use std::cell::OnceCell;
use std::sync::atomic::{
    AtomicBool, AtomicU32,
    Ordering::{self, Relaxed},
};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use bytes::{BufMut, Bytes};
use crossbeam::atomic::AtomicCell;
use dashmap::DashMap;
use pumpkin_data::data_component_impl::EquipmentSlot;
use pumpkin_data::entity::EntityType;
use pumpkin_data::packet::CURRENT_MC_VERSION;
use pumpkin_protocol::bedrock::client::CSetActorMotion;
use pumpkin_protocol::bedrock::client::level_event::CVibrationSignal;
use pumpkin_protocol::bedrock::client::move_actor_delta::{
    CMoveActorDelta, MOVE_ACTOR_DELTA_FLAG_HAS_HEAD_YAW, MOVE_ACTOR_DELTA_FLAG_HAS_PITCH,
    MOVE_ACTOR_DELTA_FLAG_HAS_X, MOVE_ACTOR_DELTA_FLAG_HAS_Y, MOVE_ACTOR_DELTA_FLAG_HAS_YAW,
    MOVE_ACTOR_DELTA_FLAG_HAS_Z, MOVE_ACTOR_DELTA_FLAG_ON_GROUND,
};
use pumpkin_protocol::bedrock::client::player_list::CPlayerList;
use pumpkin_protocol::bedrock::client::remove_actor::CRemoveActor;
use pumpkin_protocol::bedrock::client::set_actor_data::{
    CSetActorData, PropertySyncData, SyncedActorDataList,
};
use pumpkin_protocol::codec::item_stack_seralizer::ItemStackSerializer;
use pumpkin_protocol::codec::var_int::VarInt;
use pumpkin_protocol::codec::var_long::VarLong;
use pumpkin_protocol::codec::{var_uint::VarUInt, var_ulong::VarULong};
use pumpkin_protocol::java::client::play::{
    CEntityPositionSync, CEntityVelocity, CHeadRot, CMoveMinecartAlongTrack, CProjectilePower,
    CRemoveEntities, CSetEntityMetadata, CSetEquipment, CSetPassengers, CUpdateAttributes,
    CUpdateEntityPos, CUpdateEntityPosRot, CUpdateEntityRot, Metadata, MinecartStep,
};
use pumpkin_protocol::ser::NetworkReadExt;
use pumpkin_protocol::serial::{PacketRead, PacketWrite};
use pumpkin_protocol::{BClientPacket, ClientPacket, Packet, packet::MultiVersionJavaPacket};
use pumpkin_util::GameMode;
use pumpkin_util::math::vector2::Vector2;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::math::{pack_degrees, position::chunk_section_from_pos};
use pumpkin_world::cylindrical_chunk_iterator::Cylindrical;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use uuid::Uuid;

use crate::entity::attributes::syncable_properties;
use crate::entity::decoration::item_frame::ItemFrameEntity;
use crate::entity::player::Player;
use crate::entity::{Entity, EntityBase};
use crate::net::ClientPlatform;
use crate::net::java::JavaClient;
use crate::world::World;
use crate::world::chunker::get_view_distance;

/// Vanilla `ServerEntity.sendChanges`: framed maps are synced every 10 tracker ticks.
const ITEM_FRAME_MAP_UPDATE_INTERVAL: u32 = 10;

/// Vanilla `VecDeltaCodec.encode`: Java `Math.round` on the 1/4096
fn encode_pos(value: f64) -> i64 {
    (value * 4096.0 + 0.5).floor() as i64
}

/// Vanilla `ServerEntity.sendChanges` packet choice.
#[derive(Clone, Copy)]
enum MoveSync {
    Pos(Vector3<i16>),
    Rot,
    PosRot(Vector3<i16>),
    Absolute,
}

impl MoveSync {
    const fn sends_position(self) -> bool {
        !matches!(self, Self::Rot)
    }

    const fn sends_rotation(self) -> bool {
        !matches!(self, Self::Pos(_))
    }
}

#[derive(Clone, Copy)]
pub(crate) struct PlayerViewSnapshot<'a> {
    player: &'a Arc<Player>,
    entity_id: i32,
    pos: Vector3<f64>,
    watched: Cylindrical,
    view_distance: i32,
}

