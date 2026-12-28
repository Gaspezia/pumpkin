use std::sync::atomic::Ordering::Relaxed;

use pumpkin_data::{Block, item::Item, item_stack::ItemStack};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{
    GameMode, Hand,
    math::{boundingbox::BoundingBox, vector3::Vector3},
};

use crate::server::server_test_manager::server_world;

const START_Z: f64 = 1.5;
const SELLER_Z: f64 = 4.5;
const WALL_Z: i32 = 7;

/// Launches a real projectile at a villager and ticks it; returns the furthest z (relative to
/// the test) it reached.
async fn furthest_z(test: &GameTestContext, kind: &str, tagged: bool) -> GameTestResult<f64> {
    let world = server_world(test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let missing = |what: &str| GameTestError::World(format!("{what} is missing"));

    // An egg may have hatched a chicken in the way.
    let area = BoundingBox::new(
        test.absolute_vec(Vector3::new(0.0, 1.0, 0.0)),
        test.absolute_vec(Vector3::new(5.0, 5.0, f64::from(WALL_Z))),
    );
    for leftover in world.get_entities_at_box(&area) {
        leftover.get_entity().remove();
    }

    let seller = test
        .spawn_entity("minecraft:villager", Vector3::new(2.5, 1.0, SELLER_Z))
        .await?;
    let seller = world
        .get_entity_by_id(seller.entity_id())
        .ok_or_else(|| missing("Villager"))?;
    if tagged {
        seller
            .get_entity()
            .add_scoreboard_tag("gaspezia.no_projectile");
    }

    let angler = if kind == "minecraft:fishing_bobber" {
        let angler = test
            .spawn_simulated_player("Angler", Vector3::new(2.5, 1.0, 0.5), GameMode::Survival)
            .await?;
        world.get_player_by_id(angler.entity_id())
    } else {
        None
    };
    let projectile = if let Some(angler) = &angler {
        let rod = ItemStack::new(1, &Item::FISHING_ROD);
        angler
            .inventory()
            .set_stack_in_hand(Hand::Right, rod.clone());
        angler.living_entity.entity.yaw.store(0.0);
        angler.living_entity.entity.pitch.store(0.0);
        server.item_registry.on_use(&rod, angler, Hand::Right);
        world
            .get_entity_by_id(angler.fishing_bobber.load(Relaxed))
            .ok_or_else(|| missing("Bobber"))?
    } else {
        let spawned = test
            .spawn_entity(kind, Vector3::new(2.5, 1.8, START_Z))
            .await?;
        let projectile = world
            .get_entity_by_id(spawned.entity_id())
            .ok_or_else(|| missing(kind))?;
        projectile
            .get_entity()
            .velocity
            .store(Vector3::new(0.0, 0.0, 0.6));
        projectile
    };

    // The world ticked during the spawns above and a villager wanders: put it back. No `await`
    // from here, so it stays.
    seller
        .get_entity()
        .set_pos(test.absolute_vec(Vector3::new(2.5, 1.0, SELLER_Z)));
    let origin_z = test.absolute_vec(Vector3::new(0.0, 0.0, 0.0)).z;
    let mut furthest = 0.0f64;
    for _ in 0..30 {
        projectile.tick(projectile.as_ref(), &server);
        furthest = furthest.max(projectile.get_entity().pos.load().z - origin_z);
        if !projectile.get_entity().is_alive() {
            break;
        }
    }
    projectile.get_entity().remove();
    seller.get_entity().remove();
    if let Some(angler) = &angler {
        angler.fishing_bobber.store(-1, Relaxed);
    }
    Ok(furthest)
}

/// A projectile goes through an entity tagged `gaspezia.no_projectile` (the `BedWars` sellers);
/// without the tag it still hits it.
pub(super) async fn test_projectiles_ignore_tagged_entity(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(5, 6, 9).await?;
    // Obsidian: the fireball explodes on the wall behind.
    test.build_floor(5, 9, &Block::OBSIDIAN).await?;
    for x in 0..5 {
        for y in 1..5 {
            test.set_block_default(
                &pumpkin_util::math::position::BlockPos::new(x, y, WALL_Z),
                &Block::OBSIDIAN,
            )
            .await?;
        }
    }

    let mut failures = Vec::new();
    for kind in [
        "minecraft:arrow",
        "minecraft:trident",
        "minecraft:snowball",
        "minecraft:egg",
        "minecraft:ender_pearl",
        "minecraft:fireball",
        "minecraft:small_fireball",
        "minecraft:fishing_bobber",
    ] {
        let untagged = furthest_z(&test, kind, false).await?;
        // A bobber still moves on the tick it hooks (about 0.2 past the villager), then sits at its z.
        if untagged > SELLER_Z + 0.5 {
            failures.push(format!("{kind} without tag went through (z {untagged:.2})"));
        }
        let tagged = furthest_z(&test, kind, true).await?;
        if tagged <= SELLER_Z + 0.5 {
            failures.push(format!("{kind} with tag was stopped (z {tagged:.2})"));
        }
    }
    test.assert_true(failures.is_empty(), failures.join("; "))?;
    test.succeed();
    Ok(())
}
