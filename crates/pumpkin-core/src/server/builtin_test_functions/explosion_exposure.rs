use std::sync::{Arc, atomic::Ordering::Relaxed};

use pumpkin_config::CombatMode;
use pumpkin_data::{Block, entity::EntityType};
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{Difficulty, GameMode, math::position::BlockPos, math::vector3::Vector3};

use crate::{
    entity::{Entity, EntityBase, tnt::TNTEntity},
    server::server_test_manager::server_world,
};

/// Health a player loses to a primed TNT standing on an obsidian floor at x = 0.5, measured on
/// Paper 26.2-123 with a `mannequin` (the player's box) at the same places.
struct Case {
    name: &'static str,
    victim: (f64, f64),
    blocks: &'static [(i32, i32, i32)],
    slab: bool,
    paper: f32,
}

static CASES: [Case; 6] = [
    Case {
        name: "flat floor",
        victim: (5.5, 1.0),
        blocks: &[],
        slab: false,
        paper: 15.4352,
    },
    Case {
        name: "behind a block",
        victim: (5.5, 1.0),
        blocks: &[(4, 1, 2)],
        slab: false,
        paper: 3.2572,
    },
    Case {
        name: "behind a slab",
        victim: (5.5, 1.0),
        blocks: &[(4, 1, 2)],
        slab: true,
        paper: 8.7164,
    },
    Case {
        name: "in the air",
        victim: (4.5, 3.0),
        blocks: &[],
        slab: false,
        paper: 18.97107,
    },
    Case {
        name: "on a slab",
        victim: (5.5, 1.5),
        blocks: &[(5, 1, 2)],
        slab: true,
        paper: 11.83405,
    },
    Case {
        name: "behind a wall",
        victim: (5.5, 1.0),
        blocks: &[(3, 1, 1), (3, 1, 2), (3, 1, 3)],
        slab: false,
        paper: 1.0,
    },
];

/// Damage and push speed of the same cases in 1.8 combat, recorded before patch 89: it must not
/// move them (they already match Paper 1.8.8 on a flat floor).
const LEGACY: [(f32, f64); 6] = [
    (17.0, 0.3720),
    (3.0, 0.0744),
    (9.0, 0.2232),
    (22.0, 0.4656),
    (13.0, 0.3000),
    (2.0, 0.0496),
];

/// The exposure of an explosion, read through the damage it deals, is Paper's (Backlogs#422).
pub(super) async fn test_explosion_exposure_matches_paper(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(9, 6, 5).await?;
    test.build_floor(9, 5, &Block::OBSIDIAN).await?;
    let world = server_world(&test)?;
    let server = world
        .server
        .upgrade()
        .ok_or_else(|| GameTestError::World("Server stopped".to_string()))?;
    let mut wrong = Vec::new();
    let previous_mode = server.combat_mode();

    let runs: Vec<(CombatMode, &Case)> = [CombatMode::Modern, CombatMode::Legacy1_8]
        .into_iter()
        .flat_map(|mode| {
            CASES
                .iter()
                .map(|case: &'static Case| (mode, case))
                .collect::<Vec<_>>()
        })
        .collect();

    for (index, (mode, case)) in runs.into_iter().enumerate() {
        for x in 0..9 {
            for z in 0..5 {
                for y in 1..4 {
                    test.set_block_default(&BlockPos::new(x, y, z), &Block::AIR)
                        .await?;
                }
            }
        }
        let block = if case.slab {
            &Block::DEEPSLATE_BRICK_SLAB
        } else {
            &Block::OBSIDIAN
        };
        for &(x, y, z) in case.blocks {
            test.set_block_default(&BlockPos::new(x, y, z), block)
                .await?;
        }
        let at = Vector3::new(case.victim.0, case.victim.1, 2.5);
        let player = test
            .spawn_simulated_player(&format!("Exposed{index}"), at, GameMode::Survival)
            .await?;
        let player = world
            .get_player_by_id(player.entity_id())
            .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))?;

        // No `await` from here: the player stays put, and the difficulty is the whole server's.
        player.get_entity().set_pos(test.absolute_vec(at));
        player.set_health(20.0);
        player.living_entity.hurt_cooldown.store(0, Relaxed);
        player.get_entity().velocity.store(Vector3::default());
        let previous = world.level_info.load().difficulty;
        let set = |difficulty| {
            world.level_info.rcu(|info| {
                let mut updated = (**info).clone();
                updated.difficulty = difficulty;
                Arc::new(updated)
            });
        };
        set(Difficulty::Normal);
        let tnt = Arc::new(TNTEntity::new(
            Entity::new(
                world.clone(),
                test.absolute_vec(Vector3::new(0.5, 1.0, 2.5)),
                &EntityType::TNT,
            ),
            TNTEntity::DEFAULT_POWER,
            1,
        ));
        world.spawn_entity(tnt.clone());
        server.set_combat_mode(mode);
        tnt.tick(tnt.as_ref(), &server);
        server.set_combat_mode(previous_mode);
        set(previous);

        // The raw damage of the blast, not capped by the player's health.
        let damage = player.living_entity.last_damage_taken.load();
        if mode == CombatMode::Modern {
            if (damage - case.paper).abs() > 0.01 {
                wrong.push(format!(
                    "{}: damage {damage}, Paper {}",
                    case.name, case.paper
                ));
            }
        } else {
            let speed = player.get_entity().velocity.load().length_squared().sqrt();
            let (kept_damage, kept_speed) = LEGACY[index - CASES.len()];
            if (damage - kept_damage).abs() > 0.01 || (speed - kept_speed).abs() > 0.001 {
                wrong.push(format!("1.8 {}: ({damage}, {speed:.4})", case.name));
            }
        }
        // Out of the next cases' blasts.
        player.set_gamemode(GameMode::Creative);
    }

    test.assert_true(wrong.is_empty(), wrong.join("; "))?;
    test.succeed();
    Ok(())
}