impl<'a> PlayerViewSnapshot<'a> {
    /// What `update_all` reads of every player once per tick, before it walks the entities.
    pub(crate) fn of_all(players: &'a [Arc<Player>]) -> Vec<Self> {
        players
            .iter()
            .map(|player| {
                let entity = player.get_entity();
                Self {
                    player,
                    entity_id: entity.entity_id,
                    pos: entity.pos.load(),
                    watched: player.watched_section.load(),
                    view_distance: get_view_distance(player).get() as i32,
                }
            })
            .collect()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BedrockUpdate {
    Hand(u8),
    Armor,
    Effect(i32),
    Link {
        vehicle: i64,
        rider: i64,
        replacement_role: Option<u8>,
    },
}

impl BedrockUpdate {
    fn overlaps(self, entity_id: i32, mut payload: &[u8]) -> bool {
        use pumpkin_protocol::bedrock::client::{
            CMobEffect, mob_armor_equipment::CMobArmorEquipment, mob_equipment::CMobEquipment,
        };
        let Ok(packet) = VarUInt::read(&mut payload) else {
            return false;
        };
        if !matches!(self, Self::Link { .. })
            && !VarULong::read(&mut payload).is_ok_and(|actor| actor.0 == entity_id as u64)
        {
            return false;
        }
        let id = packet.0 as i32;
        match self {
            Self::Link {
                vehicle,
                rider,
                replacement_role,
            } => {
                id == pumpkin_protocol::bedrock::client::CSetActorLink::PACKET_ID
                    && VarLong::read(&mut payload).is_ok_and(|id| id.0 == vehicle)
                    && VarLong::read(&mut payload).is_ok_and(|id| id.0 == rider)
                    && u8::read(&mut payload)
                        .is_ok_and(|kind| kind != 0 && Some(kind) != replacement_role)
            }
            // MobEquipment ends in the inventory container ID.
            Self::Hand(container) => {
                id == CMobEquipment::PACKET_ID && payload.last() == Some(&container)
            }
            Self::Armor => id == CMobArmorEquipment::PACKET_ID,
            Self::Effect(effect) => {
                id == CMobEffect::PACKET_ID
                    && u8::read(&mut payload).is_ok()
                    && VarInt::read(&mut payload).is_ok_and(|e| e.0 == effect)
            }
        }
    }
}

/// Replaceable metadata belongs to one pairing. A new pairing gets a complete
/// snapshot from `AddActor`, even if the previous client rejected an update.
#[derive(Default)]
pub(crate) struct PendingActorData {
    updates: Mutex<FxHashMap<Uuid, PendingUpdate>>,
}

struct PendingUpdate {
    viewer: std::sync::Weak<TrackingViewer>,
    packet: Arc<CSetActorData>,
    retries: u8,
    skip_ticks: u8,
}

impl PendingActorData {
    fn updates(&self) -> std::sync::MutexGuard<'_, FxHashMap<Uuid, PendingUpdate>> {
        self.updates.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn retry(&self, world: &World, id: i32) {
        if self.updates().is_empty() {
            return;
        }
        if let Some(tracked) = world.entity_tracker.get_tracked_entity(id) {
            self.send(&tracked, None);
        } else {
            self.updates().clear();
        }
    }

    pub(crate) fn send(&self, tracked: &TrackedEntity, data: Option<&SyncedActorDataList>) {
        let packet_for = |actor_data| {
            Arc::new(CSetActorData {
                target_runtime_id: VarULong(tracked.entity_id as u64),
                actor_data,
                synced_properties: PropertySyncData::default(),
                tick: VarULong(0),
            })
        };
        let fresh = data.cloned().map(packet_for);
        let viewers = tracked.bedrock_viewers();
        let mut pending = self.updates();
        pending.retain(|_, entry| entry.viewer.strong_count() > 0);
        let mut sends = Vec::new();
        for viewer in viewers {
            let id = viewer.player.gameprofile.id;
            let spawn_queued = viewer.bedrock_spawn_queued.load(Ordering::Acquire);
            let pairing = Arc::downgrade(&viewer);
            let previous = pending
                .get_mut(&id)
                .filter(|old| old.viewer.ptr_eq(&pairing));
            let packet = if let Some(fresh) = &fresh {
                let packet = previous.map_or_else(
                    || fresh.clone(),
                    |old| {
                        let mut merged = old.packet.actor_data.clone();
                        merged.0.extend(fresh.actor_data.0.clone());
                        packet_for(merged)
                    },
                );
                pending.insert(
                    id,
                    PendingUpdate {
                        viewer: pairing,
                        packet: packet.clone(),
                        retries: 0,
                        skip_ticks: 0,
                    },
                );
                packet
            } else if let Some(old) = previous {
                if !spawn_queued {
                    continue;
                }
                // Retry promptly after transient rejection. A persistent veto
                // should cost at most one attempt per second after two retries.
                if old.skip_ticks > 0 {
                    old.skip_ticks -= 1;
                    continue;
                }
                old.retries = old.retries.saturating_add(1);
                if old.retries >= 2 {
                    old.skip_ticks = 19;
                }
                old.packet.clone()
            } else {
                continue;
            };
            // An AddActor observer can synchronously publish newer metadata.
            // Keep it pending until this pairing has actually queued the actor.
            if spawn_queued {
                sends.push((viewer, packet));
            }
        }
        drop(pending);
        for (viewer, packet) in sends {
            let id = viewer.player.gameprofile.id;
            let current = |updates: &FxHashMap<Uuid, PendingUpdate>| {
                updates
                    .get(&id)
                    .is_some_and(|update| Arc::ptr_eq(&update.packet, &packet))
            };
            if !current(&self.updates()) {
                continue;
            }
            // Observers run before the guard is acquired. A nested update
            // supersedes the older packet through enqueue and acknowledgment.
            let sent = tracked.send_bedrock_viewer(&viewer, packet.as_ref(), || {
                let updates = self.updates();
                current(&updates).then_some(updates)
            });
            if sent {
                let mut updates = self.updates();
                if current(&updates) {
                    updates.remove(&id);
                }
            }
        }
    }
}

struct TrackingViewer {
    bedrock_spawn_queued: AtomicBool,
    forgotten: AtomicBool,
    player: Arc<Player>,
}

pub struct TrackedEntity {
    pub entity: Arc<dyn EntityBase>,
    pub entity_id: i32,
    pub tracking_range: u32,
    pub update_interval: u32,
    pub track_deltas: bool,
    seen_by: RwLock<FxHashMap<Uuid, Arc<TrackingViewer>>>,
    retired: AtomicBool,
    /// Bedrock players in `seen_by`.
    bedrock_watchers: AtomicU32,
    pub last_section_pos: AtomicCell<Vector3<i32>>,
    pos_dirty: AtomicBool,
    tick_count: AtomicU32,
    teleport_delay: AtomicU32,
    was_on_ground: AtomicBool,
    was_riding: AtomicBool,
    bedrock_pos: AtomicCell<Vector3<f64>>,
    /// Packed pitch, yaw, head yaw.
    bedrock_rot: AtomicCell<[u8; 3]>,
}

/// Vanilla `Entity.getYHeadRot()`: 0 unless the entity is a `LivingEntity`.
fn tracked_head_yaw(entity: &dyn EntityBase) -> f32 {
    head_yaw_for(
        entity.get_living_entity().is_some(),
        entity.get_entity().head_yaw.load(),
    )
}

const fn head_yaw_for(is_living: bool, head_yaw: f32) -> f32 {
    if is_living { head_yaw } else { 0.0 }
}

impl TrackedEntity {
    #[must_use]
    pub fn new(
        entity: Arc<dyn EntityBase>,
        range: u32,
        update_interval: u32,
        track_deltas: bool,
    ) -> Self {
        let base = entity.get_entity();
        let entity_id = base.entity_id;
        let pos = entity.tracking_position();
        let on_ground = base.on_ground.load(Relaxed);
        let bedrock_pos = entity.bedrock_pos();
        let rot = [
            pack_degrees(base.pitch.load()),
            pack_degrees(base.yaw.load()),
            pack_degrees(tracked_head_yaw(entity.as_ref())),
        ];
        // Vanilla `ServerEntity` ctor: sync state starts at the current values.
        base.last_sent_pos.store(pos);
        base.last_sent_velocity.store(base.velocity.load());
        base.last_sent_pitch.store(rot[0], Relaxed);
        base.last_sent_yaw.store(rot[1], Relaxed);
        base.last_sent_head_yaw.store(rot[2], Relaxed);
        let last_section_pos = chunk_section_from_pos(&base.block_pos.load());
        Self {
            entity,
            entity_id,
            tracking_range: range,
            update_interval,
            track_deltas,
            seen_by: RwLock::default(),
            retired: AtomicBool::new(false),
            bedrock_watchers: AtomicU32::new(0),
            last_section_pos: AtomicCell::new(last_section_pos),
            pos_dirty: AtomicBool::new(false),
            tick_count: AtomicU32::new(0),
            teleport_delay: AtomicU32::new(0),
            was_on_ground: AtomicBool::new(on_ground),
            was_riding: AtomicBool::new(false),
            bedrock_pos: AtomicCell::new(bedrock_pos),
            bedrock_rot: AtomicCell::new(rot),
        }
    }

    #[must_use]
    pub fn has_bedrock_watchers(&self) -> bool {
        self.bedrock_watchers.load(Relaxed) > 0
    }

    #[must_use]
    pub fn has_viewers(&self) -> bool {
        !self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_empty()
    }

    /// True once the entity left the tracker: it is never paired with a player again.
    #[must_use]
    pub fn is_removed(&self) -> bool {
        self.retired.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn is_seen_by(&self, uuid: &Uuid) -> bool {
        self.seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .contains_key(uuid)
    }

    /// Vanilla `ServerEntity.sendChanges`. Non-player entities only.
    pub fn send_changes(&self, world: &World) {
        let entity = self.entity.get_entity();
        self.send_bedrock_move(entity, world);
        let tick = self.tick_count.fetch_add(1, Relaxed);
        if tick.is_multiple_of(ITEM_FRAME_MAP_UPDATE_INTERVAL)
            && let Some(frame) = self.entity.cast_any().downcast_ref::<ItemFrameEntity>()
        {
            frame.send_map_data(world);
        }
        let needs_sync = entity.velocity_dirty.swap(false, Ordering::SeqCst);
        // Head yaw stays live every tick, only position/rotation sync is throttled.
        if tick.is_multiple_of(self.update_interval.max(1))
            || needs_sync
            || entity.synched_data.is_dirty()
        {
            let yaw = pack_degrees(entity.yaw.load());
            let pitch = pack_degrees(entity.pitch.load());
            let rot_changed = yaw != entity.last_sent_yaw.load(Relaxed)
                || pitch != entity.last_sent_pitch.load(Relaxed);

            if self.entity.is_passenger() {
                if rot_changed {
                    self.send_move(entity, MoveSync::Rot, yaw, pitch, world);
                    entity.last_sent_yaw.store(yaw, Relaxed);
                    entity.last_sent_pitch.store(pitch, Relaxed);
                }
                entity.last_sent_pos.store(self.entity.tracking_position());
                entity.send_dirty_entity_data();
                self.was_riding.store(true, Relaxed);
            } else if let Some(steps) = self.entity.minecart_lerp_steps() {
                self.send_minecart_steps(entity, steps, tick, rot_changed, world);
                entity.last_sent_yaw.store(yaw, Relaxed);
                entity.last_sent_pitch.store(pitch, Relaxed);
            } else {
                let pos = self.entity.tracking_position();
                let sync = self.pick_move(entity, pos, tick, rot_changed);
                if needs_sync || self.track_deltas || entity.is_fall_flying() {
                    self.send_motion(entity, world, self.entity.projectile_acceleration_power());
                }
                if let Some(sync) = sync {
                    self.send_move(entity, sync, yaw, pitch, world);
                }
                entity.send_dirty_entity_data();
                if let Some(sync) = sync {
                    if sync.sends_position() {
                        entity.last_sent_pos.store(pos);
                    }
                    if sync.sends_rotation() {
                        entity.last_sent_yaw.store(yaw, Relaxed);
                        entity.last_sent_pitch.store(pitch, Relaxed);
                    }
                }
                self.was_riding.store(false, Relaxed);
            }
        }

        // Vanilla `ServerEntity.sendChanges`: after the needsSync block, `syncVelocity`
        // (`hurtMarked`) sends motion to tracking players (and self, for players).
        if entity.sync_velocity.swap(false, Ordering::SeqCst) {
            self.send_motion(entity, world, None);
        }

        // Java `CHeadRot` is per-tick. Bedrock watchers of this entity get head yaw from
        // `send_bedrock_move` (`MoveActorDelta` HAS_HEAD_YAW), not from this packet.
        // Vanilla `Entity.getYHeadRot()` is 0 for non-living entities (only `LivingEntity`
        // has `yHeadRot`), so their byte never changes and no packet is sent.
        let head_yaw = pack_degrees(tracked_head_yaw(self.entity.as_ref()));
        if head_yaw != entity.last_sent_head_yaw.load(Relaxed) {
            self.send_to_tracking_players(&CHeadRot::new(VarInt(self.entity_id), head_yaw), world);
            entity.last_sent_head_yaw.store(head_yaw, Relaxed);
        }
    }

    fn pick_move(
        &self,
        entity: &Entity,
        pos: Vector3<f64>,
        tick: u32,
        rot_changed: bool,
    ) -> Option<MoveSync> {
        let teleport_delay = self.teleport_delay.fetch_add(1, Relaxed) + 1;
        let base = entity.last_sent_pos.load();
        let send_pos = (pos - base).length_squared() >= f64::from(7.629_394_5e-6f32)
            || tick.is_multiple_of(60);
        let delta = match (
            i16::try_from(encode_pos(pos.x) - encode_pos(base.x)),
            i16::try_from(encode_pos(pos.y) - encode_pos(base.y)),
            i16::try_from(encode_pos(pos.z) - encode_pos(base.z)),
        ) {
            (Ok(x), Ok(y), Ok(z)) => Some(Vector3::new(x, y, z)),
            _ => None,
        };
        let on_ground = entity.on_ground.load(Relaxed);
        let is_arrow = [
            &EntityType::ARROW,
            &EntityType::SPECTRAL_ARROW,
            &EntityType::TRIDENT,
        ]
        .contains(&entity.entity_type);

        match delta {
            Some(delta)
                if !entity.requires_precise_position.load(Relaxed)
                    && teleport_delay <= 400
                    && !self.was_riding.load(Relaxed)
                    && self.was_on_ground.load(Relaxed) == on_ground =>
            {
                if (send_pos && rot_changed) || is_arrow {
                    Some(MoveSync::PosRot(delta))
                } else if send_pos {
                    Some(MoveSync::Pos(delta))
                } else if rot_changed {
                    Some(MoveSync::Rot)
                } else {
                    None
                }
            }
            _ => {
                self.was_on_ground.store(on_ground, Relaxed);
                self.teleport_delay.store(0, Relaxed);
                Some(MoveSync::Absolute)
            }
        }
    }

    /// Vanilla `handleMinecartPosRot`: experimental carts move along their track steps.
    fn send_minecart_steps(
        &self,
        entity: &Entity,
        steps: &Mutex<Vec<MinecartStep>>,
        tick: u32,
        rot_changed: bool,
        world: &World,
    ) {
        entity.send_dirty_entity_data();
        let pos = entity.pos.load();
        let steps = std::mem::take(&mut *steps.lock().unwrap_or_else(PoisonError::into_inner));
        let id = VarInt(self.entity_id);
        if steps.is_empty() {
            let velocity = entity.velocity.load();
            // Vanilla never updates `lastSentMovement` here.
            let velocity_changed =
                velocity.squared_distance_to_vec(&entity.last_sent_velocity.load()) > 1.0e-7;
            let pos_changed = (pos - entity.last_sent_pos.load()).length_squared()
                >= f64::from(7.629_394_5e-6f32);
            if pos_changed || tick.is_multiple_of(60) || rot_changed || velocity_changed {
                let step = MinecartStep {
                    position: pos,
                    movement: velocity,
                    yaw: entity.yaw.load(),
                    pitch: entity.pitch.load(),
                    weight: 1.0,
                };
                self.send_to_tracking_players(&CMoveMinecartAlongTrack::new(id, &[step]), world);
            }
        } else {
            self.send_to_tracking_players(&CMoveMinecartAlongTrack::new(id, &steps), world);
        }
        entity.last_sent_pos.store(pos);
    }

    fn send_motion(&self, entity: &Entity, world: &World, projectile_power: Option<f64>) {
        let velocity = entity.velocity.load();
        if entity.velocity_changed_since_sent() {
            entity.last_sent_velocity.store(velocity);
            let motion = CEntityVelocity::new(VarInt(self.entity_id), velocity);
            let bedrock_motion = CSetActorMotion {
                target_runtime_id: VarULong(self.entity_id as u64),
                motion: velocity.to_f32_lossy(),
                tick: VarULong(0),
            };
            if let Some(power) = projectile_power {
                self.send_projectile_motion(&motion, power);
                self.send_to_tracking_players_bedrock(&bedrock_motion, world);
            } else {
                self.send_to_tracking_players_editioned(&motion, &bedrock_motion, world);
            }
        }
    }

    /// Java `ServerEntity.sendChanges` sends motion and acceleration in one bundle.
    fn send_projectile_motion(&self, motion: &CEntityVelocity, power: f64) {
        // Java observers run on the writer, so enqueuing cannot reenter the tracker.
        let viewers = self.seen_by.read().unwrap_or_else(PoisonError::into_inner);
        let mut java_viewers = viewers
            .values()
            .filter_map(|viewer| viewer.player.client.java().map(|client| (viewer, client)))
            .peekable();
        if java_viewers.peek().is_none() || self.entity.get_entity().is_removed() {
            return;
        }
        let power = CProjectilePower::new(VarInt(self.entity_id), power, 0.0, 0.0);
        let (Ok(motion), Ok(power)) = (
            JavaClient::serialize_packet_for_version(motion, CURRENT_MC_VERSION),
            JavaClient::serialize_packet_for_version(&power, CURRENT_MC_VERSION),
        ) else {
            return;
        };
        for (viewer, client) in java_viewers {
            self.enqueue_java_pairing(client, viewer, motion.clone(), Some(power.clone()));
        }
    }

    fn enqueue_java_pairing(
        &self,
        client: &JavaClient,
        viewer: &Arc<TrackingViewer>,
        data: Bytes,
        power: Option<Bytes>,
    ) {
        let viewer = viewer.clone();
        let entity_id = self.entity_id;
        client.enqueue_entity_packets(
            data,
            power,
            move || !viewer.forgotten.load(Ordering::Acquire),
            move |extra| Self::filter_java_pairing_extra(entity_id, extra),
        );
    }

    /// Java only -> Bedrock uses [`Self::send_bedrock_move`].
    fn send_move(&self, entity: &Entity, sync: MoveSync, yaw: u8, pitch: u8, world: &World) {
        let on_ground = entity.on_ground.load(Relaxed);
        let id = VarInt(self.entity_id);
        match sync {
            MoveSync::Pos(delta) => {
                self.send_to_tracking_players(&CUpdateEntityPos::new(id, delta, on_ground), world);
            }
            MoveSync::Rot => {
                self.send_to_tracking_players(
                    &CUpdateEntityRot::new(id, yaw, pitch, on_ground),
                    world,
                );
            }
            MoveSync::PosRot(delta) => self.send_to_tracking_players(
                &CUpdateEntityPosRot::new(id, delta, yaw, pitch, on_ground),
                world,
            ),
            MoveSync::Absolute => {
                let head_yaw = entity.head_yaw.load();
                self.send_to_tracking_players(
                    &CEntityPositionSync::new(
                        id,
                        self.entity.tracking_position(),
                        entity.velocity.load(),
                        entity.yaw.load(),
                        entity.pitch.load(),
                        head_yaw,
                        on_ground,
                    ),
                    world,
                );
                entity
                    .last_sent_head_yaw
                    .store(pack_degrees(head_yaw), Relaxed);
            }
        }
    }

    /// Bedrock -> every tick, only changed fields.
    fn send_bedrock_move(&self, entity: &Entity, world: &World) {
        let pos = self.entity.bedrock_pos();
        let rot = [
            pack_degrees(entity.pitch.load()),
            pack_degrees(entity.yaw.load()),
            pack_degrees(entity.head_yaw.load()),
        ];
        let last_pos = self.bedrock_pos.load();
        let last_rot = self.bedrock_rot.load();

        let mut flags = 0;
        if !self.entity.is_passenger() {
            for (now, last, flag) in [
                (pos.x, last_pos.x, MOVE_ACTOR_DELTA_FLAG_HAS_X),
                (pos.y, last_pos.y, MOVE_ACTOR_DELTA_FLAG_HAS_Y),
                (pos.z, last_pos.z, MOVE_ACTOR_DELTA_FLAG_HAS_Z),
            ] {
                if (now as f32).to_bits() != (last as f32).to_bits() {
                    flags |= flag;
                }
            }
        }
        for (i, flag) in [
            MOVE_ACTOR_DELTA_FLAG_HAS_PITCH,
            MOVE_ACTOR_DELTA_FLAG_HAS_YAW,
            MOVE_ACTOR_DELTA_FLAG_HAS_HEAD_YAW,
        ]
        .into_iter()
        .enumerate()
        {
            if rot[i] != last_rot[i] {
                flags |= flag;
            }
        }
        if flags == 0 {
            return;
        }

        if flags
            & (MOVE_ACTOR_DELTA_FLAG_HAS_X
                | MOVE_ACTOR_DELTA_FLAG_HAS_Y
                | MOVE_ACTOR_DELTA_FLAG_HAS_Z)
            != 0
        {
            self.bedrock_pos.store(pos);
        }
        self.bedrock_rot.store(rot);
        if !self.has_bedrock_watchers() {
            return;
        }
        if entity.on_ground.load(Relaxed) {
            flags |= MOVE_ACTOR_DELTA_FLAG_ON_GROUND;
        }
        self.send_to_tracking_players_bedrock(
            &CMoveActorDelta::new(
                VarULong(self.entity_id as u64),
                flags,
                pos.x as f32,
                pos.y as f32,
                pos.z as f32,
                rot[0],
                rot[1],
                rot[2],
            ),
            world,
        );
    }

    fn collect_indirect_passengers(
        entity: &Arc<dyn EntityBase>,
        result: &mut Vec<Arc<dyn EntityBase>>,
    ) {
        if let Ok(passengers) = entity.get_entity().passengers.try_lock() {
            for passenger in passengers.iter() {
                result.push(passenger.clone());
                Self::collect_indirect_passengers(passenger, result);
            }
        }
    }

    #[must_use]
    pub fn get_effective_range(&self) -> u32 {
        let mut effective_range = self.tracking_range;
        let mut passengers = Vec::new();
        Self::collect_indirect_passengers(&self.entity, &mut passengers);
        for passenger in passengers {
            let passenger_range = passenger.get_entity().entity_type.client_tracking_range;
            if passenger_range > effective_range {
                effective_range = passenger_range;
            }
        }
        effective_range
    }

    pub(crate) fn for_each_viewer_and_self(&self, mut send: impl FnMut(&Player)) {
        for viewer in self
            .seen_by
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
        {
            send(&viewer.player);
        }
        if let Some(player) = self.entity.get_player() {
            send(player);
        }
    }

    pub(crate) fn entity(&self) -> &Entity {
        self.entity.get_entity()
    }

    fn broadcast_to_player(&self, player: &Player) -> bool {
        if !player.can_see_entity(self.entity.get_entity()) {
            return false;
        }
        let target = self
            .entity
            .get_player()
            .map(|t| (t.gameprofile.id, t.gamemode.load()));
        entity_visible_to(
            player.gamemode.load(),
            target,
            self.entity.get_entity().entity_uuid,
            |id| player.can_see(id),
        )
    }

    pub fn update_player(&self, player: &Arc<Player>, _world: &World) {
        if player.get_entity().entity_id == self.entity_id {
            return;
        }
        let entity_chunk = self.entity.get_entity().chunk_pos.load();
        if !player
            .watched_section
            .load()
            .is_within_distance(entity_chunk.x, entity_chunk.y)
        {
            self.remove_player(player);
            return;
        }
        let player_pos = player.get_entity().pos.load();
        let player_vd = get_view_distance(player).get() as i32;
        let entity_pos = self.entity.get_entity().pos.load();
        self.update_player_in_view(
            player,
            player_pos,
            player_vd,
            entity_chunk,
            entity_pos,
            self.get_effective_range(),
            true,
        );
    }

    #[expect(clippy::too_many_arguments)]
    fn update_player_in_view(
        &self,
        player: &Arc<Player>,
        player_pos: Vector3<f64>,
        player_vd: i32,
        entity_chunk: Vector2<i32>,
        entity_pos: Vector3<f64>,
        effective_range: u32,
        chunk_changed: bool,
    ) {
        if self.is_removed() {
            // `broadcast_removed` already despawned it for every viewer.
            return;
        }
        let dx = player_pos.x - entity_pos.x;
        let dz = player_pos.z - entity_pos.z;
        let dist_sq = dx.mul_add(dx, dz * dz);

        let visible_range_blocks = f64::from((effective_range as i32).min(player_vd) * 16);
        let range_sq = visible_range_blocks * visible_range_blocks;

        if dist_sq <= range_sq && self.broadcast_to_player(player) {
            if !chunk_changed
                && self
                    .seen_by
                    .read()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .contains_key(&player.gameprofile.id)
            {
                return;
            }
            // Vanilla `isChunkTracked`: never spawn before the chunk packet.
            if player
                .chunk_sender
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .is_chunk_ready(&entity_chunk)
            {
                if chunk_changed
                    && self
                        .seen_by
                        .read()
                        .unwrap_or_else(std::sync::PoisonError::into_inner)
                        .contains_key(&player.gameprofile.id)
                {
                    return;
                }
                self.add_pairing(player);
                return;
            }
        }
        self.remove_player(player);
    }

    pub fn update_players(&self, players: &[Arc<Player>], _world: &World) {
        if players.is_empty() {
            return;
        }
        let entity_chunk = self.entity.get_entity().chunk_pos.load();
        let mut lazy_state: Option<(Vector3<f64>, u32)> = None;
        for player in players {
            let player_entity = player.get_entity();
            if player_entity.entity_id == self.entity_id {
                continue;
            }
            if !player
                .watched_section
                .load()
                .is_within_distance(entity_chunk.x, entity_chunk.y)
            {
                self.remove_player(player);
                continue;
            }
            let (entity_pos, effective_range) = *lazy_state.get_or_insert_with(|| {
                (
                    self.entity.get_entity().pos.load(),
                    self.get_effective_range(),
                )
            });
            let player_pos = player_entity.pos.load();
            let player_vd = get_view_distance(player).get() as i32;
            self.update_player_in_view(
                player,
                player_pos,
                player_vd,
                entity_chunk,
                entity_pos,
                effective_range,
                true,
            );
        }
    }

    pub(crate) fn update_players_from_snapshots(
        &self,
        snapshots: &[PlayerViewSnapshot<'_>],
        chunk_changed: bool,
    ) {
        if snapshots.is_empty() {
            return;
        }
        let entity_chunk = self.entity.get_entity().chunk_pos.load();
        let mut lazy_state: Option<(Vector3<f64>, u32)> = None;
        for snap in snapshots {
            if snap.entity_id == self.entity_id {
                continue;
            }
            if !snap
                .watched
                .is_within_distance(entity_chunk.x, entity_chunk.y)
            {
                self.remove_player(snap.player);
                continue;
            }
            let (entity_pos, effective_range) = *lazy_state.get_or_insert_with(|| {
                (
                    self.entity.get_entity().pos.load(),
                    self.get_effective_range(),
                )
            });
            self.update_player_in_view(
                snap.player,
                snap.pos,
                snap.view_distance,
                entity_chunk,
                entity_pos,
                effective_range,
                chunk_changed,
            );
        }
    }

    pub fn add_pairing(&self, player: &Arc<Player>) {
        if let Some(viewer) = self.insert_viewer(player) {
            self.send_pairing(&viewer);
        }
    }

    #[allow(clippy::too_many_lines)]
    fn send_pairing(&self, viewer: &Arc<TrackingViewer>) {
        let player = &viewer.player;
        let lock_if_current = || self.lock_current_viewer(viewer);
        let filter_stale = |extra: Bytes| (!self.is_bedrock_pairing_actor(&extra)).then_some(extra);
        let mut enqueue = |data: Bytes| match player.client.as_ref() {
            ClientPlatform::Java(client) => {
                if let Some(_guard) = lock_if_current() {
                    self.enqueue_java_pairing(client, viewer, data, None);
                }
            }
            ClientPlatform::Bedrock(client) => {
                if lock_if_current().is_some() {
                    let spawn = self.entity.get_entity().entity_type == &EntityType::WARDEN
                        && self.is_bedrock_actor_spawn(&data);
                    let queued = client.try_enqueue_with_replacement(
                        data,
                        lock_if_current,
                        |extra| spawn && self.is_bedrock_actor_spawn(extra),
                        filter_stale,
                    );
                    if spawn && queued {
                        viewer.bedrock_spawn_queued.store(true, Ordering::Release);
                    }
                }
            }
            ClientPlatform::SimulatedPlayer(_) => {}
        };
        match player.client.as_ref() {
            ClientPlatform::Java(client) => {
                self.entity.send_java_spawn_packets(client, &mut enqueue);
            }
            ClientPlatform::Bedrock(client) => {
                let target_player = self.entity.get_player();
                let entries = &client.temporary_list_entries;
                let mut owner = None;
                self.entity.send_bedrock_spawn_packets(client, &mut |data| {
                    let Some(target) = target_player else {
                        return enqueue(data);
                    };
                    let uuid = target.gameprofile.id;
                    if Self::player_list_entry(&data, uuid, CPlayerList::ACTION_ADD) {
                        // Only an accepted ADD transfers cleanup to a newer pairing.
                        let mut pending = None;
                        if lock_if_current().is_some()
                            && client.try_enqueue_with_replacement(
                                data,
                                || {
                                    let viewer = lock_if_current()?;
                                    pending = Some(
                                        entries.lock().unwrap_or_else(PoisonError::into_inner),
                                    );
                                    Some(viewer)
                                },
                                |extra| {
                                    // Legacy player-list packet IDs belong to the translator.
                                    !client.is_current_protocol()
                                        || Self::player_list_entry(
                                            extra,
                                            uuid,
                                            CPlayerList::ACTION_ADD,
                                        )
                                },
                                |extra| {
                                    Self::without_list_entry(extra, uuid, CPlayerList::ACTION_ADD)
                                        .and_then(filter_stale)
                                },
                            )
                            && let Some(mut pending) = pending
                        {
                            let token = Arc::new(());
                            owner = Some(Arc::downgrade(&token));
                            pending.insert(uuid, token);
                        }
                    } else if Self::player_list_entry(&data, uuid, CPlayerList::ACTION_REMOVE) {
                        if let Some(token) = owner.as_ref() {
                            client.enqueue_list_cleanup(data, |protocol, extras| {
                                self.validate_list_cleanup(
                                    viewer, target, token, entries, protocol, extras,
                                )
                            });
                        }
                    } else {
                        enqueue(data);
                    }
                });
                if let (Some(target), Some(token)) = (target_player, owner) {
                    let mut pending = entries.lock().unwrap_or_else(PoisonError::into_inner);
                    if token.strong_count() != 0 {
                        pending.remove(&target.gameprofile.id);
                    }
                }
            }
            ClientPlatform::SimulatedPlayer(_) => {}
        }
        if lock_if_current().is_none() {
            return;
        }
        player.try_restore_vehicle(&self.entity);

        if let Some(target_player) = self.entity.get_player() {
            let skin_parts = target_player.config.load().skin_parts;
            let target_entity = target_player.get_entity();
            let target_id = target_entity.entity_id;

            if let ClientPlatform::Java(client) = player.client.as_ref() {
                let version = CURRENT_MC_VERSION;
                let mut buf = Vec::new();
                for meta in [
                    Metadata::new(
                        pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMISATION,
                        skin_parts,
                    ),
                    Metadata::new(
                        pumpkin_data::tracked_data::player::PLAYER_MODE_CUSTOMIZATION_ID,
                        skin_parts,
                    ),
                ] {
                    let _ = meta.write(&mut buf, &version);
                }
                buf.put_u8(255);
                let meta_packet = CSetEntityMetadata::new(target_id.into(), buf.into());
                if let Ok(packet_data) =
                    JavaClient::serialize_packet_for_version(&meta_packet, version)
                {
                    enqueue(packet_data);
                }

                let head_yaw = target_entity.head_yaw.load();
                // TODO: use `pumpkin_util::math::pack_degrees`.
                let head_rot_packet = CHeadRot::new(
                    target_id.into(),
                    (head_yaw * 256.0 / 360.0).rem_euclid(256.0) as u8,
                );
                if let Ok(data) = client.serialize_packet(&head_rot_packet) {
                    enqueue(data);
                }
            }
        } else if self.entity.get_living_entity().is_some()
            && let ClientPlatform::Java(client) = player.client.as_ref()
        {
            let head_yaw = self.entity.get_entity().head_yaw.load();
            // TODO: use `pumpkin_util::math::pack_degrees`.
            let head_rot_packet = CHeadRot::new(
                self.entity_id.into(),
                (head_yaw * 256.0 / 360.0).rem_euclid(256.0) as u8,
            );
            if let Ok(data) = client.serialize_packet(&head_rot_packet) {
                enqueue(data);
            }
        }

        let vel = self.entity.get_entity().velocity.load();
        if vel.length_squared() > 1e-4 {
            match player.client.as_ref() {
                ClientPlatform::Java(client) => {
                    let motion = CEntityVelocity::new(self.entity_id.into(), vel);
                    if let Ok(data) = client.serialize_packet(&motion) {
                        enqueue(data);
                    }
                }
                ClientPlatform::Bedrock(client) => {
                    let motion =
                        pumpkin_protocol::bedrock::client::set_actor_motion::CSetActorMotion {
                            target_runtime_id: (self.entity_id as u64).into(),
                            motion: vel.to_f32_lossy(),
                            tick: 0u64.into(),
                        };
                    if let Ok(data) = client.serialize_packet(&motion) {
                        enqueue(data);
                    }
                }
                ClientPlatform::SimulatedPlayer(_) => {}
            }
        }

        if player.client.java().is_some() {
            let version = CURRENT_MC_VERSION;
            if let Some(non_default) = self
                .entity
                .get_entity()
                .synched_data
                .get_non_default_values_for_version(&version)
            {
                let packet = CSetEntityMetadata::new(self.entity_id.into(), non_default);
                if let Ok(packet_data) = JavaClient::serialize_packet_for_version(&packet, version)
                {
                    enqueue(packet_data);
                }
            }
        }

        if let Some(living) = self.entity.get_living_entity() {
            // Vanilla `ServerEntity.sendPairingData`: after the metadata, before the equipment.
            if let ClientPlatform::Java(client) = player.client.as_ref() {
                let properties = syncable_properties(living);
                if !properties.is_empty() {
                    let packet = CUpdateAttributes::new(self.entity_id.into(), properties);
                    if let Ok(data) = client.serialize_packet(&packet) {
                        enqueue(data);
                    }
                }
            }

            match player.client.as_ref() {
                ClientPlatform::Java(client) => {
                    // Acquire the viewer before equipment or effects on both platforms.
                    let Some(_viewer) = lock_if_current() else {
                        return;
                    };
                    // Vanilla `ServerEntity.sendPairingData` sends every slot. A player's main hand
                    // is in its inventory, not in `entity_equipment`.
                    let holder = self.entity.get_player();
                    // Locked before the hand is read: `Player::detect_equipment_updates` takes this
                    // lock between its own read of the hand and its broadcast, so a newer hand
                    // cannot be told before this one.
                    let gear = living.entity_equipment.try_lock();
                    let held_item = holder.and_then(|holder| holder.inventory.try_held_item());
                    if holder.is_some() && (held_item.is_none() || gear.is_err()) {
                        living.equipment_resync.store(true, Ordering::Release);
                    }
                    if let Ok(gear) = gear {
                        let equipment: Vec<_> = held_item
                            .iter()
                            .map(|stack| (&EquipmentSlot::MAIN_HAND, stack))
                            .chain(gear.equipment.iter().filter(|(slot, _)| {
                                holder.is_none() || **slot != EquipmentSlot::MAIN_HAND
                            }))
                            .filter(|(_, stack)| !stack.is_empty())
                            .map(|(slot, stack)| {
                                (
                                    slot.discriminant(),
                                    ItemStackSerializer::from(stack.clone()),
                                )
                            })
                            .collect();
                        if !equipment.is_empty()
                            && let Ok(data) = client.serialize_packet(&CSetEquipment::new(
                                self.entity_id.into(),
                                equipment,
                            ))
                        {
                            self.enqueue_java_pairing(client, viewer, data, None);
                        }
                    }
                    if let Ok(effects) = living.active_effects.try_lock() {
                        for effect in effects.values() {
                            let (packet, _) = crate::entity::effect::effect_update_packets(
                                self.entity_id,
                                effect,
                                false,
                                pumpkin_protocol::bedrock::client::CMobEffect::EVENT_ADD,
                            );
                            if let Ok(data) = client.serialize_packet(&packet) {
                                self.enqueue_java_pairing(client, viewer, data, None);
                            }
                        }
                    }
                }
                ClientPlatform::Bedrock(client) => {
                    self.send_bedrock_equipment(viewer, client, living);
                    self.send_bedrock_effects(viewer, client, living);
                }
                ClientPlatform::SimulatedPlayer(_) => {}
            }
        }

        let entity = self.entity.get_entity();
        if let Some(holder) = entity.get_leash_holder()
            && holder.get_entity().hidden_by_default.load(Relaxed)
            && viewer.player.can_see_entity(holder.get_entity())
            && let ClientPlatform::Java(client) = viewer.player.client.as_ref()
            && let Ok(data) =
                client.serialize_packet(&pumpkin_protocol::java::client::play::CSetEntityLink::new(
                    entity.entity_id,
                    holder.get_entity().entity_id,
                    true,
                ))
        {
            self.enqueue_java_pairing(client, viewer, data, None);
        }
        self.send_pairing_passengers(viewer, entity);
        let vehicle = entity
            .vehicle
            .try_lock()
            .ok()
            .and_then(|v| v.as_ref()?.upgrade());
        if let Some(vehicle) = vehicle {
            self.send_pairing_passengers(viewer, vehicle.get_entity());
        }
    }

    fn rider_role(mut ids: impl Iterator<Item = i32>, rider: i64) -> Option<u8> {
        ids.position(|id| i64::from(id) == rider)
            .map(|index| if index == 0 { 1 } else { 2 })
    }

    // A dismount only unlinks the departing rider. Reobserve one changed role,
    // after any independent extras from the stale attempt. Never retry cancellation.
    fn send_rider_role(role: u8, mut send: impl FnMut(u8) -> Option<(u8, bool)>) {
        if let Some((current, true)) = send(role)
            && current != role
        {
            let _ = send(current);
        }
    }

    fn send_pairing_passengers(&self, viewer: &Arc<TrackingViewer>, vehicle: &Entity) {
        use pumpkin_protocol::bedrock::client::CSetActorLink;
        let rider_side = vehicle.entity_id != self.entity_id;
        match viewer.player.client.as_ref() {
            ClientPlatform::Java(client) => {
                // Java observers run on the writer. Order this snapshot before any dismount.
                let Some(_guard) = self.lock_current_viewer(viewer) else {
                    return;
                };
                let Ok(passengers) = vehicle.passengers.try_lock() else {
                    return;
                };
                if !viewer.player.can_see_entity(vehicle) {
                    return;
                }
                let ids: Vec<_> = passengers
                    .iter()
                    .filter(|p| viewer.player.can_see_entity(p.get_entity()))
                    .map(|p| VarInt(p.get_entity().entity_id))
                    .collect();
                if !ids.is_empty()
                    && (!rider_side || ids.contains(&VarInt(self.entity_id)))
                    && let Ok(data) = client
                        .serialize_packet(&CSetPassengers::new(VarInt(vehicle.entity_id), &ids))
                {
                    self.enqueue_java_pairing(client, viewer, data, None);
                }
            }
            ClientPlatform::Bedrock(client) => {
                if !viewer.player.can_see_entity(vehicle) {
                    return;
                }
                for link in vehicle.bedrock_actor_links(Some(&viewer.player)) {
                    let rider = link.rider_unique_id.0;
                    if rider_side && rider != i64::from(self.entity_id) {
                        continue;
                    }
                    let mut packet = CSetActorLink { link };
                    Self::send_rider_role(packet.link.link_type, |role| {
                        packet.link.link_type = role;
                        let data = client.serialize_packet(&packet).ok()?;
                        let mut observed = None;
                        self.enqueue_bedrock_update(
                            viewer,
                            client,
                            data,
                            &vehicle.passengers,
                            |passengers, primary| {
                                let accepted = primary.is_some();
                                let ids = passengers.iter().map(|p| p.get_entity().entity_id);
                                observed =
                                    Self::rider_role(ids, rider).map(|current| (current, accepted));
                                if observed.is_some_and(|(current, _)| current == role) {
                                    return None;
                                }
                                // An accepted primary gets a retry. A cancelled one may
                                // already have a replacement for the new seat.
                                Some(BedrockUpdate::Link {
                                    vehicle: i64::from(vehicle.entity_id),
                                    rider,
                                    replacement_role: observed.and_then(|(current, accepted)| {
                                        (!accepted).then_some(current)
                                    }),
                                })
                            },
                        );
                        observed
                    });
                }
            }
            ClientPlatform::SimulatedPlayer(_) => {}
        }
    }

    fn validate_list_cleanup<'a>(
        &'a self,
        viewer: &'a Arc<TrackingViewer>,
        target: &'a Player,
        owner: &std::sync::Weak<()>,
        entries: &'a crate::net::bedrock::TemporaryListEntries,
        current_protocol: bool,
        extras: &mut Vec<Bytes>,
    ) -> (bool, impl Sized + use<'a>) {
        let tracking = self.lock_current_viewer(viewer);
        let visibility = target
            .tab_list_visibility
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let entries = entries.lock().unwrap_or_else(PoisonError::into_inner);
        let remove = !target.tab_list_listed.load(Relaxed) && owner.strong_count() != 0;
        // A temporary list entry can outlive tracking, but its actor extras cannot.
        if current_protocol {
            extras.retain_mut(|extra| {
                if tracking.is_none() && self.is_bedrock_pairing_actor(extra) {
                    return false;
                }
                if !remove {
                    let Some(filtered) = Self::without_list_entry(
                        std::mem::take(extra),
                        target.gameprofile.id,
                        CPlayerList::ACTION_REMOVE,
                    ) else {
                        return false;
                    };
                    *extra = filtered;
                }
                true
            });
        } else if !remove || tracking.is_none() {
            extras.clear();
        }
        (remove, (tracking, visibility, entries))
    }

    fn player_list_entries(mut payload: &[u8]) -> Option<impl Iterator<Item = (u8, Uuid, &[u8])>> {
        if VarUInt::read(&mut payload).ok()?.0 as i32 != CPlayerList::PACKET_ID {
            return None;
        }
        let count = VarUInt::read(&mut payload).ok()?.0;
        Some((0..count).map_while(move |_| {
            let start = payload;
            let (action, uuid) = CPlayerList::read_entry_key(&mut payload)?;
            Some((action, uuid, &start[..start.len() - payload.len()]))
        }))
    }

    fn player_list_entry(payload: &[u8], uuid: Uuid, action: u8) -> bool {
        Self::player_list_entries(payload)
            .is_some_and(|mut entries| entries.any(|(kind, id, _)| kind == action && id == uuid))
    }

    pub(super) fn without_list_entry(data: Bytes, uuid: Uuid, action: u8) -> Option<Bytes> {
        if !Self::player_list_entry(&data, uuid, action) {
            return Some(data);
        }
        let mut kept = Vec::new();
        let mut count = 0;
        for (kind, id, entry) in Self::player_list_entries(&data)? {
            if kind != action || id != uuid {
                kept.extend_from_slice(entry);
                count += 1;
            }
        }
        if count == 0 {
            return None;
        }
        let mut packet = Vec::new();
        VarUInt(CPlayerList::PACKET_ID as u32)
            .write(&mut packet)
            .ok()?;
        VarUInt(count).write(&mut packet).ok()?;
        packet.extend(kept);
        Some(packet.into())
    }

    fn enqueue_bedrock_update<T>(
        &self,
        viewer: &Arc<TrackingViewer>,
        client: &crate::net::bedrock::BedrockClient,
        data: Bytes,
        state: &Mutex<T>,
        stale_update: impl FnOnce(&T, Option<&mut Bytes>) -> Option<BedrockUpdate>,
    ) {
        if self.lock_current_viewer(viewer).is_none() {
            return;
        }
        // A state owner can broadcast to viewers. Wait for it outside the viewer lock.
        let current = OnceCell::new();
        client.try_enqueue_packet_data_filtering(
            data,
            |primary| loop {
                let viewer_guard = self.lock_current_viewer(viewer)?;
                let state_guard = match state.try_lock() {
                    Ok(guard) => guard,
                    Err(std::sync::TryLockError::Poisoned(err)) => err.into_inner(),
                    Err(std::sync::TryLockError::WouldBlock) => {
                        drop(viewer_guard);
                        drop(state.lock().unwrap_or_else(PoisonError::into_inner));
                        continue;
                    }
                };
                let stale = stale_update(&state_guard, primary);
                // Keep both guards through filtering and enqueue of replacement packets.
                current.get_or_init(|| (viewer_guard, state_guard, stale));
                return stale.is_none().then_some(());
            },
            |extra| {
                let stale = if let Some((_, _, Some(update))) = current.get() {
                    update.overlaps(self.entity_id, &extra)
                } else {
                    self.is_bedrock_pairing_actor(&extra)
                };
                (!stale).then_some(extra)
            },
        );
    }

    fn send_bedrock_equipment(
        &self,
        viewer: &Arc<TrackingViewer>,
        client: &crate::net::bedrock::BedrockClient,
        living: &crate::entity::living::LivingEntity,
    ) {
        use pumpkin_data::item_stack::ItemStack;
        // A player's main hand is in its inventory, not in `entity_equipment` (see `send_pairing`).
        let holder = self.entity.get_player();
        let guard = living.entity_equipment.try_lock();
        let held_item = holder.and_then(|holder| holder.inventory.try_held_item());
        if holder.is_some() && (held_item.is_none() || guard.is_err()) {
            living.equipment_resync.store(true, Ordering::Release);
        }
        let Ok(guard) = guard else {
            return;
        };
        let gear = guard.clone();
        drop(guard);
        let send = |data, update, slots: &[EquipmentSlot]| {
            self.enqueue_bedrock_update(
                viewer,
                client,
                data,
                &living.entity_equipment,
                |current, _| {
                    slots
                        .iter()
                        .any(|slot| {
                            let old = gear.equipment.get(slot).unwrap_or(ItemStack::EMPTY);
                            let new = current.equipment.get(slot).unwrap_or(ItemStack::EMPTY);
                            old.uid != new.uid || !old.are_equal(new)
                        })
                        .then_some(update)
                },
            );
        };
        for (slot, container_id) in [
            (EquipmentSlot::MAIN_HAND, 0),
            (EquipmentSlot::OFF_HAND, 119),
        ] {
            let in_inventory = holder.is_some() && slot == EquipmentSlot::MAIN_HAND;
            let stack = if in_inventory {
                held_item.as_ref()
            } else {
                gear.equipment.get(&slot)
            }
            .unwrap_or(ItemStack::EMPTY);
            if !stack.is_empty()
                && let Ok(data) =
                    client.serialize_packet(&living.bedrock_hand_packet(stack, container_id))
            {
                // The staleness check reads `entity_equipment`, which has no player main hand:
                // `Player::detect_equipment_updates` corrects that one on the next tick.
                let checked: &[EquipmentSlot] = if in_inventory { &[] } else { &[slot] };
                send(data, BedrockUpdate::Hand(container_id), checked);
            }
        }
        let armor = [
            EquipmentSlot::HEAD,
            EquipmentSlot::CHEST,
            EquipmentSlot::LEGS,
            EquipmentSlot::FEET,
            EquipmentSlot::BODY,
        ];
        if armor.iter().any(|slot| {
            gear.equipment
                .get(slot)
                .is_some_and(|stack| !stack.is_empty())
        }) && let Ok(data) =
            client.serialize_packet(&living.bedrock_armor_from_equipment(&gear, &[]))
        {
            send(data, BedrockUpdate::Armor, &armor);
        }
    }

    fn send_bedrock_effects(
        &self,
        viewer: &Arc<TrackingViewer>,
        client: &crate::net::bedrock::BedrockClient,
        living: &crate::entity::living::LivingEntity,
    ) {
        use pumpkin_protocol::bedrock::client::CMobEffect;
        for (effect, identity) in living.bedrock_pairing_effects() {
            let (_, packet) = crate::entity::effect::effect_update_packets(
                self.entity_id,
                &effect,
                false,
                CMobEffect::EVENT_ADD,
            );
            if let Ok(data) = client.serialize_packet(&packet) {
                self.enqueue_bedrock_update(
                    viewer,
                    client,
                    data,
                    &living.active_effects,
                    |active, primary| {
                        let stale = Some(BedrockUpdate::Effect(packet.effect_id.0));
                        let Some(current) = active.get(effect.effect_type) else {
                            return stale;
                        };
                        if identity.strong_count() == 0 {
                            return stale;
                        }
                        // Ordinary ticking preserves identity but shortens the remaining duration.
                        if current.duration != effect.duration
                            && client.is_current_protocol()
                            && let Some(data) = primary
                        {
                            let mut refreshed = packet;
                            refreshed.effect_duration_ticks = VarInt(current.duration);
                            let Ok(bytes) = client.serialize_packet(&refreshed) else {
                                return stale;
                            };
                            *data = bytes;
                        }
                        None
                    },
                );
            }
        }
    }

    fn java_pairing_actor(mut payload: &[u8]) -> Option<i32> {
        use pumpkin_protocol::java::client::play::{
            CRemoveMobEffect, CSpawnEntity, CTeleportEntity, CUpdateMobEffect,
        };

        let id = payload.get_var_int().ok()?.0;
        if [
            CSpawnEntity::to_id(CURRENT_MC_VERSION),
            CUpdateEntityPos::to_id(CURRENT_MC_VERSION),
            CUpdateEntityPosRot::to_id(CURRENT_MC_VERSION),
            CUpdateEntityRot::to_id(CURRENT_MC_VERSION),
            CEntityPositionSync::to_id(CURRENT_MC_VERSION),
            CTeleportEntity::to_id(CURRENT_MC_VERSION),
            CMoveMinecartAlongTrack::to_id(CURRENT_MC_VERSION),
            CSetEntityMetadata::to_id(CURRENT_MC_VERSION),
            CHeadRot::to_id(CURRENT_MC_VERSION),
            CEntityVelocity::to_id(CURRENT_MC_VERSION),
            CProjectilePower::to_id(CURRENT_MC_VERSION),
            CUpdateMobEffect::to_id(CURRENT_MC_VERSION),
            CRemoveMobEffect::to_id(CURRENT_MC_VERSION),
            CSetEquipment::to_id(CURRENT_MC_VERSION),
            CUpdateAttributes::to_id(CURRENT_MC_VERSION),
        ]
        .contains(&id)
        {
            Some(payload.get_var_int().ok()?.0)
        } else {
            None
        }
    }

    fn java_link_update_overlaps(entity_id: i32, mut payload: &[u8]) -> bool {
        use pumpkin_protocol::{ServerPacket, java::client::play::CSetEntityLink};

        let Ok(packet_id) = payload.get_var_int() else {
            return false;
        };
        if packet_id.0 == CSetEntityLink::to_id(CURRENT_MC_VERSION) {
            return CSetEntityLink::read(&mut payload, &CURRENT_MC_VERSION).is_ok_and(|link| {
                link.holding_entity_id == entity_id || link.attached_entity_id == entity_id
            });
        }
        if packet_id.0 != CSetPassengers::to_id(CURRENT_MC_VERSION) {
            return false;
        }
        if payload.get_var_int().is_ok_and(|id| id.0 == entity_id) {
            return true;
        }
        payload.get_var_int().is_ok_and(|count| {
            (0..count.0)
                .map_while(|_| payload.get_var_int().ok())
                .any(|id| id.0 == entity_id)
        })
    }

    fn filter_java_pairing_extra(entity_id: i32, data: Bytes) -> Option<Bytes> {
        (Self::java_pairing_actor(&data) != Some(entity_id)
            && !Self::java_link_update_overlaps(entity_id, &data))
        .then_some(data)
        .and_then(|data| Self::without_java_removal(data, entity_id))
    }

    fn without_java_removal(data: Bytes, entity_id: i32) -> Option<Bytes> {
        let mut payload = data.as_ref();
        if !payload
            .get_var_int()
            .is_ok_and(|id| id.0 == CRemoveEntities::to_id(CURRENT_MC_VERSION))
        {
            return Some(data);
        }
        let count = payload.get_var_int().ok()?.0;
        let mut ids = Vec::new();
        for _ in 0..count {
            let id = payload.get_var_int().ok()?;
            if id.0 != entity_id {
                ids.push(id);
            }
        }
        if ids.is_empty() {
            None
        } else if ids.len() == count as usize {
            Some(data)
        } else {
            JavaClient::serialize_packet_for_version(
                &CRemoveEntities::new(&ids),
                CURRENT_MC_VERSION,
            )
            .ok()
        }
    }

    // A cancelled AddActor may be replaced by an observer. Neither motion
    // nor a spawn for another actor makes this viewer ready for metadata.
    fn is_bedrock_actor_spawn(&self, mut payload: &[u8]) -> bool {
        use pumpkin_protocol::bedrock::client::CAddActor;

        VarUInt::read(&mut payload).is_ok_and(|id| id.0 as i32 == CAddActor::PACKET_ID)
            && VarLong::read(&mut payload).is_ok_and(|id| id.0 == i64::from(self.entity_id))
            && VarULong::read(&mut payload).is_ok_and(|id| id.0 == self.entity_id as u64)
    }

    fn is_bedrock_pairing_actor(&self, mut payload: &[u8]) -> bool {
        use pumpkin_protocol::bedrock::client::{
            CAddActor, CAddItemActor, CAddPlayer, CMobEffect,
            mob_armor_equipment::CMobArmorEquipment, mob_equipment::CMobEquipment,
        };
        let Ok(id) = VarUInt::read(&mut payload) else {
            return false;
        };
        let id = id.0 as i32;
        if id == pumpkin_protocol::bedrock::client::CSetActorLink::PACKET_ID {
            let actor = i64::from(self.entity_id);
            return (0..2).any(|_| VarLong::read(&mut payload).is_ok_and(|id| id.0 == actor));
        }
        if id == CRemoveActor::PACKET_ID {
            return VarLong::read(&mut payload).is_ok_and(|id| id.0 == i64::from(self.entity_id));
        }
        if id == CAddPlayer::PACKET_ID {
            return self.entity.get_player().is_some_and(|player| {
                Uuid::read(&mut payload).is_ok_and(|uuid| uuid == player.gameprofile.id)
            });
        }
        if id == CAddActor::PACKET_ID || id == CAddItemActor::PACKET_ID {
            return VarLong::read(&mut payload).is_ok_and(|id| id.0 == i64::from(self.entity_id));
        }
        if id == CVibrationSignal::PACKET_ID {
            return CVibrationSignal::actor_target(payload) == Some(i64::from(self.entity_id));
        }
        if id == pumpkin_protocol::bedrock::server::actor_event::SActorEvent::PACKET_ID {
            return self.entity.get_entity().entity_type == &EntityType::WARDEN
                && VarULong::read(&mut payload).is_ok_and(|id| id.0 == self.entity_id as u64);
        }
        [
            CMoveActorDelta::PACKET_ID,
            CSetActorMotion::PACKET_ID,
            CSetActorData::PACKET_ID,
            CMobEffect::PACKET_ID,
            CMobEquipment::PACKET_ID,
            CMobArmorEquipment::PACKET_ID,
        ]
        .contains(&id)
            && VarULong::read(&mut payload).is_ok_and(|id| id.0 == self.entity_id as u64)
    }

    fn lock_pairing_transitions(&self) -> std::sync::MutexGuard<'_, ()> {
        self.entity
            .get_entity()
            .tracking_pairing_lock
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    // Called under the transition lock. Java events run later on the writer.
    fn begin_removal(&self, player: &Player, java_data: &OnceCell<Option<Bytes>>) -> bool {
        match player.client.as_ref() {
            ClientPlatform::Java(client) => {
                if let Some(data) = java_data.get_or_init(|| {
                    client
                        .serialize_packet(&CRemoveEntities::new(&[self.entity_id.into()]))
                        .ok()
                }) {
                    client.try_enqueue_packet(data.clone());
                }
                false
            }
            ClientPlatform::Bedrock(client) => {
                client.pending_actor_removals().insert(self.entity_id)
            }
            ClientPlatform::SimulatedPlayer(_) => false,
        }
    }

    fn finish_bedrock_removal(&self, player: &Player, world: &World) {
        let Some(client) = player.client.bedrock() else {
            return;
        };
        // A synchronous observer may re-pair this viewer, even on a replacement tracker.
        client.try_enqueue_client_packet(&CRemoveActor::new(VarLong(i64::from(self.entity_id))));
        let transition = self.lock_pairing_transitions();
        client.pending_actor_removals().remove(&self.entity_id);
        let current = world.entity_tracker.get_tracked_entity(self.entity_id);
        let tracker = current.as_deref().unwrap_or(self);
        let viewer = tracker
            .seen_by
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&player.gameprofile.id)
            .cloned();
        drop(transition);
        if let Some(viewer) = viewer
            && std::ptr::eq(viewer.player.as_ref(), player)
        {
            tracker.send_pairing(&viewer);
        }
    }

    pub fn broadcast_removed(&self, world: &World) {
        let transition = self.lock_pairing_transitions();
        let mut viewers = {
            let mut viewers = self.seen_by.write().unwrap_or_else(PoisonError::into_inner);
            self.retired.store(true, Relaxed);
            self.bedrock_watchers.store(0, Relaxed);
            std::mem::take(&mut *viewers)
        };
        let java_data = OnceCell::new();
        viewers.retain(|_, viewer| self.begin_removal(&viewer.player, &java_data));
        drop(transition);
        for viewer in viewers.values() {
            self.finish_bedrock_removal(&viewer.player, world);
        }
    }

    /// Vanilla `TrackedEntity.removePlayer`: despawn on the client, only if it was paired.
    pub fn remove_player(&self, player: &Player) {
        let transition = self.lock_pairing_transitions();
        if self.remove_viewer(player, false) && self.begin_removal(player, &OnceCell::new()) {
            drop(transition);
            self.finish_bedrock_removal(player, &self.entity.get_entity().world.load());
        }
    }

    /// Only a client-side reset invalidates queued spawns. An ordered removal must
    /// preserve the spawn for any intervening entity events.
    pub fn forget_player(&self, player: &Player) {
        self.remove_viewer(player, true);
    }

    fn remove_viewer(&self, player: &Player, forget: bool) -> bool {
        use std::collections::hash_map::Entry;

        let mut viewers = self.seen_by.write().unwrap_or_else(PoisonError::into_inner);
        if let Entry::Occupied(entry) = viewers.entry(player.gameprofile.id)
            && std::ptr::eq(entry.get().player.as_ref(), player)
        {
            if player.client.bedrock().is_some() {
                self.bedrock_watchers.fetch_sub(1, Relaxed);
            }
            let viewer = entry.remove();
            if forget {
                viewer.forgotten.store(true, Ordering::Release);
            }
            true
        } else {
            false
        }
    }

    fn insert_viewer(&self, player: &Arc<Player>) -> Option<Arc<TrackingViewer>> {
        use std::collections::hash_map::Entry;

        let _transition = self.lock_pairing_transitions();
        let mut viewers = self.seen_by.write().unwrap_or_else(PoisonError::into_inner);
        // `broadcast_to_player` is read again under the write lock: `hide_player` may have run
        // since the caller's check, and its `remove_player` would then find nothing to remove.
        if self.retired.load(Relaxed)
            || self.entity.get_entity().is_removed()
            || !self.broadcast_to_player(player)
        {
            return None;
        }
        let Entry::Vacant(entry) = viewers.entry(player.gameprofile.id) else {
            return None;
        };
        let viewer = Arc::new(TrackingViewer {
            bedrock_spawn_queued: AtomicBool::new(false),
            forgotten: AtomicBool::new(false),
            player: player.clone(),
        });
        entry.insert(viewer.clone());
        if let Some(client) = player.client.bedrock() {
            self.bedrock_watchers.fetch_add(1, Relaxed);
            if client.pending_actor_removals().contains(&self.entity_id) {
                return None;
            }
        }
        Some(viewer)
    }

    fn lock_current_viewer(&self, viewer: &Arc<TrackingViewer>) -> Option<impl Sized + '_> {
        let seen_by = self.seen_by.read().unwrap_or_else(PoisonError::into_inner);
        (!self.retired.load(Relaxed)
            && !self.entity.get_entity().is_removed()
            && seen_by
                .get(&viewer.player.gameprofile.id)
                .is_some_and(|current| Arc::ptr_eq(current, viewer)))
        .then_some(seen_by)
    }

    pub fn send_to_tracking_players<P: ClientPacket + Sync>(&self, packet: &P, _world: &World) {
        let seen_by = self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen_by.is_empty() {
            return;
        }
        World::broadcast_java_players(packet, seen_by.values().map(|viewer| &viewer.player));
    }

    pub fn send_to_tracking_players_bedrock<P: BClientPacket + Sync>(
        &self,
        packet: &P,
        _world: &World,
    ) {
        if self.entity.get_entity().entity_type == &EntityType::WARDEN {
            self.send_bedrock_if(packet, |_| true);
            return;
        }
        if !self.has_bedrock_watchers() {
            return;
        }
        let seen_by = self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let recipients = seen_by
            .values()
            .filter_map(|viewer| viewer.player.client.bedrock());
        World::broadcast_bedrock_grouped(packet, recipients);
    }

    fn bedrock_viewers(&self) -> Vec<Arc<TrackingViewer>> {
        if !self.has_bedrock_watchers() {
            return Vec::new();
        }
        self.seen_by
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .filter(|v| v.player.client.bedrock().is_some())
            .cloned()
            .collect()
    }

    /// Observers run synchronously and may remove an actor or replace its pairing.
    /// Snapshot recipients, then validate the exact pairing through enqueue.
    fn send_bedrock_viewer<P: BClientPacket + Sync, G>(
        &self,
        viewer: &Arc<TrackingViewer>,
        packet: &P,
        lock_update: impl FnOnce() -> Option<G>,
    ) -> bool {
        let Some(client) = viewer.player.client.bedrock() else {
            return false;
        };
        if self.lock_current_viewer(viewer).is_none() {
            return false;
        }
        client.serialize_packet(packet).is_ok_and(|bytes| {
            let lock_current = || Some((lock_update()?, self.lock_current_viewer(viewer)?));
            // A translator can deliberately omit an unsupported update. Unlike
            // actor pairing, this needs no replacement to finish the send.
            if !client.is_current_protocol() {
                return client.try_enqueue_packet_data_filtering(
                    bytes,
                    |_| lock_current(),
                    |_| None,
                );
            }
            let original = bytes.clone();
            let replaces = |extra: &Bytes| {
                if *extra == original {
                    return true;
                }
                let mut payload = extra.as_ref();
                matches!(
                    P::PACKET_ID,
                    CSetActorData::PACKET_ID | CVibrationSignal::PACKET_ID
                ) && VarUInt::read(&mut payload).is_ok_and(|id| id.0 as i32 == P::PACKET_ID)
                    && self.is_bedrock_pairing_actor(extra)
            };
            client.try_enqueue_with_replacement(bytes, lock_current, replaces, |extra| {
                (extra != original && !self.is_bedrock_pairing_actor(&extra)).then_some(extra)
            })
        })
    }

    pub(crate) fn send_warden_vibration(
        &self,
        signal: &CVibrationSignal,
        nearby: impl Fn(&Player) -> bool,
    ) -> bool {
        self.send_bedrock_if(signal, |viewer| nearby(&viewer.player))
    }

    fn send_bedrock_if<P: BClientPacket + Sync>(
        &self,
        packet: &P,
        include: impl Fn(&TrackingViewer) -> bool,
    ) -> bool {
        let mut any = false;
        for viewer in self.bedrock_viewers() {
            if viewer.bedrock_spawn_queued.load(Ordering::Acquire) && include(&viewer) {
                any |= self.send_bedrock_viewer(&viewer, packet, || Some(()));
            }
        }
        any
    }

    pub fn send_to_tracking_players_editioned<J: ClientPacket + Sync, B: BClientPacket + Sync>(
        &self,
        je_packet: &J,
        be_packet: &B,
        world: &World,
    ) {
        if self.entity.get_entity().entity_type == &EntityType::WARDEN {
            self.send_to_tracking_players(je_packet, world);
            self.send_bedrock_if(be_packet, |_| true);
            return;
        }
        let seen_by = self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen_by.is_empty() {
            return;
        }
        World::broadcast_java_players(je_packet, seen_by.values().map(|viewer| &viewer.player));
        if self.has_bedrock_watchers() {
            World::broadcast_bedrock_grouped(
                be_packet,
                seen_by
                    .values()
                    .filter_map(|viewer| viewer.player.client.bedrock()),
            );
        }
    }

    pub fn send_to_tracking_players_and_self<P: ClientPacket + Sync>(
        &self,
        packet: &P,
        world: &World,
    ) {
        self.send_to_tracking_players(packet, world);
        if let Some(player) = self.entity.get_player() {
            player.try_send_client_packet(packet);
        }
    }

    pub fn send_to_tracking_players_and_self_editioned<
        J: ClientPacket + Sync,
        B: BClientPacket + Sync,
    >(
        &self,
        je_packet: &J,
        be_packet: &B,
        world: &World,
    ) {
        self.send_to_tracking_players_editioned(je_packet, be_packet, world);
        if let Some(player) = self.entity.get_player() {
            player.try_enqueue_packet_editioned(je_packet, be_packet);
        }
    }

    pub fn send_to_tracking_players_filtered<P: ClientPacket + Sync, F: Fn(&Player) -> bool>(
        &self,
        packet: &P,
        _world: &World,
        filter: F,
    ) {
        let seen_by = self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen_by.is_empty() {
            return;
        }
        World::broadcast_java_players(
            packet,
            seen_by
                .values()
                .map(|viewer| &viewer.player)
                .filter(|p| filter(p)),
        );
    }

    pub fn send_to_tracking_players_filtered_editioned<
        J: ClientPacket + Sync,
        B: BClientPacket + Sync,
        F: Fn(&Player) -> bool,
    >(
        &self,
        je_packet: &J,
        be_packet: &B,
        _world: &World,
        filter: F,
    ) {
        let seen_by = self
            .seen_by
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if seen_by.is_empty() {
            return;
        }
        let recipients = seen_by
            .values()
            .map(|viewer| &viewer.player)
            .filter(|p| filter(p));
        if !self.has_bedrock_watchers() {
            World::broadcast_java_players(je_packet, recipients);
            return;
        }
        let mut java_recipients = Vec::new();
        let mut bedrock_recipients = Vec::new();
        for p in recipients {
            match p.client.as_ref() {
                ClientPlatform::Java(java_client) => java_recipients.push(java_client),
                ClientPlatform::Bedrock(be_client) => bedrock_recipients.push(be_client),
                ClientPlatform::SimulatedPlayer(_) => {}
            }
        }
        World::broadcast_java_clients(je_packet, java_recipients.into_iter());
        World::broadcast_bedrock_grouped(be_packet, bedrock_recipients.into_iter());
    }
}

pub struct EntityTracker {
    pub entity_map: DashMap<i32, Arc<TrackedEntity>>,
}

impl Default for EntityTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityTracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entity_map: DashMap::new(),
        }
    }

    #[must_use]
    pub fn get_tracked_entity(&self, entity_id: i32) -> Option<Arc<TrackedEntity>> {
        self.entity_map.get(&entity_id).map(|r| r.value().clone())
    }

    #[must_use]
    pub fn has_entity_with_id(&self, entity_id: i32) -> bool {
        self.entity_map.contains_key(&entity_id)
    }

    fn tracking_snapshot(
        &self,
        filter: impl Fn(&TrackedEntity) -> bool,
    ) -> Vec<Arc<TrackedEntity>> {
        // Pairing can fire packet observers that add or remove a tracked entity.
        self.entity_map
            .iter()
            .filter(|entry| filter(entry.value()))
            .map(|entry| entry.value().clone())
            .collect()
    }

    #[must_use]
    pub fn is_tracked_by_any_player(&self, entity_id: i32) -> bool {
        self.entity_map
            .get(&entity_id)
            .is_some_and(|t| t.has_viewers())
    }

    pub fn for_each_entity_tracked_by<F: FnMut(&Arc<dyn EntityBase>)>(
        &self,
        player: &Player,
        mut f: F,
    ) {
        for entry in &self.entity_map {
            if entry.value().is_seen_by(&player.gameprofile.id) {
                f(&entry.value().entity);
            }
        }
    }

    pub fn add_entity(&self, entity: &Arc<dyn EntityBase>, world: &World) {
        let entity_type = entity.get_entity().entity_type;
        let range = entity_type.client_tracking_range;
        if range == 0 {
            return;
        }
        let update_interval = entity_type.update_interval;
        let track_deltas = entity_type.track_deltas;
        let entity_id = entity.get_entity().entity_id;

        let tracked = Arc::new(TrackedEntity::new(
            entity.clone(),
            range,
            update_interval,
            track_deltas,
        ));
        self.entity_map.insert(entity_id, tracked.clone());

        let players = world.players.load();
        tracked.update_players(players.as_ref(), world);
    }

    /// Must only be called after the player's own `CLogin` packet has been sent.
    pub fn pair_new_player_with_tracked_entities(&self, player_arc: &Arc<Player>, world: &World) {
        let entity_id = player_arc.get_entity().entity_id;
        for tracked in self.tracking_snapshot(|tracked| tracked.entity_id != entity_id) {
            tracked.update_player(player_arc, world);
        }
    }

    /// Vanilla `PlayerList.respawn` -> viewers drop the dead entity, then spawn it fresh.
    pub fn respawn_entity(&self, entity: &Arc<dyn EntityBase>, world: &World) {
        if let Some((_, tracked)) = self.entity_map.remove(&entity.get_entity().entity_id) {
            tracked.broadcast_removed(world);
        }
        self.add_entity(entity, world);
    }

    /// Vanilla `PlayerList.respawn` recreates the player -> forget and re-pair it as a viewer.
    pub fn repair_respawned_player(&self, player: &Arc<Player>, world: &World) {
        let entity_id = player.get_entity().entity_id;
        for tracked in self.tracking_snapshot(|tracked| tracked.entity_id != entity_id) {
            tracked.forget_player(player);
            tracked.update_player(player, world);
        }
    }

    /// Pairs entities in chunks whose packet was just queued for `player`.
    pub fn update_player_chunks(
        &self,
        player: &Arc<Player>,
        world: &World,
        chunks: &[Vector2<i32>],
    ) {
        if chunks.is_empty() {
            return;
        }
        let chunks: FxHashSet<_> = chunks.iter().copied().collect();
        let entity_id = player.get_entity().entity_id;
        for tracked in self.tracking_snapshot(|tracked| {
            tracked.entity_id != entity_id
                && chunks.contains(&tracked.entity.get_entity().chunk_pos.load())
        }) {
            tracked.update_player(player, world);
        }
    }

    pub fn remove_entity(&self, entity: &dyn EntityBase, world: &World) {
        let entity_id = entity.get_entity().entity_id;
        if let Some(player) = entity.get_player() {
            for tracked in
                self.tracking_snapshot(|tracked| tracked.is_seen_by(&player.gameprofile.id))
            {
                tracked.remove_player(player);
            }
        }

        if let Some((_, tracked)) = self.entity_map.remove(&entity_id) {
            tracked.broadcast_removed(world);
        }
    }

    pub fn update_player_position(&self, player: &Arc<Player>, _world: &World) {
        let player_id = player.get_entity().entity_id;
        if let Some(tracked) = self.entity_map.get(&player_id) {
            tracked.pos_dirty.store(true, Relaxed);
        }
    }

    pub fn update_entity_position(&self, entity: &dyn EntityBase, world: &World) {
        if let Some(tracked) = self.get_tracked_entity(entity.get_entity().entity_id) {
            let new_pos = chunk_section_from_pos(&entity.get_entity().block_pos.load());
            tracked.last_section_pos.store(new_pos);
            let players = world.players.load();
            tracked.update_players(players.as_ref(), world);
        }
    }

    pub fn update_all(&self, world: &World) {
        let players = world.players.load();
        let all_snapshots = PlayerViewSnapshot::of_all(&players);

        let tracked_entities = self.tracking_snapshot(|_| true);

        let mut entity_moved = vec![false; tracked_entities.len()];
        let moved_player_ids: FxHashSet<i32> = tracked_entities
            .par_iter()
            .zip(entity_moved.par_iter_mut())
            .filter_map(|(tracked, moved_slot)| {
                let new_pos = chunk_section_from_pos(&tracked.entity.get_entity().block_pos.load());
                let old_pos = tracked.last_section_pos.load();
                let section_changed = old_pos != new_pos;
                let sub_section_moved = tracked.pos_dirty.swap(false, Relaxed);
                if !section_changed && !sub_section_moved {
                    None
                } else {
                    *moved_slot = true;
                    let chunk_changed = old_pos.x != new_pos.x || old_pos.z != new_pos.z;
                    tracked.update_players_from_snapshots(&all_snapshots, chunk_changed);
                    if section_changed {
                        tracked.last_section_pos.store(new_pos);
                    }
                    tracked.entity.get_player().map(|_| tracked.entity_id)
                }
            })
            .collect();

        if !moved_player_ids.is_empty() {
            let moved_snapshots: Vec<PlayerViewSnapshot<'_>> = all_snapshots
                .iter()
                .copied()
                .filter(|snap| moved_player_ids.contains(&snap.entity_id))
                .collect();
            tracked_entities
                .par_iter()
                .zip(entity_moved.par_iter())
                .for_each(|(tracked, &moved)| {
                    if !moved {
                        tracked.update_players_from_snapshots(&moved_snapshots, false);
                    }
                });
        }

        tracked_entities.par_iter().for_each(|tracked| {
            if tracked.entity.get_player().is_none() {
                tracked.send_changes(world);
            } else if tracked.entity.get_entity().synched_data.is_dirty() {
                tracked.entity.get_entity().send_dirty_entity_data();
            }
        });
    }
}

