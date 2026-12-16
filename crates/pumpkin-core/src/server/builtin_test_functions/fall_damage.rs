use pumpkin_data::Block;
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, math::position::BlockPos, math::vector3::Vector3};

use crate::{
    entity::player::{ClientMove, ClientMoveOutcome},
    server::server_test_manager::server_world,
};

const WIDTH: i32 = 29;
const HEIGHT: i32 = 14;
const DEPTH: i32 = 5;
const COLUMN_Z: i32 = 2;
const COLUMN_SPACING: i32 = 4;
const DROP_TOP: f64 = 11.0;

/// Client move packets of a 10 block fall; the last one crosses the blocks at y = 1 and 2.
const DROP: [(f64, bool); 4] = [(8.0, false), (5.0, false), (3.5, false), (1.0, true)];

const fn column_x(index: i32) -> i32 {
    1 + index * COLUMN_SPACING
}

/// Lets a survival player fall 10 blocks above the stone floor in the given column and returns
/// the health it lost.
async fn drop_in_column(
    test: &GameTestContext,
    name: &str,
    column: i32,
    sneaking: bool,
) -> GameTestResult<f32> {
    let x = f64::from(column_x(column)) + 0.5;
    let z = f64::from(COLUMN_Z) + 0.5;
    let simulated_player = test
        .spawn_simulated_player(name, Vector3::new(x, 1.0, z), GameMode::Survival)
        .await?;
    let world = server_world(test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let player = world
        .get_player_by_id(simulated_player.entity_id())
        .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))?;
    if sneaking {
        player.living_entity.entity.set_sneaking(true);
    }
    simulated_player.teleport_to(test.absolute_vec(Vector3::new(x, DROP_TOP, z)))?;

    let health = player.living_entity.health.load();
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
            format!("{name}: a move of the fall was not applied"),
        )?;
    }
    Ok(health - player.living_entity.health.load())
}

async fn place_beside(test: &GameTestContext, column: i32, block: &Block) -> GameTestResult<()> {
    test.set_block_default(&BlockPos::new(column_x(column) + 1, 0, COLUMN_Z), block)
        .await
}

/// Vanilla only resets the fall of a block of `#minecraft:fall_damage_resetting` the player passes
/// through, and a slime only cushions the player who lands on it: a block next to the landing
/// spot changes nothing.
pub(super) async fn test_fall_damage_beside_cushioning_blocks(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(WIDTH, HEIGHT, DEPTH).await?;
    test.build_floor(WIDTH, DEPTH, &Block::STONE).await?;

    let blocks = [
        ("slime", &Block::SLIME_BLOCK),
        ("ladder", &Block::LADDER),
        ("cobweb", &Block::COBWEB),
        ("powder snow", &Block::POWDER_SNOW),
    ];
    for (column, (_, block)) in (0..).zip(blocks) {
        place_beside(&test, column, block).await?;
    }

    let mut lost = Vec::new();
    for (column, (label, _)) in (0..).zip(blocks) {
        let health = drop_in_column(&test, &format!("Beside{column}"), column, false).await?;
        lost.push((label, health));
    }

    test.start_sequence()
        .then_idle(2)
        .then_execute(move |test| {
            let failures: Vec<String> = lost
                .iter()
                .filter(|(_, health)| *health <= 0.0)
                .map(|(label, _)| format!("a 10 block fall next to {label} did no damage"))
                .collect();
            async move { test.assert_true(failures.is_empty(), failures.join("; ")) }
        })
        .then_succeed();
    Ok(())
}

/// A web or a ladder the fall passes through, not only one the player ends in, cancels it; so do
/// a slime or powder snow landed on, and water; hay reduces it; a sneaking player is not
/// cushioned by a slime.
pub(super) async fn test_fall_damage_cushioning_blocks(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(WIDTH, HEIGHT, DEPTH).await?;
    test.build_floor(WIDTH, DEPTH, &Block::STONE).await?;

    let landing = |column: i32| BlockPos::new(column_x(column), 0, COLUMN_Z);
    test.set_block_default(&landing(0), &Block::SLIME_BLOCK)
        .await?;
    test.set_block_default(&landing(1), &Block::POWDER_SNOW)
        .await?;
    test.set_block_default(&landing(2), &Block::HAY_BLOCK)
        .await?;
    test.set_block_default(&landing(3), &Block::SLIME_BLOCK)
        .await?;
    test.set_block_default(&BlockPos::new(column_x(4), 2, COLUMN_Z), &Block::COBWEB)
        .await?;
    test.set_block_default(&BlockPos::new(column_x(5), 2, COLUMN_Z), &Block::LADDER)
        .await?;
    test.set_block_default(&BlockPos::new(column_x(5), 2, COLUMN_Z + 1), &Block::STONE)
        .await?;
    test.set_block_default(&BlockPos::new(column_x(6), 1, COLUMN_Z), &Block::WATER)
        .await?;

    let slime = drop_in_column(&test, "Slime", 0, false).await?;
    let powder_snow = drop_in_column(&test, "PowderSnow", 1, false).await?;
    let hay = drop_in_column(&test, "Hay", 2, false).await?;
    let sneaking_on_slime = drop_in_column(&test, "SneakingSlime", 3, true).await?;
    let cobweb = drop_in_column(&test, "Cobweb", 4, false).await?;
    let ladder = drop_in_column(&test, "Ladder", 5, false).await?;
    let water = drop_in_column(&test, "Water", 6, false).await?;

    test.start_sequence()
        .then_idle(2)
        .then_execute(move |test| {
            let expectations = [
                (slime <= 0.0, "landing on a slime did damage"),
                (powder_snow <= 0.0, "landing on powder snow did damage"),
                (hay > 0.0 && hay < 5.0, "hay did not reduce the fall damage"),
                (
                    sneaking_on_slime > 0.0,
                    "a sneaking player was cushioned by a slime",
                ),
                (cobweb <= 0.0, "falling through a cobweb did damage"),
                (ladder <= 0.0, "falling through a ladder did damage"),
                (water <= 0.0, "landing in water did damage"),
            ];
            let failures: Vec<&str> = expectations
                .iter()
                .filter(|(holds, _)| !holds)
                .map(|(_, message)| *message)
                .collect();
            async move { test.assert_true(failures.is_empty(), failures.join("; ")) }
        })
        .then_succeed();
    Ok(())
}
