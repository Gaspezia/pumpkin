//! Explosion knockback of a player (patch 88). Since 26.4 the impulse goes out in an
//! `AddEntityMotion` packet, which the client adds to its own motion (before, in the
//! `playerKnockback` field of the explosion packet); a velocity packet instead replaces that
//! motion with the server's stale copy.
//! A primed TNT two blocks from a real client's player explodes through `server.tick()`, and the
//! test reads the packets the client receives.

use std::{net::SocketAddr, sync::Arc, time::Duration};

use pumpkin_config::CombatMode;
use pumpkin_core::{
    entity::{Entity, player::Player, tnt::TNTEntity},
    plugin::{EventPriority, EventRwHandler, player::player_velocity::PlayerVelocityEvent},
    server::Server,
    world::BlockFlags,
};
use pumpkin_data::{
    Block, effect::StatusEffect, entity::EntityType, packet::CURRENT_MC_VERSION, potion::Effect,
};
use pumpkin_protocol::{
    codec::{lp_vector_3d::LpVector3d, var_int::VarInt},
    java::client::play::{CAddEntityMotion, CEntityVelocity, CExplosion, CSystemChatMessage},
    packet::MultiVersionJavaPacket,
    ser::NetworkReadExt,
};
use pumpkin_util::{
    Difficulty, GameMode,
    math::{position::BlockPos, vector3::Vector3},
    text::TextComponent,
};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

/// Cancels `PlayerVelocityEvent` when asked to.
#[derive(Default)]
struct Canceller(AtomicBool);

impl EventRwHandler<PlayerVelocityEvent> for Canceller {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut PlayerVelocityEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if self.0.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
}

/// What one blast sent to the client.
#[derive(Debug, Default)]
struct Received {
    /// The centre of each explosion packet.
    explosions: Vec<Vector3<f64>>,
    /// The impulses added to the motion of the bot's own player.
    impulses: Vec<Vector3<f64>>,
    /// Velocity packets for the bot's own player.
    own_velocity_packets: usize,
    /// Whether one of them came before the impulse.
    velocity_first: bool,
}

/// Reads until the chat marker the server is asked to send now.
async fn read_until_marker(bot: &mut HeadlessBot, player: &Player) -> Result<Received, String> {
    let marker = TextComponent::text("explosion_knockback_marker");
    player.try_send_client_packet(&CSystemChatMessage::new(&marker, false));
    let mut received = Received::default();
    loop {
        let packet = bot.next_packet().await?;
        let mut bytes = &packet.payload[..];
        if packet.id == CSystemChatMessage::to_id(CURRENT_MC_VERSION) {
            if packet
                .payload
                .windows(26)
                .any(|window| window == b"explosion_knockback_marker")
            {
                return Ok(received);
            }
        } else if packet.id == CExplosion::to_id(CURRENT_MC_VERSION) {
            received.explosions.push(read_centre(&mut bytes)?);
        } else if packet.id == CAddEntityMotion::to_id(CURRENT_MC_VERSION) {
            let error = |_| "explosion_knockback: short motion packet".to_string();
            if bytes.get_var_int().map_err(error)? == VarInt(player.entity_id()) {
                let impulse = LpVector3d::read(&mut bytes).map_err(error)?;
                received.impulses.push(impulse.0);
            }
        } else if packet.id == CEntityVelocity::to_id(CURRENT_MC_VERSION)
            && bytes
                .get_var_int()
                .is_ok_and(|id| id == VarInt(player.entity_id()))
        {
            received.own_velocity_packets += 1;
            received.velocity_first |= received.impulses.is_empty();
        }
    }
}

/// The centre: the first 3 doubles of the explosion packet.
fn read_centre(bytes: &mut &[u8]) -> Result<Vector3<f64>, String> {
    let error = |_| "explosion_knockback: short explosion packet".to_string();
    Ok(Vector3::new(
        bytes.get_f64_be().map_err(error)?,
        bytes.get_f64_be().map_err(error)?,
        bytes.get_f64_be().map_err(error)?,
    ))
}

