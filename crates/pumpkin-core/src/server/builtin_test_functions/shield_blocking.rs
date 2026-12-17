use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_data::{item::Item, item_stack::ItemStack};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, Hand, math::vector3::Vector3};

use crate::{
    entity::{EntityBase, player::Player},
    server::server_test_manager::server_world,
};

const BLOCKER_Z: f64 = 2.5;
const ARROW_Y: f64 = 1.6;

fn player_of(test: &GameTestContext, entity_id: i32) -> GameTestResult<Arc<Player>> {
    server_world(test)?
        .get_player_by_id(entity_id)
        .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))
}

async fn spawn_arrow(test: &GameTestContext, z: f64, velocity_z: f64) -> GameTestResult<()> {
    let arrow = test
        .spawn_entity("minecraft:arrow", Vector3::new(2.5, ARROW_Y, z))
        .await?;
    let world = server_world(test)?;
    let arrow = world
        .get_entity_by_id(arrow.entity_id())
        .ok_or_else(|| GameTestError::World("Arrow is missing".to_string()))?;
    arrow
        .get_entity()
        .velocity
        .store(Vector3::new(0.0, 0.0, velocity_z));
    Ok(())
}

/// A raised shield blocks a melee hit from the front (the attacker's position is the source
/// position, like vanilla `DamageSource.getSourcePosition`), not one from behind, and still
/// blocks an arrow from the front.
pub(super) async fn test_shield_blocks_melee_from_front(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(7, 5, 7).await?;
    test.build_floor(7, 7, &Block::STONE).await?;

    let blocker = test
        .spawn_simulated_player(
            "Blocker",
            Vector3::new(2.5, 1.0, BLOCKER_Z),
            GameMode::Survival,
        )
        .await?;
    let front = test
        .spawn_simulated_player("Front", Vector3::new(2.5, 1.0, 4.5), GameMode::Survival)
        .await?;
    let back = test
        .spawn_simulated_player("Back", Vector3::new(2.5, 1.0, 0.5), GameMode::Survival)
        .await?;

    // The blocker looks along +z, with a shield that has been raised long enough to block.
    let shield = ItemStack::new(1, &Item::SHIELD);
    blocker.set_held_item(Hand::Left, shield.clone())?;
    let blocker_player = player_of(&test, blocker.entity_id())?;
    blocker_player.living_entity.entity.yaw.store(0.0);
    blocker_player.living_entity.entity.head_yaw.store(0.0);
    blocker_player.living_entity.set_active_hand(
        Hand::Left,
        shield.clone(),
        shield.get_max_use_time() - 10,
    );
    test.assert_true(
        blocker_player.living_entity.is_blocking(),
        "the shield is not raised",
    )?;

    let blocker_id = blocker.entity_id();
    let health = blocker_player.living_entity.health.load();
    let victim: Arc<dyn EntityBase> = blocker_player.clone();

    player_of(&test, front.entity_id())?.attack(&victim);
    let after_front = blocker_player.living_entity.health.load();
    test.assert_true(
        (health - after_front).abs() < f32::EPSILON,
        format!("a melee hit from the front was not blocked ({health} -> {after_front})"),
    )?;

    player_of(&test, back.entity_id())?.attack(&victim);
    let after_back = blocker_player.living_entity.health.load();
    test.assert_true(
        after_back < health,
        format!("a melee hit from behind was blocked ({health} -> {after_back})"),
    )?;

    // Heal, then shoot: an arrow from the front is blocked, one from behind is not (so the
    // arrow does reach the player).
    blocker_player.living_entity.set_health(health);
    blocker_player
        .living_entity
        .hurt_cooldown
        .store(0, std::sync::atomic::Ordering::Relaxed);
    spawn_arrow(&test, BLOCKER_Z + 1.0, -1.5).await?;

    test.start_sequence()
        .then_idle(10)
        .then_execute(move |test| {
            let player = player_of(&test, blocker_id);
            async move {
                let player = player?;
                let now = player.living_entity.health.load();
                test.assert_true(
                    (health - now).abs() < f32::EPSILON,
                    format!("an arrow from the front was not blocked ({health} -> {now})"),
                )?;
                spawn_arrow(&test, BLOCKER_Z - 1.0, 1.5).await
            }
        })
        .then_idle(10)
        .then_execute(move |test| {
            let player = player_of(&test, blocker_id);
            async move {
                let now = player?.living_entity.health.load();
                test.assert_true(
                    now < health,
                    format!("an arrow from behind was blocked ({health} -> {now})"),
                )
            }
        })
        .then_succeed();
    Ok(())
}
