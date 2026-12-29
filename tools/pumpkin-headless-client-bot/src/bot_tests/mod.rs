mod arena_recette;
mod attack_event;
mod attributes_on_pairing;
mod embedded_stop;
mod explosion_knockback;
mod held_item_broadcast;
mod hunger_events;
mod login_and_movement;
mod passenger_chunk_view;
mod peaceful_despawn;
mod player_freed;
mod player_lookup_transit;
mod plugin_passengers;
mod pose_ack;
mod rider_recenter;
mod spectator_chunks;
mod status_ping;
mod teleport_recenter;
mod world_border;
mod world_key;

use std::{net::SocketAddr, sync::Arc};

use pumpkin_core::{entity::EntityBase, server::Server};

/// `BOT_TEST=<name>` restricts the run to one test (`spectator_chunks`, `teleport_recenter`...), so a
/// single scenario can be iterated on without the whole harness. Unset, everything runs.
fn selected(name: &str) -> bool {
    std::env::var("BOT_TEST").map_or(true, |wanted| wanted == name)
}

pub async fn run_bot_tests(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    if selected("status_ping") {
        status_ping::run_bot_status_ping_test(addr, summary_lines).await?;
    }

    if selected("plugin_passengers") {
        plugin_passengers::run_plugin_passengers_test(server, summary_lines)?;
    }

    if [
        "login_and_movement",
        "peaceful_despawn",
        "attack_event",
        "world_border",
    ]
    .into_iter()
    .any(selected)
    {
        let (mut bot1, bot2) =
            login_and_movement::run_login_and_movement_tests(server, addr, summary_lines).await?;

        if selected("peaceful_despawn") {
            // Use this isolated server to control the clock and difficulty without affecting
            // other GameTests sharing a world.
            let player = server
                .get_player_by_name(&bot1.name)
                .ok_or("Missing despawn test player")?;
            let chunk = player.get_entity().chunk_pos.load();
            // The bot's movement can finish before the fixture chunk loads, and mobs only tick in loaded chunks.
            player.world().level.get_or_fetch_chunk(chunk, |_| ()).await;
            peaceful_despawn::run_peaceful_despawn_test(server, &bot1, summary_lines)?;
            peaceful_despawn::run_mid_tick_difficulty_test(server, &bot1, summary_lines)?;
        }

        if selected("attack_event") {
            attack_event::run_attack_event_test(server, &mut bot1, summary_lines).await?;
        }
        if selected("world_border") {
            world_border::run_world_border_test(server, &mut bot1, summary_lines).await?;
        }

        drop(bot1);
        drop(bot2);
    }

    if selected("teleport_recenter") {
        teleport_recenter::run_teleport_recenter_test(server, addr, summary_lines).await?;
    }

    if selected("world_key") {
        world_key::run_world_key_test(server, addr, summary_lines).await?;
    }

    if selected("spectator_chunks") {
        spectator_chunks::run_spectator_chunks_test(server, addr, summary_lines).await?;
    }

    if selected("explosion_knockback") {
        explosion_knockback::run_explosion_knockback_test(server, addr, summary_lines).await?;
    }

    if selected("hunger_events") {
        hunger_events::run_hunger_events_test(server, addr, summary_lines).await?;
    }

    if selected("rider_recenter") {
        rider_recenter::run_rider_recenter_test(server, addr, summary_lines).await?;
    }

    if selected("player_freed") {
        player_freed::run_player_freed_test(server, addr, summary_lines).await?;
    }

    if selected("arena_recette") {
        arena_recette::run_arena_recette_tests(server, addr, summary_lines).await?;
    }

    if selected("pose_ack") {
        pose_ack::run_pose_ack_test(server, addr, summary_lines).await?;
    }

    if selected("held_item_broadcast") {
        held_item_broadcast::run_held_item_broadcast_test(server, addr, summary_lines).await?;
    }

    if selected("attributes_on_pairing") {
        attributes_on_pairing::run_attributes_on_pairing_test(server, addr, summary_lines).await?;
    }

    if selected("passenger_chunk_view") {
        passenger_chunk_view::run_passenger_chunk_view_test(server, addr, summary_lines).await?;
    }

    if selected("embedded_stop") {
        embedded_stop::run_embedded_stop_test(summary_lines).await?;
    }

    if selected("player_lookup_transit") {
        player_lookup_transit::run_player_lookup_transit_test(server, addr, summary_lines).await?;
    }

    Ok(())
}
