use std::{sync::Arc, time::Duration};

use pumpkin_core::{
    entity::{Entity, EntityBase, passive::sheep::SheepEntity, position_riders},
    server::Server,
};
use pumpkin_data::{dimension::Dimension, entity::EntityType};
use pumpkin_protocol::java::server::play::{SConfirmTeleport, SPlayerRotation};
use pumpkin_util::math::vector3::Vector3;

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const BOT_NAME: &str = "RiderBot";

/// A passenger of a server-driven vehicle only sends `Rot` packets. The server moves the rider
/// with the vehicle, and each `Rot` must recenter the rider's chunk view (vanilla
/// `handleMovePlayer`, `isPassenger()` branch).
pub async fn run_rider_recenter_test(
    server: &Arc<Server>,
    addr: std::net::SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let mut bot = HeadlessBot::connect_and_join(addr, BOT_NAME).await?;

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

    // `handle_rotation` drops every packet until the client reported "loaded": a slow runner
    // would lose the first `Rot` packets and the rider would never recenter.
    for _ in 0..MAX_POLL_TICKS {
        if player.has_client_loaded() {
            break;
        }
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    if !player.has_client_loaded() {
        return Err(format!("'{BOT_NAME}' never reported its client as loaded"));
    }

    let from = player.get_entity().pos.load();
    let sheep = SheepEntity::new(Entity::new(world.clone(), from, &EntityType::SHEEP));
    if !world.spawn_entity(sheep.clone()) {
        return Err("Could not spawn the vehicle sheep".into());
    }
    let vehicle: Arc<dyn EntityBase> = sheep.clone();
    vehicle
        .get_entity()
        .add_passenger(vehicle.clone(), player.clone());
    if !player.get_entity().has_vehicle() {
        return Err("rider_recenter: the bot did not mount the sheep".into());
    }

    // Mounting a player sends it a `CPlayerPosition` and the server then treats every `Rot` as
    // look-only until the client confirms it (vanilla `awaiting_teleport`). A real client
    // confirms at once; this bot has to do it too, or the view never recenters.
    let pending = *player
        .awaiting_teleport
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((teleport_id, position)) = pending {
        bot.send_packet(&SConfirmTeleport {
            teleport_id,
            position,
            yaw: 0.0,
            pitch: 0.0,
        })
        .await?;
        for _ in 0..MAX_POLL_TICKS {
            let confirmed = player
                .awaiting_teleport
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_none();
            if confirmed {
                break;
            }
            server.tick();
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    // The server drives the vehicle, never the player: 8 blocks a tick, the rider follows the
    // seat (`position_riders`) and the client only reports its rotation.
    let start = player.get_entity().chunk_pos.load();
    for step in 1..=20 {
        let to = Vector3::new(from.x + 8.0 * f64::from(step), from.y, from.z);
        vehicle.get_entity().set_pos(to);
        position_riders(vehicle.as_ref());
        bot.send_packet(&SPlayerRotation {
            yaw: 0.0,
            pitch: 0.0,
            ground: false,
            horizontal_collision: false,
        })
        .await?;
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
    }

    let expected = player.get_entity().chunk_pos.load();
    if expected == start {
        return Err("rider_recenter: the rider never left its starting chunk".into());
    }

    // Let the last `Rot` packets reach the server: poll instead of a fixed wait, a slow CI
    // runner delivers them well after 100 ms.
    for _ in 0..MAX_POLL_TICKS {
        if player.watched_section.load().center == expected {
            break;
        }
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    let watched = player.watched_section.load().center;
    if watched != expected {
        return Err(format!(
            "rider_recenter: watched section stayed at {watched:?}, expected {expected:?}"
        ));
    }

    summary_lines.push("[PASS] bot:rider_view_follows_vehicle".to_string());
    Ok(())
}
