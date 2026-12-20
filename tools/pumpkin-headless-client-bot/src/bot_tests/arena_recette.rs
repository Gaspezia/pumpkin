//! Arena Rust staging acceptance (Backlogs): the world border seen by the client, the break sound
//! of a thrown potion, the live combat mode switch and an arrow against a victim on 1 HP.
//! Each test goes through the code the server runs (packets read by a real client connection).

use std::{
    net::SocketAddr,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bytes::Bytes;
use pumpkin_config::CombatMode;
use pumpkin_core::{
    entity::{
        Entity, EntityBase,
        player::Player,
        projectile::{
            ProjectileHit,
            arrow::{ArrowEntity, ArrowPickup},
            splash_potion::SplashPotionEntity,
        },
    },
    plugin::player::player_item_consume::PlayerItemConsumeEvent,
    plugin::{
        EventPriority, EventRwHandler, entity::entity_damage_by_entity::EntityDamageByEntityEvent,
    },
    server::Server,
    world::BlockFlags,
};
use pumpkin_data::{
    Block, attributes::Attributes, data_component::DataComponent,
    data_component_impl::PotionContentsImpl, dimension::Dimension, effect::StatusEffect,
    entity::EntityType, item::Item, item_stack::ItemStack, packet::CURRENT_MC_VERSION,
    potion::Potion,
};
use pumpkin_protocol::{
    java::client::play::{CInitializeWorldBorder, CSetBorderLerpSize, CWorldEvent},
    packet::MultiVersionJavaPacket,
};
use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
use tokio::{sync::Notify, task::JoinHandle};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

pub async fn run_arena_recette_tests(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    potion_break_sound(server, addr, summary_lines).await?;
    border_in_ticks(server, addr, summary_lines).await?;
    combat_mode_switch(server, addr, summary_lines).await?;
    arrow_on_one_heart(server, addr, summary_lines).await?;
    consume_slot_change(server, addr, summary_lines).await?;
    consume_slot_change_to_other_potion(server, addr, summary_lines).await?;
    item_consume_at_the_end(server, addr, summary_lines).await?;
    Ok(())
}

async fn tick(server: &Arc<Server>, n: usize) {
    for _ in 0..n {
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

async fn join(
    server: &Arc<Server>,
    addr: SocketAddr,
    name: &str,
) -> Result<(HeadlessBot, Arc<Player>), String> {
    let bot = HeadlessBot::connect_and_join(addr, name).await?;
    for _ in 0..MAX_POLL_TICKS {
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
        if let Some(player) = server.get_player_by_name(name) {
            return Ok((bot, player));
        }
    }
    Err(format!("could not find '{name}' on the server"))
}

/// Reads a bot's packets in the background, keeping the ones whose id is in `ids`.
struct Collector {
    stop: Arc<Notify>,
    handle: JoinHandle<(HeadlessBot, Vec<(i32, Bytes)>)>,
}

fn collect(mut bot: HeadlessBot, ids: Vec<i32>) -> Collector {
    let stop = Arc::new(Notify::new());
    let stopper = stop.clone();
    let handle = tokio::spawn(async move {
        let mut found: Vec<(i32, Bytes)> = bot
            .join_packets
            .iter()
            .filter(|(id, _)| ids.contains(id))
            .cloned()
            .collect();
        loop {
            tokio::select! {
                () = stopper.notified() => break,
                pkt = bot.next_packet() => match pkt {
                    Ok(pkt) if ids.contains(&pkt.id) => found.push((pkt.id, pkt.payload)),
                    Ok(_) => {}
                    Err(_) => break,
                },
            }
        }
        (bot, found)
    });
    Collector { stop, handle }
}

impl Collector {
    async fn finish(self) -> Result<(HeadlessBot, Vec<(i32, Bytes)>), String> {
        self.stop.notify_one();
        self.handle
            .await
            .map_err(|err| format!("packet collector task failed: {err}"))
    }
}

fn var_long(bytes: &[u8]) -> i64 {
    let mut value = 0i64;
    for (i, b) in bytes.iter().enumerate() {
        value |= i64::from(b & 0x7f) << (7 * i);
        if b & 0x80 == 0 {
            break;
        }
    }
    value
}

fn potion_stack(potion: &Potion) -> ItemStack {
    potion_stack_of(&Item::SPLASH_POTION, potion)
}

fn potion_stack_of(item: &'static Item, potion: &Potion) -> ItemStack {
    ItemStack::new_with_component(
        1,
        item,
        vec![(
            DataComponent::PotionContents,
            Some(Box::new(PotionContentsImpl {
                potion_id: Some(i32::from(potion.id)),
                custom_color: None,
                custom_effects: Vec::new(),
                custom_name: None,
            }) as Box<_>),
        )],
    )
}

/// Vanilla sends the break sound of a splash potion as its own level event (1053 for effects,
/// 1054 for instant ones); 2002/2007 are only the particles, so the client heard nothing.
async fn potion_break_sound(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (bot, player) = join(server, addr, "PotionBot").await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let at = player.get_entity().pos.load();
    let collector = collect(bot, vec![CWorldEvent::to_id(CURRENT_MC_VERSION)]);

    let throw = |potion: &Potion, silent: bool| {
        let entity =
            SplashPotionEntity::new(Entity::new(world.clone(), at, &EntityType::SPLASH_POTION));
        *entity
            .item_stack
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = potion_stack(potion);
        entity.get_entity().silent.store(silent, Ordering::Relaxed);
        entity.on_hit(ProjectileHit::Block {
            pos: BlockPos(Vector3::new(at.x as i32, at.y as i32 - 1, at.z as i32)),
            face: pumpkin_data::BlockDirection::Up,
            hit_pos: at,
            normal: Vector3::new(0.0, 1.0, 0.0),
            world_border: false,
        });
    };
    throw(&Potion::AWKWARD, true); // silent: particles only
    throw(&Potion::AWKWARD, false); // 2002 then 1053
    throw(&Potion::HARMING, false); // 2007 then 1054
    tick(server, 20).await;

    let (_bot, packets) = collector.finish().await?;
    let events: Vec<i32> = packets
        .iter()
        .map(|(_, p)| i32::from_be_bytes([p[0], p[1], p[2], p[3]]))
        .collect();
    let count = |e: i32| events.iter().filter(|x| **x == e).count();
    if count(2002) != 2 || count(2007) != 1 || count(1053) != 1 || count(1054) != 1 {
        return Err(format!(
            "potion_break_sound: expected one 1053 and one 1054 (none for the silent potion), got level events {events:?}"
        ));
    }
    summary_lines.push("[PASS] bot:splash_potion_break_sound".to_string());
    Ok(())
}

/// The client counts a border transition in game ticks. A 30 s shrink must reach it as 600, also
/// for a player who joins while it runs (the remaining ticks), not as 30000 milliseconds.
async fn border_in_ticks(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (bot, _player) = join(server, addr, "BorderA").await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let collector = collect(bot, vec![CSetBorderLerpSize::to_id(CURRENT_MC_VERSION)]);
    let set_border = |diameter: f64, ticks: Option<i64>| {
        world
            .worldborder
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .set_diameter(&world, diameter, ticks);
    };
    set_border(200.0, None);
    set_border(100.0, Some(600));
    tick(server, 20).await;
    let (bot_a, packets) = collector.finish().await?;
    let lerp = packets
        .first()
        .map(|(_, p)| var_long(&p[16..]))
        .ok_or("border: no set_border_lerp_size reached the client")?;
    if lerp != 600 {
        return Err(format!(
            "border: a 30 s shrink reached the client as {lerp}, expected 600 ticks"
        ));
    }

    // A second player joining mid-transition.
    let bot_b = HeadlessBot::connect_and_join(addr, "BorderB").await?;
    let collector = collect(
        bot_b,
        vec![CInitializeWorldBorder::to_id(CURRENT_MC_VERSION)],
    );
    tick(server, 40).await;
    let (_bot_b, packets) = collector.finish().await?;
    let init = packets
        .first()
        .map(|(_, p)| var_long(&p[32..]))
        .ok_or("border: no initialize_border reached the joining client")?;
    if !(500..=600).contains(&init) {
        return Err(format!(
            "border: the joining client got {init} remaining ticks, expected about 600"
        ));
    }
    drop(bot_a);
    set_border(29_999_984.0, None);
    summary_lines.push("[PASS] bot:border_transition_in_ticks".to_string());
    Ok(())
}

/// `server.set-combat-mode` (WIT) is `Server::set_combat_mode`: the attack cooldown of the online
/// players goes away in 1.8 mode and comes back in the modern one.
async fn combat_mode_switch(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (_bot, player) = join(server, addr, "CombatBot").await?;
    tick(server, 40).await;
    let progress = |p: &Player| {
        let speed = p
            .living_entity
            .get_attribute_value(&Attributes::ATTACK_SPEED);
        p.last_attacked_ticks.store(1, Ordering::Release);
        p.get_attack_cooldown_progress(20.0, 0.0, speed)
    };
    server.set_combat_mode(CombatMode::Modern);
    let modern = progress(&player);
    server.set_combat_mode(CombatMode::Legacy1_8);
    let legacy = progress(&player);
    server.set_combat_mode(CombatMode::Modern);
    let back = progress(&player);
    if !(modern < 1.0 && legacy >= 1.0 && back < 1.0) {
        return Err(format!(
            "combat_mode: cooldown right after a swing: modern {modern}, legacy {legacy}, modern again {back}"
        ));
    }
    summary_lines.push("[PASS] bot:combat_mode_switch_live".to_string());
    Ok(())
}

struct Seen {
    hits: Mutex<Vec<(f32, f32)>>,
    count: AtomicUsize,
}

impl EventRwHandler<EntityDamageByEntityEvent> for Seen {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut EntityDamageByEntityEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            self.hits
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((event.final_damage, event.health));
            self.count.fetch_add(1, Ordering::SeqCst);
        })
    }
}

