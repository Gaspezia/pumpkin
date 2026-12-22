use pumpkin_protocol::java::client::play::{
    CInitializeWorldBorder, CSetBorderCenter, CSetBorderLerpSize, CSetBorderSize,
    CSetBorderWarningDelay, CSetBorderWarningDistance,
};
use pumpkin_util::math::boundingbox::BoundingBox;
use pumpkin_util::math::vector3::Vector3;
use std::time::Instant;

use crate::entity::Entity;
use crate::net::java::JavaClient;

use super::World;

/// Milliseconds in one game tick: the server follows the border by the clock, the client by ticks.
const TICK_MILLIS: i64 = 50;

pub struct Worldborder {
    pub center_x: f64,
    pub center_z: f64,
    pub old_diameter: f64,
    pub new_diameter: f64,
    /// Length of the current transition in game ticks, the unit of the packets and of the WIT.
    pub speed: i64,
    pub portal_teleport_boundary: i32,
    pub warning_blocks: i32,
    pub warning_time: i32,
    pub damage_per_block: f32,
    pub buffer: f32,
    /// Start of the running size transition (`speed` ticks); `None` outside a transition.
    lerp_start: Option<Instant>,
}

impl Worldborder {
    #[must_use]
    pub const fn new(
        x: f64,
        z: f64,
        diameter: f64,
        speed: i64,
        warning_blocks: i32,
        warning_time: i32,
    ) -> Self {
        Self {
            center_x: x,
            center_z: z,
            old_diameter: diameter,
            new_diameter: diameter,
            speed,
            portal_teleport_boundary: 29_999_984,
            warning_blocks,
            warning_time,
            // Vanilla defaults (`WorldBorder.DEFAULT_DAMAGE_PER_BLOCK` and `DEFAULT_SAFE_ZONE`).
            damage_per_block: 0.2,
            buffer: 5.0,
            lerp_start: None,
        }
    }

    /// Diameter `elapsed_ms` after the start of the transition (vanilla `MovingBorderExtent.getSize`).
    #[must_use]
    pub fn diameter_at(&self, elapsed_ms: u64) -> f64 {
        if self.speed <= 0 {
            return self.new_diameter;
        }
        let t = (elapsed_ms as f64 / (self.speed * TICK_MILLIS) as f64).min(1.0);
        self.old_diameter + (self.new_diameter - self.old_diameter) * t
    }

    /// Current diameter: the server shrinks the border at the pace the client draws it.
    #[must_use]
    pub fn diameter(&self) -> f64 {
        self.lerp_start.map_or(self.new_diameter, |start| {
            self.diameter_at(start.elapsed().as_millis() as u64)
        })
    }

    /// Remaining ticks of the transition (`getLerpTime`), rounded up, 0 outside a transition.
    #[must_use]
    pub fn lerp_remaining_ticks(&self) -> i64 {
        self.lerp_start.map_or(0, |start| {
            let remaining_ms =
                (self.speed * TICK_MILLIS - start.elapsed().as_millis() as i64).max(0);
            (remaining_ms + TICK_MILLIS - 1) / TICK_MILLIS
        })
    }

    /// Damage a player standing at (`x`, `z`) takes this tick, as vanilla
    /// `LivingEntity.baseTick`: `max(1, floor(-(distance + safe zone) * damage per block))`
    /// once past the safe zone.
    #[must_use]
    pub fn outside_damage(&self, x: f64, z: f64) -> Option<f32> {
        let past_safe_zone = self.get_distance_to_border(x, z) + f64::from(self.buffer);
        if past_safe_zone >= 0.0 || self.damage_per_block <= 0.0 {
            return None;
        }
        Some(((-past_safe_zone * f64::from(self.damage_per_block)).floor() as f32).max(1.0))
    }