/// Whether `observer` is shown a player: never one it hid (`hide-player`, Bukkit `hidePlayer`),
/// and spectators are only visible to other spectators. Any entity (`target: None` for a
/// non-player) is also hidden by `hide-entity`.
const fn player_visible_to(observer: GameMode, target: Option<GameMode>, hidden: bool) -> bool {
    !hidden
        && (matches!(observer, GameMode::Spectator) || !matches!(target, Some(GameMode::Spectator)))
}

/// The decision `broadcast_to_player` returns: `target` is the profile uuid and game mode when
/// the tracked entity is a player, `entity_uuid` is used otherwise.
fn entity_visible_to(
    observer: GameMode,
    target: Option<(uuid::Uuid, GameMode)>,
    entity_uuid: uuid::Uuid,
    can_see: impl Fn(&uuid::Uuid) -> bool,
) -> bool {
    let id = target.map_or(entity_uuid, |(id, _)| id);
    player_visible_to(observer, target.map(|(_, m)| m), !can_see(&id))
}

#[cfg(test)]
mod visibility_tests {
    use super::{GameMode, entity_visible_to, player_visible_to};

    #[test]
    fn spectators_are_seen_only_by_spectators() {
        assert!(player_visible_to(
            GameMode::Spectator,
            Some(GameMode::Spectator),
            false
        ));
        assert!(!player_visible_to(
            GameMode::Survival,
            Some(GameMode::Spectator),
            false
        ));
        assert!(player_visible_to(
            GameMode::Survival,
            Some(GameMode::Survival),
            false
        ));
    }

