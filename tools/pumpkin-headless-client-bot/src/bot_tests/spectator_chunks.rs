use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use pumpkin_core::{
    entity::{EntityBase, player::Player},
    server::Server,
};
use pumpkin_data::{
    dimension::Dimension,
    game_rules::{GameRule, GameRuleValue},
    packet::CURRENT_MC_VERSION,
};
use pumpkin_protocol::{
    ServerPacket,
    java::{
        client::play::{CChunkBatchEnd, CChunkData, CPlayerPosition},
        server::play::{SChunkBatch, SConfirmTeleport},
    },
    packet::MultiVersionJavaPacket,
};
use pumpkin_util::{GameMode, math::vector3::Vector3};
use tokio::{sync::Notify, task::JoinHandle};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const BOT_NAME: &str = "SpectatorBot";

type Received = Arc<Mutex<HashSet<(i32, i32)>>>;

fn got(received: &Received) -> std::sync::MutexGuard<'_, HashSet<(i32, i32)>> {
    received
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Reads the bot's packets like a real client: records the column of every chunk packet, acknowledges
/// every batch and every server teleport.
fn read_chunks(mut bot: HeadlessBot, received: Received) -> (Arc<Notify>, JoinHandle<()>) {
    let stop = Arc::new(Notify::new());
    let stopper = stop.clone();
    let handle = tokio::spawn(async move {
        let chunk_id = CChunkData::to_id(CURRENT_MC_VERSION);
        let end_id = CChunkBatchEnd::to_id(CURRENT_MC_VERSION);
        let position_id = CPlayerPosition::to_id(CURRENT_MC_VERSION);
        loop {
            tokio::select! {
                () = stopper.notified() => break,
                pkt = bot.next_packet() => {
                    let Ok(pkt) = pkt else { break };
                    if pkt.id == chunk_id && pkt.payload.len() >= 8 {
                        let x = i32::from_be_bytes([
                            pkt.payload[0],
                            pkt.payload[1],
                            pkt.payload[2],
                            pkt.payload[3],
                        ]);
                        let z = i32::from_be_bytes([
                            pkt.payload[4],
                            pkt.payload[5],
                            pkt.payload[6],
                            pkt.payload[7],
                        ]);
                        got(&received).insert((x, z));
                    } else if pkt.id == end_id {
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

fn set_rule(world: &Arc<pumpkin_core::world::World>, value: bool) {
    world.set_game_rule(
        &GameRule::SpectatorsGenerateChunks,
        GameRuleValue::Bool(value),
    );
}

async fn tick(server: &Arc<Server>, n: usize) {
    for _ in 0..n {
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

fn holds_tickets(player: &Arc<Player>) -> bool {
    player
        .held_chunk_tickets
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some_and(|(_, view, _)| view.is_some())
}

/// Waits (server ticking) until the bot received the column at `chunk`.
/// Real time, not ticks: a far zone has to be generated, which takes seconds in a debug build under load.
async fn wait_for(server: &Arc<Server>, received: &Received, chunk: (i32, i32)) -> bool {
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline {
        if got(received).contains(&chunk) {
            return true;
        }
        tick(server, 1).await;
    }
    false
}

/// With `spectators_generate_chunks = false`, vanilla `ChunkMap.move` and `updatePlayerStatus` follow
/// `skipPlayer` (spectator and rule off) on every change of game mode, not only on a move:
/// - a far spectator holds no ticket and receives nothing of an unloaded zone (vanilla behaviour);
/// - a spectator who goes back to survival is registered again and receives the chunks around him,
///   even if he does not change chunk.
pub async fn run_spectator_chunks_test(
    server: &Arc<Server>,
    addr: std::net::SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let bot = HeadlessBot::connect_and_join(addr, BOT_NAME).await?;
    let mut player = None;
    for _ in 0..MAX_POLL_TICKS {
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
        player = world.get_player_by_name(BOT_NAME);
        if player.is_some() {
            break;
        }
    }
    let Some(player) = player else {
        return Err(format!("Could not find '{BOT_NAME}' in Overworld"));
    };
    for _ in 0..MAX_POLL_TICKS {
        if player.has_client_loaded() {
            break;
        }
        tick(server, 1).await;
    }

    let received: Received = Arc::default();
    let (stop, handle) = read_chunks(bot, received.clone());
    set_rule(&world, false);
    let result = scenario(server, &world, &player, &received, summary_lines).await;
    set_rule(&world, true);
    player.set_gamemode(GameMode::Survival);
    stop.notify_one();
    let _ = handle.await;
    result
}

async fn scenario(
    server: &Arc<Server>,
    world: &Arc<pumpkin_core::world::World>,
    player: &Arc<Player>,
    received: &Received,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let _ = world;
    let from = player.get_entity().pos.load();
    tick(server, 40).await;

    // 1. Spectator far from everybody, rule off: vanilla gives no ticket, so an unloaded zone stays empty.
    player.set_gamemode(GameMode::Spectator);
    let zone_a = Vector3::new(from.x + 6400.0, from.y, from.z);
    player.request_teleport(zone_a, 0.0, 0.0);
    tick(server, 60).await;
    let chunk_a = player.get_entity().chunk_pos.load();
    if holds_tickets(player) {
        return Err("spectator_chunks: a far spectator still holds chunk tickets".into());
    }
    if got(received).contains(&(chunk_a.x, chunk_a.y)) {
        return Err(
            "spectator_chunks: a far spectator received a chunk nobody keeps loaded".into(),
        );
    }
    summary_lines.push("[PASS] bot:far_spectator_gets_no_chunks_of_unloaded_zone".to_string());

    // 2. Arena order: teleport while spectator to another unloaded zone, then back to survival in place.
    let zone_b = Vector3::new(from.x, from.y, from.z + 6400.0);
    player.request_teleport(zone_b, 0.0, 0.0);
    tick(server, 40).await;
    let chunk_b = player.get_entity().chunk_pos.load();
    player.set_gamemode(GameMode::Survival);
    if !wait_for(server, received, (chunk_b.x, chunk_b.y)).await {
        return Err(format!(
            "spectator_chunks: back in survival at {chunk_b:?}, the client never received the chunk it stands in \
             (tickets held: {})",
            holds_tickets(player)
        ));
    }
    if !holds_tickets(player) {
        return Err("spectator_chunks: back in survival, the player holds no chunk ticket".into());
    }
    summary_lines.push("[PASS] bot:spectator_back_to_survival_gets_chunks".to_string());

    // 3. Back to survival, then a walk to another unloaded zone: chunks follow.
    let zone_c = Vector3::new(from.x - 6400.0, from.y, from.z);
    player.set_gamemode(GameMode::Spectator);
    player.request_teleport(zone_c, 0.0, 0.0);
    tick(server, 40).await;
    player.set_gamemode(GameMode::Survival);
    let chunk_c = player.get_entity().chunk_pos.load();
    if !wait_for(server, received, (chunk_c.x, chunk_c.y)).await {
        return Err(format!(
            "spectator_chunks: spectator -> survival in place at {chunk_c:?} received no chunk \
             (tickets held: {}, columns received since the join: {})",
            holds_tickets(player),
            got(received).len()
        ));
    }
    summary_lines.push("[PASS] bot:spectator_to_survival_in_place_gets_chunks".to_string());
    Ok(())
}