    /// The packet a joining client gets (vanilla `ClientboundInitializeBorderPacket(border)`).
    #[must_use]
    pub fn initialize_packet(&self) -> CInitializeWorldBorder {
        CInitializeWorldBorder::new(
            self.center_x,
            self.center_z,
            self.diameter(),
            self.new_diameter,
            self.lerp_remaining_ticks().into(),
            self.portal_teleport_boundary.into(),
            self.warning_blocks.into(),
            self.warning_time.into(),
        )
    }

    pub fn init_client(&self, client: &JavaClient) {
        if let Ok(data) = client.serialize_packet(&self.initialize_packet()) {
            client.try_enqueue_packet(data);
        }
    }

    pub fn set_center(&mut self, world: &World, x: f64, z: f64) {
        self.center_x = x;
        self.center_z = z;

        world.broadcast_packet_all(&CSetBorderCenter::new(self.center_x, self.center_z));
    }

    /// The packet announcing a transition of `speed` ticks from `old_diameter` to `new_diameter`.
    #[must_use]
    pub fn lerp_packet(&self, speed: i64) -> CSetBorderLerpSize {
        CSetBorderLerpSize::new(self.old_diameter, self.new_diameter, speed.into())
    }

    pub fn set_diameter(&mut self, world: &World, diameter: f64, speed: Option<i64>) {
        // Vanilla `lerpSizeBetween(getSize(), ...)`: start from the current size, not from the previous target.
        let current = self.diameter();
        self.new_diameter = diameter;
        self.speed = speed.unwrap_or(0);
        self.lerp_start = speed.filter(|s| *s > 0).map(|_| Instant::now());
        self.old_diameter = if self.lerp_start.is_some() {
            current
        } else {
            diameter
        };

        match speed {
            Some(speed) => {
                world.broadcast_packet_all(&self.lerp_packet(speed));
            }
            None => {
                world.broadcast_packet_all(&CSetBorderSize::new(self.new_diameter));
            }
        }
    }

    pub fn add_diameter(&mut self, world: &World, offset: f64, speed: Option<i64>) {
        self.set_diameter(world, self.new_diameter + offset, speed);
    }

    pub fn set_warning_delay(&mut self, world: &World, delay: i32) {
        self.warning_time = delay;

        world.broadcast_packet_all(&CSetBorderWarningDelay::new(self.warning_time.into()));
    }

    pub fn set_warning_distance(&mut self, world: &World, distance: i32) {
        self.warning_blocks = distance;

        world.broadcast_packet_all(&CSetBorderWarningDistance::new(self.warning_blocks.into()));
    }

    pub const fn set_damage_buffer(&mut self, buffer: f32) {
        self.buffer = buffer;
    }

    pub const fn set_damage_per_block(&mut self, damage: f32) {
        self.damage_per_block = damage;
    }

    pub fn reset(&mut self, world: &World) {
        self.center_x = 0.0;
        self.center_z = 0.0;
        self.old_diameter = 29_999_984.0;
        self.new_diameter = 29_999_984.0;
        self.speed = 0;
        self.lerp_start = None;
        self.portal_teleport_boundary = 29_999_984;
        self.warning_blocks = 5;
        self.warning_time = 15;
        self.damage_per_block = 0.2;
        self.buffer = 5.0;

        world.broadcast_packet_all(&CInitializeWorldBorder::new(
            self.center_x,
            self.center_z,
            self.old_diameter,
            self.new_diameter,
            self.speed.into(),
            self.portal_teleport_boundary.into(),
            self.warning_blocks.into(),
            self.warning_time.into(),
        ));
    }

    #[must_use]
    pub fn get_distance_to_border(&self, x: f64, z: f64) -> f64 {
        let half = self.diameter() / 2.0;
        let from_west = x - (self.center_x - half);
        let from_east = self.center_x + half - x;
        let from_north = z - (self.center_z - half);
        let from_south = self.center_z + half - z;
        from_west.min(from_east).min(from_north).min(from_south)
    }

