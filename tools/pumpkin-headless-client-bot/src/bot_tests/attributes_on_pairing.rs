//! The attributes of a living entity told to a player who starts watching it (patch 92, Backlogs#458):
//! without them an entity with a changed scale keeps its normal size for a newcomer. Vanilla
//! `ServerEntity.sendPairingData` sends the syncable ones after the metadata and before the equipment.
//! Two real clients, everything goes through `server.tick()` (the path of production).

use std::{
    net::SocketAddr,
    sync::{Arc, Mutex},
    time::Duration,
};

use pumpkin_core::{
    entity::{
        Entity, EntityBase,
        attributes::{Modifier, ModifierOperation},
        item::ItemEntity,
        living::LivingEntity,
        passive::sheep::SheepEntity,
        player::Player,
    },
    server::Server,
};
use pumpkin_data::{
    attributes::Attributes, data_component_impl::EquipmentSlot, entity::EntityType, item::Item,
    item_stack::ItemStack, packet::CURRENT_MC_VERSION,
};
use pumpkin_protocol::{
    ServerPacket,
    java::{
        client::play::{
            CChunkBatchEnd, CPlayerPosition, CSetEntityMetadata, CSetEquipment, CSpawnEntity,
            CUpdateAttributes, Property,
        },
        server::play::{SChunkBatch, SConfirmTeleport},
    },
    packet::MultiVersionJavaPacket,
    ser::NetworkReadExt,
};
use pumpkin_util::{GameMode, math::vector3::Vector3};
use tokio::{sync::Notify, task::JoinHandle};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const SCALE_MODIFIER: &str = "test:scale";

#[derive(Clone, Debug, PartialEq)]
enum Kind {
    Spawn,
    Metadata,
    Attributes(Vec<Property>),
    Equipment,
}

type Log = Arc<Mutex<Vec<(i32, Kind)>>>;

fn record(log: &Log, id: i32, payload: &[u8]) {
    let mut bytes = payload;
    let (entity, kind) = if id == CUpdateAttributes::to_id(CURRENT_MC_VERSION) {
        let Ok(packet) = CUpdateAttributes::read(&mut bytes, &CURRENT_MC_VERSION) else {
            return;
        };
        (packet.entity_id.0, Kind::Attributes(packet.properties))
    } else {
        let kind = if id == CSpawnEntity::to_id(CURRENT_MC_VERSION) {
            Kind::Spawn
        } else if id == CSetEntityMetadata::to_id(CURRENT_MC_VERSION) {
            Kind::Metadata
        } else if id == CSetEquipment::to_id(CURRENT_MC_VERSION) {
            Kind::Equipment
        } else {
            return;
        };
        let Ok(entity) = bytes.get_var_int() else {
            return;
        };
        (entity.0, kind)
    };
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .push((entity, kind));
}

/// Reads the bot's packets like a client (acknowledges batches and teleports) and logs them.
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
    Err(format!("attributes_on_pairing: could not find '{name}'"))
}

fn clear(log: &Log) {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clear();
}

fn packets(log: &Log, entity: i32) -> Vec<Kind> {
    log.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter(|(id, _)| *id == entity)
        .map(|(_, kind)| kind.clone())
        .collect()
}

fn attribute_packets(kinds: &[Kind]) -> Vec<&Vec<Property>> {
    kinds
        .iter()
        .filter_map(|kind| match kind {
            Kind::Attributes(properties) => Some(properties),
            _ => None,
        })
        .collect()
}

/// Sets the scale without telling anyone, so that only the pairing can.
fn set_scale(living: &LivingEntity) {
    living.update_attribute(&Attributes::SCALE, |scale| {
        scale.base_value = 2.0;
        scale.add_or_replace_modifier(Modifier {
            id: SCALE_MODIFIER.to_string(),
            amount: 0.5,
            operation: ModifierOperation::MultiplyTotal,
        });
    });
}

fn has_scale(properties: &[Property]) -> bool {
    properties.iter().any(|property| {
        property.id.0 == i32::from(Attributes::SCALE.id)
            && (property.value - 2.0).abs() < f64::EPSILON
            && property.modifiers.iter().any(|m| {
                m.id == SCALE_MODIFIER && (m.amount - 0.5).abs() < f64::EPSILON && m.operation == 2
            })
    })
}