    #[test]
    fn a_hidden_non_player_entity_is_not_broadcast_until_shown() {
        let entity = uuid::Uuid::from_u128(7);
        let mut hidden = std::collections::HashSet::new();
        for observer in [GameMode::Survival, GameMode::Creative, GameMode::Spectator] {
            hidden.insert(entity);
            assert!(!entity_visible_to(observer, None, entity, |u| !hidden.contains(u)));
            hidden.remove(&entity);
            assert!(entity_visible_to(observer, None, entity, |u| !hidden.contains(u)));
        }
    }

    #[test]
    fn a_hidden_player_is_hidden_by_profile_uuid() {
        let (profile, other) = (uuid::Uuid::from_u128(1), uuid::Uuid::from_u128(2));
        let can_see = |u: &uuid::Uuid| *u != profile;
        let t = Some((profile, GameMode::Survival));
        assert!(!entity_visible_to(GameMode::Survival, t, other, can_see));
        assert!(entity_visible_to(GameMode::Survival, t, other, |_| true));
    }

    #[test]
    fn a_hidden_player_is_never_visible() {
        for observer in [GameMode::Survival, GameMode::Creative, GameMode::Spectator] {
            for target in [GameMode::Survival, GameMode::Spectator] {
                assert!(!player_visible_to(observer, Some(target), true));
            }
            assert!(!player_visible_to(observer, None, true));
        }
    }
}