    /// Pulls `x` and `z` just inside the border.
    #[must_use]
    pub fn clamp_to_bounds(&self, position: Vector3<f64>) -> Vector3<f64> {
        let half = self.diameter() / 2.0;
        let inset = f64::from(1.0e-5f32);
        Vector3::new(
            position
                .x
                .clamp(self.center_x - half, self.center_x + half - inset),
            position.y,
            position
                .z
                .clamp(self.center_z - half, self.center_z + half - inset),
        )
    }

    #[must_use]
    pub fn is_within_bounds(&self, x: f64, z: f64, margin: f64) -> bool {
        let half = self.diameter() / 2.0;
        x >= self.center_x - half - margin
            && x < self.center_x + half + margin
            && z >= self.center_z - half - margin
            && z < self.center_z + half + margin
    }

    #[must_use]
    pub fn is_inside_close_to_border(&self, entity: &Entity, bounding_box: &BoundingBox) -> bool {
        let size = (bounding_box.max.x - bounding_box.min.x)
            .abs()
            .max((bounding_box.max.z - bounding_box.min.z).abs())
            .max(1.0);
        let pos = entity.pos.load();
        self.get_distance_to_border(pos.x, pos.z) < size * 2.0
            && self.is_within_bounds(pos.x, pos.z, size)
    }

    #[must_use]
    pub fn collision_shape_contains(&self, bounding_box: &BoundingBox) -> bool {
        let half = self.diameter() / 2.0;
        let min_x = (self.center_x - half).floor();
        let max_x = (self.center_x + half).ceil();
        let min_z = (self.center_z - half).floor();
        let max_z = (self.center_z + half).ceil();
        bounding_box.min.x >= min_x
            && bounding_box.max.x <= max_x
            && bounding_box.min.z >= min_z
            && bounding_box.max.z <= max_z
    }

    #[must_use]
    pub fn contains(&self, x: f64, z: f64) -> bool {
        self.is_within_bounds(x, z, 0.0)
    }

    #[must_use]
    pub fn distance_to_border(&self, x: f64, z: f64) -> f64 {
        let half = self.new_diameter / 2.0;
        let from_west = x - (self.center_x - half);
        let from_east = (self.center_x + half) - x;
        let from_north = z - (self.center_z - half);
        let from_south = (self.center_z + half) - z;
        from_west.min(from_east).min(from_north).min(from_south)
    }

    #[must_use]
    pub fn no_border_collision(&self, x: f64, z: f64, bounding_box: &BoundingBox) -> bool {
        let half = self.new_diameter / 2.0;
        let x_size = bounding_box.max.x - bounding_box.min.x;
        let z_size = bounding_box.max.z - bounding_box.min.z;
        let margin = x_size.abs().max(z_size.abs()).max(1.0);
        let is_inside_close_to_border = self.distance_to_border(x, z) < margin * 2.0
            && x >= self.center_x - half - margin
            && x < self.center_x + half + margin
            && z >= self.center_z - half - margin
            && z < self.center_z + half + margin;
        !is_inside_close_to_border
            || (bounding_box.min.x >= self.center_x - half
                && bounding_box.max.x <= self.center_x + half
                && bounding_box.min.z >= self.center_z - half
                && bounding_box.max.z <= self.center_z + half)
    }

    /// Vanilla `WorldBorder.isWithinBounds(AABB)`: checks half-open `[min, max)` border bounds.
    #[must_use]
    pub fn is_within_bounds_aabb(&self, bounding_box: &BoundingBox) -> bool {
        let inset = f64::from(1.0e-5f32);
        self.is_within_bounds(bounding_box.min.x, bounding_box.min.z, 0.0)
            && self.is_within_bounds(bounding_box.max.x - inset, bounding_box.max.z - inset, 0.0)
    }

    #[must_use]
    pub fn contains_block(&self, x: i32, z: i32) -> bool {
        self.contains(f64::from(x), f64::from(z))
            && self.contains(f64::from(x + 1), f64::from(z + 1))
    }