/// An arrow that lands on a victim must deal the damage the event announces, and kill a victim
/// that has less health left than that (Arena cancels the lethal hit and needs the numbers to be right).
async fn arrow_on_one_heart(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (_bot_a, shooter) = join(server, addr, "ArrowShooter").await?;
    let (_bot_b, victim) = join(server, addr, "ArrowVictim").await?;
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let seen = Arc::new(Seen {
        hits: Mutex::new(Vec::new()),
        count: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<EntityDamageByEntityEvent, _>(
            seen.clone(),
            EventPriority::Normal,
            Some("arrow_test".to_string()),
        );
    tick(server, 100).await;
    // The world seed is random in the harness: a tree (birch leaves) can grow on the firing lane and
    // stop the arrow short of the victim (Backlogs#380). Clear the lane, never the floor below it.
    {
        let v = victim.get_entity().pos.load();
        let (bx, by, bz) = (v.x.floor() as i32, v.y.floor() as i32, v.z.floor() as i32);
        for x in (bx - 6)..=(bx + 2) {
            for y in by..=(by + 3) {
                for z in (bz - 1)..=(bz + 1) {
                    world.set_block_state(
                        &BlockPos(Vector3::new(x, y, z)),
                        Block::AIR.default_state.id,
                        BlockFlags::NOTIFY_ALL,
                    );
                }
            }
        }
    }
    tick(server, 5).await;
    let shoot = |health: f32| {
        victim.set_health(health);
        let v = victim.get_entity().pos.load();
        let from = Vector3::new(v.x - 4.0, v.y + 1.0, v.z);
        let arrow = Arc::new(ArrowEntity::new_shot(
            Entity::new(world.clone(), from, &EntityType::ARROW),
            shooter.get_entity(),
            &ItemStack::new(1, &Item::ARROW),
            ArrowPickup::Allowed,
        ));
        arrow.get_entity().set_pos(from);
        arrow.get_entity().set_velocity(Vector3::new(3.0, 0.0, 0.0));
        world.spawn_entity(arrow.clone());
        arrow
    };
    // Full health: the hit lands and takes exactly what the event announced.
    shoot(20.0);
    for _ in 0..40 {
        tick(server, 1).await;
        if seen.count.load(Ordering::SeqCst) > 0 {
            break;
        }
    }
    let first = seen
        .hits
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    let after = victim.living_entity.health.load();
    let Some(&(final_damage, health)) = first.first() else {
        return Err(format!(
            "arrow: no damage event for an arrow on a victim on 20 HP (health {after})"
        ));
    };
    if (health - after - final_damage).abs() > 1.0 || final_damage < 1.0 {
        return Err(format!(
            "arrow: the event announced {final_damage} damage on {health} HP, the victim went to {after}"
        ));
    }
    // Half a heart: the arrow kills.
    tick(server, 40).await;
    shoot(1.0);
    for _ in 0..40 {
        tick(server, 1).await;
        if victim.living_entity.health.load() <= 0.0 {
            break;
        }
    }
    let health = victim.living_entity.health.load();
    if health > 0.0 {
        let hits = seen
            .hits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        return Err(format!(
            "arrow: the victim on 1 HP survived with {health} (damage events: {hits:?})"
        ));
    }
    summary_lines.push(format!(
        "[PASS] bot:arrow_kills_victim_on_one_heart (arrow = {final_damage} damage)"
    ));
    Ok(())
}

/// What the consume handler does with the next event.
struct ConsumeProbe {
    /// 0: record, 1: record and empty the replacement, 2: record and cancel.
    mode: AtomicUsize,
    fired: AtomicUsize,
}

impl EventRwHandler<PlayerItemConsumeEvent> for ConsumeProbe {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut PlayerItemConsumeEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            self.fired.fetch_add(1, Ordering::SeqCst);
            match self.mode.load(Ordering::SeqCst) {
                1 => event.replacement = Some(ItemStack::EMPTY.clone()),
                2 => event.cancelled = true,
                _ => {}
            }
        })
    }
}

