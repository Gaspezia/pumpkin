use std::sync::Arc;

use pumpkin_data::{Block, damage::DamageType, effect::StatusEffect, potion::Effect};
use pumpkin_data::{item::Item, item_stack::ItemStack};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, Hand, math::vector3::Vector3};

use crate::{
    entity::{EntityBase, player::Player},
    plugin::{
        BoxFuture, EventRwHandler,
        api::events::{EventPriority, entity::entity_damage::EntityDamageEvent},
    },
    server::server_test_manager::server_world,
    world::explosion::{BlockInteraction, Explosion},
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

/// The `final_damage` an event carries is what the hit really takes off the health: a raised
/// shield (from the front, not from behind) and the 1.8 sword block are in the preview, and the
/// preview itself wears nothing.
#[allow(clippy::too_many_lines)]
pub(super) async fn test_blocking_is_in_final_damage_preview(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(7, 5, 7).await?;
    test.build_floor(7, 7, &Block::STONE).await?;
    let server = server_world(&test)?
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;

    let blocker = test
        .spawn_simulated_player(
            "Blocker",
            Vector3::new(1.5, 1.0, BLOCKER_Z),
            GameMode::Survival,
        )
        .await?;
    let swordsman = test
        .spawn_simulated_player(
            "Swordsman",
            Vector3::new(5.5, 1.0, BLOCKER_Z),
            GameMode::Survival,
        )
        .await?;
    let front = test
        .spawn_simulated_player("Front", Vector3::new(1.5, 1.0, 4.5), GameMode::Survival)
        .await?;
    let back = test
        .spawn_simulated_player("Back", Vector3::new(1.5, 1.0, 0.5), GameMode::Survival)
        .await?;
    let front_id = front.entity_id();
    let front: Arc<dyn EntityBase> = player_of(&test, front_id)?;
    let back: Arc<dyn EntityBase> = player_of(&test, back.entity_id())?;

    let blocker_player = player_of(&test, blocker.entity_id())?;
    let shield = ItemStack::new(1, &Item::SHIELD);
    blocker.set_held_item(Hand::Left, shield.clone())?;
    blocker_player.living_entity.entity.head_yaw.store(0.0);
    blocker_player.living_entity.set_active_hand(
        Hand::Left,
        shield.clone(),
        shield.get_max_use_time() - 10,
    );
    let victim: Arc<dyn EntityBase> = blocker_player.clone();
    let living = &blocker_player.living_entity;

    // Preview and real hit, from one side: returns (preview, health really lost).
    let hit = |victim: &Arc<dyn EntityBase>,
               source: Option<&Arc<dyn EntityBase>>,
               amount: f32,
               damage_type: DamageType|
     -> GameTestResult<(f32, f32)> {
        let living = victim
            .get_living_entity()
            .ok_or_else(|| GameTestError::World("not living".to_string()))?;
        living
            .hurt_cooldown
            .store(0, std::sync::atomic::Ordering::Relaxed);
        let source = source.map(|source| &**source);
        let preview = living.preview_final_damage(
            victim.as_ref(),
            amount,
            &damage_type,
            None,
            source,
            source,
        );
        let health = living.health.load();
        victim.damage_with_context(victim.as_ref(), amount, damage_type, None, source, source);
        let lost = health - living.health.load();
        living.set_health(health);
        Ok((preview, lost))
    };
    let close = |a: f32, b: f32| (a - b).abs() < 1e-3;

    // The preview wears nothing and starts no cooldown.
    let shield_before = blocker_player.inventory().get_stack_in_hand(Hand::Left);
    let _ = living.preview_final_damage(
        victim.as_ref(),
        5.0,
        &DamageType::PLAYER_ATTACK,
        None,
        Some(front.as_ref()),
        Some(front.as_ref()),
    );
    test.assert_true(
        living
            .hurt_cooldown
            .load(std::sync::atomic::Ordering::Relaxed)
            == 0
            && living.is_blocking()
            && blocker_player
                .inventory()
                .get_stack_in_hand(Hand::Left)
                .are_equal(&shield_before),
        "a preview changed the shield or the hurt cooldown",
    )?;

    let (preview, lost) = hit(&victim, Some(&front), 5.0, DamageType::PLAYER_ATTACK)?;
    test.assert_true(
        close(preview, 0.0) && close(lost, 0.0),
        format!("shield, front: preview {preview}, lost {lost}, expected 0 and 0"),
    )?;
    let (preview, lost) = hit(&victim, Some(&back), 5.0, DamageType::PLAYER_ATTACK)?;
    test.assert_true(
        close(preview, 5.0) && close(lost, 5.0),
        format!("shield, back: preview {preview}, lost {lost}, expected 5 and 5"),
    )?;

    // No blocking at all: unchanged.
    living.clear_active_hand();
    let (preview, lost) = hit(&victim, Some(&front), 5.0, DamageType::PLAYER_ATTACK)?;
    test.assert_true(
        close(preview, 5.0) && close(lost, 5.0),
        format!("no block: preview {preview}, lost {lost}, expected 5 and 5"),
    )?;

    // Fire resistance: lava does nothing, and the preview says so.
    let fire_victim: Arc<dyn EntityBase> = player_of(&test, front_id)?;
    let (preview, lost) = hit(&fire_victim, None, 4.0, DamageType::LAVA)?;
    test.assert_true(
        close(preview, lost) && close(preview, 4.0),
        format!("lava: preview {preview}, lost {lost}, expected 4 and 4"),
    )?;
    fire_victim
        .get_living_entity()
        .ok_or_else(|| GameTestError::World("not living".to_string()))?
        .add_effect(Effect {
            effect_type: &StatusEffect::FIRE_RESISTANCE,
            duration: 600,
            amplifier: 0,
            ambient: false,
            show_particles: false,
            show_icon: false,
            blend: false,
        });
    let (preview, lost) = hit(&fire_victim, None, 4.0, DamageType::LAVA)?;
    test.assert_true(
        close(preview, 0.0) && close(lost, 0.0),
        format!("lava with fire resistance: preview {preview}, lost {lost}, expected 0 and 0"),
    )?;

    // 1.8 sword block, then armor.
    let previous_mode = server.combat_mode();
    server.set_combat_mode(pumpkin_config::CombatMode::Legacy1_8);
    let sword_result = (|| -> GameTestResult<()> {
        let sword = ItemStack::new(1, &Item::IRON_SWORD);
        let swordsman = player_of(&test, swordsman.entity_id())?;
        swordsman
            .living_entity
            .set_active_hand(Hand::Right, sword, 72_000);
        let sword_victim: Arc<dyn EntityBase> = swordsman.clone();
        let sword_living = &swordsman.living_entity;
        test.assert_true(
            sword_living.is_blocking_with_sword(),
            "the sword is not raised",
        )?;

        sword_living.set_health(4.0);
        let (preview, lost) = hit(&sword_victim, Some(&front), 5.0, DamageType::PLAYER_ATTACK)?;
        sword_living.set_health(20.0);
        test.assert_true(
            close(preview, 3.0) && close(lost, 3.0),
            format!("1.8 sword block: preview {preview}, lost {lost}, expected 3 and 3"),
        )?;

        sword_living.set_attribute_base(&pumpkin_data::attributes::Attributes::ARMOR, 15.0);
        let (preview, lost) = hit(&sword_victim, Some(&back), 8.0, DamageType::PLAYER_ATTACK)?;
        test.assert_true(
            close(preview, lost) && close(preview, 1.8),
            format!("1.8 sword block with armor: preview {preview}, lost {lost}, expected 1.8"),
        )?;

        sword_living.clear_active_hand();
        let (preview, lost) = hit(&sword_victim, Some(&back), 8.0, DamageType::PLAYER_ATTACK)?;
        test.assert_true(
            close(preview, lost) && close(preview, 3.2),
            format!("armor without block: preview {preview}, lost {lost}"),
        )?;

        // A hit already brought to 0 (an allied explosion) stays at 0 behind the sword.
        sword_living.set_attribute_base(&pumpkin_data::attributes::Attributes::ARMOR, 0.0);
        sword_living.set_active_hand(Hand::Right, ItemStack::new(1, &Item::IRON_SWORD), 72_000);
        let (preview, lost) = hit(&sword_victim, Some(&back), 0.0, DamageType::PLAYER_ATTACK)?;
        test.assert_true(
            close(preview, 0.0) && close(lost, 0.0),
            format!("1.8 sword block of a 0 hit: preview {preview}, lost {lost}, expected 0 and 0"),
        )
    })();
    server.set_combat_mode(previous_mode);
    sword_result?;

    test.succeed();
    Ok(())
}

struct CancelDamage(i32);

impl EventRwHandler<EntityDamageEvent> for CancelDamage {
    fn handle<'a>(
        &'a self,
        _server: &'a Arc<crate::server::Server>,
        event: &'a mut EntityDamageEvent,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            if event.entity_id == self.0 {
                event.cancelled = true;
            }
        })
    }
}

