use pumpkin_data::Block;
use pumpkin_macros::pumpkin_block;
use pumpkin_util::math::vector3::Vector3;

use crate::block::{BlockBehaviour, OnEntityStepArgs, OnLandedUponArgs};

#[pumpkin_block("minecraft:slime_block")]
pub struct SlimeBlock;

impl BlockBehaviour for SlimeBlock {
    fn is_sticky(&self) -> bool {
        true
    }

    fn can_stick_to(&self, other: &Block) -> bool {
        other != &Block::HONEY_BLOCK
    }

    fn launches_entities_when_moved(&self) -> bool {
        true
    }

    fn on_landed_upon(&self, args: OnLandedUponArgs<'_>) {
        // Vanilla `SlimeBlock.fallOn`: an entity that suppresses the bounce takes the plain
        // `Block.fallOn` damage.
        if args.entity.is_suppressing_bounce() {
            let reduced_fall_distance =
                args.fall_distance * f64::from(1.0 - args.block.fall_distance_reduction);
            args.entity
                .cause_fall_damage(args.entity, reduced_fall_distance, 1.0);
        } else {
            args.entity
                .cause_fall_damage(args.entity, args.fall_distance, 0.0);
        }
    }

    fn on_entity_step(&self, args: OnEntityStepArgs<'_>) {
        let entity = args.entity.get_entity();
        let velocity = entity.velocity.load();
        let abs_y = velocity.y.abs();
        if abs_y < 0.1 && !args.entity.is_stepping_carefully() {
            let scale = 0.4 + abs_y * 0.2;
            entity.velocity.store(Vector3::new(
                velocity.x * scale,
                velocity.y,
                velocity.z * scale,
            ));
        }
    }
}