async fn tick(server: &Arc<Server>, n: usize) {
    for _ in 0..n {
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// A real primed TNT two blocks along +x from the player, gone off after a few ticks.
async fn blast(
    server: &Arc<Server>,
    bot: &mut HeadlessBot,
    player: &Arc<Player>,
    window: Option<f32>,
) -> Result<Received, String> {
    player.set_health(20.0);
    player
        .living_entity
        .hurt_cooldown
        .store(0, Ordering::SeqCst);
    player
        .living_entity
        .entity
        .velocity
        .store(Vector3::default());
    tick(server, 5).await;
    read_until_marker(bot, player).await?;

    // Inside the invulnerability window, after a hit of `last` damage.
    if let Some(last) = window {
        player
            .living_entity
            .hurt_cooldown
            .store(20, Ordering::SeqCst);
        player.living_entity.last_damage_taken.store(last);
    }
    let world = player.world();
    let position = player.position();
    let tnt = Arc::new(TNTEntity::new(
        Entity::new(
            world.clone(),
            position.add_raw(2.0, 0.0, 0.0),
            &EntityType::TNT,
        ),
        TNTEntity::DEFAULT_POWER,
        2,
    ));
    world.spawn_entity(tnt);
    tick(server, 8).await;
    read_until_marker(bot, player).await
}

/// Whether `impulse` is the push of a power 4 blast two blocks away: towards the eyes, `1 - 2/8`
/// in the open. Lower bound at 0.55: the exposure is not what this test is about.
fn is_blast_push(impulse: Vector3<f64>, player: &Player, centre: Vector3<f64>) -> bool {
    let towards_eyes = (player.eye_position() - centre).normalize();
    (impulse.normalize() - towards_eyes).length_squared() < 0.01
        && (0.55..0.8).contains(&impulse.length_squared().sqrt())
}

async fn scenarios(
    server: &Arc<Server>,
    bot: &mut HeadlessBot,
    player: &Arc<Player>,
    canceller: &Canceller,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    for (mode, label) in [
        (CombatMode::Modern, "modern"),
        (CombatMode::Legacy1_8, "legacy"),
    ] {
        server.set_combat_mode(mode);

        canceller.0.store(false, Ordering::SeqCst);
        // A hurt player: the impulse, then the absolute velocity at the end of the tick, like
        // Paper (`hurtMarked`).
        let received = blast(server, bot, player, None).await?;
        let pushed = |received: &Received| {
            matches!(
                (received.explosions.as_slice(), received.impulses.as_slice()),
                ([centre], [impulse]) if is_blast_push(*impulse, player, *centre)
            )
        };
        if !pushed(&received) || received.own_velocity_packets != 1 || received.velocity_first {
            return Err(format!(
                "explosion_knockback[{label}]: hurt by TNT at 2 blocks, expected one explosion packet, one impulse, then one velocity packet, got {received:?}"
            ));
        }

        // A hit that does not mark the player: the impulse alone. 1.8 refuses a weaker hit inside
        // the window and still pushes (SPIGOT-949). Modern combat cancels the push of a refused
        // hit, so there the blast is the stronger hit, which deals the difference only.
        let last = if mode == CombatMode::Modern {
            1.0
        } else {
            1000.0
        };
        let received = blast(server, bot, player, Some(last)).await?;
        if !pushed(&received) || received.own_velocity_packets != 0 {
            return Err(format!(
                "explosion_knockback[{label}]: inside the invulnerability window, expected one explosion packet, one impulse and no velocity packet, got {received:?}"
            ));
        }

        canceller.0.store(true, Ordering::SeqCst);
        let received = blast(server, bot, player, None).await?;
        if received.own_velocity_packets != 0
            || received.explosions.len() != 1
            || !received.impulses.is_empty()
        {
            return Err(format!(
                "explosion_knockback[{label}]: a cancelled PlayerVelocityEvent still pushed: {received:?}"
            ));
        }
        summary_lines.push(format!("[PASS] bot:explosion_player_knockback_{label}"));
    }
    Ok(())
}

pub async fn run_explosion_knockback_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let mut bot = HeadlessBot::connect_and_join(addr, "BlastBot").await?;
    let mut found = None;
    for _ in 0..MAX_POLL_TICKS {
        tick(server, 1).await;
        found = server.get_player_by_name("BlastBot");
        if found.is_some() {
            break;
        }
    }
    let player = found.ok_or("explosion_knockback: the bot never joined")?;
    tick(server, 70).await;

    // Open air around the player on a floor, so the exposure is 1.
    let world = player.world();
    let feet = BlockPos::floored_v(player.position());
    let mut before = Vec::new();
    for x in -3..=5 {
        for z in -3..=3 {
            for y in -1..=3 {
                let block = if y < 0 { &Block::OBSIDIAN } else { &Block::AIR };
                let pos = BlockPos::new(feet.0.x + x, feet.0.y + y, feet.0.z + z);
                before.push((pos, world.get_block_state_id(&pos)));
                world.set_block_state(&pos, block.default_state.id, BlockFlags::NOTIFY_LISTENERS);
            }
        }
    }
    player.set_gamemode(GameMode::Survival);
    // Resistance IV: the player takes each hit and survives all the blasts of the test.
    player.living_entity.add_effect(Effect {
        effect_type: &StatusEffect::RESISTANCE,
        duration: 6000,
        amplifier: 3,
        ambient: false,
        show_particles: false,
        show_icon: false,
        blend: false,
    });

    let canceller = Arc::new(Canceller::default());
    server
        .plugin_manager
        .register_blocking::<PlayerVelocityEvent, _>(
            canceller.clone(),
            EventPriority::Normal,
            Some("explosion_knockback_test".to_string()),
        );
    let difficulty = server.get_difficulty();
    server.set_difficulty(Difficulty::Normal, true);
    let combat = server.combat_mode();
    let result = scenarios(server, &mut bot, &player, &canceller, summary_lines).await;
    canceller.0.store(false, Ordering::SeqCst);
    server.set_combat_mode(combat);
    server.set_difficulty(difficulty, true);
    for (pos, state) in before {
        world.set_block_state(&pos, state, BlockFlags::NOTIFY_LISTENERS);
    }
    result
}