#[cfg(test)]
mod head_tests {
    use super::*;

    /// `Some(byte)` when vanilla `ServerEntity.sendChanges` would send `CHeadRot`.
    fn head_packet(is_living: bool, head_yaw: f32, last: u8) -> Option<u8> {
        let b = pack_degrees(head_yaw_for(is_living, head_yaw));
        (b != last).then_some(b)
    }

    #[test]
    fn living_head_follows_even_when_body_is_still() {
        assert_eq!(head_packet(true, 90.0, 0), Some(pack_degrees(90.0)));
        assert_eq!(head_packet(true, 90.0, pack_degrees(90.0)), None);
    }

    #[test]
    fn non_living_never_sends_head_rotation() {
        for yaw in [0.0, 33.0, 90.0, -170.0] {
            assert_eq!(head_packet(false, yaw, 0), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        entity::ai::test_support::{java_sound_recipient, server},
        plugin::{BoxFuture, EventPriority, EventRwHandler, server::packet::PacketSentEvent},
        server::Server,
    };
    use pumpkin_data::{
        data_component_impl::EquipmentSlot, dimension::Dimension, item::Item, item_stack::ItemStack,
    };
    use pumpkin_protocol::ServerPacket;
    use pumpkin_protocol::java::{
        client::play::{CBundleDelimiter, CEntityStatus, CKeepAlive, CSpawnEntity},
        packet_decoder::TCPNetworkDecoder,
    };
    use std::time::Duration;
    use tokio::io::BufReader;

    // The writer emits event extras before processing a replacement pairing.
    // The handler may enqueue that pairing behind the first marker.
    async fn drain_pairing(viewer: &Player) -> Result<(), Box<dyn std::error::Error>> {
        let client = viewer.client.java().ok_or("Expected a Java client")?;
        for _ in 0..2 {
            let marker = client.serialize_packet(&CKeepAlive::new(71))?;
            assert!(
                tokio::time::timeout(Duration::from_secs(5), client.wait_for_packet(marker))
                    .await?
            );
        }
        Ok(())
    }

    #[test]
    fn stale_tracking_drops_only_the_departing_actors_movement()
    -> Result<(), Box<dyn std::error::Error>> {
        let movement = |id| {
            JavaClient::serialize_packet_for_version(
                &CUpdateEntityPos::new(VarInt(id), Vector3::new(1, 0, 0), false),
                CURRENT_MC_VERSION,
            )
        };
        let other = movement(301)?;
        assert!(TrackedEntity::filter_java_pairing_extra(300, movement(300)?).is_none());
        assert_eq!(
            TrackedEntity::filter_java_pairing_extra(300, other.clone()),
            Some(other)
        );
        Ok(())
    }

    #[test]
    fn dismount_changes_the_remaining_riders_role() {
        let role = |ids: &[i32]| TrackedEntity::rider_role(ids.iter().copied(), 2);
        assert_eq!(role(&[1, 2]), Some(2));
        assert_eq!(role(&[2]), Some(1));
        assert_eq!(role(&[1]), None);

        for (observed, expected) in [
            (None, &[2][..]),
            (Some((2, true)), &[2]),
            (Some((1, false)), &[2]),
            (Some((1, true)), &[2, 1]),
        ] {
            let mut attempts = Vec::new();
            TrackedEntity::send_rider_role(2, |sent| {
                attempts.push(sent);
                // Even if the role changes back, there is no third attempt.
                if sent == 2 { observed } else { Some((2, true)) }
            });
            assert_eq!(attempts, expected);
        }

        // SetActorLink header followed by signed VarLong IDs and the link type.
        let update = BedrockUpdate::Link {
            vehicle: 3,
            rider: 2,
            replacement_role: role(&[2]),
        };
        let id = pumpkin_protocol::bedrock::client::CSetActorLink::PACKET_ID as u8;
        assert!(update.overlaps(3, &[id, 6, 4, 2]));
        assert!(!update.overlaps(3, &[id, 6, 4, 1]));
        assert!(!update.overlaps(3, &[id, 6, 4, 0]));
        assert!(!update.overlaps(3, &[id, 6, 2, 1]));
    }

    #[tokio::test]
    async fn temporary_list_cleanup_filters_extras_when_tracking_or_ownership_expires()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::net::bedrock::{BedrockClient, TemporaryListEntries};
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let (target, _peer) = java_sound_recipient(&server, &world, "ListedPlayer")?;
        target.tab_list_listed.store(false, Relaxed);
        let tracked = TrackedEntity::new(target.clone(), 64, 1, true);
        let (player, _viewer_peer) = java_sound_recipient(&server, &world, "ListViewer")?;
        let viewer = tracked.insert_viewer(&player).ok_or("Missing viewer")?;
        let uuid = target.gameprofile.id;
        let owner = Arc::new(());
        let token = Arc::downgrade(&owner);
        let entries = TemporaryListEntries::new([(uuid, owner)].into());
        let delta = |id| -> std::io::Result<Bytes> {
            let mut data = Vec::new();
            BedrockClient::write_raw_packet(
                &CMoveActorDelta::new(
                    VarULong(id),
                    MOVE_ACTOR_DELTA_FLAG_HAS_X,
                    1.,
                    0.,
                    0.,
                    0,
                    0,
                    0,
                ),
                &mut data,
            )?;
            Ok(data.into())
        };
        let actor = delta(tracked.entity_id as u64)?;
        let marker = delta(player.get_entity().entity_id as u64)?;
        let cleanup = |current, extras: &mut Vec<Bytes>| {
            tracked
                .validate_list_cleanup(&viewer, &target, &token, &entries, current, extras)
                .0
        };
        let mut translated = vec![actor, marker.clone()];
        assert!(cleanup(false, &mut translated));
        assert_eq!(translated.len(), 2);
        tracked.forget_player(&player);
        let mut hand = Vec::new();
        BedrockClient::write_raw_packet(
            &target
                .living_entity
                .bedrock_hand_packet(ItemStack::EMPTY, 0),
            &mut hand,
        )?;
        let mut extras = translated.clone();
        extras.push(hand.into());
        assert!(cleanup(true, &mut extras));
        assert_eq!(extras.as_slice(), std::slice::from_ref(&marker));
        assert!(cleanup(false, &mut translated));
        assert!(translated.is_empty());
        entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(uuid, Arc::new(()));
        let encode = |list: &CPlayerList| -> std::io::Result<Bytes> {
            let mut raw = Vec::new();
            BedrockClient::write_raw_packet(list, &mut raw)?;
            Ok(raw.into())
        };
        let mut batch = player.bedrock_player_list();
        batch.entries.extend(target.bedrock_player_list().entries);
        let add = encode(&batch)?;
        assert!(TrackedEntity::player_list_entry(
            &add,
            uuid,
            CPlayerList::ACTION_ADD
        ));
        assert_eq!(
            TrackedEntity::without_list_entry(add, uuid, CPlayerList::ACTION_ADD),
            Some(encode(&player.bedrock_player_list())?)
        );
        batch.action = CPlayerList::ACTION_REMOVE;
        extras.push(encode(&batch)?);
        assert!(!cleanup(true, &mut extras));
        batch.entries.pop();
        assert_eq!(extras, [marker, encode(&batch)?]);
        assert!(!cleanup(false, &mut extras));
        assert!(extras.is_empty());
        server.shutdown().await;
        Ok(())
    }

    struct RepairViewer {
        tracked: Arc<TrackedEntity>,
        viewer: Uuid,
        with_extras: Uuid,
        replacing_motion: Uuid,
        repair_on: i32,
        saw_power: AtomicBool,
        repaired: AtomicBool,
        replaced_motion: AtomicBool,
    }

    impl EventRwHandler<PacketSentEvent> for RepairViewer {
        fn handle<'a>(
            &'a self,
            _: &'a Arc<Server>,
            event: &'a mut PacketSentEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                let version = CURRENT_MC_VERSION;
                if event.payload.as_ref().get_var_int().ok() != Some(VarInt(self.tracked.entity_id))
                {
                    return;
                }
                if event.packet_id == CEntityVelocity::to_id(version)
                    && event.player.gameprofile.id == self.replacing_motion
                    && !self.replaced_motion.swap(true, Relaxed)
                {
                    event.cancelled = true;
                    event
                        .extra_packets
                        .push((event.packet_id, event.payload.clone()));
                    return;
                }
                if event.player.gameprofile.id == self.with_extras
                    && [
                        CEntityVelocity::to_id(version),
                        CProjectilePower::to_id(version),
                    ]
                    .contains(&event.packet_id)
                {
                    event.extra_packets.push((
                        CKeepAlive::to_id(version),
                        Bytes::copy_from_slice(&72i64.to_be_bytes()),
                    ));
                }
                if event.player.gameprofile.id != self.viewer {
                    return;
                }
                if event.packet_id == CProjectilePower::to_id(version) {
                    self.saw_power.store(true, Relaxed);
                }
                if event.packet_id != self.repair_on || self.repaired.swap(true, Relaxed) {
                    return;
                }
                self.tracked.forget_player(&event.player);
                self.tracked.add_pairing(&event.player);
                event.extra_packets.extend([
                    (event.packet_id, event.payload.clone()),
                    (
                        CKeepAlive::to_id(version),
                        Bytes::copy_from_slice(&72i64.to_be_bytes()),
                    ),
                ]);
            })
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    enum ChargePacket {
        Spawn(i32),
        Motion,
        Power,
        Bundle,
        Unrelated,
    }