    #[must_use]
    pub fn contains_chunk(&self, chunk_x: i32, chunk_z: i32) -> bool {
        let min_x = f64::from(chunk_x << 4);
        let min_z = f64::from(chunk_z << 4);
        let max_x = f64::from((chunk_x << 4) + 15);
        let max_z = f64::from((chunk_z << 4) + 15);
        self.contains(min_x, min_z) && self.contains(max_x, max_z)
    }

    #[must_use]
    pub fn clamp_block(&self, x: i32, z: i32) -> (i32, i32) {
        let half = self.diameter() / 2.0;
        // A border narrower than one block spans no block boundary, leaving `max`
        // below `min`. `Ord::clamp` panics on an inverted range, so collapse the
        // range onto the single block that holds the centre instead.
        let min_x = (self.center_x - half).floor() as i32;
        let max_x = ((self.center_x + half).floor() as i32 - 1).max(min_x);
        let min_z = (self.center_z - half).floor() as i32;
        let max_z = ((self.center_z + half).floor() as i32 - 1).max(min_z);
        (x.clamp(min_x, max_x), z.clamp(min_z, max_z))
    }

    /// Clamps a position into the border on the horizontal axes.
    #[must_use]
    pub fn clamp_to_bound(&self, x: f64, z: f64) -> (f64, f64) {
        // Unlike `f64::clamp`, an inverted range does not panic.
        let clamp = |value: f64, min: f64, max: f64| if value < min { min } else { value.min(max) };
        let half = self.diameter() / 2.0;
        let margin = f64::from(1.0E-5f32);
        (
            clamp(x, self.center_x - half, self.center_x + half - margin),
            clamp(z, self.center_z - half, self.center_z + half - margin),
        )
    }
}

#[cfg(test)]
mod tests {
    use pumpkin_util::math::boundingbox::BoundingBox;
    use pumpkin_util::math::vector3::Vector3;

    use super::Worldborder;

    fn centered_border(diameter: f64) -> Worldborder {
        Worldborder::new(0.0, 0.0, diameter, 0, 5, 300)
    }

    /// `find_safe_location` only falls through to the `clamp_block` fallback
    /// because a zero-width border rejects every candidate it scans: `contains`
    /// reduces to `x >= center && x < center`, which no coordinate satisfies.
    #[test]
    fn a_zero_width_border_contains_no_block() {
        let border = centered_border(0.0);

        assert!(!border.contains_block(0, 0));
        assert!(
            (-32..=32).all(|x| (-32..=32).all(|z| !border.contains_block(x, z))),
            "a zero-width border should contain no block in the portal search area"
        );
    }

    /// `/worldborder set 0` is accepted, because the command's consumer is
    /// `BoundedNumArgumentConsumer::new().min(0.0)` and that bound is inclusive.
    #[test]
    fn clamp_block_handles_a_zero_width_border() {
        let border = centered_border(0.0);

        assert_eq!(border.clamp_block(0, 0), (0, 0));
        assert_eq!(border.clamp_block(100, -100), (0, 0));
    }

    /// A centre off the block grid puts both edges inside the same block, so the
    /// border spans no block boundary even though its diameter is not zero.
    #[test]
    fn clamp_block_handles_a_border_narrower_than_one_block() {
        let border = Worldborder::new(0.5, 0.5, 0.5, 0, 5, 300);

        assert_eq!(border.clamp_block(100, -100), (0, 0));
    }