/// Primed TNT two blocks in front of a player whose shield is raised; returns the health lost and
/// the speed the blast gave. `cancel` has a plugin cancel the damage event of that player.
async fn tnt_in_front_of_shield(
    test: &GameTestContext,
    cancel: bool,
) -> GameTestResult<(f32, f64)> {
    test.set_dimensions(9, 5, 9).await?;
    test.build_floor(9, 9, &Block::STONE).await?;
    let blocker = test
        .spawn_simulated_player(
            "Blocker",
            Vector3::new(4.5, 1.0, BLOCKER_Z),
            GameMode::Survival,
        )
        .await?;
    let world = server_world(test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let player = player_of(test, blocker.entity_id())?;
    let shield = ItemStack::new(1, &Item::SHIELD);
    blocker.set_held_item(Hand::Left, shield.clone())?;
    player.living_entity.entity.head_yaw.store(0.0);
    player.living_entity.set_active_hand(
        Hand::Left,
        shield.clone(),
        shield.get_max_use_time() - 10,
    );
    if cancel {
        server
            .plugin_manager
            .register_blocking::<EntityDamageEvent, _>(
                Arc::new(CancelDamage(blocker.entity_id())),
                EventPriority::Normal,
                None,
            );
    }

    let tnt = test
        .spawn_entity("minecraft:tnt", Vector3::new(4.5, 1.0, BLOCKER_Z + 2.0))
        .await?;
    let tnt = world
        .get_entity_by_id(tnt.entity_id())
        .ok_or_else(|| GameTestError::World("TNT is missing".to_string()))?;
    player
        .living_entity
        .entity
        .velocity
        .store(Vector3::new(0.0, 0.0, 0.0));
    let health = player.living_entity.health.load();
    let explosion = Explosion::new(4.0, tnt.get_entity().pos.load(), BlockInteraction::Keep)
        .with_source(tnt.as_ref());
    world.run_explosion(&explosion);
    let speed = player.living_entity.entity.velocity.load().length();
    let lost = health - player.living_entity.health.load();
    tnt.get_entity().remove();
    Ok((lost, speed))
}

/// Vanilla ignores the result of `hurtServer` and pushes: a blast the shield took whole still
/// pushes the player (and does no damage).
pub(super) async fn test_tnt_blocked_by_shield_still_pushes(
    test: GameTestContext,
) -> GameTestResult<()> {
    let (lost, speed) = tnt_in_front_of_shield(&test, false).await?;
    test.assert_true(
        lost.abs() < 1e-4 && speed > 0.01,
        format!("shield vs TNT: lost {lost}, speed {speed}, expected 0 and a push"),
    )?;
    test.succeed();
    Ok(())
}

/// A plugin that cancels the damage event of the blast also cancels its push (patch 15).
pub(super) async fn test_tnt_cancelled_damage_does_not_push(
    test: GameTestContext,
) -> GameTestResult<()> {
    let (lost, speed) = tnt_in_front_of_shield(&test, true).await?;
    test.assert_true(
        lost.abs() < 1e-4 && speed < 1e-6,
        format!("cancelled TNT damage: lost {lost}, speed {speed}, expected 0 and no push"),
    )?;
    test.succeed();
    Ok(())
}

/// A hit the shield takes whole still opens the invulnerability window, like vanilla
/// `hurtServer` (no early return: `lastHurt = 0`, `invulnerableTime = 20`). Inside that window a
/// hit from behind lands in full, since 0 is the last damage taken.
pub(super) async fn test_shield_block_opens_invulnerability_window(
    test: GameTestContext,
) -> GameTestResult<()> {
    use std::sync::atomic::Ordering::Relaxed;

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

    let living = &blocker_player.living_entity;
    let health = living.health.load();
    test.assert_true(
        living.hurt_cooldown.load(Relaxed) == 0,
        "the blocker starts inside an invulnerability window",
    )?;
    let victim: Arc<dyn EntityBase> = blocker_player.clone();

    player_of(&test, front.entity_id())?.attack(&victim);
    test.assert_true(
        (health - living.health.load()).abs() < f32::EPSILON,
        "a melee hit from the front was not blocked",
    )?;
    let cooldown = living.hurt_cooldown.load(Relaxed);
    test.assert_true(
        cooldown == 20,
        format!("a fully blocked hit left the invulnerability time at {cooldown}, expected 20"),
    )?;
    test.assert_true(
        living.last_damage_taken.load().abs() < f32::EPSILON,
        "a fully blocked hit left a last damage above 0",
    )?;

    // Inside the window, 0 is the last damage taken: the whole hit from behind lands.
    player_of(&test, back.entity_id())?.attack(&victim);
    let after_back = living.health.load();
    test.assert_true(
        after_back < health,
        format!("a hit from behind inside the window did not land ({health} -> {after_back})"),
    )?;
    test.succeed();
    Ok(())
}