    async fn read_charge_packets(
        viewer: &Player,
        peer: tokio::io::DuplexStream,
        entity_id: i32,
    ) -> Result<Vec<ChargePacket>, Box<dyn std::error::Error>> {
        use ChargePacket::{Bundle, Motion, Power, Spawn, Unrelated};

        let client = viewer.client.java().ok_or("Expected a Java client")?;
        assert!(client.try_send_packet(&CKeepAlive::new(73)));
        let version = CURRENT_MC_VERSION;
        let mut decoder = TCPNetworkDecoder::new(BufReader::new(peer));
        tokio::time::timeout(Duration::from_secs(5), async {
            let mut packets = Vec::new();
            loop {
                let packet = decoder.get_raw_packet().await?;
                let mut payload = packet.payload.as_ref();
                let id = packet.id;
                if id == CKeepAlive::to_id(version) {
                    let marker = payload.get_i64_be()?;
                    if marker == 71 {
                        continue;
                    }
                    if marker == 73 {
                        return Ok::<_, Box<dyn std::error::Error>>(packets);
                    }
                    assert_eq!(marker, 72);
                    packets.push(Unrelated);
                } else if id == CBundleDelimiter::to_id(version) {
                    assert!(payload.is_empty());
                    packets.push(Bundle);
                } else if id == CSpawnEntity::to_id(version) {
                    let spawn = CSpawnEntity::read_packet_data(payload, &version)?;
                    if spawn.entity_id.0 == entity_id {
                        packets.push(Spawn(spawn.data.0));
                    }
                } else if id == CEntityVelocity::to_id(version)
                    && payload.get_var_int()?.0 == entity_id
                {
                    packets.push(Motion);
                } else if id == CProjectilePower::to_id(version)
                    && payload.get_var_int()?.0 == entity_id
                {
                    assert_eq!(payload.get_f64_be()?.to_bits(), 0.1f64.to_bits());
                    assert!(payload.is_empty());
                    packets.push(Power);
                }
            }
        })
        .await?
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn deflected_breeze_charge_sends_current_owner_and_guarded_power()
    -> Result<(), Box<dyn std::error::Error>> {
        check_deflection(CProjectilePower::to_id(CURRENT_MC_VERSION)).await?;
        check_deflection(CEntityVelocity::to_id(CURRENT_MC_VERSION)).await
    }

    async fn check_deflection(repair_on: i32) -> Result<(), Box<dyn std::error::Error>> {
        use ChargePacket::{Bundle, Motion, Power, Spawn, Unrelated};

        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let (attacker, attacker_peer) = java_sound_recipient(&server, &world, "Deflector")?;
        let (repaired, repaired_peer) = java_sound_recipient(&server, &world, "ReturningViewer")?;
        let pos = attacker.get_entity().pos.load();
        let shooter =
            crate::entity::r#type::from_type(&EntityType::BREEZE, pos, &world, Uuid::new_v4());
        let charge = crate::entity::r#type::from_type(
            &EntityType::BREEZE_WIND_CHARGE,
            pos,
            &world,
            Uuid::new_v4(),
        );
        let owner = charge
            .get_projectile_owner()
            .ok_or("Expected a projectile owner")?;
        owner.set_uuid(Some(shooter.get_entity().entity_uuid));
        assert!(world.add_entity_silent(shooter.clone()));
        assert!(world.add_entity_silent(charge.clone()));
        let entity = charge.get_entity();
        let tracked = world
            .entity_tracker
            .get_tracked_entity(entity.entity_id)
            .ok_or("Expected a tracker for the Breeze charge")?;
        tracked.add_pairing(&attacker);
        tracked.add_pairing(&repaired);

        assert_eq!(
            charge.projectile_acceleration_power().map(f64::to_bits),
            Some(0.0f64.to_bits())
        );
        attacker.attack(&charge);
        assert_eq!(owner.uuid(), Some(attacker.gameprofile.id));

        let (late, late_peer) = java_sound_recipient(&server, &world, "LateViewer")?;
        tracked.add_pairing(&late);
        let observer = Arc::new(RepairViewer {
            tracked: tracked.clone(),
            viewer: repaired.gameprofile.id,
            with_extras: attacker.gameprofile.id,
            replacing_motion: late.gameprofile.id,
            repair_on,
            saw_power: AtomicBool::new(false),
            repaired: AtomicBool::new(false),
            replaced_motion: AtomicBool::new(false),
        });
        server
            .plugin_manager
            .register_blocking(observer.clone(), EventPriority::Normal, None);
        tracked.send_changes(&world);
        drain_pairing(&repaired).await?;
        drain_pairing(&late).await?;
        assert!(observer.repaired.load(Relaxed));
        assert_eq!(
            observer.saw_power.load(Relaxed),
            repair_on == CProjectilePower::to_id(CURRENT_MC_VERSION)
        );
        assert!(observer.replaced_motion.load(Relaxed));
        assert!(tracked.is_seen_by(&repaired.gameprofile.id));

        // Drive the next motion synchronization without attacking again.
        entity.velocity.store(entity.velocity.load() * 1.1);
        entity.velocity_dirty.store(true, Relaxed);
        tracked.send_changes(&world);

        let initial_owner = shooter.get_entity().entity_id;
        let new_owner = attacker.get_entity().entity_id;
        let update = [Bundle, Motion, Power, Bundle];
        let extras = [Bundle, Motion, Unrelated, Power, Bundle, Unrelated];
        for (viewer, peer, mut expected, updates) in [
            (
                attacker,
                attacker_peer,
                vec![Spawn(initial_owner)],
                extras.repeat(2),
            ),
            (
                repaired,
                repaired_peer,
                vec![Spawn(initial_owner), Unrelated, Spawn(new_owner), Motion],
                update.to_vec(),
            ),
            (
                late,
                late_peer,
                vec![Spawn(new_owner), Motion, Motion, Power],
                update.to_vec(),
            ),
        ] {
            let packets = read_charge_packets(&viewer, peer, entity.entity_id).await?;
            expected.extend(updates);
            assert_eq!(packets, expected);
        }
        server.shutdown().await;
        Ok(())
    }

