use crate::block::blocks::beehive::BeehiveBlock;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering::Relaxed},
};

use pumpkin_data::{
    Block, BlockDirection, BlockState, BlockStateId,
    attributes::Attributes,
    damage::DamageType,
    entity::EntityType,
    fluid::Fluid,
    item_stack::ItemStack,
    particle::Particle,
    sound::Sound,
    tag::{Tag, Taggable},
};
use pumpkin_protocol::java::client::play::CAddEntityMotion;
use pumpkin_util::math::{
    boundingbox::BoundingBox, position::BlockPos, vector2::Vector2, vector3::Vector3,
};
use pumpkin_util::version::JavaMinecraftVersion;
use pumpkin_world::chunk::ChunkData;
use pumpkin_world::world::BlockAccessor;
use rand::seq::SliceRandom;
use rustc_hash::{FxHashMap, FxHashSet};

use crate::{
    block::{
        ExplodeArgs, ExplosionRemoval,
        blocks::{
            fire::{fire::FireBlock, soul_fire::SoulFireBlock},
            infested::InfestedBlock,
        },
        finish_loot, roll_loot,
    },
    entity::{
        Entity, EntityBase, item::ItemEntity, player::Player, projectile::is_redirectable,
        tnt::TNTEntity,
    },
    world::loot::LootContextParameters,
};

use super::{BlockFlags, World};

/// The push of each player hit, by entity id, for the `playerKnockback` of its explosion packet.
pub type PlayerImpulses = FxHashMap<i32, Vector3<f64>>;

/// Defines the type of explosion interaction with the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExplosionInteraction {
    None,
    Block,
    Mob,
    Tnt,
    Trigger,
}

/// Defines how an explosion interacts with blocks in the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockInteraction {
    /// Keeps blocks intact (no block damage, no drops).
    Keep,
    /// Destroys blocks and drops 100% of items without decay.
    Destroy,
    /// Destroys blocks and applies loot decay based on explosion radius.
    DestroyWithDecay,
    /// Triggers block effects without destroying them.
    TriggerBlock,
}

/// Defines how damage and block destruction are calculated for an explosion.
pub trait ExplosionDamageCalculator: Send + Sync {
    /// Returns the block's explosion resistance. If None, the block is treated as air/empty.
    fn get_block_explosion_resistance(
        &self,
        _explosion: &Explosion,
        _world: &World,
        _pos: &BlockPos,
        block: &Block,
        fluid: &pumpkin_data::fluid::FluidState,
    ) -> Option<f32> {
        if block.default_state.is_air() && fluid.is_empty {
            None
        } else {
            Some(fluid.blast_resistance.max(block.blast_resistance))
        }
    }

    /// Returns whether this block should be destroyed / affected by the explosion.
    fn should_block_explode(
        &self,
        _explosion: &Explosion,
        _world: &World,
        _pos: &BlockPos,
        _block: &Block,
        _power: f32,
    ) -> bool {
        true
    }

    /// Returns whether the entity should take damage from the explosion.
    fn should_damage_entity(&self, _explosion: &Explosion, _entity: &dyn EntityBase) -> bool {
        true
    }

    /// Returns knockback multiplier for the given entity (default 1.0).
    fn get_knockback_multiplier(&self, _entity: &dyn EntityBase) -> f32 {
        1.0
    }

    /// Calculates the damage amount to deal to the entity given the exposure.
    fn get_entity_damage_amount(
        &self,
        explosion: &Explosion,
        entity: &dyn EntityBase,
        exposure: f32,
    ) -> f32 {
        let radius = explosion.power as f64 * 2.0;
        let distance = (entity
            .get_entity()
            .pos
            .load()
            .squared_distance_to_vec(&explosion.pos))
        .sqrt()
            / radius;
        let damage_multiplier = (1.0 - distance) * exposure as f64;
        // Vanilla scales by the doubled radius, not the power.
        (f64::midpoint(damage_multiplier * damage_multiplier, damage_multiplier) * 7.0 * radius
            + 1.0) as f32
    }
}

/// Default explosion damage calculator implementing vanilla standard explosion rules.
pub struct DefaultExplosionDamageCalculator;

impl ExplosionDamageCalculator for DefaultExplosionDamageCalculator {}

/// A configurable explosion damage calculator (e.g. for wind charges, mace wind bursts).
pub struct SimpleExplosionDamageCalculator {
    pub explodes_blocks: bool,
    pub damages_entities: bool,
    pub knockback_multiplier: Option<f32>,
    pub immune_blocks: Option<&'static Tag>,
}

impl SimpleExplosionDamageCalculator {
    #[must_use]
    pub const fn new(
        explodes_blocks: bool,
        damages_entities: bool,
        knockback_multiplier: Option<f32>,
        immune_blocks: Option<&'static Tag>,
    ) -> Self {
        Self {
            explodes_blocks,
            damages_entities,
            knockback_multiplier,
            immune_blocks,
        }
    }
}

impl ExplosionDamageCalculator for SimpleExplosionDamageCalculator {
    fn get_block_explosion_resistance(
        &self,
        _explosion: &Explosion,
        _world: &World,
        _pos: &BlockPos,
        block: &Block,
        fluid: &pumpkin_data::fluid::FluidState,
    ) -> Option<f32> {
        if let Some(immune_tag) = self.immune_blocks {
            return block.has_tag(immune_tag).then_some(3_600_000.0);
        }
        if block.default_state.is_air() && fluid.is_empty {
            None
        } else {
            Some(fluid.blast_resistance.max(block.blast_resistance))
        }
    }

    fn should_block_explode(
        &self,
        _explosion: &Explosion,
        _world: &World,
        _pos: &BlockPos,
        _block: &Block,
        _power: f32,
    ) -> bool {
        self.explodes_blocks
    }

    fn should_damage_entity(&self, _explosion: &Explosion, _entity: &dyn EntityBase) -> bool {
        self.damages_entities
    }

    fn get_knockback_multiplier(&self, _entity: &dyn EntityBase) -> f32 {
        self.knockback_multiplier.unwrap_or(1.0)
    }
}

fn is_wind_charge(entity_type: &EntityType) -> bool {
    entity_type == &EntityType::WIND_CHARGE || entity_type == &EntityType::BREEZE_WIND_CHARGE
}

/// The loaded chunks around an explosion, looked up once. Its rays and exposure checks read
/// blocks through them instead of finding the chunk in the level for every block.
pub(crate) struct ExplosionChunks<'w> {
    world: &'w World,
    min_x: i32,
    min_z: i32,
    width: i32,
    depth: i32,
    chunks: Vec<Option<Arc<ChunkData>>>,
    cache: Option<BlockCache>,
}

/// Block states read during one pass, in a cube around the explosion. Each cell holds the
/// pass stamp in its high half and the state in its low half: a cell from an earlier pass is
/// stale, so starting a pass forgets everything without clearing the cube. A pass is a stretch
/// in which nothing can change a block: the ray march, or one entity's exposure.
struct BlockCache {
    origin: [i32; 3],
    side: i32,
    cells: Vec<AtomicU32>,
    stamp: AtomicU32,
}

impl BlockCache {
    /// Cubes past this side read the chunks directly, rather than allocate a large cube.
    const MAX_SIDE: i32 = 64;

    fn new(center: Vector3<f64>, radius: f64) -> Option<Self> {
        let radius = radius.ceil() as i32;
        let side = 2 * radius + 1;
        if side > Self::MAX_SIDE {
            return None;
        }
        let at = |v: f64| v.floor() as i32 - radius;
        Some(Self {
            origin: [at(center.x), at(center.y), at(center.z)],
            side,
            cells: (0..side * side * side).map(|_| AtomicU32::new(0)).collect(),
            stamp: AtomicU32::new(1),
        })
    }

