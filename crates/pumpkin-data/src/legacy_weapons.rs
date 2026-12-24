//! Minecraft 1.8 weapon damage (`[pvp] combat = "legacy_1_8"`), the single source for the damage
//! the server applies (`pumpkin-core`) and the one the client shows (`pumpkin-protocol`).

use crate::item::Item;

/// Item attack bonus (on top of the player's base 1.0) in 1.8, for the tools that exist there.
#[must_use]
pub fn weapon_bonus(item: &Item) -> Option<f64> {
    // (sword, axe, pickaxe, shovel) share the tier: wood 0, stone 1, iron 2, diamond 3, gold 0.
    const TIERS: [([&Item; 4], f64); 5] = [
        (
            [
                &Item::WOODEN_SWORD,
                &Item::WOODEN_AXE,
                &Item::WOODEN_PICKAXE,
                &Item::WOODEN_SHOVEL,
            ],
            0.0,
        ),
        (
            [
                &Item::STONE_SWORD,
                &Item::STONE_AXE,
                &Item::STONE_PICKAXE,
                &Item::STONE_SHOVEL,
            ],
            1.0,
        ),
        (
            [
                &Item::IRON_SWORD,
                &Item::IRON_AXE,
                &Item::IRON_PICKAXE,
                &Item::IRON_SHOVEL,
            ],
            2.0,
        ),
        (
            [
                &Item::DIAMOND_SWORD,
                &Item::DIAMOND_AXE,
                &Item::DIAMOND_PICKAXE,
                &Item::DIAMOND_SHOVEL,
            ],
            3.0,
        ),
        (
            [
                &Item::GOLDEN_SWORD,
                &Item::GOLDEN_AXE,
                &Item::GOLDEN_PICKAXE,
                &Item::GOLDEN_SHOVEL,
            ],
            0.0,
        ),
    ];
    const KIND_BASE: [f64; 4] = [4.0, 3.0, 2.0, 1.0];
    for (items, tier) in TIERS {
        for (index, candidate) in items.iter().enumerate() {
            if candidate.id == item.id {
                return Some(KIND_BASE[index] + tier);
            }
        }
    }
    None
}