    struct ChangePairingDuringSpawnAndRemoval {
        tracked: Arc<TrackedEntity>,
        skipped_spawn: AtomicBool,
        repaired_equipment: AtomicBool,
        repaired_removal: AtomicBool,
        cancel_removal: AtomicBool,
        stall_removal: AtomicBool,
        entered: tokio::sync::Notify,
        resume: tokio::sync::Notify,
    }

    impl ChangePairingDuringSpawnAndRemoval {
        fn register(server: &Server, tracked: Arc<TrackedEntity>) -> Arc<Self> {
            let observer = Arc::new(Self {
                tracked,
                skipped_spawn: AtomicBool::new(false),
                repaired_equipment: AtomicBool::new(false),
                repaired_removal: AtomicBool::new(false),
                cancel_removal: AtomicBool::new(false),
                stall_removal: AtomicBool::new(false),
                entered: tokio::sync::Notify::new(),
                resume: tokio::sync::Notify::new(),
            });
            server
                .plugin_manager
                .register_blocking(observer.clone(), EventPriority::Normal, None);
            observer
        }
    }

    impl EventRwHandler<PacketSentEvent> for ChangePairingDuringSpawnAndRemoval {
        fn handle<'a>(
            &'a self,
            _: &'a Arc<Server>,
            event: &'a mut PacketSentEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                let version = CURRENT_MC_VERSION;
                let mut payload = event.payload.as_ref();
                let actor = Some(VarInt(self.tracked.entity_id));
                if event.packet_id == CKeepAlive::to_id(version)
                    && event.payload.as_ref() == 74i64.to_be_bytes()
                {
                    self.entered.notify_one();
                    self.resume.notified().await;
                    event.cancelled = true;
                    return;
                }
                if event.packet_id == CSpawnEntity::to_id(version)
                    && payload.get_var_int().ok() == actor
                    && !self.skipped_spawn.swap(true, Relaxed)
                {
                    self.tracked.forget_player(&event.player);
                } else if event.packet_id == CSetEquipment::to_id(version)
                    && payload.get_var_int().ok() == actor
                    && !self.repaired_equipment.swap(true, Relaxed)
                {
                    self.tracked.forget_player(&event.player);
                    self.tracked.add_pairing(&event.player);
                } else if event.packet_id == CRemoveEntities::to_id(version)
                    && payload.get_var_int().ok() == Some(VarInt(1))
                    && payload.get_var_int().ok() == actor
                {
                    if self.stall_removal.swap(false, Relaxed) {
                        self.entered.notify_one();
                        self.resume.notified().await;
                        return;
                    }
                    if self.cancel_removal.swap(false, Relaxed) {
                        event.cancelled = true;
                    } else if !self.repaired_removal.swap(true, Relaxed) {
                        self.tracked.add_pairing(&event.player);
                    } else {
                        return;
                    }
                } else {
                    return;
                }
                if event.packet_id != CRemoveEntities::to_id(version) {
                    event
                        .extra_packets
                        .push((event.packet_id, event.payload.clone()));
                }
                event.extra_packets.push((
                    CKeepAlive::to_id(version),
                    Bytes::copy_from_slice(&72i64.to_be_bytes()),
                ));
            })
        }
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn stale_spawn_filters_extras_and_queued_removal_precedes_repair()
    -> Result<(), Box<dyn std::error::Error>> {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let (viewer, peer) = java_sound_recipient(&server, &world, "PairingViewer")?;
        let client = viewer.client.java().ok_or("Expected a Java client")?;
        let mob = crate::entity::r#type::from_type(
            &EntityType::ZOMBIE,
            viewer.get_entity().pos.load(),
            &world,
            Uuid::new_v4(),
        );
        let slot = EquipmentSlot::MAIN_HAND;
        mob.get_living_entity()
            .ok_or("Expected a living entity")?
            .entity_equipment
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .equipment
            .insert(slot, ItemStack::new(1, &Item::IRON_SWORD));
        let entity = mob.get_entity();
        assert!(world.add_entity_silent(mob.clone()));
        let tracked = world
            .entity_tracker
            .get_tracked_entity(entity.entity_id)
            .ok_or("Expected a tracker for the mob")?;
        let viewer_id = viewer.gameprofile.id;
        assert!(!tracked.is_seen_by(&viewer_id));

        let observer = ChangePairingDuringSpawnAndRemoval::register(&server, tracked.clone());

        tracked.add_pairing(&viewer);
        drain_pairing(&viewer).await?;
        assert!(observer.skipped_spawn.load(Relaxed));
        assert!(!tracked.is_seen_by(&viewer_id));
        tracked.add_pairing(&viewer);
        drain_pairing(&viewer).await?;
        assert!(observer.repaired_equipment.load(Relaxed));
        assert!(tracked.is_seen_by(&viewer_id));
        tracked.remove_player(&viewer);
        drain_pairing(&viewer).await?;
        assert!(observer.repaired_removal.load(Relaxed));
        assert!(tracked.is_seen_by(&viewer_id));
        // Re-pair before the writer starts the removal, first on the same tracker,
        // then on a replacement tracker as in same-dimension respawn.
        for respawn in [false, true] {
            assert!(client.try_send_packet(&CKeepAlive::new(74)));
            tokio::time::timeout(Duration::from_secs(5), observer.entered.notified()).await?;
            if respawn {
                world.entity_tracker.respawn_entity(&mob, &world);
            } else {
                tracked.remove_player(&viewer);
            }
            let current = world
                .entity_tracker
                .get_tracked_entity(entity.entity_id)
                .ok_or("Expected the current tracker")?;
            assert_eq!(Arc::ptr_eq(&tracked, &current), !respawn);
            current.add_pairing(&viewer);
            assert!(current.is_seen_by(&viewer_id));
            observer.resume.notify_one();
            drain_pairing(&viewer).await?;
        }
        let replacement = world
            .entity_tracker
            .get_tracked_entity(entity.entity_id)
            .ok_or("Expected a replacement tracker")?;
        observer.stall_removal.store(true, Relaxed);
        replacement.remove_player(&viewer);
        tokio::time::timeout(Duration::from_secs(5), observer.entered.notified()).await?;
        world.entity_tracker.respawn_entity(&mob, &world);
        let fresh = world
            .entity_tracker
            .get_tracked_entity(entity.entity_id)
            .ok_or("Expected a fresh tracker during the removal event")?;
        fresh.add_pairing(&viewer);
        assert!(fresh.is_seen_by(&viewer_id));
        observer.resume.notify_one();
        drain_pairing(&viewer).await?;
        observer.cancel_removal.store(true, Relaxed);
        fresh.remove_player(&viewer);
        // The entity can disappear before the writer reaches its spawn and final event.
        assert!(client.try_send_packet(&CKeepAlive::new(74)));
        tokio::time::timeout(Duration::from_secs(5), observer.entered.notified()).await?;
        fresh.add_pairing(&viewer);
        fresh.send_to_tracking_players(
            &CEntityStatus::new(
                entity.entity_id,
                pumpkin_data::entity::EntityStatus::Death as i8,
            ),
            &world,
        );
        entity.remove();
        observer.resume.notify_one();
        assert!(client.try_send_packet(&CKeepAlive::new(73)));

        assert_pairing_packets(peer, entity.entity_id).await?;
        server.shutdown().await;
        Ok(())
    }

    async fn assert_pairing_packets(
        peer: tokio::io::DuplexStream,
        entity_id: i32,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let version = CURRENT_MC_VERSION;
        let spawn = CSpawnEntity::to_id(version);
        let equipment = CSetEquipment::to_id(version);
        let removal = CRemoveEntities::to_id(version);
        let status = CEntityStatus::to_id(version);
        let keep_alive = CKeepAlive::to_id(version);
        let mut decoder = TCPNetworkDecoder::new(BufReader::new(peer));
        let packets = tokio::time::timeout(Duration::from_secs(5), async {
            let mut observed = Vec::new();
            loop {
                let packet = decoder.get_raw_packet().await?;
                let mut payload = packet.payload.as_ref();
                if packet.id == keep_alive {
                    let marker = payload.get_i64_be()?;
                    if marker == 71 {
                        continue;
                    }
                    if marker == 73 {
                        return Ok::<_, Box<dyn std::error::Error>>(observed);
                    }
                    assert_eq!(marker, 72);
                } else if packet.id == spawn {
                    assert_eq!(payload.get_var_int()?.0, entity_id);
                } else if packet.id == equipment {
                    let update = CSetEquipment::read(&mut payload, &version)?;
                    assert_eq!(update.entity_id.0, entity_id);
                    assert!(update.equipment.iter().any(|(id, stack)| {
                        *id == EquipmentSlot::MAIN_HAND.discriminant()
                            && stack.0.item.id == Item::IRON_SWORD.id
                    }));
                } else if packet.id == status {
                    assert_eq!(payload.get_i32_be()?, entity_id);
                } else if packet.id == removal {
                    assert_eq!(payload.get_var_int()?.0, 1);
                    assert_eq!(payload.get_var_int()?.0, entity_id);
                } else {
                    continue;
                }
                observed.push(packet.id);
            }
        })
        .await??;
        assert_eq!(
            packets,
            [
                keep_alive, spawn, keep_alive, spawn, equipment, removal, keep_alive, spawn,
                equipment, removal, spawn, equipment, removal, spawn, equipment, removal, spawn,
                equipment, keep_alive, spawn, equipment, status, removal
            ]
        );
        Ok(())
    }
}

#[cfg(test)]
mod hidden_by_default_tests {
    use super::*;
    use crate::{
        entity::ai::test_support::{
            java_sound_recipient, read_java_packets_through_marker, server,
        },
        server::Server,
    };
    use pumpkin_data::{
        data_component_impl::EquipmentSlot, dimension::Dimension, item::Item,
        item_stack::ItemStack, sound::Sound,
    };
    use pumpkin_protocol::{
        RawPacket,
        java::{
            client::play::{CKeepAlive, CSoundEffect, CSpawnEntity},
            packet_decoder::TCPNetworkDecoder,
        },
        ser::NetworkReadExt,
    };
    use pumpkin_util::math::position::BlockPos;
    use tokio::io::{BufReader, DuplexStream};

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    struct Client {
        player: Arc<Player>,
        decoder: TCPNetworkDecoder<BufReader<DuplexStream>>,
    }

    impl Client {
        /// A player whose client holds the chunk of `at`, paired like a join does.
        fn join(
            server: &Arc<Server>,
            world: &Arc<World>,
            name: &str,
            at: Vector3<f64>,
        ) -> TestResult<Self> {
            let (player, peer) = java_sound_recipient(server, world, name)?;
            player.get_entity().set_pos(at);
            Self::load_chunk(&player, at);
            world
                .entity_tracker
                .pair_new_player_with_tracked_entities(&player, world);
            Ok(Self {
                player,
                decoder: TCPNetworkDecoder::new(BufReader::new(peer)),
            })
        }

        fn load_chunk(player: &Player, at: Vector3<f64>) {
            let chunk = BlockPos::floored_v(at).chunk_position();
            player.watched_section.store(Cylindrical::new(
                chunk,
                std::num::NonZero::<u8>::new(8).unwrap_or(std::num::NonZero::<u8>::MIN),
            ));
            player
                .chunk_sender
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .mark_sent_out_of_band(chunk);
        }

        async fn received(&mut self) -> TestResult<Vec<RawPacket>> {
            let client = self.player.client.java().ok_or("Expected a Java client")?;
            let marker = client.serialize_packet(&CKeepAlive::new(99))?;
            if !client.try_enqueue_packet_data_unobserved(marker) {
                return Err("Could not queue the packet marker".into());
            }
            read_java_packets_through_marker(&mut self.decoder, CURRENT_MC_VERSION, 99).await
        }
    }

    /// The entity ids a packet names. A packet nobody classified fails the test.
    fn named(packet: &RawPacket) -> Vec<i32> {
        use pumpkin_data::packet::clientbound::play;
        use pumpkin_protocol::java::client::play::{
            CDamageEvent, CEntityAnimation, CHurtAnimation, CProjectilePower, CRemoveMobEffect,
            CSetEntityLink, CSwingArm, CTakeItemEntity, CUpdateMobEffect,
        };

        let v = CURRENT_MC_VERSION;
        let mut payload = packet.payload.as_ref();
        let read = |payload: &mut &[u8]| payload.get_var_int().map_or(-1, |id| id.0);
        let mut ids = Vec::new();
        if packet.id == CSetPassengers::to_id(v) {
            ids.push(read(&mut payload));
            for _ in 0..read(&mut payload) {
                ids.push(read(&mut payload));
            }
        } else if packet.id == CRemoveEntities::to_id(v) {
            for _ in 0..read(&mut payload) {
                ids.push(read(&mut payload));
            }
        } else if packet.id == CTakeItemEntity::to_id(v) {
            ids.extend([read(&mut payload), read(&mut payload)]);
        } else if packet.id == CDamageEvent::to_id(v) {
            ids.push(read(&mut payload));
            let _source_type = read(&mut payload);
            // Sent off by one, 0 for none.
            ids.extend([read(&mut payload) - 1, read(&mut payload) - 1]);
        } else if packet.id == CSetEntityLink::to_id(v) || packet.id == play::ENTITY_EVENT.0 {
            let int = |at: usize| {
                payload
                    .get(at..at + 4)
                    .and_then(|bytes| bytes.try_into().ok())
                    .map(i32::from_be_bytes)
            };
            ids.extend(int(0));
            if packet.id == CSetEntityLink::to_id(v) {
                ids.extend(int(4));
            }
        } else if [
            CSpawnEntity::to_id(v),
            CSetEntityMetadata::to_id(v),
            CSetEquipment::to_id(v),
            CUpdateAttributes::to_id(v),
            CEntityPositionSync::to_id(v),
            CUpdateEntityPos::to_id(v),
            CUpdateEntityPosRot::to_id(v),
            CUpdateEntityRot::to_id(v),
            CHeadRot::to_id(v),
            CEntityVelocity::to_id(v),
            CProjectilePower::to_id(v),
            CSwingArm::to_id(v),
            CEntityAnimation::to_id(v),
            CHurtAnimation::to_id(v),
            CUpdateMobEffect::to_id(v),
            CRemoveMobEffect::to_id(v),
        ]
        .contains(&packet.id)
        {
            ids.push(read(&mut payload));
        } else {
            let no_entity = [
                CSoundEffect::to_id(v),
                play::BUNDLE_DELIMITER.0,
                play::LEVEL_PARTICLES.0,
            ];
            assert!(
                no_entity.contains(&packet.id),
                "unclassified packet {:#x}",
                packet.id
            );
        }
        ids
    }

    fn names(packets: &[RawPacket], entity: &dyn EntityBase) -> bool {
        let id = entity.get_entity().entity_id;
        packets.iter().any(|packet| named(packet).contains(&id))
    }

    fn spawns(packets: &[RawPacket], entity: &dyn EntityBase) -> bool {
        packets.iter().any(|packet| {
            packet.id == CSpawnEntity::to_id(CURRENT_MC_VERSION)
                && named(packet).contains(&entity.get_entity().entity_id)
        })
    }

    fn has_sound(packets: &[RawPacket]) -> bool {
        packets
            .iter()
            .any(|packet| packet.id == CSoundEffect::to_id(CURRENT_MC_VERSION))
    }

    const AT: Vector3<f64> = Vector3::new(8.5, 80.0, 8.5);

    fn create(
        world: &Arc<World>,
        entity_type: &'static EntityType,
        hidden: bool,
    ) -> Arc<dyn EntityBase> {
        let entity = crate::entity::r#type::from_type(entity_type, AT, world, Uuid::new_v4());
        entity.get_entity().hidden_by_default.store(hidden, Relaxed);
        entity
    }

    fn show(client: &Client, entity: &dyn EntityBase) {
        let entity = entity.get_entity();
        client
            .player
            .show_entity(entity.entity_id, entity.entity_uuid);
    }

    fn hide(client: &Client, entity: &dyn EntityBase) {
        let entity = entity.get_entity();
        client
            .player
            .hide_entity(entity.entity_id, entity.entity_uuid);
    }