    fn cell(&self, position: &BlockPos) -> Option<&AtomicU32> {
        let offset = |axis: usize, v: i32| {
            let d = v - self.origin[axis];
            (0..self.side).contains(&d).then_some(d)
        };
        let x = offset(0, position.0.x)?;
        let y = offset(1, position.0.y)?;
        let z = offset(2, position.0.z)?;
        self.cells
            .get(((y * self.side + z) * self.side + x) as usize)
    }

    fn next_pass(&self) {
        let stamp = self.stamp.load(Relaxed) + 1;
        if stamp > u32::from(u16::MAX) {
            for cell in &self.cells {
                cell.store(0, Relaxed);
            }
            self.stamp.store(1, Relaxed);
        } else {
            self.stamp.store(stamp, Relaxed);
        }
    }
}

impl<'w> ExplosionChunks<'w> {
    /// The chunks within `radius` blocks of `center`, horizontally.
    pub(crate) fn around(world: &'w World, center: Vector3<f64>, radius: f64) -> Self {
        let chunk_of = |v: f64| (v.floor() as i32) >> 4;
        let (min_x, max_x) = (chunk_of(center.x - radius), chunk_of(center.x + radius));
        let (min_z, max_z) = (chunk_of(center.z - radius), chunk_of(center.z + radius));
        let (width, depth) = (max_x - min_x + 1, max_z - min_z + 1);
        let mut chunks = Vec::with_capacity((width * depth).max(0) as usize);
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                chunks.push(
                    world
                        .level
                        .read_chunk_sync(&Vector2::new(x, z), std::clone::Clone::clone),
                );
            }
        }
        Self {
            world,
            min_x,
            min_z,
            width,
            depth,
            chunks,
            cache: BlockCache::new(center, radius),
        }
    }

    /// Starts a pass: blocks may have changed since the previous one, so none of its reads
    /// are reused.
    fn next_pass(&self) {
        if let Some(cache) = &self.cache {
            cache.next_pass();
        }
    }

    /// The block state at `position`, air outside the build limit and in unloaded chunks,
    /// like `World::get_block_state_id`.
    fn state_id(&self, position: &BlockPos) -> BlockStateId {
        let Some((cache, cell)) = self
            .cache
            .as_ref()
            .and_then(|cache| Some((cache, cache.cell(position)?)))
        else {
            return self.read_state_id(position);
        };
        let stamp = cache.stamp.load(Relaxed);
        let cached = cell.load(Relaxed);
        if cached >> 16 == stamp {
            return BlockStateId::new_or_air(cached as u16);
        }
        let id = self.read_state_id(position);
        cell.store(stamp << 16 | u32::from(id.as_u16()), Relaxed);
        id
    }

    fn read_state_id(&self, position: &BlockPos) -> BlockStateId {
        if !self.world.is_in_build_limit(*position) {
            return Block::AIR.default_state.id;
        }
        let (chunk, relative) = position.chunk_and_chunk_relative_position();
        let (dx, dz) = (chunk.x - self.min_x, chunk.y - self.min_z);
        if !(0..self.width).contains(&dx) || !(0..self.depth).contains(&dz) {
            return self.world.get_block_state_id(position);
        }
        self.chunks[(dz * self.width + dx) as usize]
            .as_ref()
            .and_then(|chunk| {
                chunk.section.get_block_absolute_y(
                    relative.x as usize,
                    position.0.y,
                    relative.z as usize,
                )
            })
            .unwrap_or(Block::AIR.default_state.id)
    }
}

impl BlockAccessor for ExplosionChunks<'_> {
    fn get_block(&self, position: &BlockPos) -> &'static Block {
        Block::from_state_id(self.state_id(position))
    }

    fn get_block_state(&self, position: &BlockPos) -> &'static BlockState {
        BlockState::from_id(self.state_id(position))
    }

    fn get_block_state_id(&self, position: &BlockPos) -> BlockStateId {
        self.state_id(position)
    }

    fn get_block_and_state(&self, position: &BlockPos) -> (&'static Block, &'static BlockState) {
        BlockState::from_id_with_block(self.state_id(position))
    }
}

/// How a block slows a ray down.
#[derive(Clone, Copy)]
enum RayResistance {
    /// Air without fluid: the ray only pays its step and never explodes it.
    Empty,
    /// A block the calculator gives no resistance: free, but it can explode.
    Free,
    Resists(f32),
}

/// What a ray learned about the block it is in, reused while its steps stay in that block.
struct RayCell {
    pos: BlockPos,
    block: &'static Block,
    resistance: RayResistance,
    protects_rail: bool,
    /// Already in the exploded positions, from an earlier step of this ray.
    added: bool,
}

pub struct Explosion<'a> {
    power: f32,
    pos: Vector3<f64>,
    block_interaction: BlockInteraction,
    damage_calculator: Option<Arc<dyn ExplosionDamageCalculator>>,
    preserve_rails: bool,
    source: Option<&'a dyn EntityBase>,
    /// The entity credited with the explosion when it isn't the source itself.
    indirect_source: Option<Arc<dyn EntityBase>>,
    source_is_indirect: bool,
    damage_type: Option<DamageType>,
    small_particle: Particle,
    large_particle: Particle,
    sound: Sound,
    from_wind_charge: bool,
    /// Vanilla `fire`: scatter fire over the crater of a block-destroying explosion.
    create_fire: bool,
}

impl<'a> Explosion<'a> {
    #[must_use]
    pub const fn new(power: f32, pos: Vector3<f64>, block_interaction: BlockInteraction) -> Self {
        Self {
            power,
            pos,
            block_interaction,
            damage_calculator: None,
            preserve_rails: false,
            source: None,
            indirect_source: None,
            source_is_indirect: false,
            damage_type: None,
            small_particle: Particle::Explosion,
            large_particle: Particle::ExplosionEmitter,
            sound: Sound::EntityGenericExplode,
            from_wind_charge: false,
            create_fire: false,
        }
    }

    #[must_use]
    pub fn with_damage_calculator(
        mut self,
        calculator: Arc<dyn ExplosionDamageCalculator>,
    ) -> Self {
        self.damage_calculator = Some(calculator);
        self
    }

    #[must_use]
    pub const fn preserving_rails(mut self) -> Self {
        self.preserve_rails = true;
        self
    }

    /// Sets the entity that exploded and who gets the credit for it:
    /// primed TNT credits whoever lit it, a living entity itself and a projectile its living owner.
    #[must_use]
    pub fn with_source(mut self, source: &'a dyn EntityBase) -> Self {
        self.source = Some(source);
        self.source_is_indirect = source.get_living_entity().is_some();
        self.indirect_source = if self.source_is_indirect {
            None
        } else {
            Self::source_owner(source)
        };
        self
    }

    /// The living owner of primed TNT or a projectile, independent of damage credit.
    pub(crate) fn source_owner(source: &dyn EntityBase) -> Option<Arc<dyn EntityBase>> {
        let world = source.get_entity().world.load();
        let owner = source.cast_any().downcast_ref::<TNTEntity>().map_or_else(
            || {
                source
                    .get_projectile_owner()
                    .and_then(|owner| owner.get(&world))
            },
            |tnt| tnt.owner.get(&world),
        );
        owner.filter(|owner| owner.get_living_entity().is_some())
    }

    /// Credits the explosion to `cause` instead of the source's owner, for sources that pass their own damage source.
    #[must_use]
    pub fn with_indirect_source(mut self, cause: Option<Arc<dyn EntityBase>>) -> Self {
        self.source_is_indirect = false;
        self.indirect_source = cause;
        self
    }

    #[must_use]
    pub const fn with_damage_type(mut self, damage_type: DamageType) -> Self {
        self.damage_type = Some(damage_type);
        self
    }

    #[must_use]
    pub const fn center(&self) -> Vector3<f64> {
        self.pos
    }

    #[must_use]
    pub const fn power(&self) -> f32 {
        self.power
    }

