use std::sync::{Arc, atomic::Ordering::Relaxed};

use pumpkin_config::CombatMode;
use pumpkin_data::{
    Block, damage::DamageType, effect::StatusEffect, item::Item, item_stack::ItemStack,
};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{
    Difficulty, GameMode, Hand,
    math::{boundingbox::BoundingBox, vector3::Vector3},
};

use crate::{
    entity::{EntityBase, player::Player},
    server::server_test_manager::server_world,
};

const VICTIM_Z: f64 = 4.5;

fn player_of(test: &GameTestContext, entity_id: i32) -> GameTestResult<Arc<Player>> {
    server_world(test)?
        .get_player_by_id(entity_id)
        .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))
}

async fn player_at(
    test: &GameTestContext,
    name: &str,
    z: f64,
    gamemode: GameMode,
) -> GameTestResult<Arc<Player>> {
    let player = test
        .spawn_simulated_player(name, Vector3::new(2.5, 1.0, z), gamemode)
        .await?;
    player_of(test, player.entity_id())
}

/// Ticks a real projectile entity until it hits `victim` or gives up; returns the victim's speed
/// along z right after the tick that hit it.
fn fly_until_hit(
    test: &GameTestContext,
    projectile_id: i32,
    victim: &Player,
) -> GameTestResult<Option<f64>> {
    let world = server_world(test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let Some(projectile) = world.get_entity_by_id(projectile_id) else {
        return Err(GameTestError::World("Projectile is missing".to_string()));
    };
    let living = &victim.living_entity;
    for _ in 0..20 {
        projectile.tick(projectile.as_ref(), &server);
        if living.hurt_cooldown.load(Relaxed) > 0 {
            return Ok(Some(living.entity.velocity.load().z));
        }
        if !projectile.get_entity().is_alive() {
            break;
        }
    }
    Ok(None)
}

/// A snowball and an egg deal 0 damage to a player. Modern combat refuses the egg's hit, and lets the
/// snowball push since 26.4 (item tag `knocks_back_players_even_with_zero_damage`); 1.8 pushes the
/// player with both. No health is lost. A splash of instant damage
/// rounded down to 0 is no projectile damage: nothing happens in either mode.
pub(super) async fn test_zero_damage_projectiles_push_a_player(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(5, 5, 9).await?;
    test.build_floor(5, 9, &Block::STONE).await?;
    let victim = player_at(&test, "Victim", VICTIM_Z, GameMode::Survival).await?;
    let health = victim.living_entity.health.load();
    let world = server_world(&test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let previous_mode = server.combat_mode();

    for mode in [CombatMode::Modern, CombatMode::Legacy1_8] {
        for kind in ["minecraft:snowball", "minecraft:egg"] {
            let pushes = mode.is_legacy() || kind == "minecraft:snowball";
            let projectile = test
                .spawn_entity(kind, Vector3::new(2.5, 2.0, VICTIM_Z - 2.0))
                .await?;
            // An egg may have hatched a chicken in the way.
            let area = BoundingBox::new(
                test.absolute_vec(Vector3::new(0.0, 1.0, 0.0)),
                test.absolute_vec(Vector3::new(5.0, 5.0, 9.0)),
            );
            for leftover in world.get_entities_at_box(&area) {
                if leftover.get_entity().entity_id != projectile.entity_id() {
                    leftover.get_entity().remove();
                }
            }
            let entity = world
                .get_entity_by_id(projectile.entity_id())
                .ok_or_else(|| GameTestError::World("Projectile is missing".to_string()))?;
            entity
                .get_entity()
                .velocity
                .store(Vector3::new(0.0, 0.0, 0.8));
            let living = &victim.living_entity;
            living.hurt_cooldown.store(0, Relaxed);
            living.entity.velocity.store(Vector3::default());

            // No `await` while the combat mode, shared by the whole server, is changed.
            server.set_combat_mode(mode);
            let push = fly_until_hit(&test, projectile.entity_id(), &victim);
            server.set_combat_mode(previous_mode);
            let push = push?;

            test.assert_true(
                !entity.get_entity().is_alive(),
                format!("{kind} ({mode:?}): the projectile never reached the player"),
            )?;
            test.assert_true(
                push.is_some_and(|z| z > 0.1) == pushes && push.is_some() == pushes,
                format!("{kind} ({mode:?}): expected a push: {pushes}, speed along z: {push:?}"),
            )?;
            test.assert_true(
                (living.health.load() - health).abs() < f32::EPSILON,
                format!("{kind} ({mode:?}): the player lost health"),
            )?;
        }

        let living = &victim.living_entity;
        living.hurt_cooldown.store(0, Relaxed);
        server.set_combat_mode(mode);
        // A splash 3.9 blocks away: `(0.025 * 6 + 0.5) as i32` is 0.
        living.apply_instant_effect(&StatusEffect::INSTANT_DAMAGE, 0, Some(0.025), None);
        server.set_combat_mode(previous_mode);
        test.assert_true(
            living.hurt_cooldown.load(Relaxed) == 0,
            format!("{mode:?}: a 0 damage splash opened the invulnerability window"),
        )?;
    }
    test.succeed();
    Ok(())
}

/// The 1.8 rod hooks by a 0 damage hit: the cast bobber must catch and push a player.
pub(super) async fn test_legacy_rod_hooks_a_player(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 5, 9).await?;
    test.build_floor(5, 9, &Block::STONE).await?;
    let victim = player_at(&test, "Hooked", VICTIM_Z, GameMode::Survival).await?;
    let angler = player_at(&test, "Angler", 1.5, GameMode::Survival).await?;
    let server = server_world(&test)?
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let rod = ItemStack::new(1, &Item::FISHING_ROD);
    angler
        .inventory()
        .set_stack_in_hand(Hand::Right, rod.clone());
    angler.living_entity.entity.yaw.store(0.0);
    angler.living_entity.entity.pitch.store(0.0);
    let health = victim.living_entity.health.load();

    // Synchronous from here: the combat mode is shared by the whole server.
    let previous_mode = server.combat_mode();
    server.set_combat_mode(CombatMode::Legacy1_8);
    server.item_registry.on_use(&rod, &angler, Hand::Right);
    let bobber_id = angler.fishing_bobber.load(Relaxed);
    let push = fly_until_hit(&test, bobber_id, &victim);
    server.set_combat_mode(previous_mode);
    let push = push?;

    test.assert_true(
        push.is_some_and(|z| z > 0.1),
        format!("the rod did not push the player (speed along z: {push:?})"),
    )?;
    test.assert_true(
        (victim.living_entity.health.load() - health).abs() < f32::EPSILON,
        "the rod took health",
    )?;
    test.succeed();
    Ok(())
}

/// What still refuses a hit on a player: creative, and damage that scales with the difficulty in
/// peaceful (`CraftBukkit` returns false there instead of passing a 0 hit).
pub(super) async fn test_refused_hits_on_a_player(test: GameTestContext) -> GameTestResult<()> {
    test.set_dimensions(5, 5, 9).await?;
    test.build_floor(5, 9, &Block::STONE).await?;
    let survivor = player_at(&test, "Peaceful", VICTIM_Z, GameMode::Survival).await?;
    let creative = player_at(&test, "Creative", 1.5, GameMode::Creative).await?;
    let world = server_world(&test)?;

    let creative_victim: Arc<dyn EntityBase> = creative.clone();
    let hit = creative.damage(creative_victim.as_ref(), 0.0, DamageType::THROWN);
    test.assert_true(
        !hit && creative.living_entity.hurt_cooldown.load(Relaxed) == 0,
        "a creative player took a 0 hit",
    )?;

    let victim: Arc<dyn EntityBase> = survivor.clone();
    let previous = world.level_info.load().difficulty;
    let set = |difficulty| {
        world.level_info.rcu(|info| {
            let mut updated = (**info).clone();
            updated.difficulty = difficulty;
            Arc::new(updated)
        });
    };
    // `EXPLOSION` always scales with the difficulty.
    set(Difficulty::Peaceful);
    let hit = survivor.damage(victim.as_ref(), 5.0, DamageType::EXPLOSION);
    set(previous);
    test.assert_true(
        !hit && survivor.living_entity.hurt_cooldown.load(Relaxed) == 0,
        "a peaceful player took a difficulty scaled hit",
    )?;
    test.succeed();
    Ok(())
}