    #[test]
    fn border_damage_follows_the_vanilla_formula() {
        let border = centered_border(10.0);
        // Inside, and inside the 5 block safe zone: no damage.
        assert_eq!(border.outside_damage(0.0, 0.0), None);
        assert_eq!(border.outside_damage(9.9, 0.0), None);
        // 5 blocks past the edge is the edge of the safe zone.
        assert_eq!(border.outside_damage(10.0, 0.0), None);
        // 6 blocks past the edge: 1 block into the damage zone, 0.2 floors up to the minimum of 1.
        assert_eq!(border.outside_damage(11.0, 0.0), Some(1.0));
        // 30 blocks into the damage zone at 0.2 per block: 6.
        assert_eq!(border.outside_damage(40.0, 0.0), Some(6.0));
        let mut off = centered_border(10.0);
        off.damage_per_block = 0.0;
        assert_eq!(off.outside_damage(500.0, 0.0), None);
    }

    #[test]
    fn the_diameter_follows_the_lerp_instead_of_jumping_to_the_target() {
        let mut border = centered_border(250.0);
        border.old_diameter = 250.0;
        border.new_diameter = 100.0;
        border.speed = 600;
        assert_eq!(border.diameter_at(0), 250.0);
        assert_eq!(border.diameter_at(15_000), 175.0);
        assert_eq!(border.diameter_at(30_000), 100.0);
        assert_eq!(border.diameter_at(90_000), 100.0);
        // Without a transition (`speed` 0), the target applies at once.
        border.speed = 0;
        assert_eq!(border.diameter_at(5), 100.0);
    }

    #[test]
    fn clamp_block_still_clamps_a_normal_border() {
        let border = centered_border(10.0);

        assert_eq!(border.clamp_block(100, 100), (4, 4));
        assert_eq!(border.clamp_block(-100, -100), (-5, -5));
        assert_eq!(border.clamp_block(2, -3), (2, -3));
    }

    #[test]
    fn is_within_bounds_aabb_checks_unrounded_border_edges() {
        let border = centered_border(3.0); // [-1.5, 1.5)
        let inside = BoundingBox::new(Vector3::new(-1.5, 0.0, -1.5), Vector3::new(1.5, 2.0, 1.5));
        let crossing_max =
            BoundingBox::new(Vector3::new(1.0, 0.0, 0.0), Vector3::new(1.51, 2.0, 1.0));
        let outside_min =
            BoundingBox::new(Vector3::new(-1.51, 0.0, 0.0), Vector3::new(0.0, 2.0, 1.0));

        assert!(border.is_within_bounds_aabb(&inside));
        assert!(!border.is_within_bounds_aabb(&crossing_max));
        assert!(!border.is_within_bounds_aabb(&outside_min));
    }

    /// The client counts a transition in game ticks (`MovingBorderExtent.update` removes one per
    /// tick). The packets used to carry the milliseconds: a 30 s shrink took 25 minutes on screen.
    #[test]
    fn a_transition_goes_to_the_client_in_ticks_not_milliseconds() {
        let mut border = centered_border(100.0);
        border.old_diameter = 100.0;
        border.new_diameter = 50.0;
        border.speed = 600;
        border.lerp_start = Some(std::time::Instant::now());

        // 30 s = 600 ticks, sent as they are.
        assert_eq!(border.lerp_packet(600).speed.0, 600);
        // A joining client gets the remaining ticks, not the remaining milliseconds.
        let remaining = border.initialize_packet().speed.0;
        assert!((590..=600).contains(&remaining), "remaining = {remaining}");
        // Without a transition a joining client gets 0.
        border.lerp_start = None;
        assert_eq!(border.initialize_packet().speed.0, 0);
    }

    #[test]
    fn contains_chunk_matches_chunk_edges() {
        let border = centered_border(32.0); // [-16.0, 16.0): chunks (-1..=0, -1..=0)
        assert!(border.contains_chunk(0, 0));
        assert!(border.contains_chunk(-1, -1));
        assert!(!border.contains_chunk(1, 0));
        assert!(!border.contains_chunk(-2, 0));

        let border = centered_border(200.0); // [-100, 100)
        assert!(border.contains_chunk(5, -6));
        assert!(!border.contains_chunk(6, 0)); // X = 96..=111
        assert!(!border.contains_chunk(0, -7)); // Z = -112..=-97
    }
}