    /// Metadata, movement, teleport, equipment and sound, as the game sends them.
    fn stir(world: &Arc<World>, entity: &Arc<dyn EntityBase>, step: f64) -> TestResult {
        let base = entity.get_entity();
        let tracked = world
            .entity_tracker
            .get_tracked_entity(base.entity_id)
            .ok_or("Expected a tracker")?;
        base.set_glowing(step % 2.0 < 1.0);
        base.set_pos(AT.add_raw(step * 0.25, 0.0, 0.0));
        tracked.send_changes(world);
        base.teleport(AT.add_raw(0.0, step, 0.0), None, None, world);
        base.play_sound(Sound::EntityZombieAmbient);
        if let Some(living) = entity.get_living_entity() {
            living.swing_hand();
            living.swing_off_hand();
            living.make_sound(
                Sound::EntityZombieAmbient,
                pumpkin_data::sound::SoundCategory::Hostile,
                1.0,
                1.0,
            );
        }
        if let Some(living) = entity.get_living_entity() {
            let item: &'static Item = if step % 2.0 < 1.0 {
                &Item::IRON_SWORD
            } else {
                &Item::STICK
            };
            living.send_equipment_changes(&[(EquipmentSlot::MAIN_HAND, ItemStack::new(1, item))]);
            living.add_effect(pumpkin_data::potion::Effect {
                effect_type: &pumpkin_data::effect::StatusEffect::SPEED,
                duration: 200,
                amplifier: step as u8,
                ambient: false,
                show_particles: true,
                show_icon: true,
                blend: false,
            });
        }
        Ok(())
    }

    fn equips(packets: &[RawPacket], entity: &dyn EntityBase) -> bool {
        packets.iter().any(|packet| {
            packet.id == CSetEquipment::to_id(CURRENT_MC_VERSION)
                && named(packet).contains(&entity.get_entity().entity_id)
        })
    }

    fn roomy_recipient(
        server: &Arc<Server>,
        world: &Arc<World>,
        name: &str,
    ) -> TestResult<(Arc<Player>, DuplexStream)> {
        use crate::net::{
            ClientPlatform, GameProfile, PacketRateLimiter, PlayerConfig,
            java::{JavaClient, pending::PendingConnection},
        };
        let (transport, peer) = tokio::io::duplex(1 << 24);
        let (read, write) = tokio::io::split(transport);
        let pending = PendingConnection::from_transport(
            Box::new(read),
            Box::new(write),
            "127.0.0.1:25565".parse()?,
            0,
            PacketRateLimiter::new(false, 0.0, 0.0),
            Arc::downgrade(server),
        );
        let profile = GameProfile {
            id: uuid::Uuid::new_v4(),
            name: name.into(),
            properties: arc_swap::ArcSwap::from_pointee(vec![]),
            profile_actions: None,
        };
        let mut client =
            JavaClient::from_pending(pending, profile.clone(), PlayerConfig::default());
        client
            .connection_state
            .store(pumpkin_protocol::ConnectionState::Play);
        client.start_outgoing_packet_task();
        let player = Arc::new(Player::new(
            Arc::new(ClientPlatform::Java(client)),
            profile,
            PlayerConfig::default(),
            world,
            pumpkin_util::GameMode::Survival,
        ));
        player
            .client
            .java()
            .ok_or("Expected Java client")?
            .set_player(player.clone());
        world.add_player(&player)?;
        Ok((player, peer))
    }

    /// The join sequence must not tell a hidden player's gear, in either direction.
    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_join_keeps_the_gear_of_hidden_players_to_itself() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut holder = Client::join(&server, &world, "Holder", AT)?;
        holder
            .player
            .inventory
            .set_held_item(ItemStack::new(1, &Item::IRON_SWORD));
        // As its own join would have.
        world
            .entity_tracker
            .add_entity(&(holder.player.clone() as Arc<dyn EntityBase>), &world);
        // The join sends more than the usual recipient buffers, and nothing reads meanwhile.
        let (player, peer) = roomy_recipient(&server, &world, "Joiner")?;
        player
            .inventory
            .set_held_item(ItemStack::new(1, &Item::IRON_AXE));
        let mut joiner = Client {
            player,
            decoder: TCPNetworkDecoder::new(BufReader::new(peer)),
        };
        joiner.player.hide_player(holder.player.gameprofile.id);
        holder.player.hide_player(joiner.player.gameprofile.id);
        holder.received().await?;

        world
            .spawn_java_player(&server.basic_config, &joiner.player, &server)
            .await;
        Client::load_chunk(&joiner.player, AT);
        joiner.player.get_entity().set_pos(AT);
        world
            .entity_tracker
            .pair_new_player_with_tracked_entities(&joiner.player, &world);

        assert!(!equips(&joiner.received().await?, holder.player.as_ref()));
        assert!(!equips(&holder.received().await?, joiner.player.as_ref()));

        joiner.player.show_player(holder.player.gameprofile.id);
        holder.player.show_player(joiner.player.gameprofile.id);
        // These players are not in the server's list, so the tracker is asked directly.
        for client in [&joiner, &holder] {
            world
                .entity_tracker
                .pair_new_player_with_tracked_entities(&client.player, &world);
        }
        assert!(equips(&joiner.received().await?, holder.player.as_ref()));
        assert!(equips(&holder.received().await?, joiner.player.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_hidden_entity_reaches_only_the_players_it_is_shown_to() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut shown = Client::join(&server, &world, "Shown", AT)?;
        let mut other = Client::join(&server, &world, "Other", AT)?;
        let mob = create(&world, &EntityType::ZOMBIE, true);
        let witness = create(&world, &EntityType::ZOMBIE, false);
        assert!(world.spawn_entity(mob.clone()));
        stir(&world, &mob, 1.0)?;
        for client in [&mut shown, &mut other] {
            let packets = client.received().await?;
            assert!(!names(&packets, mob.as_ref()));
            assert!(!has_sound(&packets));
        }
        assert!(world.spawn_entity(witness.clone()));
        stir(&world, &witness, 1.0)?;
        for client in [&mut shown, &mut other] {
            assert!(names(&client.received().await?, witness.as_ref()));
        }

        show(&shown, mob.as_ref());
        assert!(spawns(&shown.received().await?, mob.as_ref()));
        stir(&world, &mob, 2.0)?;
        let packets = shown.received().await?;
        assert!(names(&packets, mob.as_ref()));
        assert!(has_sound(&packets));
        let packets = other.received().await?;
        assert_eq!(
            packets
                .iter()
                .filter(|p| named(p).contains(&mob.get_entity().entity_id))
                .map(|p| p.id)
                .collect::<Vec<_>>(),
            Vec::<i32>::new()
        );
        assert!(!has_sound(&packets));

        let mut newcomer = Client::join(&server, &world, "Newcomer", AT)?;
        stir(&world, &mob, 3.0)?;
        let packets = newcomer.received().await?;
        assert!(!names(&packets, mob.as_ref()));
        assert!(!has_sound(&packets));

        hide(&shown, mob.as_ref());
        let packets = shown.received().await?;
        assert!(packets.iter().any(|p| {
            p.id == CRemoveEntities::to_id(CURRENT_MC_VERSION)
                && named(p).contains(&mob.get_entity().entity_id)
        }));
        stir(&world, &mob, 4.0)?;
        let packets = shown.received().await?;
        assert!(!names(&packets, mob.as_ref()));
        assert!(!has_sound(&packets));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn leaving_the_world_forgets_what_was_shown() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut client = Client::join(&server, &world, "Traveller", AT)?;
        let mob = create(&world, &EntityType::ZOMBIE, true);
        assert!(world.spawn_entity(mob.clone()));
        show(&client, mob.as_ref());
        assert!(spawns(&client.received().await?, mob.as_ref()));

        assert!(world.remove_player(&client.player, false).await.is_some());
        world.add_player(&client.player)?;
        Client::load_chunk(&client.player, AT);
        client.received().await?;
        world
            .entity_tracker
            .pair_new_player_with_tracked_entities(&client.player, &world);
        stir(&world, &mob, 1.0)?;
        assert!(!names(&client.received().await?, mob.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_saved_hidden_entity_is_still_hidden_once_loaded() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut client = Client::join(&server, &world, "Watcher", AT)?;
        let mob = create(&world, &EntityType::ZOMBIE, true);
        assert!(world.spawn_entity(mob.clone()));
        let mut nbt = pumpkin_nbt::compound::NbtCompound::new();
        mob.write_nbt(&mut nbt);
        world.remove_entity(mob.as_ref());

        let loaded = crate::entity::r#type::load_entity(&EntityType::ZOMBIE, AT, &nbt, &world);
        assert!(world.add_entity_silent(loaded.clone()));
        stir(&world, &loaded, 1.0)?;
        let packets = client.received().await?;
        assert!(!names(&packets, loaded.as_ref()));
        show(&client, loaded.as_ref());
        assert!(spawns(&client.received().await?, loaded.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    fn mount(vehicle: &Arc<dyn EntityBase>, rider: &Arc<dyn EntityBase>) {
        assert!(
            vehicle
                .get_entity()
                .add_passenger_for_plugin(vehicle.clone(), rider.clone())
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_hidden_passenger_is_left_out_of_the_passenger_list() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut shown = Client::join(&server, &world, "Shown", AT)?;
        let mut other = Client::join(&server, &world, "Other", AT)?;
        let carrier = create(&world, &EntityType::PIG, false);
        let hidden = create(&world, &EntityType::CHICKEN, true);
        let plain = create(&world, &EntityType::CHICKEN, false);
        for entity in [&carrier, &hidden, &plain] {
            assert!(world.spawn_entity(entity.clone()));
        }
        show(&shown, hidden.as_ref());
        shown.received().await?;
        other.received().await?;

        let lists = |packets: &[RawPacket]| {
            packets
                .iter()
                .filter(|p| p.id == CSetPassengers::to_id(CURRENT_MC_VERSION))
                .map(named)
                .collect::<Vec<_>>()
        };
        let id = |e: &Arc<dyn EntityBase>| e.get_entity().entity_id;
        mount(&carrier, &hidden);
        assert_eq!(
            lists(&shown.received().await?),
            vec![vec![id(&carrier), id(&hidden)]]
        );
        let packets = other.received().await?;
        assert_eq!(lists(&packets), Vec::<Vec<i32>>::new());
        assert!(!names(&packets, hidden.as_ref()));
        mount(&carrier, &plain);
        assert_eq!(
            lists(&shown.received().await?),
            vec![vec![id(&carrier), id(&hidden), id(&plain)]]
        );
        let packets = other.received().await?;
        assert!(!names(&packets, hidden.as_ref()));
        assert_eq!(lists(&packets), vec![vec![id(&carrier), id(&plain)]]);

        // Pairing path.
        let mut newcomer = Client::join(&server, &world, "Newcomer", AT)?;
        let packets = newcomer.received().await?;
        assert!(!names(&packets, hidden.as_ref()));
        assert!(!lists(&packets).is_empty());
        assert!(
            lists(&packets)
                .iter()
                .all(|list| *list == vec![id(&carrier), id(&plain)])
        );

        // Dismount paths.
        assert!(carrier.get_entity().remove_passenger(id(&plain)));
        assert_eq!(lists(&other.received().await?), vec![vec![id(&carrier)]]);
        carrier
            .get_entity()
            .remove_passenger_on_disconnect(id(&hidden));
        let packets = other.received().await?;
        assert_eq!(lists(&packets), Vec::<Vec<i32>>::new());
        assert!(!names(&packets, carrier.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_hidden_vehicle_is_never_named_by_its_passenger_list() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut other = Client::join(&server, &world, "Other", AT)?;
        let carrier = create(&world, &EntityType::PIG, true);
        let hidden = create(&world, &EntityType::CHICKEN, true);
        let plain = create(&world, &EntityType::CHICKEN, false);
        for entity in [&carrier, &hidden, &plain] {
            assert!(world.spawn_entity(entity.clone()));
        }
        mount(&carrier, &hidden);
        mount(&carrier, &plain);
        let mut newcomer = Client::join(&server, &world, "Newcomer", AT)?;
        for client in [&mut other, &mut newcomer] {
            let packets = client.received().await?;
            assert!(!names(&packets, carrier.as_ref()));
            assert!(!names(&packets, hidden.as_ref()));
        }
        assert!(
            carrier
                .get_entity()
                .remove_passenger(plain.get_entity().entity_id)
        );
        assert!(!names(&other.received().await?, carrier.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_hit_on_a_hidden_entity_is_not_announced() -> TestResult {
        use pumpkin_protocol::java::client::play::CEntityAnimation;

        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        for legacy in [false, true] {
            server.set_combat_mode(if legacy {
                pumpkin_config::CombatMode::Legacy1_8
            } else {
                pumpkin_config::CombatMode::Modern
            });
            let mut attacker = Client::join(&server, &world, "Attacker", AT)?;
            let mut other = Client::join(&server, &world, "Other", AT)?;
            let mob = create(&world, &EntityType::ZOMBIE, true);
            assert!(world.spawn_entity(mob.clone()));
            show(&attacker, mob.as_ref());
            attacker.received().await?;

            let body = attacker.player.get_entity();
            body.on_ground.store(false, Relaxed);
            attacker
                .player
                .living_entity
                .entity
                .fall_distance
                .store(1.0);
            attacker.player.last_attacked_ticks.store(100, Relaxed);
            attacker.player.attack(&mob);

            let packets = attacker.received().await?;
            assert!(
                packets
                    .iter()
                    .any(|p| p.id == CEntityAnimation::to_id(CURRENT_MC_VERSION)),
                "legacy: {legacy}"
            );
            let packets = other.received().await?;
            assert!(!names(&packets, mob.as_ref()), "legacy: {legacy}");
        }
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn damage_does_not_name_a_hidden_attacker() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let mut shown = Client::join(&server, &world, "Shown", AT)?;
        let mut other = Client::join(&server, &world, "Other", AT)?;
        let attacker = create(&world, &EntityType::ZOMBIE, true);
        let victim = create(&world, &EntityType::ZOMBIE, false);
        assert!(world.spawn_entity(attacker.clone()));
        assert!(world.spawn_entity(victim.clone()));
        show(&shown, attacker.as_ref());
        shown.received().await?;
        other.received().await?;

        assert!(victim.damage_with_context(
            victim.as_ref(),
            1.0,
            pumpkin_data::damage::DamageType::MOB_ATTACK,
            None,
            Some(attacker.as_ref()),
            Some(attacker.as_ref()),
        ));
        assert!(names(&shown.received().await?, attacker.as_ref()));
        let packets = other.received().await?;
        assert!(names(&packets, victim.as_ref()));
        assert!(!names(&packets, attacker.as_ref()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_change_of_world_forgets_what_was_shown() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let arena = server.create_world("arena".into(), world.dimension.clone());
        let chunk = BlockPos::floored_v(AT).chunk_position();
        for level in [&world.level, &arena.level] {
            level.loaded_chunks.insert(
                chunk,
                pumpkin_world::chunk::ChunkData::empty_sync(chunk.x, chunk.y),
            );
        }
        let mut client = Client::join(&server, &world, "Traveller", AT)?;
        let mut config = (**client.player.config.load()).clone();
        config.view_distance = std::num::NonZero::<u8>::MIN;
        client.player.config.store(Arc::new(config));
        let mob = create(&world, &EntityType::ZOMBIE, true);
        assert!(world.spawn_entity(mob.clone()));
        show(&client, mob.as_ref());
        assert!(spawns(&client.received().await?, mob.as_ref()));
        assert!(client.player.can_see_entity(mob.get_entity()));

        for destination in [&arena, &world] {
            client
                .player
                .clone()
                .teleport_world(destination.clone(), AT, None, None)
                .await;
            assert!(Arc::ptr_eq(&client.player.world(), destination));
        }
        assert!(!client.player.can_see_entity(mob.get_entity()));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn only_live_hidden_entities_are_remembered_as_shown() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
        let client = Client::join(&server, &world, "Viewer", AT)?;
        let remembered = || {
            client
                .player
                .shown_entities
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .len()
        };
        let plain = create(&world, &EntityType::ZOMBIE, false);
        let hidden = create(&world, &EntityType::ZOMBIE, true);
        assert!(world.spawn_entity(plain.clone()));
        assert!(world.spawn_entity(hidden.clone()));
        show(&client, plain.as_ref());
        assert_eq!(remembered(), 0);
        show(&client, hidden.as_ref());
        assert_eq!(remembered(), 1);
        world.remove_entity(hidden.as_ref());
        assert_eq!(remembered(), 0);
        show(&client, hidden.as_ref());
        assert_eq!(remembered(), 0);
        server.shutdown().await;
        Ok(())
    }
}