    #[must_use]
    pub const fn source(&self) -> Option<&'a dyn EntityBase> {
        self.source
    }

    #[must_use]
    pub fn indirect_source(&self) -> Option<&dyn EntityBase> {
        if self.source_is_indirect {
            self.source
        } else {
            self.indirect_source.as_deref()
        }
    }

    /// Credited explosions with a source deal `player_explosion` damage, which changes the death message.
    #[must_use]
    pub fn damage_type(&self) -> DamageType {
        self.damage_type.unwrap_or(
            if self.source.is_some() && self.indirect_source().is_some() {
                DamageType::PLAYER_EXPLOSION
            } else {
                DamageType::EXPLOSION
            },
        )
    }

    #[must_use]
    pub const fn with_particles_and_sound(
        mut self,
        small_particle: Particle,
        large_particle: Particle,
        sound: Sound,
    ) -> Self {
        self.small_particle = small_particle;
        self.large_particle = large_particle;
        self.sound = sound;
        self
    }

    #[must_use]
    pub const fn from_wind_charge(mut self) -> Self {
        self.from_wind_charge = true;
        self
    }

    /// Makes the explosion light fires in its crater (vanilla `fire`, Bukkit `setFire`).
    #[must_use]
    pub const fn with_fire(mut self) -> Self {
        self.create_fire = true;
        self
    }

    #[must_use]
    pub const fn creates_fire(&self) -> bool {
        self.create_fire
    }

    /// Mirrors `ServerExplosion.isSmall`.
    /// Whether running this explosion reads the world's blocks (anything but `Keep`).
    #[must_use]
    pub const fn touches_blocks(&self) -> bool {
        !matches!(self.block_interaction, BlockInteraction::Keep)
    }

    #[must_use]
    pub const fn is_small(&self) -> bool {
        self.power < 2.0 || matches!(self.block_interaction, BlockInteraction::Keep)
    }

    #[must_use]
    pub fn can_trigger_blocks(&self, world: &World) -> bool {
        self.block_interaction == BlockInteraction::TriggerBlock
            && (self.source.is_none_or(|source| {
                source.get_entity().entity_type != &EntityType::BREEZE_WIND_CHARGE
            }) || world.level_info.load().game_rules.mob_griefing)
    }

    #[must_use]
    pub const fn destroys_blocks(&self) -> bool {
        matches!(
            self.block_interaction,
            BlockInteraction::Destroy | BlockInteraction::DestroyWithDecay
        )
    }

    pub(crate) fn should_affect_blocklike_entities(&self, world: &World) -> bool {
        !self
            .source
            .is_some_and(|source| is_wind_charge(source.get_entity().entity_type))
            && (world.level_info.load().game_rules.mob_griefing || self.destroys_blocks())
    }

    #[must_use]
    pub const fn particle(&self) -> Particle {
        if self.is_small() {
            self.small_particle
        } else {
            self.large_particle
        }
    }

    #[must_use]
    pub const fn sound(&self) -> Sound {
        self.sound
    }

    fn protects_rail(&self, world: &World, pos: &BlockPos, block: &Block) -> bool {
        self.preserve_rails && (Self::is_rail(block) || Self::is_rail(world.get_block(&pos.up())))
    }

    fn is_rail(block: &Block) -> bool {
        block.id == Block::RAIL.id
            || block.id == Block::POWERED_RAIL.id
            || block.id == Block::DETECTOR_RAIL.id
            || block.id == Block::ACTIVATOR_RAIL.id
    }

    /// Vanilla `calculateExplodedPositions`, shuffled like `interactWithBlocks`.
    fn get_blocks_to_destroy(&self, world: &World, blocks: &ExplosionChunks<'_>) -> Vec<BlockPos> {
        // TODO: vanilla rolls from `level.random`; same odds, not seed-reproducible.
        let positions = self.exploded_positions(world, blocks, rand::random::<f32>);
        let mut positions: Vec<_> = positions.into_iter().collect();
        // TODO: vanilla shuffles with `level.random`, same odds, not seed-reproducible.
        positions.shuffle(&mut rand::rng());
        positions
    }

    /// The ray march of `calculateExplodedPositions`; `ray_roll` gives each ray's random draw.
    ///
    /// A ray takes steps of 0.3, about three per block. A step in the block the previous step
    /// was in costs what that one did (blocks don't change while rays march), so the block,
    /// its fluid and its resistance are read once per block, not once per step, as in Horizon.
    fn exploded_positions(
        &self,
        world: &World,
        blocks: &ExplosionChunks<'_>,
        mut ray_roll: impl FnMut() -> f32,
    ) -> FxHashSet<BlockPos> {
        let mut positions = FxHashSet::default();

        let default_calc = DefaultExplosionDamageCalculator;
        let calc: &dyn ExplosionDamageCalculator = match &self.damage_calculator {
            Some(c) => c.as_ref(),
            None => &default_calc,
        };
        blocks.next_pass();

        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    if x > 0 && x < 15 && y > 0 && y < 15 && z > 0 && z < 15 {
                        continue;
                    }

                    let mut dir_x = f64::from(x) / 7.5 - 1.0;
                    let mut dir_y = f64::from(y) / 7.5 - 1.0;
                    let mut dir_z = f64::from(z) / 7.5 - 1.0;

                    let length = (dir_x * dir_x + dir_y * dir_y + dir_z * dir_z).sqrt();
                    dir_x /= length;
                    dir_y /= length;
                    dir_z /= length;

                    let mut pos_x = self.pos.x;
                    let mut pos_y = self.pos.y;
                    let mut pos_z = self.pos.z;

                    let random_val = ray_roll();
                    let mut h = self.power * random_val.mul_add(0.6, 0.7);
                    let mut cell: Option<RayCell> = None;

                    while h > 0.0 {
                        let block_pos = BlockPos::floored(pos_x, pos_y, pos_z);

                        if !world.is_in_build_limit(block_pos) {
                            break;
                        }

                        if cell.as_ref().is_some_and(|cell| cell.pos != block_pos) {
                            cell = None;
                        }
                        let cell = cell.get_or_insert_with(|| {
                            self.explosion_cell(world, blocks, calc, block_pos)
                        });

                        if !matches!(cell.resistance, RayResistance::Empty) {
                            if let RayResistance::Resists(resistance) = cell.resistance {
                                h -= (resistance + 0.3) * 0.3;
                            }

                            if h > 0.0
                                && !cell.added
                                && !cell.protects_rail
                                && calc.should_block_explode(self, world, &block_pos, cell.block, h)
                            {
                                positions.insert(block_pos);
                                cell.added = true;
                            }
                        }

                        pos_x += dir_x * 0.3;
                        pos_y += dir_y * 0.3;
                        pos_z += dir_z * 0.3;
                        h -= 0.225_000_01;
                    }
                }
            }
        }

        positions
    }

    /// Reads the block a ray step is in: its resistance to this explosion and whether the
    /// rails rule spares it.
    fn explosion_cell(
        &self,
        world: &World,
        blocks: &ExplosionChunks<'_>,
        calc: &dyn ExplosionDamageCalculator,
        block_pos: BlockPos,
    ) -> RayCell {
        let state_id = blocks.state_id(&block_pos);
        let (block, state) = BlockState::from_id_with_block(state_id);
        let (_fluid, fluid_state) = Fluid::fluid_state_of(state_id);

        if state.is_air() && fluid_state.is_empty {
            return RayCell {
                pos: block_pos,
                block,
                resistance: RayResistance::Empty,
                protects_rail: false,
                added: false,
            };
        }

        let protects_rail = self.protects_rail(world, &block_pos, block);
        let resistance = if protects_rail {
            Some(0.0)
        } else {
            calc.get_block_explosion_resistance(self, world, &block_pos, block, &fluid_state)
        };

        // The exploding entity adjusts resistance
        // unless the explosion brought its own calculator.
        let resistance = match (self.source, &self.damage_calculator) {
            (Some(source), None) => {
                resistance.map(|r| source.get_block_explosion_resistance(block, r))
            }
            _ => resistance,
        };
        RayCell {
            pos: block_pos,
            block,
            resistance: resistance.map_or(RayResistance::Free, RayResistance::Resists),
            protects_rail,
            added: false,
        }
    }

    #[allow(clippy::too_many_lines)]
    fn damage_entities(
        &self,
        world: &Arc<World>,
        blocks: &ExplosionChunks<'_>,
        impulses: &mut PlayerImpulses,
    ) {
        // Explosion is too small
        if self.power < 1.0e-5 {
            return;
        }

        let radius = self.power as f64 * 2.0;
        let min_x = (self.pos.x - radius - 1.0).floor() as i32;
        let max_x = (self.pos.x + radius + 1.0).floor() as i32;
        let min_y = (self.pos.y - radius - 1.0).floor() as i32;
        let max_y = (self.pos.y + radius + 1.0).floor() as i32;
        let min_z = (self.pos.z - radius - 1.0).floor() as i32;
        let max_z = (self.pos.z + radius + 1.0).floor() as i32;

        let search_box = BoundingBox::new(
            Vector3::new(min_x as f64, min_y as f64, min_z as f64),
            Vector3::new(max_x as f64, max_y as f64, max_z as f64),
        );

        let entities = world.get_all_at_box(&search_box);

        let default_calc = DefaultExplosionDamageCalculator;
        let calc: &dyn ExplosionDamageCalculator = match &self.damage_calculator {
            Some(c) => c.as_ref(),
            None => &default_calc,
        };

        for entity_base in entities {
            let entity = entity_base.get_entity();
            if entity_base.ignore_explosion(self, world) {
                continue;
            }

            // Skip spectators (no damage, no knockback)
            if entity_base.is_spectator() {
                continue;
            }

            if self
                .source
                .is_some_and(|source| source.get_entity().entity_id == entity.entity_id)
            {
                continue;
            }

            let distance = (entity.pos.load().squared_distance_to_vec(&self.pos)).sqrt() / radius;
            if distance > 1.0 {
                continue;
            }

            let should_damage = calc.should_damage_entity(self, entity_base.as_ref());
            let knockback_multiplier = calc.get_knockback_multiplier(entity_base.as_ref()) as f64;

            let exposure = if !should_damage && knockback_multiplier == 0.0 {
                0.0
            } else {
                // Hurting or pushing the previous entity may have changed blocks.
                blocks.next_pass();
                Self::calculate_exposure(&self.pos, entity, blocks, world.combat_mode().is_legacy())
                    as f64
            };

            let legacy = world.combat_mode().is_legacy();
            // The explosion packet carries this player's push. A hit that marks the player hurt
            // also sends the absolute velocity at the end of the tick, like Paper (`hurtMarked`).
            let by_packet = entity_base
                .get_player()
                .filter(|player| self.sends_impulse_to(player));
            // No exposure still deals the formula's flat 1 damage, like vanilla (and 1.8).
            let damage_refused = if should_damage
                && self
                    .source
                    .is_none_or(|source| source.do_teams_allow_damage(entity_base.as_ref()))
            {
                let damage = if legacy {
                    crate::entity::combat_legacy::explosion_damage(
                        (1.0 - distance) * exposure,
                        self.power,
                    )
                } else {
                    calc.get_entity_damage_amount(self, entity_base.as_ref(), exposure as f32)
                };
                crate::entity::living::clear_fully_blocked();
                let damaged = entity_base.damage_with_context(
                    entity_base.as_ref(),
                    damage,
                    self.damage_type(),
                    None,
                    self.source,
                    self.indirect_source(),
                );
                // A hit the shield took whole is still a hit: vanilla ignores the result of
                // `hurtServer` and pushes. Only a cancelled or refused hit cancels the push.
                !damaged && !crate::entity::living::was_fully_blocked(entity.entity_id)
            } else {
                false
            };

            // Paper parity: a damage event cancelled by a plugin also cancels the knockback.
            // 1.8 (SPIGOT-949): the hurt cooldown does not, and primed TNT is always pushed.
            let damage_refused = damage_refused
                && !(legacy
                    && (entity.entity_type == &EntityType::TNT
                        || entity_base
                            .get_living_entity()
                            .is_some_and(|living| living.hurt_cooldown.load(Relaxed) > 10)));
            if !knockback_allowed(damage_refused) {
                continue;
            }

            // Calculate and apply knockback
            let dir_pos = if entity.entity_type == &EntityType::TNT {
                entity.pos.load()
            } else {
                entity.get_eye_pos()
            };
            let direction = (dir_pos - self.pos).normalize();
            if legacy {
                // Entities 1.8 did not have keep their own rule.
                if entity_base.accepts_push_impulses()
                    && !is_wind_charge(entity.entity_type)
                    && let Some(push) = Self::legacy_push(
                        entity_base.as_ref(),
                        direction,
                        (1.0 - distance) * exposure,
                    )
                {
                    Self::push(entity_base.as_ref(), by_packet, push, impulses);
                }
                self.on_explosion_hit(entity_base.as_ref());
                continue;
            }

            // Vanilla's `RangedAttribute` keeps this in 0..=1, Pumpkin's attribute values are unclamped.
            let knockback_resistance = entity_base.get_living_entity().map_or(0.0, |living| {
                living
                    .get_attribute_value(&Attributes::EXPLOSION_KNOCKBACK_RESISTANCE)
                    .clamp(0.0, 1.0)
            });
            let knockback_power =
                (1.0 - distance) * exposure * knockback_multiplier * (1.0 - knockback_resistance);
            let knockback = direction * knockback_power;
            // Vanilla `isPushedByExplosions`: passengers and creative flyers get no knockback.
            // Wind charges ignore the impulse but still participate in owner redirection.
            let pushed = entity_base.accepts_push_impulses()
                && !is_wind_charge(entity.entity_type)
                && !entity.has_vehicle()
                && !entity_base
                    .get_player()
                    .is_some_and(|player| player.is_creative() && player.is_flying());
            if pushed {
                // A living entity's goes through `EntityKnockbackEvent`
                let knockback = if entity_base.get_living_entity().is_some() {
                    entity.fire_knockback_events(knockback_power, knockback, None)
                } else {
                    Some(knockback)
                };
                if let Some(knockback) = knockback {
                    Self::push(entity_base.as_ref(), by_packet, knockback, impulses);
                }
            }

            self.on_explosion_hit(entity_base.as_ref());
        }
    }

    /// 1.8 push: `direction * d10` (reduced by Blast Protection for the server-side motion of a
    /// living entity, not for the packet a player gets), no knockback resistance, none for a
    /// creative player.
    fn legacy_push(
        entity_base: &dyn EntityBase,
        direction: Vector3<f64>,
        d10: f64,
    ) -> Option<Vector3<f64>> {
        if !direction.x.is_finite() || !d10.is_finite() {
            return None;
        }
        let entity = entity_base.get_entity();
        let player = entity_base.get_player();
        if player.is_some_and(crate::entity::player::Player::is_creative) {
            return None;
        }
        let d11 = if player.is_some() {
            d10
        } else {
            entity_base.get_living_entity().map_or(d10, |living| {
                crate::entity::combat_legacy::explosion_push_reduced(
                    d10,
                    living.max_blast_protection_level(),
                )
            })
        };
        let push = direction * d11;
        if entity_base.get_living_entity().is_some() {
            entity.fire_knockback_events(d11, push, None)
        } else {
            Some(push)
        }
    }

    /// Whether `player` gets its push in the `playerKnockback` of this explosion's packet: a
    /// Java client close enough to be sent it.
    fn sends_impulse_to(&self, player: &Player) -> bool {
        player.client.java().is_some() && self.is_in_packet_range(player.position())
    }

    /// Vanilla `ServerExplosion.EXPLOSION_PACKET` range.
    pub(super) fn is_in_packet_range(&self, position: Vector3<f64>) -> bool {
        position.squared_distance_to_vec(&self.pos) <= 4096.0
    }

    /// Vanilla `Entity.push` and `hitPlayers`: the server adds the push to its own motion; a
    /// Java player gets it as an impulse to add to its own motion, in `AddEntityMotion` since
    /// 26.4 and in the explosion packet before. Any other entity gets the velocity sent at once,
    /// except a vehicle: its Java driver moves it, so it gets the impulse too.
    fn push(
        entity_base: &dyn EntityBase,
        by_packet: Option<&Player>,
        push: Vector3<f64>,
        impulses: &mut PlayerImpulses,
    ) {
        let entity = entity_base.get_entity();
        let Some(player) = by_packet else {
            let controller = entity_base.get_controlling_passenger();
            if let Some(player) = controller.as_deref().and_then(EntityBase::get_player)
                && player.client.java_version() >= JavaMinecraftVersion::V_26_4
            {
                player
                    .try_send_client_packet(&CAddEntityMotion::new(entity.entity_id.into(), push));
            } else {
                entity.add_velocity(push);
            }
            return;
        };
        // Plugins keep `PlayerVelocityEvent`: cancelled, no push; changed, the plugin's
        // velocity replaces the impulse.
        let requested = entity.velocity.load() + push;
        match player.fire_velocity_event(requested) {
            Some(velocity) if velocity == requested => {
                entity_base.push_by(push);
                if player.client.java_version() >= JavaMinecraftVersion::V_26_4 {
                    player.try_send_client_packet(&CAddEntityMotion::new(
                        entity.entity_id.into(),
                        push,
                    ));
                } else {
                    impulses.insert(entity.entity_id, push);
                }
            }
            Some(velocity) => {
                entity.velocity.store(velocity);
                entity.send_velocity_to_watchers();
                player.send_own_velocity(velocity);
            }
            None => {}
        }
    }

    /// A pushed redirectable projectile now belongs to whoever caused the explosion, and a player remembers the
    /// impulse for fall damage.
    fn on_explosion_hit(&self, entity_base: &dyn EntityBase) {
        if is_redirectable(entity_base.get_entity())
            && let Some(owner) = entity_base.get_projectile_owner()
        {
            owner.set_uuid(
                self.indirect_source()
                    .map(|cause| cause.get_entity().entity_uuid),
            );
        } else if let Some(player) = entity_base.get_player() {
            // Vanilla `ServerPlayer.onExplosionHit`: wind-charge explosions skip fall damage.
            player
                .living_entity
                .set_ignore_fall_damage_from_current_impulse(
                    self.from_wind_charge,
                    player.position(),
                );
        }
    }

    fn calculate_exposure(
        explosion_pos: &Vector3<f64>,
        entity: &Entity,
        blocks: &(impl BlockAccessor + ?Sized),
        legacy: bool,
    ) -> f32 {
        // The ray walk starts 1e-7 behind its origin, so a sample on the top face of the floor
        // an entity stands on starts inside the floor and is blocked: the whole feet row is lost
        // (a fifth of the exposure). Lift the samples a hair. Modern combat lifts the centre with
        // them: a blast standing on the floor would otherwise end every ray on its face. 1.8
        // keeps its centre.
        const LIFT: f64 = 1.0e-6;

        let bbox = entity.bounding_box.load();
        let centre_lift = if legacy { 0.0 } else { LIFT };
        let centre = explosion_pos.add_raw(0.0, centre_lift, 0.0);

        let step_x = 1.0 / ((bbox.max.x - bbox.min.x) * 2.0 + 1.0);
        let step_y = 1.0 / ((bbox.max.y - bbox.min.y) * 2.0 + 1.0);
        let step_z = 1.0 / ((bbox.max.z - bbox.min.z) * 2.0 + 1.0);

        if step_x < 0.0 || step_y < 0.0 || step_z < 0.0 {
            return 0.0;
        }

        let offset_x = (1.0 - (1.0 / step_x).floor() * step_x) / 2.0;
        let offset_z = (1.0 - (1.0 / step_z).floor() * step_z) / 2.0;

        let mut visible_points = 0;
        let mut total_points = 0;

        let mut k = 0.0;
        while k <= 1.0 {
            let mut l = 0.0;
            while l <= 1.0 {
                let mut m = 0.0;
                while m <= 1.0 {
                    let n = bbox.min.x + (bbox.max.x - bbox.min.x) * k;
                    let o = bbox.min.y + (bbox.max.y - bbox.min.y) * l;
                    let p = bbox.min.z + (bbox.max.z - bbox.min.z) * m;

                    let vec3d = Vector3::new(n + offset_x, o + LIFT, p + offset_z);

                    if pumpkin_world::clip::clip(
                        blocks,
                        &pumpkin_world::clip::ClipContext::new(
                            vec3d,
                            centre,
                            pumpkin_world::clip::ClipBlock::Collider,
                            pumpkin_world::clip::ClipFluid::None,
                        ),
                    )
                    .is_miss
                    {
                        visible_points += 1;
                    }

                    total_points += 1;
                    m += step_z;
                }
                l += step_y;
            }
            k += step_x;
        }

        if total_points == 0 {
            return 0.0;
        }

        visible_points as f32 / total_points as f32
    }

    /// Vanilla `ServerExplosion.explode`: returns the count of affected positions, also for `Keep`.
    pub fn explode(&self, world: &Arc<World>) -> u32 {
        self.explode_inner(world, &mut PlayerImpulses::default())
            .unwrap_or(0)
    }

    fn fire_entity_explode_event(
        &self,
        world: &Arc<World>,
        blocks: Vec<BlockPos>,
    ) -> Option<Vec<BlockPos>> {
        let Some(source) = self.source else {
            return Some(blocks);
        };
        let Some(server) = world.server.upgrade() else {
            return Some(blocks);
        };
        let yield_rate = if self.power > 0.0 {
            1.0 / self.power
        } else {
            1.0
        };
        let event = server.plugin_manager.fire_blocking(
            &server,
            self.entity_explode_event(world, source, yield_rate, blocks),
        );
        (!event.cancelled).then_some(event.affected_blocks)
    }

    /// The plugin event of an explosion with a source. The credited owner is set whether or not
    /// the explosion touches blocks (a fireball with `mobGriefing` off still has a shooter).
    pub(crate) fn entity_explode_event(
        &self,
        world: &Arc<World>,
        source: &dyn EntityBase,
        yield_rate: f32,
        blocks: Vec<BlockPos>,
    ) -> crate::plugin::api::events::entity::entity_explode::EntityExplodeEvent {
        let mut event = crate::plugin::api::events::entity::entity_explode::EntityExplodeEvent::new(
            world.clone(),
            source.get_entity().entity_id,
            self.pos,
            yield_rate,
            blocks,
        );
        event.owner_id = self
            .indirect_source()
            .map(|owner| owner.get_entity().entity_id);
        event
    }

    fn fire_block_explode_event(
        &self,
        world: &Arc<World>,
        blocks: Vec<BlockPos>,
    ) -> Option<Vec<BlockPos>> {
        let Some(server) = world.server.upgrade() else {
            return Some(blocks);
        };
        let center_pos = BlockPos::floored(self.pos.x, self.pos.y, self.pos.z);
        let yield_rate = if self.power > 0.0 {
            1.0 / self.power
        } else {
            1.0
        };
        let event = server.plugin_manager.fire_blocking(
            &server,
            crate::plugin::api::events::block::block_explode::BlockExplodeEvent::new(
                world.clone(),
                center_pos,
                yield_rate,
                blocks,
            ),
        );
        (!event.cancelled).then_some(event.affected_blocks)
    }

    fn trigger_blocks(&self, world: &Arc<World>, blocks: &[BlockPos]) {
        for pos in blocks {
            // Vanilla `interactWithBlocks` reads the live state.
            let block = world.get_block(pos);
            if let Some(pumpkin_block) = world.block_registry.get_pumpkin_block(block.id) {
                pumpkin_block.explode(ExplodeArgs {
                    world,
                    block,
                    position: pos,
                    explosion: self,
                });
            }
        }
    }

    /// Runs the explosion, returning `None` if cancelled by a plugin explosion event.
    /// `impulses` receives the knockback of each player, for the explosion packet (patch 88).
    #[allow(clippy::too_many_lines)]
    pub(crate) fn explode_inner(
        &self,
        world: &Arc<World>,
        impulses: &mut PlayerImpulses,
    ) -> Option<u32> {
        // Vanilla collects the positions before `hurtEntities`: a crystal set off by the damage
        // must not change which blocks this explosion breaks. `Keep` counts them too, for the packet.
        // Covers the rays (at most 1.74 × power long) and the entity search box (2 × power + 1).
        let chunks = ExplosionChunks::around(world, self.pos, f64::from(self.power) * 2.0 + 2.0);
        let candidate_blocks = self.get_blocks_to_destroy(world, &chunks);
        let blocks = if self.source.is_some() {
            self.fire_entity_explode_event(world, candidate_blocks)?
        } else {
            self.fire_block_explode_event(world, candidate_blocks)?
        };

        world.emit_game_event_with_context(
            pumpkin_data::game_event::GameEvent::Explode.name(),
            self.pos,
            &crate::world::game_event::GameEventContext::new(self.source, None),
        );
        self.damage_entities(world, &chunks, impulses);
        drop(chunks);

        let count = match self.block_interaction {
            BlockInteraction::Keep => blocks.len() as u32,
            BlockInteraction::TriggerBlock => {
                self.trigger_blocks(world, &blocks);
                blocks.len() as u32
            }
            BlockInteraction::Destroy | BlockInteraction::DestroyWithDecay => {
                let decay_drops = self.block_interaction == BlockInteraction::DestroyWithDecay;
                let base_params = LootContextParameters {
                    explosion_radius: decay_drops.then_some(self.power),
                    world_time: world.level_info.load().day_time as u64,
                    is_raining: Some(world.is_raining()),
                    is_thundering: Some(world.is_thundering()),
                    // Vanilla `THIS_ENTITY` is the explosion's direct source.
                    this_entity: self.source,
                    ..Default::default()
                };
                let mut drops: Vec<(BlockPos, ItemStack)> = Vec::new();

                for pos in &blocks {
                    // Vanilla reads the live state: updates from earlier blocks may have broken or replaced this one.
                    let (block, state) = world.get_block_and_state(pos);
                    if state.is_air() {
                        continue;
                    }
                    let pumpkin_block = world.block_registry.get_pumpkin_block(block.id);

                    // TODO vanilla `onExplosionHit`: blocks drop XP (`spawnAfterBreak`) when the indirect source is a player.
                    let drop_items =
                        pumpkin_block.is_none_or(|s| s.should_drop_items_on_explosion());
                    if drop_items
                        && !BeehiveBlock::evacuate_for_drop(world, pos, state.id, self.source, None)
                    {
                        continue;
                    }
                    let items = drop_items.then(|| {
                        let params = LootContextParameters {
                            block_state: Some(state),
                            // Vanilla `ORIGIN` is `Vec3.atCenterOf(pos)`.
                            position: Some(pos.to_centered_f64()),
                            ..base_params.clone()
                        };
                        roll_loot(world, block, &params)
                    });
                    let infested = block.id.host_by_infested().is_some();
                    let args = ExplodeArgs {
                        world,
                        block,
                        position: pos,
                        explosion: self,
                    };
                    let removal = pumpkin_block.map_or(ExplosionRemoval::Default, |behavior| {
                        behavior.remove_on_explosion(&args, state.id)
                    });
                    if matches!(removal, ExplosionRemoval::Skip) {
                        continue;
                    }
                    if infested
                        && world
                            .remove_block_before_loot(pos, state.id, BlockFlags::NOTIFY_ALL)
                            .is_none()
                    {
                        continue;
                    }
                    if let Some(items) = items {
                        for stack in finish_loot(world, block, pos, None, items) {
                            add_or_append_stack(&mut drops, stack, *pos);
                        }
                    }
                    if infested {
                        if drop_items {
                            InfestedBlock::spawn_after_break(world, pos, ItemStack::EMPTY);
                        }
                    } else if matches!(removal, ExplosionRemoval::Default) {
                        world.set_block_state(pos, BlockStateId::AIR, BlockFlags::NOTIFY_ALL);
                    }
                    world.close_container_screens_at(pos);

                    if let Some(pumpkin_block) = pumpkin_block {
                        pumpkin_block.explode(args);
                    }
                }
                for (pos, stack) in drops {
                    world.drop_stack(&pos, stack);
                }
                if self.create_fire {
                    for pos in fire_positions(
                        blocks.iter().copied(),
                        || rand::random::<u32>() % 3,
                        |pos| world.get_block_state(pos).is_air(),
                        |pos| {
                            world
                                .get_block_state(&pos.down())
                                .is_side_solid(BlockDirection::Up)
                        },
                    ) {
                        let fire = if SoulFireBlock::is_soul_base(world.get_block(&pos.down())) {
                            Block::SOUL_FIRE.default_state.id
                        } else {
                            FireBlock.get_state_for_position(world.as_ref(), &Block::FIRE, &pos)
                        };
                        world.set_block_state(&pos, fire, BlockFlags::NOTIFY_ALL);
                    }
                }
                blocks.len() as u32
            }
        };
        Some(count)
    }
}

