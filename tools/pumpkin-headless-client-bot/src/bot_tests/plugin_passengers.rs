use std::sync::Arc;

use pumpkin_core::{
    entity::{
        Entity, EntityBase,
        passive::{chicken::ChickenEntity, sheep::SheepEntity},
    },
    server::Server,
};
use pumpkin_data::{dimension::Dimension, entity::EntityType};
use pumpkin_util::math::vector3::Vector3;

/// A plugin that hangs a model on a mob (bones as passengers, then the rider) calls `add-passenger`
/// several times on the same carrier. Bukkit's `Entity.addPassenger` is `startRiding(vehicle, true)`,
/// so every call mounts; a mob only seats one passenger for a player's right click, but a plugin's
/// mount must not be refused (gapi-rs 3D mounts broke at the v0.2 rebase because of that).
///
/// This runs the entry point the WASM hosts call (`Entity::add_passenger_for_plugin`).
pub fn run_plugin_passengers_test(
    server: &Arc<Server>,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let world = server.get_world_from_dimension(&Dimension::OVERWORLD);
    let at = Vector3::new(0.5, 80.0, 0.5);

    let carrier = SheepEntity::new(Entity::new(world.clone(), at, &EntityType::SHEEP));
    if !world.spawn_entity(carrier.clone()) {
        return Err("plugin_passengers: could not spawn the carrier sheep".into());
    }
    let vehicle: Arc<dyn EntityBase> = carrier;

    let mut passengers: Vec<Arc<dyn EntityBase>> = Vec::new();
    for _ in 0..3 {
        let chicken = ChickenEntity::new(Entity::new(world.clone(), at, &EntityType::CHICKEN));
        if !world.spawn_entity(chicken.clone()) {
            return Err("plugin_passengers: could not spawn a passenger".into());
        }
        passengers.push(chicken);
    }

    for (index, passenger) in passengers.iter().enumerate() {
        let mounted = vehicle
            .get_entity()
            .add_passenger_for_plugin(vehicle.clone(), passenger.clone());
        if !mounted {
            return Err(format!(
                "plugin_passengers: passenger {} of 3 was refused by the carrier",
                index + 1
            ));
        }
    }

    let seated = vehicle
        .get_entity()
        .passengers
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .len();
    if seated != 3 {
        return Err(format!(
            "plugin_passengers: the carrier holds {seated} passengers, expected 3"
        ));
    }
    for (index, passenger) in passengers.iter().enumerate() {
        let rides = passenger
            .get_entity()
            .get_vehicle()
            .is_some_and(|v| v.get_entity().entity_id == vehicle.get_entity().entity_id);
        if !rides {
            return Err(format!(
                "plugin_passengers: passenger {} does not ride the carrier",
                index + 1
            ));
        }
    }

    summary_lines.push("[PASS] bot:plugin_passengers_all_mount".to_string());
    Ok(())
}
