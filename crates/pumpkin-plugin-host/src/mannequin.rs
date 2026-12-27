use crate::uuid::Uuid;
use pumpkin_core::entity::{EntityBase, decoration::mannequin};
use pumpkin_data::data_component_impl::{ProfileImpl, ProfileProperty as InternalProperty};
use pumpkin_macros::api;
use std::sync::Arc;

pub const API_SINCE: &str = "0.2.1";

#[api(import = "world")]
pub type Entity = Arc<dyn EntityBase>;
#[api(import = "text")]
pub type TextComponent = pumpkin_util::text::TextComponent;
#[api(import = "common")]
pub type Hand = crate::event_types::Hand;

/// A single profile property (typically `textures`) with an optional Mojang signature.
#[api]
pub struct ProfileProperty {
    pub name: String,
    pub value: String,
    pub signature: Option<String>,
}

/// Skin profile of a mannequin. When both `name` and `id` are present the profile is sent
/// to clients as a complete static game profile (no Mojang lookup); otherwise as a partial one.
#[api]
pub struct MannequinProfile {
    pub name: Option<String>,
    pub id: Option<Uuid>,
    pub properties: Vec<ProfileProperty>,
}

const fn uuid_to_words(id: Uuid) -> [i32; 4] {
    [
        (id.high >> 32) as i32,
        id.high as i32,
        (id.low >> 32) as i32,
        id.low as i32,
    ]
}

fn words_to_uuid([a, b, c, d]: [i32; 4]) -> Uuid {
    let join = |high: i32, low: i32| (u64::from(high as u32) << 32) | u64::from(low as u32);
    Uuid {
        high: join(a, b),
        low: join(c, d),
    }
}

impl From<MannequinProfile> for ProfileImpl {
    fn from(profile: MannequinProfile) -> Self {
        Self {
            name: profile.name,
            id: profile.id.map(uuid_to_words),
            properties: profile
                .properties
                .into_iter()
                .map(|p| InternalProperty {
                    name: p.name,
                    value: p.value,
                    signature: p.signature,
                })
                .collect(),
            ..Default::default()
        }
    }
}

impl From<ProfileImpl> for MannequinProfile {
    fn from(profile: ProfileImpl) -> Self {
        Self {
            name: profile.name,
            id: profile.id.map(words_to_uuid),
            properties: profile
                .properties
                .into_iter()
                .map(|p| ProfileProperty {
                    name: p.name,
                    value: p.value,
                    signature: p.signature,
                })
                .collect(),
        }
    }
}

/// The vanilla `minecraft:mannequin` entity (a player-shaped, server-side NPC).
pub struct MannequinEntity(Arc<mannequin::MannequinEntity>);

#[api(resource)]
impl MannequinEntity {
    /// Casts an entity to a mannequin. Returns none if the entity is not a mannequin.
    #[must_use]
    pub fn from_entity(entity: &Entity) -> Option<Self> {
        Arc::downcast(entity.clone()).ok().map(Self)
    }

    /// Returns the underlying entity.
    #[must_use]
    pub fn get_entity(&self) -> Entity {
        self.0.clone()
    }

    /// Returns the current skin profile.
    #[must_use]
    pub fn get_profile(&self) -> MannequinProfile {
        self.0.get_profile().into()
    }

    /// Sets the skin profile.
    pub fn set_profile(&self, profile: MannequinProfile) {
        self.0.set_profile(profile.into());
    }

    /// Sets the visible skin layers bitmask (0x7F = all layers).
    pub fn set_layers(&self, mask: u8) {
        self.0.set_layers_mask(mask);
    }

    /// Sets the dominant hand.
    pub fn set_main_hand(&self, hand: Hand) {
        self.0.set_main_hand_id(match hand {
            Hand::Left => 0,
            Hand::Right => 1,
        });
    }

    /// Sets whether the mannequin is immovable.
    pub fn set_immovable(&self, immovable: bool) {
        self.0.set_immovable(immovable);
    }

    /// Sets the description shown under the name. none hides it.
    pub fn set_description(&self, text: Option<TextComponent>) {
        let hide = text.is_none();
        self.0
            .set_description_state(text.unwrap_or_else(|| TextComponent::text("")), hide);
    }
}