/// `PlayerItemConsumeEvent` fires when the drink ends (about 32 ticks after the right click), not at
/// the click; the replacement it carries is what stays in the hand (an empty bottle by default).
async fn item_consume_at_the_end(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    use pumpkin_protocol::{codec::var_int::VarInt, java::server::play::SUseItem};

    let (mut bot, player) = join(server, addr, "DrinkBot").await?;
    let probe = Arc::new(ConsumeProbe {
        mode: AtomicUsize::new(0),
        fired: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<PlayerItemConsumeEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("consume_test".to_string()),
        );
    tick(server, 40).await;
    let drink = |bot_seq: i32| SUseItem {
        hand: VarInt(0),
        sequence: VarInt(bot_seq),
        yaw: 0.0,
        pitch: 0.0,
    };
    let potion = || potion_stack_of(&Item::POTION, &Potion::SWIFTNESS);
    let hand_item = || player.inventory.held_item();

    // Default: the empty bottle stays; the event is late, not at the click.
    player.inventory.set_held_item(potion());
    bot.send_packet(&drink(1)).await?;
    tick(server, 5).await;
    let early = probe.fired.load(Ordering::SeqCst);
    tick(server, 50).await;
    if early != 0 || probe.fired.load(Ordering::SeqCst) != 1 {
        return Err(format!(
            "consume: the event fired {early} time(s) 5 ticks after the click and {} in all after the drink; expected 0 then 1",
            probe.fired.load(Ordering::SeqCst)
        ));
    }
    if hand_item().item.id != Item::GLASS_BOTTLE.id {
        return Err("consume: the vanilla remainder (empty bottle) is missing".into());
    }

    // The plugin empties the replacement: nothing stays in the hand.
    probe.mode.store(1, Ordering::SeqCst);
    player.inventory.set_held_item(potion());
    bot.send_packet(&drink(2)).await?;
    tick(server, 60).await;
    if probe.fired.load(Ordering::SeqCst) != 2 || !hand_item().is_empty() {
        return Err("consume: an emptied replacement did not leave the hand empty".into());
    }

    // Cancelled: the potion is not drunk.
    probe.mode.store(2, Ordering::SeqCst);
    player.inventory.set_held_item(potion());
    bot.send_packet(&drink(3)).await?;
    tick(server, 60).await;
    if probe.fired.load(Ordering::SeqCst) != 3 || hand_item().item.id != Item::POTION.id {
        return Err("consume: a cancelled consumption still used the potion up".into());
    }
    summary_lines.push("[PASS] bot:item_consume_event_at_the_end_with_replacement".to_string());
    Ok(())
}

/// Patch 73, vanilla `LivingEntity.updatingUsingItem`: the player drinks, changes hotbar slot
/// (real `SSetHeldItem` packet) and keeps the right click. The drink stops: no event, no effect,
/// the potion is intact and so is the stack of the new slot (before the fix the end of the drink
/// fell back on the item held at that time, applied the potion and used up one of it).
async fn consume_slot_change(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    use pumpkin_protocol::{
        codec::var_int::VarInt,
        java::server::play::{SSetHeldItem, SUseItem},
    };

    let (mut bot, player) = join(server, addr, "SwapBot").await?;
    let probe = Arc::new(ConsumeProbe {
        mode: AtomicUsize::new(0),
        fired: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<PlayerItemConsumeEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("slot_swap_test".to_string()),
        );
    tick(server, 40).await;

    let wool = || ItemStack::new(10, &Item::WHITE_WOOL);
    player.inventory.set_selected_slot(0);
    player
        .inventory
        .set_held_item(potion_stack_of(&Item::POTION, &Potion::SWIFTNESS));
    player.inventory.set_selected_slot(1);
    player.inventory.set_held_item(wool());
    player.inventory.set_selected_slot(0);

    bot.send_packet(&SUseItem {
        hand: VarInt(0),
        sequence: VarInt(1),
        yaw: 0.0,
        pitch: 0.0,
    })
    .await?;
    tick(server, 5).await;
    if player
        .living_entity
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_none()
    {
        return Err("consume_slot_change: the drink did not start".into());
    }
    bot.send_packet(&SSetHeldItem { slot: 1 }).await?;
    tick(server, 60).await;

    let fired = probe.fired.load(Ordering::SeqCst);
    if fired != 0 {
        return Err(format!(
            "consume_slot_change: {fired} consume event(s) after a slot change, expected none"
        ));
    }
    if player.living_entity.has_effect(&StatusEffect::SPEED) {
        return Err("consume_slot_change: the potion effect applied after a slot change".into());
    }
    if player
        .living_entity
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
    {
        return Err("consume_slot_change: the use did not stop on the slot change".into());
    }
    let held = player.inventory.held_item();
    if held.item.id != Item::WHITE_WOOL.id || held.item_count != 10 {
        return Err(format!(
            "consume_slot_change: the stack of the new slot was touched ({} x{})",
            held.item.registry_key, held.item_count
        ));
    }
    player.inventory.set_selected_slot(0);
    let potion = player.inventory.held_item();
    if potion.item.id != Item::POTION.id || potion.item_count != 1 {
        return Err("consume_slot_change: the drunk potion is no longer intact".into());
    }
    summary_lines.push("[PASS] bot:consume_stops_on_slot_change".to_string());
    Ok(())
}

/// Patch 74, vanilla `ServerGamePacketListenerImpl.handleSetCarriedItem`: when the selected slot
/// changes while the main hand is in use, `stopUsingItem()` runs whatever the new slot holds. The
/// player drinks, switches to a slot holding ANOTHER potion (same item type, so the check of
/// patch 73 alone lets the drink go on) and keeps the right click: no event, no effect, and both
/// potions are intact.
async fn consume_slot_change_to_other_potion(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    use pumpkin_protocol::{
        codec::var_int::VarInt,
        java::server::play::{SSetHeldItem, SUseItem},
    };

    let (mut bot, player) = join(server, addr, "SwapPotionBot").await?;
    let probe = Arc::new(ConsumeProbe {
        mode: AtomicUsize::new(0),
        fired: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<PlayerItemConsumeEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("slot_swap_potion_test".to_string()),
        );
    tick(server, 40).await;

    player.inventory.set_selected_slot(0);
    player
        .inventory
        .set_held_item(potion_stack_of(&Item::POTION, &Potion::SWIFTNESS));
    player.inventory.set_selected_slot(1);
    player
        .inventory
        .set_held_item(potion_stack_of(&Item::POTION, &Potion::STRENGTH));
    player.inventory.set_selected_slot(0);

    bot.send_packet(&SUseItem {
        hand: VarInt(0),
        sequence: VarInt(1),
        yaw: 0.0,
        pitch: 0.0,
    })
    .await?;
    tick(server, 5).await;
    if player
        .living_entity
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_none()
    {
        return Err("consume_slot_change_to_other_potion: the drink did not start".into());
    }
    bot.send_packet(&SSetHeldItem { slot: 1 }).await?;
    tick(server, 60).await;

    let fired = probe.fired.load(Ordering::SeqCst);
    if fired != 0 {
        return Err(format!(
            "consume_slot_change_to_other_potion: {fired} consume event(s) after a slot change, expected none"
        ));
    }
    if player.living_entity.has_effect(&StatusEffect::SPEED)
        || player.living_entity.has_effect(&StatusEffect::STRENGTH)
    {
        return Err(
            "consume_slot_change_to_other_potion: a potion effect applied after a slot change"
                .into(),
        );
    }
    if player
        .living_entity
        .item_in_use
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .is_some()
    {
        return Err(
            "consume_slot_change_to_other_potion: the use did not stop on the slot change".into(),
        );
    }
    for slot in [0, 1] {
        player.inventory.set_selected_slot(slot);
        let potion = player.inventory.held_item();
        if potion.item.id != Item::POTION.id || potion.item_count != 1 {
            return Err(format!(
                "consume_slot_change_to_other_potion: the potion of slot {slot} is no longer intact"
            ));
        }
    }
    summary_lines.push("[PASS] bot:consume_stops_on_slot_change_to_other_potion".to_string());
    Ok(())
}
