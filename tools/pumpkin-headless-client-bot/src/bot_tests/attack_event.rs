use std::{
    future::Future,
    pin::Pin,
    sync::{
        Arc, Mutex,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::Duration,
};

use pumpkin_core::{
    entity::{Entity, EntityBase, passive::sheep::SheepEntity},
    plugin::{
        EventPriority, EventRwHandler,
        player::player_interact_entity_event::PlayerInteractEntityEvent,
    },
    server::Server,
};
use pumpkin_data::{dimension::Dimension, entity::EntityType};
use pumpkin_protocol::{
    codec::var_int::VarInt,
    java::server::play::{ActionType, SAttack},
};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const BOT_NAME: &str = "AttackBot";

/// Records every `PlayerInteractEntityEvent` and cancels it, so the target is left untouched.
struct Recorder {
    seen: Mutex<Vec<(i32, ActionType)>>,
    count: AtomicUsize,
}

impl EventRwHandler<PlayerInteractEntityEvent> for Recorder {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut PlayerInteractEntityEvent,
    ) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            self.seen
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((event.target.get_entity().entity_id, event.action));
            self.count.fetch_add(1, SeqCst);
            event.cancelled = true;
        })
    }
}

/// Since 1.21.11 a left click is the serverbound `Attack` packet, not `Interact(Attack)`. The
/// packet used to be handled without any plugin event: a plugin could not see a left click on a
/// non-living entity (Gaspezia/Backlogs: the Hall of Fame holograms of the Rust lobby).
pub async fn run_attack_event_test(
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

    let at = player.get_entity().pos.load().add_raw(1.0, 0.0, 0.0);
    let sheep = SheepEntity::new(Entity::new(world.clone(), at, &EntityType::SHEEP));
    if !world.spawn_entity(sheep.clone()) {
        return Err("attack_event: could not spawn the target sheep".into());
    }
    let target_id = sheep.get_entity().entity_id;

    let recorder = Arc::new(Recorder {
        seen: Mutex::new(Vec::new()),
        count: AtomicUsize::new(0),
    });
    server
        .plugin_manager
        .register_blocking::<PlayerInteractEntityEvent, _>(
            recorder.clone(),
            EventPriority::Normal,
            Some("attack_event_test".to_string()),
        );

    bot.send_packet(&SAttack {
        entity_id: VarInt(target_id),
    })
    .await?;
    for _ in 0..50 {
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
        if recorder.count.load(SeqCst) > 0 {
            break;
        }
    }

    let seen = recorder
        .seen
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone();
    if seen != [(target_id, ActionType::Attack)] {
        return Err(format!(
            "attack_event: expected one Attack event on entity {target_id}, got {seen:?}"
        ));
    }

    summary_lines.push("[PASS] bot:attack_packet_fires_interact_entity_event".to_string());
    Ok(())
}
