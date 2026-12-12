use crate::entity::player::Player;
use pumpkin_data::item_stack::ItemStack;
use pumpkin_macros::{Event, cancellable};
use std::sync::Arc;

/// An event that occurs when a player finishes consuming an item (food, potion, etc.).
///
/// It fires at the END of the consumption (vanilla `completeUsingItem`). Cancelling it consumes
/// nothing: no effect, no item used up.
#[cancellable]
#[derive(Event, Clone)]
pub struct PlayerItemConsumeEvent {
    /// The player consuming the item.
    pub player: Arc<Player>,

    /// The registry name of the item being consumed.
    pub item_name: String,

    /// The item that takes the place of the consumed one: vanilla's use remainder (empty bottle,
    /// bowl...) or nothing. A plugin can empty or change it (Bukkit `setReplacement`).
    /// `None` leaves the vanilla remainder (events coming from older hosts do not know the field).
    pub replacement: Option<ItemStack>,
}

impl PlayerItemConsumeEvent {
    #[must_use]
    pub const fn new(
        player: Arc<Player>,
        item_name: String,
        replacement: Option<ItemStack>,
    ) -> Self {
        Self {
            player,
            item_name,
            replacement,
            cancelled: false,
        }
    }
}
