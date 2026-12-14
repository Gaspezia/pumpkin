use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, math::vector3::Vector3};

use super::TestEventHandlers;

use crate::{
    plugin::{
        BoxFuture, EventRwHandler, api::events::entity::food_level_change::FoodLevelChangeEvent,
    },
    server::{Server, server_test_manager::server_world},
};

struct CancelFoodChange {
    player_id: i32,
}

impl EventRwHandler<FoodLevelChangeEvent> for CancelFoodChange {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<Server>,
        event: &'a mut FoodLevelChangeEvent,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if event.entity_id == self.player_id {
                event.cancelled = true;
            }
        })
    }
}

pub(super) async fn test_hunger_tick_cancelled_food_change(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(5, 4, 5).await?;
    test.build_floor(5, 5, &Block::STONE).await?;
    let simulated = test
        .spawn_simulated_player(
            "HungerTester",
            Vector3::new(2.5, 1.0, 2.5),
            GameMode::Survival,
        )
        .await?;
    let world = server_world(&test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let player = world
        .get_player_by_name(simulated.name())
        .ok_or_else(|| GameTestError::World("Simulated player not found".to_string()))?;
    let handlers = TestEventHandlers::new(&server.plugin_manager, player.entity_id());
    handlers.register::<FoodLevelChangeEvent>(Arc::new(CancelFoodChange {
        player_id: player.entity_id(),
    }));

    // At 20 food and no saturation, healing costs 6 exhaustion, which takes a food point next tick.
    player.set_health(10.0);
    player.hunger_manager.saturation.store(0.0);
    for _ in 0..90 {
        player.hunger_manager.tick(&player);
    }
    let (health, food) = (player.living_entity.health.load(), player.get_food_level());
    test.assert_true(
        health > 10.0 && food == 20,
        format!("Regeneration with FoodLevelChangeEvent cancelled: health {health}, food {food}"),
    )?;
    test.succeed();
    Ok(())
}
