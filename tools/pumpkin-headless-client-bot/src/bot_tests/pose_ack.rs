//! Block placement acknowledgement (patch 82). The client predicts a placed block and drops the
//! prediction when the server acknowledges the sequence of the packet (`BlockChangedAck`). Vanilla
//! (`ServerGamePacketListenerImpl.handleUseItemOn`) acknowledges even when the client is not loaded
//! yet, and always sends the clicked block and the block next to it again before the acknowledgement,
//! whatever the outcome. The fork dropped the acknowledgement of a client that is not loaded (after
//! a `teleport_world`, a death) and sent nothing for the neighbour of a cancelled placement.
//! The test drives a real client's packets through `server.tick()` (the path of production).

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use pumpkin_core::{
    entity::player::Player,
    plugin::{
        EventPriority, EventRwHandler, block::block_can_build::BlockCanBuildEvent,
        block::block_place::BlockPlaceEvent, player::player_interact_event::PlayerInteractEvent,
    },
    server::Server,
    world::BlockFlags,
};
use pumpkin_data::{Block, item::Item, item_stack::ItemStack, packet::CURRENT_MC_VERSION};
use pumpkin_protocol::{
    ServerPacket,
    codec::var_int::VarInt,
    java::{
        client::play::{CAcknowledgeBlockChange, CBlockUpdate, CChunkBatchEnd, CPlayerPosition},
        server::play::{SChunkBatch, SConfirmTeleport, SUseItem, SUseItemOn},
    },
    packet::MultiVersionJavaPacket,
    ser::NetworkReadExt,
};
use pumpkin_util::{
    GameMode,
    math::{position::BlockPos, vector3::Vector3},
};
use tokio::{
    sync::{Notify, mpsc},
    task::JoinHandle,
};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Event {
    BlockUpdate(BlockPos),
    Ack(i32),
}

type Log = Arc<Mutex<Vec<Event>>>;

enum Out {
    UseItemOn { position: BlockPos, sequence: i32 },
    UseItem { sequence: i32 },
}

/// The test plugin: cancels what it is asked to.
#[derive(Default)]
struct Canceller {
    interact: AtomicBool,
    can_build: AtomicBool,
    place: AtomicBool,
}

impl EventRwHandler<PlayerInteractEvent> for Canceller {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut PlayerInteractEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if self.interact.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
}

impl EventRwHandler<BlockCanBuildEvent> for Canceller {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut BlockCanBuildEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if self.can_build.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
}

impl EventRwHandler<BlockPlaceEvent> for Canceller {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut BlockPlaceEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if self.place.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
}

fn record(log: &Log, id: i32, payload: &[u8]) {
    let event = if id == CBlockUpdate::to_id(CURRENT_MC_VERSION) {
        let mut bytes = payload;
        bytes
            .get_block_pos(&CURRENT_MC_VERSION)
            .ok()
            .map(Event::BlockUpdate)
    } else if id == CAcknowledgeBlockChange::to_id(CURRENT_MC_VERSION) {
        let mut bytes = payload;
        bytes.get_var_int().ok().map(|seq| Event::Ack(seq.0))
    } else {
        None
    };
    if let Some(event) = event {
        log.lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(event);
    }
}

/// Reads the bot's packets like a client (acknowledges batches and teleports), logs the block
/// updates and acknowledgements, and sends the click packets it is given.
fn run_client(
    mut bot: HeadlessBot,
    log: Log,
    mut out: mpsc::UnboundedReceiver<Out>,
) -> (Arc<Notify>, JoinHandle<()>) {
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
                Some(packet) = out.recv() => {
                    let _ = match packet {
                        Out::UseItemOn { position, sequence } => {
                            bot.send_packet(&SUseItemOn {
                                hand: VarInt(0),
                                position,
                                face: VarInt(1),
                                cursor_pos: Vector3::new(0.5, 1.0, 0.5),
                                inside_block: false,
                                is_against_world_border: false,
                                sequence: VarInt(sequence),
                            })
                            .await
                        }
                        Out::UseItem { sequence } => {
                            bot.send_packet(&SUseItem {
                                hand: VarInt(0),
                                sequence: VarInt(sequence),
                                yaw: 0.0,
                                pitch: 0.0,
                            })
                            .await
                        }
                    };
                }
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
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn find_player(server: &Arc<Server>, name: &str) -> Result<Arc<Player>, String> {
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        if let Some(player) = server.get_player_by_name(name) {
            return Ok(player);
        }
    }
    Err(format!("pose_ack: could not find '{name}'"))
}

