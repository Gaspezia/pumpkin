use std::sync::Arc;

use pumpkin_data::Block;
use pumpkin_gametest::{GameTestContext, GameTestError, GameTestResult};
use pumpkin_util::{GameMode, math::vector3::Vector3};
use pumpkin_world::cylindrical_chunk_iterator::Cylindrical;

use crate::{
    entity::{EntityBase, player::Player},
    server::server_test_manager::server_world,
    world::entity_tracker::{PlayerViewSnapshot, TrackedEntity},
};

fn player_of(test: &GameTestContext, entity_id: i32) -> GameTestResult<Arc<Player>> {
    server_world(test)?
        .get_player_by_id(entity_id)
        .ok_or_else(|| GameTestError::World("Simulated player is missing".to_string()))
}

fn tracked_of(test: &GameTestContext, entity_id: i32) -> GameTestResult<Arc<TrackedEntity>> {
    server_world(test)?
        .entity_tracker
        .get_tracked_entity(entity_id)
        .ok_or_else(|| GameTestError::World("The entity is not tracked".to_string()))
}

/// An entity a plugin removed is never paired with a player again, even through an
/// `Arc<TrackedEntity>` or a view snapshot taken before the removal (Backlogs#373: a bomb of
/// the Arena airstrike stayed on one client forever). Deterministic: every call comes after
/// `remove_entity`, there is no race between two tasks.
pub(super) async fn test_tracker_no_spawn_after_removal(
    test: GameTestContext,
) -> GameTestResult<()> {
    test.set_dimensions(7, 5, 7).await?;
    test.build_floor(7, 7, &Block::STONE).await?;

    let watcher = test
        .spawn_simulated_player("Watcher", Vector3::new(2.5, 1.0, 2.5), GameMode::Survival)
        .await?;
    let stand = test
        .spawn_entity("minecraft:armor_stand", Vector3::new(3.5, 1.0, 3.5))
        .await?;
    let watcher_id = watcher.entity_id();
    let stand_id = stand.entity_id();

    test.start_sequence()
        .then_wait_until(move |test| async move {
            // Control: once the chunk reached the watcher, the tracker pairs it for real, so
            // the checks after the removal cannot pass for want of a ready chunk.
            let watcher = player_of(&test, watcher_id)?;
            let tracked = tracked_of(&test, stand_id)?;
            // A simulated player has no client to acknowledge chunk batches: declare the
            // chunk of the armor stand held, as the villager and long-jump tests do, and run
            // the pairing the tick would run.
            let chunk = tracked.entity.get_entity().chunk_pos.load();
            watcher.watched_section.store(Cylindrical::new(
                chunk,
                std::num::NonZeroU8::new(8)
                    .ok_or_else(|| GameTestError::World("Missing view distance".to_string()))?,
            ));
            watcher
                .chunk_sender
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .mark_sent_out_of_band(chunk);
            tracked.update_player(&watcher, &*server_world(&test)?);
            test.assert_true(
                tracked.is_seen_by(&watcher.gameprofile.id),
                "the watcher does not see the armor stand yet",
            )
        })
        .then_execute(move |test| async move {
            let world = server_world(&test)?;
            let watcher = player_of(&test, watcher_id)?;
            let uuid = watcher.gameprofile.id;
            let tracked = tracked_of(&test, stand_id)?;
            let entity: Arc<dyn EntityBase> = world
                .get_entity_by_id(stand_id)
                .ok_or_else(|| GameTestError::World("The armor stand is missing".to_string()))?;

            // The `update_all` view of the players, taken before the removal.
            let players = world.players.load();
            let snapshots = PlayerViewSnapshot::of_all(&players);

            world.remove_entity(entity.as_ref());
            test.assert_true(tracked.is_removed(), "the tracker did not flag the removal")?;
            test.assert_false(
                tracked.is_seen_by(&uuid),
                "the watcher still sees the removed armor stand",
            )?;

            // The paths that pair a player, called on the `Arc` kept from before the removal.
            tracked.update_player(&watcher, &world);
            test.assert_false(tracked.is_seen_by(&uuid), "update_player paired it again")?;
            tracked.update_players(players.as_ref(), &world);
            test.assert_false(tracked.is_seen_by(&uuid), "update_players paired it again")?;
            tracked.update_players_from_snapshots(&snapshots, true);
            test.assert_false(
                tracked.is_seen_by(&uuid),
                "update_all (chunk changed) paired it again",
            )?;
            tracked.update_players_from_snapshots(&snapshots, false);
            test.assert_false(
                tracked.is_seen_by(&uuid),
                "update_all (a player moved) paired it again",
            )?;
            test.assert_false(tracked.has_viewers(), "the removed armor stand has viewers")?;
            Ok(())
        })
        .then_succeed();
    Ok(())
}