/// An explosion pushes an entity unless it tried to damage it and the damage was refused.
const fn knockback_allowed(damage_refused: bool) -> bool {
    !damage_refused
}

/// Vanilla `ServerExplosion.interactWithBlocks` fire rule: each destroyed position has a 1 in 3
/// chance (`roll() == 0`) to burn, if it is now air above a solid face.
fn fire_positions(
    destroyed: impl IntoIterator<Item = BlockPos>,
    mut roll: impl FnMut() -> u32,
    is_air: impl Fn(&BlockPos) -> bool,
    solid_below: impl Fn(&BlockPos) -> bool,
) -> Vec<BlockPos> {
    destroyed
        .into_iter()
        .filter(|pos| roll() == 0 && is_air(pos) && solid_below(pos))
        .collect()
}

/// Vanilla `ServerExplosion.addOrAppendStack`: explosion drops merge into piles of up to 16
/// before they spawn, each pile at the first block that dropped it.
fn add_or_append_stack(
    drops: &mut Vec<(BlockPos, ItemStack)>,
    mut stack: ItemStack,
    pos: BlockPos,
) {
    // Vanilla reads an empty stack as air: it never merges and spawns nothing.
    if stack.is_empty() {
        return;
    }
    for (_, pile) in drops.iter_mut() {
        if ItemEntity::are_mergeable(pile, &stack) {
            ItemEntity::merge(pile, &mut stack, 16);
        }
        if stack.is_empty() {
            return;
        }
    }
    drops.push((pos, stack));
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::{
        BlockInteraction, Explosion, ExplosionDamageCalculator, SimpleExplosionDamageCalculator,
        add_or_append_stack,
    };
    use crate::block::entities::creaking_heart::CreakingHeartBlockEntity;
    use pumpkin_data::item::Item;
    use pumpkin_data::item_stack::ItemStack;
    use pumpkin_data::{Block, fluid::Fluid, particle::Particle, sound::Sound, tag};
    use pumpkin_data::{
        block_properties::CreakingHeartLikeProperties, dimension::Dimension, entity::EntityType,
    };
    use pumpkin_util::math::{position::BlockPos, vector3::Vector3};
    use pumpkin_world::{chunk::ChunkData, world::BlockFlags};

    use crate::{
        entity::{Entity, EntityBase, mob::creaking::CreakingEntity},
        plugin::{
            BoxFuture, EventRwHandler,
            api::events::{
                EventPriority, block::block_drop_item::BlockDropItemEvent,
                world::generic_game::GenericGameEvent,
            },
        },
        server::Server,
    };

    struct ReplantHeart(BlockPos);

    impl EventRwHandler<GenericGameEvent> for ReplantHeart {
        fn handle<'a>(
            &'a self,
            server: &'a Arc<Server>,
            event: &'a mut GenericGameEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                if event.event_key == "entity_die" {
                    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
                    let mut props = CreakingHeartLikeProperties::from_state_id(
                        Block::CREAKING_HEART.default_state.id,
                    );
                    props.natural = !props.natural;
                    world.set_block_state(
                        &self.0,
                        props.to_state_id(&Block::CREAKING_HEART),
                        BlockFlags::NOTIFY_ALL,
                    );
                }
            })
        }
    }

    impl EventRwHandler<BlockDropItemEvent> for ReplantHeart {
        fn handle<'a>(
            &'a self,
            _server: &'a Arc<Server>,
            event: &'a mut BlockDropItemEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                if event.block_pos == self.0 {
                    event.world.set_block_state(
                        &self.0,
                        Block::CREAKING_HEART.default_state.id,
                        BlockFlags::NOTIFY_ALL,
                    );
                }
            })
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn destructive_explosion_preserves_creaking_hearts_replanted_by_listeners()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let server = crate::entity::ai::test_support::server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let position = BlockPos::new(8, 64, 8);
        let chunk_pos = position.chunk_position();
        world
            .level
            .loaded_chunks
            .insert(chunk_pos, ChunkData::empty_sync(chunk_pos.x, chunk_pos.y));
        let heart_state = Block::CREAKING_HEART.default_state.id;
        world.set_block_state(&position, heart_state, BlockFlags::NOTIFY_ALL);
        let block_entity = world.get_block_entity(&position).ok_or("missing heart")?;
        let heart = block_entity
            .as_any()
            .downcast_ref::<CreakingHeartBlockEntity>()
            .ok_or("wrong heart type")?;
        let protector = CreakingEntity::new(Entity::new(
            world.clone(),
            Vector3::new(11.5, 64.0, 8.5),
            &EntityType::CREAKING,
        ));
        protector.set_transient(position);
        assert!(world.spawn_entity(protector.clone()));
        assert!(heart.try_adopt_legacy_protector(&world, &protector));
        assert!(heart.is_protector(protector.get_entity().entity_uuid));
        assert!(!protector.is_tearing_down());

        let explode = |interaction| {
            Explosion::new(6.0, position.to_centered_f64(), interaction)
                .with_damage_calculator(Arc::new(SimpleExplosionDamageCalculator::new(
                    true, false, None, None,
                )))
                .explode(&world)
        };
        assert!(explode(BlockInteraction::TriggerBlock) > 0);
        assert_eq!(world.get_block_state_id(&position), heart_state);
        assert!(!protector.is_tearing_down());

        let listener = Arc::new(ReplantHeart(position));
        server
            .plugin_manager
            .register_blocking::<GenericGameEvent, _>(
                listener.clone(),
                EventPriority::Normal,
                None,
            );
        assert!(explode(BlockInteraction::Destroy) > 0);
        assert!(protector.is_tearing_down());
        assert!(!protector.get_entity().is_removed());
        let next = world
            .get_block_entity(&position)
            .ok_or("missing death replacement")?;
        assert!(!Arc::ptr_eq(&block_entity, &next));
        assert_ne!(world.get_block_state_id(&position), heart_state);

        server
            .plugin_manager
            .register_blocking::<BlockDropItemEvent, _>(listener, EventPriority::Normal, None);
        assert!(explode(BlockInteraction::Destroy) > 0);
        assert_eq!(world.get_block_state_id(&position), heart_state);
        let last = world
            .get_block_entity(&position)
            .ok_or("missing loot replacement")?;
        assert!(!Arc::ptr_eq(&next, &last));
        world.level.shutdown().await;
        Ok(())
    }

    #[test]
    fn tnt_minecart_rail_protection_covers_every_rail_type() {
        for rail in [
            &Block::RAIL,
            &Block::POWERED_RAIL,
            &Block::DETECTOR_RAIL,
            &Block::ACTIVATOR_RAIL,
        ] {
            assert!(Explosion::is_rail(rail));
        }
        assert!(!Explosion::is_rail(&Block::STONE));
    }

    #[test]
    fn refused_damage_cancels_the_knockback() {
        assert!(!super::knockback_allowed(true));
        assert!(super::knockback_allowed(false));
    }

    #[test]
    fn fire_is_scattered_on_one_in_three_air_positions_above_solid() {
        let positions: Vec<BlockPos> = (0..6).map(|x| BlockPos::new(x, 64, 0)).collect();
        let mut rolls = [0, 1, 0, 2, 0, 0].into_iter();
        let burning = super::fire_positions(
            positions.clone(),
            || rolls.next().unwrap(),
            |pos| pos.0.x != 4, // x = 4 is not air
            |pos| pos.0.x != 5, // x = 5 has no solid floor
        );
        // x = 1 and 3 fail the roll, 4 is not air, 5 has no floor.
        assert_eq!(burning, vec![positions[0], positions[2]]);

        assert!(
            !Explosion::new(1.0, Vector3::new(0.0, 0.0, 0.0), BlockInteraction::Destroy)
                .creates_fire()
        );
        assert!(
            Explosion::new(1.0, Vector3::new(0.0, 0.0, 0.0), BlockInteraction::Destroy)
                .with_fire()
                .creates_fire()
        );
    }

    #[test]
    fn explosion_drops_merge_into_piles_of_16() {
        let mut drops = Vec::new();
        for x in 0..20 {
            add_or_append_stack(
                &mut drops,
                ItemStack::new(1, &Item::COBBLESTONE),
                BlockPos::new(x, 0, 0),
            );
        }
        add_or_append_stack(
            &mut drops,
            ItemStack::new(1, &Item::DIRT),
            BlockPos::new(0, 1, 0),
        );

        let counts: Vec<_> = drops
            .iter()
            .map(|(pos, stack)| (pos.0.x, stack.item.id, stack.item_count))
            .collect();
        assert_eq!(
            counts,
            [
                (0, Item::COBBLESTONE.id, 16),
                (16, Item::COBBLESTONE.id, 4),
                (0, Item::DIRT.id, 1),
            ]
        );
    }

    /// A multi-item stack tops up a pile to 16, the rest becomes one pile of any size.
    #[test]
    fn multi_item_drop_tops_up_then_stays_one_pile() {
        let mut drops = vec![(
            BlockPos::new(0, 0, 0),
            ItemStack::new(10, &Item::COBBLESTONE),
        )];

        add_or_append_stack(
            &mut drops,
            ItemStack::new(32, &Item::COBBLESTONE),
            BlockPos::new(1, 0, 0),
        );

        let counts: Vec<_> = drops.iter().map(|(_, stack)| stack.item_count).collect();
        assert_eq!(counts, [16, 26]);
    }

    /// Vanilla `areMergable` checks the whole incoming count: 10 + 60 > 64 skips a pile with room for 6.
    #[test]
    fn pile_with_room_is_skipped_when_both_exceed_the_max_stack() {
        let mut drops = vec![(
            BlockPos::new(0, 0, 0),
            ItemStack::new(10, &Item::COBBLESTONE),
        )];

        add_or_append_stack(
            &mut drops,
            ItemStack::new(60, &Item::COBBLESTONE),
            BlockPos::new(1, 0, 0),
        );

        let counts: Vec<_> = drops.iter().map(|(_, stack)| stack.item_count).collect();
        assert_eq!(counts, [10, 60]);
    }

    /// The pre-cache ray march, one block read per 0.3 step, kept as the reference.
    fn stepwise_positions(
        explosion: &Explosion<'_>,
        world: &crate::world::World,
        mut ray_roll: impl FnMut() -> f32,
    ) -> rustc_hash::FxHashSet<BlockPos> {
        use pumpkin_data::BlockState;
        let mut positions = rustc_hash::FxHashSet::default();
        let calc = super::DefaultExplosionDamageCalculator;
        for x in 0..16 {
            for y in 0..16 {
                for z in 0..16 {
                    if x > 0 && x < 15 && y > 0 && y < 15 && z > 0 && z < 15 {
                        continue;
                    }
                    let mut dir_x = f64::from(x) / 7.5 - 1.0;
                    let mut dir_y = f64::from(y) / 7.5 - 1.0;
                    let mut dir_z = f64::from(z) / 7.5 - 1.0;
                    let length = (dir_x * dir_x + dir_y * dir_y + dir_z * dir_z).sqrt();
                    dir_x /= length;
                    dir_y /= length;
                    dir_z /= length;
                    let (mut pos_x, mut pos_y, mut pos_z) =
                        (explosion.pos.x, explosion.pos.y, explosion.pos.z);
                    let mut h = explosion.power * ray_roll().mul_add(0.6, 0.7);
                    while h > 0.0 {
                        let block_pos = BlockPos::floored(pos_x, pos_y, pos_z);
                        if !world.is_in_build_limit(block_pos) {
                            break;
                        }
                        let state_id = world.get_block_state_id(&block_pos);
                        let (block, state) = BlockState::from_id_with_block(state_id);
                        let (_fluid, fluid_state) = Fluid::fluid_state_of(state_id);
                        if !state.is_air() || !fluid_state.is_empty {
                            let protects_rail = explosion.protects_rail(world, &block_pos, block);
                            let resistance = if protects_rail {
                                Some(0.0)
                            } else {
                                calc.get_block_explosion_resistance(
                                    explosion,
                                    world,
                                    &block_pos,
                                    block,
                                    &fluid_state,
                                )
                            };
                            if let Some(resistance) = resistance {
                                h -= (resistance + 0.3) * 0.3;
                            }
                            if h > 0.0
                                && !protects_rail
                                && calc.should_block_explode(explosion, world, &block_pos, block, h)
                            {
                                positions.insert(block_pos);
                            }
                        }
                        pos_x += dir_x * 0.3;
                        pos_y += dir_y * 0.3;
                        pos_z += dir_z * 0.3;
                        h -= 0.225_000_01;
                    }
                }
            }
        }
        positions
    }

    /// Reading each block once per ray, not once per step, explodes exactly the same blocks.
    #[tokio::test]
    async fn cached_ray_march_matches_the_stepwise_march() -> Result<(), Box<dyn std::error::Error>>
    {
        use crate::world::BlockFlags;
        use pumpkin_util::math::vector2::Vector2;

        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        for cx in -2..=1 {
            for cz in -2..=1 {
                world.level.loaded_chunks.insert(
                    Vector2::new(cx, cz),
                    pumpkin_world::chunk::ChunkData::empty_sync(cx, cz),
                );
            }
        }
        // A deterministic mix of air, weak, strong and fluid blocks, rails included.
        let palette = [
            Block::AIR.default_state.id,
            Block::AIR.default_state.id,
            Block::AIR.default_state.id,
            Block::STONE.default_state.id,
            Block::OAK_PLANKS.default_state.id,
            Block::GLASS.default_state.id,
            Block::OBSIDIAN.default_state.id,
            Block::WATER.default_state.id,
            Block::TNT.default_state.id,
            Block::RAIL.default_state.id,
            Block::DIRT.default_state.id,
        ];
        let mut seed = 7u64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32
        };
        for x in -9..9 {
            for y in 56..74 {
                for z in -9..9 {
                    let state = palette[next() as usize % palette.len()];
                    world.set_block_state(&BlockPos::new(x, y, z), state, BlockFlags::FORCE_STATE);
                }
            }
        }

        for (power, rails) in [(4.0, false), (4.0, true), (2.0, false), (6.0, false)] {
            let center = Vector3::new(0.37, 64.81, -0.52);
            let mut explosion = Explosion::new(power, center, BlockInteraction::Destroy);
            if rails {
                explosion = explosion.preserving_rails();
            }
            let rolls: Vec<f32> = (0..1352).map(|_| (next() % 1000) as f32 / 1000.0).collect();
            let mut cached_rolls = rolls.iter().copied();
            let mut stepwise_rolls = rolls.iter().copied();
            let chunks =
                super::ExplosionChunks::around(&world, center, f64::from(power) * 2.0 + 2.0);
            let cached = explosion
                .exploded_positions(&world, &chunks, || cached_rolls.next().unwrap_or(0.5));
            let stepwise =
                stepwise_positions(&explosion, &world, || stepwise_rolls.next().unwrap_or(0.5));
            assert!(!stepwise.is_empty());
            assert_eq!(cached, stepwise, "power {power}, rails {rails}");

            // Exposure through the cached chunks sees what a clip through the world sees.
            for _ in 0..40 {
                let at = Vector3::new(
                    f64::from(next() % 1400) / 100.0 - 7.0,
                    f64::from(next() % 1400) / 100.0 + 57.0,
                    f64::from(next() % 1400) / 100.0 - 7.0,
                );
                let body = crate::entity::Entity::new(
                    world.clone(),
                    at,
                    &pumpkin_data::entity::EntityType::ZOMBIE,
                );
                chunks.next_pass();
                let through_cache = Explosion::calculate_exposure(&center, &body, &chunks, false);
                let through_world =
                    Explosion::calculate_exposure(&center, &body, world.as_ref(), false);
                assert_eq!(
                    through_cache.to_bits(),
                    through_world.to_bits(),
                    "at {at:?}"
                );
            }
        }
        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn only_a_destructive_explosion_releases_a_silverfish()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::world::BlockFlags;
        use pumpkin_data::entity::EntityType;
        use pumpkin_world::chunk::ChunkData;

        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let pos = BlockPos::new(8, 64, 8);
        world
            .level
            .loaded_chunks
            .insert(pos.chunk_position(), ChunkData::empty_sync(0, 0));
        world.set_block_state(
            &pos,
            Block::INFESTED_STONE.default_state.id,
            BlockFlags::FORCE_STATE,
        );

        let center = pos.to_centered_f64();
        Explosion::new(2.0, center, BlockInteraction::TriggerBlock).explode(&world);
        assert_eq!(world.get_block(&pos), &Block::INFESTED_STONE);
        assert!(world.entities.load().is_empty());

        Explosion::new(2.0, center, BlockInteraction::DestroyWithDecay).explode(&world);
        assert_eq!(world.get_block(&pos), &Block::AIR);
        let entities = world.entities.load_full();
        assert_eq!(entities.len(), 1);
        let silverfish = &entities[0];
        assert_eq!(silverfish.get_entity().entity_type, &EntityType::SILVERFISH);
        assert!(
            silverfish
                .get_mob()
                .is_some_and(|mob| mob.get_mob_entity().living_entity.is_alive())
        );

        world.level.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn wind_burst_explosion_uses_large_gust_particle_and_immune_block_resistance()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let world = crate::entity::ai::test_support::world(&folder);
        let explosion = Explosion::new(
            3.5,
            Vector3::new(0.0, 64.0, 0.0),
            BlockInteraction::TriggerBlock,
        )
        .with_particles_and_sound(
            Particle::GustEmitterSmall,
            Particle::GustEmitterLarge,
            Sound::EntityWindChargeWindBurst,
        );
        assert!(!explosion.is_small());
        assert_eq!(explosion.particle(), Particle::GustEmitterLarge);
        assert_eq!(explosion.sound(), Sound::EntityWindChargeWindBurst);

        let calc = SimpleExplosionDamageCalculator::new(
            true,
            false,
            Some(1.2),
            Some(&tag::Block::MINECRAFT_BLOCKS_WIND_CHARGE_EXPLOSIONS),
        );
        let pos = BlockPos::new(0, 64, 0);
        let empty_fluid = &Fluid::EMPTY.states[0];
        assert_eq!(
            calc.get_block_explosion_resistance(
                &explosion,
                &world,
                &pos,
                &Block::BEDROCK,
                empty_fluid
            ),
            Some(3_600_000.0)
        );
        assert_eq!(
            calc.get_block_explosion_resistance(
                &explosion,
                &world,
                &pos,
                &Block::LEVER,
                empty_fluid
            ),
            None
        );
        assert!(calc.should_block_explode(&explosion, &world, &pos, &Block::LEVER, 1.0));

        world.level.shutdown().await;
        Ok(())
    }
}
