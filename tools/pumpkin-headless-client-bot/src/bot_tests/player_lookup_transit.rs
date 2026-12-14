//! Player lookups during a world change (patch 78, Backlogs#355). `Player::teleport_world` removes the player
//! from the old world's list before pushing it on the new one's, and the server lookups walk those lists:
//! for that instant an online player was unknown to `get_player_by_uuid`, `get_player_by_name` and
//! `get_all_players`, so every plugin call that searched for it was lost without a message.
//! The test hammers the lookups from OS threads while a real client's player changes world back and forth
//! through `teleport_world` (the path of `Player::teleport` in production).

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use pumpkin_core::{
    entity::{EntityBase, player::Player},
    server::Server,
};
use pumpkin_data::{dimension::Dimension, item::Item, item_stack::ItemStack, sound::SoundCategory};
use pumpkin_inventory::inventory::Inventory;
use pumpkin_util::{math::vector3::Vector3, text::TextComponent};
use uuid::Uuid;

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const BOT_NAME: &str = "TransitBot";
const ROUND_TRIPS: usize = 100;

#[derive(Default)]
struct Counters {
    lookups: AtomicUsize,
    missing: AtomicUsize,
    duplicated: AtomicUsize,
    by_uuid: AtomicUsize,
    by_name: AtomicUsize,
    in_all: AtomicUsize,
    count_off: AtomicUsize,
    host_calls: AtomicUsize,
    /// World change under way (`usize::MAX` once the loop is over) when the first lookup failed.
    first_miss_at: AtomicUsize,
    progress: AtomicUsize,
}

/// What a plugin does on a player it just looked up: the host calls on its `Arc<Player>`.
fn host_calls(player: &Player) {
    player
        .inventory()
        .set_stack(20, ItemStack::new(1, &Item::STONE));
    player.sync_hand_slot(20, ItemStack::new(1, &Item::STONE));
    player.send_system_message(&TextComponent::text("in transit"));
    player.play_sound(
        0,
        SoundCategory::Players,
        &Vector3::new(0.0, 0.0, 0.0),
        1.0,
        1.0,
        0,
    );
}

fn note_miss(counters: &Counters) {
    let at = counters.progress.load(Ordering::SeqCst);
    let _ =
        counters
            .first_miss_at
            .compare_exchange(usize::MAX, at, Ordering::SeqCst, Ordering::SeqCst);
}

fn spin(server: &Arc<Server>, id: Uuid, stop: &AtomicBool, counters: &Counters) {
    while !stop.load(Ordering::Relaxed) {
        counters.lookups.fetch_add(1, Ordering::Relaxed);
        if let Some(player) = server.get_player_by_uuid(id) {
            host_calls(&player);
            counters.host_calls.fetch_add(1, Ordering::Relaxed);
        } else {
            note_miss(counters);
            counters.missing.fetch_add(1, Ordering::Relaxed);
            counters.by_uuid.fetch_add(1, Ordering::Relaxed);
        }
        if server.get_player_by_name(BOT_NAME).is_none() {
            note_miss(counters);
            counters.missing.fetch_add(1, Ordering::Relaxed);
            counters.by_name.fetch_add(1, Ordering::Relaxed);
        }
        let listed = server
            .get_all_players()
            .iter()
            .filter(|p| p.gameprofile.id == id)
            .count();
        match listed {
            0 => {
                note_miss(counters);
                counters.in_all.fetch_add(1, Ordering::Relaxed);
                counters.missing.fetch_add(1, Ordering::Relaxed)
            }
            1 => 0,
            _ => counters.duplicated.fetch_add(1, Ordering::Relaxed),
        };
        if server.get_player_count() != 1 {
            counters.count_off.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub async fn run_player_lookup_transit_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let overworld = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let other = server.create_world("transit_b".to_string(), Dimension::OVERWORLD);
    let mut bot = HeadlessBot::connect_and_join(addr, BOT_NAME).await?;
    // A real client reads what the server sends (chunks of every world change); one that does not
    // gets disconnected, and the test would then measure a player who left.
    let reader = tokio::spawn(async move { while bot.next_packet().await.is_ok() {} });

    let mut found = None;
    for _ in 0..MAX_POLL_TICKS {
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
        found = server.get_player_by_name(BOT_NAME);
        if found.is_some() {
            break;
        }
    }
    let player = found.ok_or_else(|| format!("could not find '{BOT_NAME}'"))?;
    let id = player.gameprofile.id;
    let spawn = player.get_entity().pos.load();

    let stop = Arc::new(AtomicBool::new(false));
    let counters = Arc::new(Counters {
        first_miss_at: AtomicUsize::new(usize::MAX),
        ..Counters::default()
    });
    let spinners: Vec<_> = (0..2)
        .map(|_| {
            let (server, stop, counters) = (server.clone(), stop.clone(), counters.clone());
            std::thread::spawn(move || spin(&server, id, &stop, &counters))
        })
        .collect();

    for i in 0..ROUND_TRIPS {
        let target = if i % 2 == 0 { &other } else { &overworld };
        player
            .teleport_world(target.clone(), spawn, None, None)
            .await;
        server.tick();
        counters.progress.store(i + 1, Ordering::SeqCst);
    }
    counters.progress.store(usize::MAX - 1, Ordering::SeqCst);
    stop.store(true, Ordering::Relaxed);
    for spinner in spinners {
        spinner
            .join()
            .map_err(|_| "a lookup thread panicked on a player in transit".to_string())?;
    }
    reader.abort();

    let missing = counters.missing.load(Ordering::Relaxed);
    let duplicated = counters.duplicated.load(Ordering::Relaxed);
    let count_off = counters.count_off.load(Ordering::Relaxed);
    if missing != 0 || duplicated != 0 || count_off != 0 {
        return Err(format!(
            "player_lookup_transit: {missing} lookup(s) lost the online player (uuid {}, name {}, all players {}), {duplicated} listed it twice, {count_off} wrong player counts, out of {} rounds of lookups ({ROUND_TRIPS} world changes), first failure during world change {} (MAX-1 = after the loop)",
            counters.by_uuid.load(Ordering::Relaxed),
            counters.by_name.load(Ordering::Relaxed),
            counters.in_all.load(Ordering::Relaxed),
            counters.lookups.load(Ordering::Relaxed),
            counters.first_miss_at.load(Ordering::SeqCst)
        ));
    }

    // A transfer that ends early (the player is in no list any more: `remove_player` finds nothing)
    // must not leave the player registered as in transit.
    let world = player.world();
    world.remove_player(&player, false).await;
    let to = if Arc::ptr_eq(&world, &other) {
        &overworld
    } else {
        &other
    };
    player.teleport_world(to.clone(), spawn, None, None).await;
    if server.get_player_by_uuid(id).is_some()
        || server.get_player_by_name(BOT_NAME).is_some()
        || !server.get_all_players().is_empty()
    {
        return Err("player_lookup_transit: an aborted transfer left the player registered".into());
    }

    summary_lines.push("[PASS] bot:player_lookup_transit".to_string());
    Ok(())
}
