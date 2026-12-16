use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::Duration,
};

use pumpkin_core::{entity::EntityBase, entity::player::Player, server::Server, world::World};
use pumpkin_data::{dimension::Dimension, packet::CURRENT_MC_VERSION};
use pumpkin_protocol::{
    ServerPacket,
    java::{
        client::play::{CChunkBatchEnd, CPlayerPosition, CRemoveEntities, CRespawn, CSpawnEntity},
        server::play::{SChunkBatch, SConfirmTeleport},
    },
    packet::MultiVersionJavaPacket,
};
use pumpkin_util::math::vector3::Vector3;
use tokio::{sync::Notify, task::JoinHandle};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const ROUNDS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
enum Event {
    Respawn(String),
    Spawn(i32),
    Remove(i32),
}

type Log = Arc<Mutex<Vec<Event>>>;

fn read_var_int(bytes: &mut &[u8]) -> Option<i32> {
    let mut value = 0i32;
    for shift in (0..35).step_by(7) {
        let (&byte, rest) = bytes.split_first()?;
        *bytes = rest;
        value |= i32::from(byte & 0x7F) << shift;
        if byte & 0x80 == 0 {
            return Some(value);
        }
    }
    None
}

fn record(log: &Log, id: i32, payload: &[u8]) {
    let event = if id == CRespawn::to_id(CURRENT_MC_VERSION) {
        CRespawn::read(&mut &payload[..], &CURRENT_MC_VERSION)
            .ok()
            .map(|respawn| Event::Respawn(respawn.player_spawn_info.world_name().to_string()))
    } else if id == CSpawnEntity::to_id(CURRENT_MC_VERSION) {
        read_var_int(&mut &payload[..]).map(Event::Spawn)
    } else {
        None
    };
    let mut log = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(event) = event {
        log.push(event);
    } else if id == CRemoveEntities::to_id(CURRENT_MC_VERSION) {
        let mut bytes = payload;
        let count = read_var_int(&mut bytes).unwrap_or(0);
        for _ in 0..count {
            if let Some(entity) = read_var_int(&mut bytes) {
                log.push(Event::Remove(entity));
            }
        }
    }
}

/// Reads the bot's packets like a client: acknowledges batches and teleports, and logs what
/// concerns its world and its entities.
fn read_packets(mut bot: HeadlessBot, log: Log) -> (Arc<Notify>, JoinHandle<()>) {
    for (id, payload) in std::mem::take(&mut bot.join_packets) {
        record(&log, id, &payload);
    }
    let stop = Arc::new(Notify::new());
    let stopper = stop.clone();
    let handle = tokio::spawn(async move {
        let end_id = CChunkBatchEnd::to_id(CURRENT_MC_VERSION);
        let position_id = CPlayerPosition::to_id(CURRENT_MC_VERSION);
        loop {
            tokio::select! {
                () = stopper.notified() => break,
                pkt = bot.next_packet() => {
                    let Ok(pkt) = pkt else { break };
                    record(&log, pkt.id, &pkt.payload);
                    if pkt.id == end_id {
                        let _ = bot.send_packet(&SChunkBatch { chunks_per_tick: 25.0 }).await;
                    } else if pkt.id == position_id {
                        let mut slice = &pkt.payload[..];
                        if let Ok(p) = CPlayerPosition::read(&mut slice, &CURRENT_MC_VERSION) {
                            let _ = bot.send_packet(&SConfirmTeleport {
                                teleport_id: p.teleport_id,
                                position: p.position,
                                yaw: p.yaw,
                                pitch: p.pitch,
                            }).await;
                        }
                    }
                }
            }
        }
    });
    (stop, handle)
}

async fn tick(server: &Arc<Server>, n: usize) {
    for _ in 0..n {
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

async fn find_player(server: &Arc<Server>, name: &str) -> Result<Arc<Player>, String> {
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        if let Some(player) = server.get_player_by_name(name) {
            return Ok(player);
        }
    }
    Err(format!("Could not find '{name}'"))
}

/// What a client that rebuilds its world on a world name change knows after the log: the entities
/// spawned since the last `CRespawn`, minus the removed ones.
fn known_entities(log: &Log) -> (Option<String>, HashSet<i32>) {
    let log = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut world = None;
    let mut known = HashSet::new();
    for event in log.iter() {
        match event {
            Event::Respawn(name) => {
                if world.as_ref() != Some(name) {
                    known.clear();
                }
                world = Some(name.clone());
            }
            Event::Spawn(id) => {
                known.insert(*id);
            }
            Event::Remove(id) => {
                known.remove(id);
            }
        }
    }
    (world, known)
}

async fn move_both(
    server: &Arc<Server>,
    players: [&Arc<Player>; 2],
    to: &Arc<World>,
) -> Result<(), String> {
    let tasks: Vec<_> = players
        .iter()
        .map(|player| {
            let player = (*player).clone();
            let to = to.clone();
            let position: Vector3<f64> = player.get_entity().pos.load();
            tokio::spawn(async move { player.teleport_world(to, position, None, None).await })
        })
        .collect();
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        if tasks.iter().all(JoinHandle::is_finished) {
            break;
        }
    }
    for task in tasks {
        task.await
            .map_err(|err| format!("world_key: teleport_world failed: {err}"))?;
    }
    tick(server, 30).await;
    Ok(())
}

/// Two players change world at the same time, back and forth. Each must announce its new world under
/// a key of its own (a client keeps its world, and the chunks of it, under the same key) and end up
/// knowing the other player, whose spawn must not be sent before the `CRespawn` that wipes it.
pub async fn run_world_key_test(
    server: &Arc<Server>,
    addr: std::net::SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (log_a, log_b): (Log, Log) = (Log::default(), Log::default());
    let bot_a = HeadlessBot::connect_and_join(addr, "KeyBotA").await?;
    let (stop_a, reader_a) = read_packets(bot_a, log_a.clone());
    let bot_b = HeadlessBot::connect_and_join(addr, "KeyBotB").await?;
    let (stop_b, reader_b) = read_packets(bot_b, log_b.clone());

    let result = async {
        let a = find_player(server, "KeyBotA").await?;
        let b = find_player(server, "KeyBotB").await?;
        let default_world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let created = server.create_world("void/WorldKeyTest".to_string(), Dimension::OVERWORLD);
        if created.world_key() == default_world.world_key() {
            return Err(format!(
                "world_key: the created world is announced as {:?}, like the default world",
                created.world_key()
            ));
        }
        tick(server, 60).await;
        let (id_a, id_b) = (a.get_entity().entity_id, b.get_entity().entity_id);

        for round in 0..ROUNDS {
            let target = if round % 2 == 0 { &created } else { &default_world };
            move_both(server, [&a, &b], target).await?;
            for (name, log, other) in [("A", &log_a, id_b), ("B", &log_b, id_a)] {
                let (world, known) = known_entities(log);
                if world.as_deref() != Some(target.world_key().as_str()) {
                    return Err(format!(
                        "world_key: round {round}, client {name} announced {world:?}, expected {:?}",
                        target.world_key()
                    ));
                }
                if !known.contains(&other) {
                    return Err(format!(
                        "world_key: round {round}, client {name} does not know the other player after its respawn"
                    ));
                }
            }
        }
        Ok(())
    }
    .await;

    stop_a.notify_one();
    stop_b.notify_one();
    let _ = reader_a.await;
    let _ = reader_b.await;
    result?;
    summary_lines.push("[PASS] bot:world_key_own_per_world_two_players".to_string());
    Ok(())
}
