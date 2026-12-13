//! Hunger events (patch 77). `HungerManager::tick` lowered the food level of a hurt player who
//! regenerates without telling the plugins: modes that cancel `FoodLevelChangeEvent` (Arena, `SheepWars`,
//! `BedWars`) still lost food, where Paper fires the event for every drop (`FoodData.tick`).
//! The test drives a real client's player through `server.tick()` (the path of production).

use std::{
    net::SocketAddr,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    time::Duration,
};

use pumpkin_config::CombatMode;
use pumpkin_core::{
    entity::player::Player,
    plugin::{
        EventPriority, EventRwHandler, entity::entity_exhaustion::EntityExhaustionEvent,
        entity::food_level_change::FoodLevelChangeEvent,
    },
    server::Server,
};
use pumpkin_util::Difficulty;

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

/// The test plugin: counts the events and cancels them when asked to.
struct Probe {
    cancel_food: AtomicBool,
    cancel_exhaustion: AtomicBool,
    food_events: AtomicUsize,
    exhaustion_events: AtomicUsize,
}

impl EventRwHandler<FoodLevelChangeEvent> for Probe {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut FoodLevelChangeEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            self.food_events.fetch_add(1, Ordering::SeqCst);
            if self.cancel_food.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
}

impl EventRwHandler<EntityExhaustionEvent> for Probe {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut EntityExhaustionEvent,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            self.exhaustion_events.fetch_add(1, Ordering::SeqCst);
            if self.cancel_exhaustion.load(Ordering::SeqCst) {
                event.cancelled = true;
            }
        })
    }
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

/// A hurt player with enough food to regenerate and no saturation left: the regeneration adds
/// exhaustion, which then eats one food point.
fn hurt_and_fed(player: &Player) {
    player.set_health(10.0);
    player.hunger_manager.level.store(20);
    player.hunger_manager.saturation.store(0.0);
    player.hunger_manager.exhaustion.store(0.0);
    player.hunger_manager.tick_timer.store(0);
}

pub async fn run_hunger_events_test(
    server: &Arc<Server>,
    addr: SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let (_bot, player) = join(server, addr, "HungerBot").await?;
    let probe = Arc::new(Probe {
        cancel_food: AtomicBool::new(false),
        cancel_exhaustion: AtomicBool::new(false),
        food_events: AtomicUsize::new(0),
        exhaustion_events: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<FoodLevelChangeEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("hunger_test".to_string()),
        );
    server
        .plugin_manager
        .register_blocking::<EntityExhaustionEvent, _>(
            probe.clone(),
            EventPriority::Normal,
            Some("hunger_test".to_string()),
        );
    tick(server, 40).await;

    let difficulty = server.get_difficulty();
    server.set_difficulty(Difficulty::Normal, true);
    let combat = server.combat_mode();
    let result = scenarios(server, &player, &probe, summary_lines).await;
    server.set_combat_mode(combat);
    server.set_difficulty(difficulty, true);
    result
}

async fn scenarios(
    server: &Arc<Server>,
    player: &Arc<Player>,
    probe: &Arc<Probe>,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    for (mode, label) in [
        (CombatMode::Modern, "modern"),
        (CombatMode::Legacy1_8, "legacy"),
    ] {
        server.set_combat_mode(mode);

        // 1. No plugin interference: the regeneration costs food and the plugin sees the drop.
        probe.cancel_food.store(false, Ordering::SeqCst);
        probe.cancel_exhaustion.store(false, Ordering::SeqCst);
        probe.food_events.store(0, Ordering::SeqCst);
        hurt_and_fed(player);
        tick(server, 260).await;
        let food = player.hunger_manager.level.load();
        let events = probe.food_events.load(Ordering::SeqCst);
        if food >= 20 || events == 0 {
            return Err(format!(
                "hunger_events[{label}]: a hurt player regenerating lost no food or no event was fired (food {food}, {events} event(s))"
            ));
        }

        // 2. The plugin cancels FoodLevelChangeEvent: the player heals and keeps all its food.
        probe.cancel_food.store(true, Ordering::SeqCst);
        probe.food_events.store(0, Ordering::SeqCst);
        hurt_and_fed(player);
        tick(server, 260).await;
        let food = player.hunger_manager.level.load();
        let health = player.living_entity.health.load();
        let events = probe.food_events.load(Ordering::SeqCst);
        if events == 0 {
            return Err(format!(
                "hunger_events[{label}]: no FoodLevelChangeEvent for the food drop of the regeneration"
            ));
        }
        if health <= 10.0 {
            return Err(format!(
                "hunger_events[{label}]: the player did not regenerate (health {health}), the scenario proves nothing"
            ));
        }
        if food != 20 {
            return Err(format!(
                "hunger_events[{label}]: food dropped to {food} while regenerating, the plugin cancelled the change ({events} event(s))"
            ));
        }
        probe.cancel_food.store(false, Ordering::SeqCst);

        // 3. The plugin cancels EntityExhaustionEvent: the regeneration adds no exhaustion at all.
        probe.cancel_exhaustion.store(true, Ordering::SeqCst);
        probe.exhaustion_events.store(0, Ordering::SeqCst);
        hurt_and_fed(player);
        tick(server, 260).await;
        let exhaustion = player.hunger_manager.exhaustion.load();
        let food = player.hunger_manager.level.load();
        if probe.exhaustion_events.load(Ordering::SeqCst) == 0 {
            return Err(format!(
                "hunger_events[{label}]: no EntityExhaustionEvent for the exhaustion of the regeneration"
            ));
        }
        if food != 20 || exhaustion > 0.0 {
            return Err(format!(
                "hunger_events[{label}]: the regeneration added exhaustion despite the cancellation (food {food}, exhaustion {exhaustion})"
            ));
        }
        probe.cancel_exhaustion.store(false, Ordering::SeqCst);

        summary_lines.push(format!("[PASS] bot:hunger_events_regeneration_{label}"));
    }
    Ok(())
}
