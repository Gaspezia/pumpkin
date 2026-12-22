//! What the other players see in a player's hands (patch 90, Backlogs#424). The main hand lives in the
//! inventory, not in `entity_equipment`: a player who came into range, or respawned, was shown with an empty
//! hand, and a held stack changed without a slot change (pickup, last item thrown or eaten, command) was not
//! told to anyone. Vanilla sends every slot in `ServerEntity.sendPairingData` and compares the equipment at
//! each tick (`LivingEntity.detectEquipmentUpdates`).
//! A real client watches the player, everything goes through `server.tick()` (the path of production).

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use pumpkin_core::{entity::player::Player, server::Server};
use pumpkin_data::{
    data_component_impl::{ContainerImpl, EquipmentSlot},
    item::Item,
    item_stack::ItemStack,
    packet::CURRENT_MC_VERSION,
};
use pumpkin_inventory::{inventory::Inventory, player::player_inventory::PlayerInventory};
use pumpkin_protocol::{
    ServerPacket,
    java::{
        client::play::{CChunkBatchEnd, CPlayerPosition, CSetEquipment},
        server::play::{SChunkBatch, SConfirmTeleport},
    },
    packet::MultiVersionJavaPacket,
};
use pumpkin_util::{GameMode, math::vector3::Vector3};
use tokio::{sync::Notify, task::JoinHandle};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const MAIN_HAND: i8 = 0;
const OFF_HAND: i8 = 1;
const HEAD: i8 = 5;

/// Ticks (10 ms each) to wait for a first packet, then to catch one that should not come.
const MAX_WAIT_TICKS: usize = 200;
const QUIET_TICKS: usize = 20;

/// An equipment slot told to the watcher.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Seen {
    entity: i32,
    slot: i8,
    count: u8,
    item: u16,
}

type Log = Arc<Mutex<Vec<Seen>>>;

fn record(log: &Log, id: i32, payload: &[u8]) {
    if id != CSetEquipment::to_id(CURRENT_MC_VERSION) {
        return;
    }
    let mut bytes = payload;
    let Ok(packet) = CSetEquipment::read(&mut bytes, &CURRENT_MC_VERSION) else {
        return;
    };
    let mut log = log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for (slot, stack) in packet.equipment {
        log.push(Seen {
            entity: packet.entity_id.0,
            slot,
            count: stack.0.item_count,
            item: if stack.0.is_empty() {
                0
            } else {
                stack.0.item.id
            },
        });
    }
}

/// Reads the bot's packets like a client (acknowledges batches and teleports) and logs the equipment.
fn run_client(mut bot: HeadlessBot, log: Log) -> (Arc<Notify>, JoinHandle<()>) {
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
    Err(format!("held_item_broadcast: could not find '{name}'"))
}

fn seen(log: &Log, entity: i32, slot: i8) -> Vec<(u8, u16)> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|seen| seen.entity == entity && seen.slot == slot)
        .map(|seen| (seen.count, seen.item))
        .collect()
}

/// Runs `change` and returns what the watcher is told about `entity` and `slot`: waits for a first
/// announcement, then long enough to catch a duplicate. With none, the whole wait goes by.
async fn told(
    server: &Arc<Server>,
    log: &Log,
    (entity, slot): (i32, i8),
    change: impl FnOnce(),
) -> Vec<(u8, u16)> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
    change();
    for _ in 0..MAX_WAIT_TICKS {
        tick(server, 1).await;
        if !seen(log, entity, slot).is_empty() {
            break;
        }
    }
    tick(server, QUIET_TICKS).await;
    seen(log, entity, slot)
}

pub async fn run_held_item_broadcast_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (holder_log, watcher_log) = (Log::default(), Log::default());
    let holder_bot = HeadlessBot::connect_and_join(addr, "HolderBot").await?;
    let (stop_holder, holder_reader) = run_client(holder_bot, holder_log.clone());
    let watcher_bot = HeadlessBot::connect_and_join(addr, "WatcherBot").await?;
    let (stop_watcher, watcher_reader) = run_client(watcher_bot, watcher_log.clone());

    let result = scenarios(server, &holder_log, &watcher_log, summary_lines).await;

    stop_holder.notify_one();
    stop_watcher.notify_one();
    let _ = holder_reader.await;
    let _ = watcher_reader.await;
    result
}