fn clear(log: &Log) {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

fn events(log: &Log) -> Vec<Event> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

/// A client that is not loaded yet (a teleport between worlds, a death) sends its clicks anyway:
/// each sequence must still be acknowledged, or the client keeps what it predicted.
async fn not_loaded(
    server: &Arc<Server>,
    player: &Arc<Player>,
    log: &Log,
    out: &mpsc::UnboundedSender<Out>,
    clicked: BlockPos,
) -> Result<(), String> {
    for (label, sequence, click) in [
        (
            "UseItemOn",
            41,
            Out::UseItemOn {
                position: clicked,
                sequence: 41,
            },
        ),
        ("UseItem", 42, Out::UseItem { sequence: 42 }),
    ] {
        clear(log);
        // The window lasts 60 ticks from here: each exchange takes far less.
        player.set_client_loaded(false);
        if player.has_client_loaded() {
            return Err("pose_ack: the player is still loaded, the scenario proves nothing".into());
        }
        out.send(click).map_err(|err| err.to_string())?;
        tick(server, 12).await;
        if !events(log).contains(&Event::Ack(sequence)) {
            return Err(format!(
                "pose_ack: {label} sequence {sequence} received while the client was not loaded was never acknowledged (got {:?})",
                events(log)
            ));
        }
        player.set_client_loaded(true);
    }
    Ok(())
}

/// A cancelled placement: the client must get the clicked block and the block next to it (where
/// it predicted the placed block) again, both before the acknowledgement.
async fn cancelled(
    server: &Arc<Server>,
    log: &Log,
    out: &mpsc::UnboundedSender<Out>,
    clicked: BlockPos,
    label: &str,
) -> Result<(), String> {
    let neighbour = clicked.up();
    clear(log);
    out.send(Out::UseItemOn {
        position: clicked,
        sequence: 51,
    })
    .map_err(|err| err.to_string())?;
    tick(server, 12).await;
    let got = events(log);
    let ack = got.iter().position(|event| *event == Event::Ack(51));
    let update = |pos: BlockPos| {
        got.iter()
            .position(|event| *event == Event::BlockUpdate(pos))
    };
    let Some(ack) = ack else {
        return Err(format!(
            "pose_ack[{label}]: sequence 51 was not acknowledged (got {got:?})"
        ));
    };
    for (what, pos) in [("clicked block", clicked), ("neighbour block", neighbour)] {
        match update(pos) {
            Some(index) if index < ack => {}
            Some(_) => {
                return Err(format!(
                    "pose_ack[{label}]: the {what} {pos:?} was sent after the acknowledgement (got {got:?})"
                ));
            }
            None => {
                return Err(format!(
                    "pose_ack[{label}]: the {what} {pos:?} was not sent again after the cancelled placement (got {got:?})"
                ));
            }
        }
    }
    Ok(())
}

pub async fn run_pose_ack_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let log = Log::default();
    let (out, out_rx) = mpsc::unbounded_channel();
    let bot = HeadlessBot::connect_and_join(addr, "PoseAckBot").await?;
    let (stop, reader) = run_client(bot, log.clone(), out_rx);

    let probe = Arc::new(Canceller::default());
    server
        .plugin_manager
        .register_blocking::<PlayerInteractEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("pose_ack_test".to_string()),
        );
    server
        .plugin_manager
        .register_blocking::<BlockCanBuildEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("pose_ack_test".to_string()),
        );
    server
        .plugin_manager
        .register_blocking::<BlockPlaceEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("pose_ack_test".to_string()),
        );

    let result = async {
        let player = find_player(server, "PoseAckBot").await?;
        // Past the load window of the join.
        tick(server, 80).await;
        player.set_gamemode(GameMode::Survival);
        player
            .inventory()
            .set_held_item(ItemStack::new(8, &Item::TNT));

        // A stone block two blocks away, air above it.
        let world = player.world();
        let clicked = player
            .position()
            .to_block_pos()
            .down()
            .offset(Vector3::new(2, 0, 0));
        world.set_block_state(
            &clicked,
            Block::STONE.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        world.set_block_state(
            &clicked.up(),
            Block::AIR.default_state.id,
            BlockFlags::NOTIFY_ALL,
        );
        tick(server, 5).await;

        // Both scenarios always run, so a failure of the first does not hide the second.
        let mut failures: Vec<String> = Vec::new();
        match not_loaded(server, &player, &log, &out, clicked).await {
            Ok(()) => summary_lines.push("[PASS] bot:pose_ack_client_not_loaded".to_string()),
            Err(err) => failures.push(err),
        }
        player.set_client_loaded(true);

        let mut cancelled_ok = true;
        for (label, flag) in [
            ("interact", &probe.interact),
            ("can_build", &probe.can_build),
            ("place", &probe.place),
        ] {
            flag.store(true, Ordering::SeqCst);
            let outcome = cancelled(server, &log, &out, clicked, label).await;
            flag.store(false, Ordering::SeqCst);
            if let Err(err) = outcome {
                cancelled_ok = false;
                failures.push(err);
            }
        }
        if cancelled_ok {
            summary_lines.push("[PASS] bot:pose_cancelled_resends_neighbour".to_string());
        }
        if !failures.is_empty() {
            return Err(failures.join("\n"));
        }
        Ok(())
    }
    .await;

    stop.notify_one();
    let _ = reader.await;
    result
}