pub async fn run_attributes_on_pairing_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (first_log, watcher_log) = (Log::default(), Log::default());
    let first_bot = HeadlessBot::connect_and_join(addr, "FirstBot").await?;
    let (stop_first, first_reader) = run_client(first_bot, first_log.clone());
    let watcher_bot = HeadlessBot::connect_and_join(addr, "LateBot").await?;
    let (stop_watcher, watcher_reader) = run_client(watcher_bot, watcher_log.clone());

    let result = scenarios(server, &first_log, &watcher_log, summary_lines).await;

    stop_first.notify_one();
    stop_watcher.notify_one();
    let _ = first_reader.await;
    let _ = watcher_reader.await;
    result
}

async fn scenarios(
    server: &Arc<Server>,
    first_log: &Log,
    log: &Log,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let first = find_player(server, "FirstBot").await?;
    let watcher = find_player(server, "LateBot").await?;
    // Past the load window of the join.
    tick(server, 80).await;
    first.set_gamemode(GameMode::Survival);
    let home = first.position();
    let away = home.add(&Vector3::new(600.0, 0.0, 0.0));
    let near = home.add(&Vector3::new(2.0, 0.0, 0.0));
    watcher.request_teleport(away, 0.0, 0.0);
    tick(server, 40).await;

    let world = first.world();
    let sheep = SheepEntity::new(Entity::new(world.clone(), home, &EntityType::SHEEP));
    let sheep_living = &sheep.mob_entity.living_entity;
    set_scale(sheep_living);
    sheep_living
        .entity_equipment
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .put(&EquipmentSlot::HEAD, ItemStack::new(1, &Item::IRON_HELMET));
    sheep.get_entity().set_custom_name_visible(true);
    // Out of pickup reach of both players.
    let aside = home.add(&Vector3::new(-6.0, 0.0, 0.0));
    let item = Arc::new(ItemEntity::new(
        Entity::new(world.clone(), aside, &EntityType::ITEM),
        ItemStack::new(1, &Item::STONE),
    ));
    if !world.spawn_entity(sheep.clone()) || !world.spawn_entity(item.clone()) {
        return Err("attributes_on_pairing: could not spawn".to_string());
    }
    let sheep_id = sheep.get_entity().entity_id;
    let item_id = item.get_entity().entity_id;
    tick(server, 20).await;
    set_scale(&first.living_entity);
    let first_id = first.entity_id();

    // The late watcher arrives: it alone is told.
    clear(first_log);
    clear(log);
    watcher.request_teleport(near, 0.0, 0.0);
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        if !packets(log, sheep_id).is_empty() && !packets(log, first_id).is_empty() {
            break;
        }
    }
    tick(server, 20).await;

    let mut failures: Vec<String> = Vec::new();
    let mut check = |label: &str, ok: bool, got: &dyn std::fmt::Debug| {
        if ok {
            summary_lines.push(format!("[PASS] bot:attributes_on_pairing_{label}"));
        } else {
            failures.push(format!("attributes_on_pairing[{label}]: got {got:?}"));
        }
    };

    for (label, id) in [("mob", sheep_id), ("player", first_id)] {
        let kinds = packets(log, id);
        let attributes = attribute_packets(&kinds);
        check(
            label,
            attributes.len() == 1 && has_scale(attributes[0]),
            &kinds,
        );
    }

    let kinds = packets(log, sheep_id);
    let position = |wanted: fn(&Kind) -> bool| kinds.iter().position(wanted);
    let spawn = position(|k| *k == Kind::Spawn);
    let metadata = kinds.iter().rposition(|k| *k == Kind::Metadata);
    let attributes = position(|k| matches!(k, Kind::Attributes(_)));
    let equipment = position(|k| *k == Kind::Equipment);
    check(
        "order",
        spawn.is_some() && spawn < metadata && metadata < attributes && attributes < equipment,
        &kinds,
    );

    let kinds = packets(log, item_id);
    check(
        "not_living",
        kinds.contains(&Kind::Spawn) && attribute_packets(&kinds).is_empty(),
        &kinds,
    );

    let kinds = packets(first_log, sheep_id);
    check(
        "others_are_not_told",
        attribute_packets(&kinds).is_empty(),
        &kinds,
    );

    sheep.get_entity().remove();
    item.get_entity().remove();

    if failures.is_empty() {
        Ok(())
    } else {
        Err(failures.join("\n"))
    }
}
