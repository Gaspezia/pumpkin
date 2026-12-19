use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, math::position::BlockPos, math::vector3::Vector3};

use crate::{
    entity::player::{ClientMove, ClientMoveOutcome},
    plugin::{
        BoxFuture, EventRwHandler,
        api::events::{EventPriority, entity::entity_change_block::EntityChangeBlockEvent},
    },
    server::server_test_manager::server_world,
};

const SIZE: i32 = 5;
const HEIGHT: i32 = 14;
const FARMLAND_X: i32 = 2;
const FARMLAND_Z: i32 = 2;
const DROP_TOP: f64 = 11.0;

/// Client move packets of a 10 block fall onto the floor (y = 0); the last one lands.
const DROP: [(f64, bool); 4] = [(8.0, false), (5.0, false), (3.5, false), (1.0, true)];

/// Cancels the `EntityChangeBlockEvent` of one entity, like a game mode that keeps its players
/// from trampling a field.
struct CancelChange(i32);

impl EventRwHandler<EntityChangeBlockEvent> for CancelChange {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<crate::server::Server>,
        event: &'a mut EntityChangeBlockEvent,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if event.entity_id == self.0 {
                event.cancelled = true;
            }
        })
    }
}

/// Drops a survival player 10 blocks onto a farmland block and returns what the block is after
/// the landing. `cancel` registers a handler that cancels the player's `EntityChangeBlockEvent`.
async fn land_on_farmland(test: &GameTestContext, cancel: bool) -> GameTestResult<&'static Block> {
    test.set_dimensions(SIZE, HEIGHT, SIZE).await?;
    test.build_floor(SIZE, SIZE, &Block::STONE).await?;
    let farmland = BlockPos::new(FARMLAND_X, 0, FARMLAND_Z);
    test.set_block_default(&farmland, &Block::FARMLAND).await?;

    let x = f64::from(FARMLAND_X) + 0.5;
    let z = f64::from(FARMLAND_Z) + 0.5;
    let simulated_player = test
        .spawn_simulated_player("Walker", Vector3::new(x, 1.0, z), GameMode::Survival)
        .await?;
    let world = server_world(test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let player = world
        .get_player_by_id(simulated_player.entity_id())
        .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))?;
    if cancel {
        server
            .plugin_manager
            .register_blocking::<EntityChangeBlockEvent, _>(
                Arc::new(CancelChange(simulated_player.entity_id())),
                EventPriority::Normal,
                None,
            );
    }
    simulated_player.teleport_to(test.absolute_vec(Vector3::new(x, DROP_TOP, z)))?;

    for (y, on_ground) in DROP {
        let outcome = player.apply_client_move(
            &server,
            ClientMove {
                position: Some(test.absolute_vec(Vector3::new(x, y, z))),
                yaw: None,
                pitch: None,
                head_yaw: None,
                on_ground,
                horizontal_collision: false,
            },
        );
        test.assert_true(
            outcome == ClientMoveOutcome::Applied,
            "a move of the fall was not applied",
        )?;
    }
    Ok(world.get_block(&test.absolute_pos(&farmland)))
}

/// A plugin that cancels the `EntityChangeBlockEvent` of a player landing on farmland keeps the
/// farmland (Paper: `FarmBlock.turnToDirt` is skipped when the entity change event is cancelled).
pub(super) async fn test_farmland_kept_when_trample_cancelled(
    test: GameTestContext,
) -> GameTestResult<()> {
    let block = land_on_farmland(&test, true).await?;
    test.assert_true(
        block == &Block::FARMLAND,
        format!(
            "the farmland became {} despite the cancelled event",
            block.name
        ),
    )?;
    test.succeed();
    Ok(())
}

/// Without a handler the landing still turns the farmland into dirt (unchanged behaviour).
pub(super) async fn test_farmland_trampled_without_handler(
    test: GameTestContext,
) -> GameTestResult<()> {
    let block = land_on_farmland(&test, false).await?;
    test.assert_true(
        block == &Block::DIRT,
        format!("the farmland is {} instead of dirt", block.name),
    )?;
    test.succeed();
    Ok(())
}