#[allow(clippy::too_many_lines)]
async fn scenarios(
    server: &Arc<Server>,
    holder_log: &Log,
    log: &Log,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let holder = find_player(server, "HolderBot").await?;
    let watcher = find_player(server, "WatcherBot").await?;
    // Past the load window of the join.
    tick(server, 80).await;
    holder.set_gamemode(GameMode::Survival);
    let home = holder.position();
    watcher.request_teleport(home.add(&Vector3::new(2.0, 0.0, 0.0)), 0.0, 0.0);
    tick(server, 40).await;

    let id = holder.entity_id();
    let (hand, off_hand, head) = ((id, MAIN_HAND), (id, OFF_HAND), (id, HEAD));
    let inventory = holder.inventory().clone();
    let sword = Item::IRON_SWORD.id;
    // Every scenario runs, so a failure of one does not hide the others.
    let mut failures: Vec<String> = Vec::new();
    let mut check = |label: &str, got: &[(u8, u16)], want: &[(u8, u16)]| {
        if got == want {
            summary_lines.push(format!("[PASS] bot:held_item_{label}"));
        } else {
            failures.push(format!(
                "held_item_broadcast[{label}]: the watcher was told {got:?}, expected {want:?}"
            ));
        }
    };

    // Written like a pickup, a `/give` or a `/clear` does: straight in the inventory, same slot held.
    let got = told(server, log, hand, || {
        inventory.set_held_item(ItemStack::new(1, &Item::IRON_SWORD));
    })
    .await;
    check("picked_up", &got, &[(1, sword)]);

    let got = told(server, log, hand, || {}).await;
    check("unchanged_is_not_sent_again", &got, &[]);

    // The paths that already broadcast must not do it twice.
    let got = told(server, log, hand, || {
        let stack = ItemStack::new(3, &Item::SNOWBALL);
        let slot = inventory.get_selected_slot() as usize;
        inventory.set_stack(slot, stack.clone());
        holder.sync_hand_slot(slot, stack);
    })
    .await;
    check("synced_once", &got, &[(3, Item::SNOWBALL.id)]);

    let got = told(server, log, hand, || {
        inventory.set_held_item(ItemStack::EMPTY.clone());
    })
    .await;
    check("last_item_used", &got, &[(0, 0)]);

    // A filled container is equal to itself: told once, not at every tick.
    let got = told(server, log, hand, || {
        let mut shulker = ItemStack::new(1, &Item::SHULKER_BOX);
        shulker.set_data_component(ContainerImpl {
            items: vec![(0, ItemStack::new(5, &Item::STONE))],
        });
        inventory.set_held_item(shulker);
    })
    .await;
    check("filled_container_once", &got, &[(1, Item::SHULKER_BOX.id)]);

    let got = told(server, log, off_hand, || {
        inventory.set_slot(
            PlayerInventory::OFF_HAND_SLOT,
            ItemStack::new(1, &Item::SHIELD),
        );
    })
    .await;
    check("off_hand", &got, &[(1, Item::SHIELD.id)]);

    // Out of range, then back: the hand comes with the player, along with the rest.
    let helmet = inventory
        .equipment_slot_index(&EquipmentSlot::HEAD)
        .ok_or("held_item_broadcast: no head slot")?;
    let got = told(server, log, head, || {
        inventory.set_held_item(ItemStack::new(1, &Item::IRON_SWORD));
        inventory.set_slot(helmet, ItemStack::new(1, &Item::IRON_HELMET));
    })
    .await;
    check("helmet", &got, &[(1, Item::IRON_HELMET.id)]);
    let tracked = holder
        .world()
        .entity_tracker
        .get_tracked_entity(id)
        .ok_or("held_item_broadcast: the holder is not tracked")?;
    let watcher_id = watcher.gameprofile.id;
    watcher.request_teleport(home.add(&Vector3::new(600.0, 0.0, 0.0)), 0.0, 0.0);
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        if !tracked.is_seen_by(&watcher_id) {
            break;
        }
    }
    if tracked.is_seen_by(&watcher_id) {
        failures.push("held_item_broadcast: still tracked from 600 blocks away".to_string());
        return Err(failures.join("\n"));
    }
    let got = told(server, log, hand, || {
        watcher.request_teleport(home.add(&Vector3::new(2.0, 0.0, 0.0)), 0.0, 0.0);
    })
    .await;
    check("back_in_range", &got, &[(1, sword)]);
    check(
        "back_in_range_helmet",
        &seen(log, id, HEAD),
        &[(1, Item::IRON_HELMET.id)],
    );

    // Paired while the equipment is being written elsewhere: nothing can be read then, so the next tick
    // of the holder tells it.
    let got = told(server, log, hand, || {
        watcher.hide_player(holder.gameprofile.id);
        let _busy = inventory
            .entity_equipment
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        watcher.show_player(holder.gameprofile.id);
    })
    .await;
    check("paired_while_busy", &got, &[(1, sword)]);
    check(
        "paired_while_busy_helmet",
        &seen(log, id, HEAD),
        &[(1, Item::IRON_HELMET.id)],
    );

    // A spectator is not shown to the others, so neither is what it holds. An invisible player is another
    // matter: vanilla still sends its equipment, and the client still draws it.
    holder.set_gamemode(GameMode::Spectator);
    tick(server, QUIET_TICKS).await;
    let got = told(server, log, hand, || {
        inventory.set_held_item(ItemStack::new(1, &Item::DIAMOND_SWORD));
    })
    .await;
    check("spectator_is_not_told", &got, &[]);
    let got = told(server, log, hand, || {
        holder.set_gamemode(GameMode::Survival);
    })
    .await;
    check("back_from_spectator", &got, &[(1, Item::DIAMOND_SWORD.id)]);

    // Vanilla `sendToTrackingPlayers`: never to the player itself.
    let own = holder_log
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|seen| seen.entity == id)
        .count();
    if own != 0 {
        failures.push(format!(
            "held_item_broadcast[own]: the holder was told {own} times about its own equipment"
        ));
    }

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
