use super::{AccessorExt, in_active_context, run_blocking};
use crate::LockIgnorePoison;
use crate::RequireServer;
use crate::RwLockIgnorePoison;

use pumpkin_util::text::TextComponent;
use wasmtime::component::{Accessor, HasSelf, Resource};

use crate::pumpkin::plugin::enchantments::{
    CustomEnchantment as WitCustomEnchantment, EnchantmentManager as WitEnchantmentManager,
};
use crate::pumpkin::plugin::recipe::RecipeManager as WitRecipeManager;
use pumpkin::plugin::server::CommandSender as WasmCommandSender;
use pumpkin_core::command::CommandSender;

use super::permission::to_wit_permission;
use super::player::{from_wit_permission_level, parse_ban_expiry, to_wit_permission_level};
use crate::state::PluginHostState;
use crate::{
    pumpkin::{
        self,
        plugin::{
            datapack::DatapackManager as WitDatapackManager,
            permission::Permission,
            player::{BanIpOptions, BanPlayerOptions, Player},
            server::{
                BanManager as WitBanManager, BannedIpEntry, BannedPlayerEntry,
                CombatMode as WitCombatMode, Difficulty, Dimension, OpEntry,
                OpManager as WitOpManager, ProcessInfo, Server, SysInfo,
                WhitelistEntry as WitWhitelistEntry, WhitelistManager as WitWhitelistManager,
            },
            uuid::Uuid as WitUuid,
        },
    },
    uuid::UuidExt,
};
use pumpkin_core::data::SaveJSONConfiguration;
use pumpkin_core::data::datapack::dynamic_registry_manager::RegisterEntryError;
use pumpkin_core::plugin::permissions;

impl pumpkin::plugin::server::Host for PluginHostState {}

impl pumpkin::plugin::server::HostServer for PluginHostState {
    fn get_sys_info(&mut self, _res: Resource<Server>) -> wasmtime::Result<SysInfo> {
        let has_perm = |p: &str| self.permissions.iter().any(|perm| perm == p);

        let sys = sysinfo::System::new_all().ok();

        let cpu_count = if has_perm(permissions::SYS_INFO) || has_perm(permissions::SYS_INFO_CPU) {
            sys.as_ref().map(|s| s.cpus().len() as u32)
        } else {
            None
        };

        let (total_memory, used_memory) =
            if has_perm(permissions::SYS_INFO) || has_perm(permissions::SYS_INFO_RAM) {
                (
                    sys.as_ref().map(sysinfo::System::total_memory),
                    sys.as_ref().map(sysinfo::System::used_memory),
                )
            } else {
                (None, None)
            };

        let (os_name, os_version) =
            if has_perm(permissions::SYS_INFO) || has_perm(permissions::SYS_INFO_OS) {
                (
                    sysinfo::System::name().ok(),
                    sysinfo::System::os_version().ok(),
                )
            } else {
                (None, None)
            };

        Ok(SysInfo {
            cpu_count,
            total_memory,
            used_memory,
            os_name,
            os_version,
            pumpkin_version: env!("CARGO_PKG_VERSION").to_string(),
        })
    }

    fn get_process_info(&mut self, _res: Resource<Server>) -> wasmtime::Result<ProcessInfo> {
        let has_perm = |p: &str| self.permissions.iter().any(|perm| perm == p);
        let cpu = has_perm(permissions::SYS_INFO) || has_perm(permissions::SYS_INFO_CPU);
        let ram = has_perm(permissions::SYS_INFO) || has_perm(permissions::SYS_INFO_RAM);
        let usage = (cpu || ram).then(current_process_usage).flatten();
        Ok(ProcessInfo {
            cpu_time_ms: usage.filter(|_| cpu).map(|(cpu_ms, _)| cpu_ms),
            available_cpus: cpu.then(available_cpus),
            memory_rss: usage.filter(|_| ram).map(|(_, rss)| rss),
            memory_working_set: ram.then(cgroup_working_set).flatten(),
            memory_limit: ram.then(cgroup_memory_limit).flatten(),
        })
    }

    fn get_difficulty(&mut self, _res: Resource<Server>) -> wasmtime::Result<Difficulty> {
        let server = self.require_server()?;

        Ok(match server.get_difficulty() {
            pumpkin_util::Difficulty::Peaceful => Difficulty::Peaceful,
            pumpkin_util::Difficulty::Easy => Difficulty::Easy,
            pumpkin_util::Difficulty::Normal => Difficulty::Normal,
            pumpkin_util::Difficulty::Hard => Difficulty::Hard,
        })
    }

    fn get_combat_mode(&mut self, _res: Resource<Server>) -> wasmtime::Result<WitCombatMode> {
        let server = self.require_server()?;
        Ok(if server.combat_mode().is_legacy() {
            WitCombatMode::Legacy18
        } else {
            WitCombatMode::Modern
        })
    }

    fn is_difficulty_locked(&mut self, _res: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        Ok(server.level_info.load().difficulty_locked)
    }

    fn get_player_count(&mut self, _res: Resource<Server>) -> wasmtime::Result<u32> {
        let server = self.require_server()?;
        Ok(server.get_player_count() as u32)
    }

    fn get_mspt(&mut self, _res: Resource<Server>) -> wasmtime::Result<f64> {
        let server = self.require_server()?;
        Ok(server.get_mspt())
    }

    fn get_tps(&mut self, _res: Resource<Server>) -> wasmtime::Result<f64> {
        let server = self.require_server()?;
        Ok(server.get_tps())
    }

    fn get_all_players(
        &mut self,
        _res: Resource<Server>,
    ) -> wasmtime::Result<Vec<Resource<Player>>> {
        let server = self.require_server()?;

        Ok(server
            .get_all_players()
            .into_iter()
            .map(|player| self.add(player).expect("failed to add player resource"))
            .collect())
    }

    fn get_player_by_name(
        &mut self,
        _rep: Resource<Server>,
        name: String,
    ) -> wasmtime::Result<Option<Resource<Player>>> {
        let server = self.require_server()?;

        server
            .get_player_by_name(&name)
            .map(|player| self.add(player))
            .transpose()
    }

    fn get_player_by_uuid(
        &mut self,
        _rep: Resource<Server>,
        id: WitUuid,
    ) -> wasmtime::Result<Option<Resource<Player>>> {
        let uuid = WitUuid::from_wit(&id);

        let server = self.require_server()?;

        server
            .get_player_by_uuid(uuid)
            .map(|player| self.add(player))
            .transpose()
    }

    fn get_all_worlds(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Vec<Resource<pumpkin::plugin::world::World>>> {
        let server = self.require_server()?;

        Ok(server
            .worlds
            .load()
            .iter()
            .map(|world| {
                self.add(world.clone())
                    .expect("failed to add world resource")
            })
            .collect())
    }

    fn get_world_by_name(
        &mut self,
        _rep: Resource<Server>,
        name: String,
    ) -> wasmtime::Result<Option<Resource<pumpkin::plugin::world::World>>> {
        let server = self.require_server()?;

        Ok(server
            .get_world_by_name(&name)
            .map(|world| self.add(world).expect("failed to add world resource")))
    }

    fn has_world(&mut self, _rep: Resource<Server>, name: String) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.get_world_by_name(&name).is_some())
    }

    fn hold_logins(
        &mut self,
        _rep: Resource<Server>,
        timeout_millis: u32,
        message: Resource<pumpkin::plugin::text::TextComponent>,
    ) -> wasmtime::Result<()> {
        let server = self.require_server()?.clone();
        let message = self.take(message)?;
        server.hold_logins(
            std::time::Duration::from_millis(timeout_millis.into()),
            message,
        );
        Ok(())
    }

    fn world_exists(&mut self, _rep: Resource<Server>, name: String) -> wasmtime::Result<bool> {
        Ok(self.require_server()?.world_exists(&name))
    }

    fn set_default_world(
        &mut self,
        _rep: Resource<Server>,
        name: String,
    ) -> wasmtime::Result<Result<(), String>> {
        let server = self.require_server()?;

        Ok(server.set_default_world(&name))
    }

    fn get_players_in_world(
        &mut self,
        _rep: Resource<Server>,
        world: Resource<pumpkin::plugin::world::World>,
    ) -> wasmtime::Result<Vec<Resource<pumpkin::plugin::player::Player>>> {
        let world_res = self.take(world)?;
        let players = world_res.players.load();
        let mut player_resources = Vec::with_capacity(players.len());
        for p in players.iter() {
            let res = self.add(p.clone())?;
            player_resources.push(res);
        }
        Ok(player_resources)
    }

    fn get_player_count_in_world(
        &mut self,
        _rep: Resource<Server>,
        world: Resource<pumpkin::plugin::world::World>,
    ) -> wasmtime::Result<u32> {
        let world_res = self.take(world)?;
        Ok(world_res.players.load().len() as u32)
    }

    fn delete_message_by_signature(
        &mut self,
        _rep: Resource<Server>,
        signature: Vec<u8>,
    ) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        let packet = pumpkin_protocol::java::client::play::CDeleteChat::from_signature(&signature);
        server.broadcast_packet_all(&packet);
        Ok(())
    }

    fn delete_message_by_id(
        &mut self,
        _rep: Resource<Server>,
        signature_id: i32,
    ) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        let packet = pumpkin_protocol::java::client::play::CDeleteChat::from_cache_id(signature_id);
        server.broadcast_packet_all(&packet);
        Ok(())
    }

    fn broadcast_tab_list_header_footer(
        &mut self,
        _rep: Resource<Server>,
        header: Resource<pumpkin::plugin::text::TextComponent>,
        footer: Resource<pumpkin::plugin::text::TextComponent>,
    ) -> wasmtime::Result<()> {
        let header = self.take(header)?;
        let footer = self.take(footer)?;
        let server = self.require_server()?;
        server.broadcast_tab_list_header_footer(&header, &footer);
        Ok(())
    }

    fn get_max_players(&mut self, _rep: Resource<Server>) -> wasmtime::Result<u32> {
        let server = self.require_server()?;

        Ok(server.advanced_config.networking.java.max_players)
    }

    fn is_hardcore(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.basic_config.hardcore)
    }

    fn is_online_mode(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.advanced_config.networking.java.online_mode)
    }

    fn get_motd(&mut self, _rep: Resource<Server>) -> wasmtime::Result<String> {
        let server = self.require_server()?;

        Ok(server.advanced_config.networking.java.motd.clone())
    }

    fn has_whitelist(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.white_list.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn get_allow_nether(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.basic_config.allow_nether)
    }

    fn get_allow_end(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;

        Ok(server.basic_config.allow_end)
    }

    fn get_view_distance(&mut self, _rep: Resource<Server>) -> wasmtime::Result<u8> {
        let server = self.require_server()?;

        Ok(server.advanced_config.networking.java.view_distance.get())
    }

    fn get_simulation_distance(&mut self, _rep: Resource<Server>) -> wasmtime::Result<u8> {
        let server = self.require_server()?;

        Ok(server
            .advanced_config
            .networking
            .java
            .simulation_distance
            .get())
    }

    fn get_default_gamemode(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<pumpkin::plugin::common::GameMode> {
        let server = self.require_server()?;
        let gm = server.defaultgamemode.lock_ignore_poison().gamemode;
        Ok(super::events::to_wasm_game_mode(gm))
    }

    fn get_spawn_protection_radius(&mut self, _rep: Resource<Server>) -> wasmtime::Result<u32> {
        let server = self.require_server()?;
        Ok(server.basic_config.spawn_protection)
    }

    fn get_port(&mut self, _rep: Resource<Server>) -> wasmtime::Result<u16> {
        let server = self.require_server()?;
        Ok(server.advanced_config.networking.java.address.port())
    }

    fn get_minecraft_version(&mut self, _rep: Resource<Server>) -> wasmtime::Result<String> {
        Ok(pumpkin_data::packet::CURRENT_MC_VERSION.to_string())
    }

    fn get_recipe_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitRecipeManager>> {
        let server = self.require_server()?;
        self.add(server.recipe_manager.clone())
    }

    fn get_op_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitOpManager>> {
        let server = self.require_server()?;
        self.add(server.clone())
    }

    fn get_ban_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitBanManager>> {
        let server = self.require_server()?;
        self.add(server.clone())
    }

    fn get_whitelist_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitWhitelistManager>> {
        let server = self.require_server()?;
        self.add(server.clone())
    }

    fn get_advancement(
        &mut self,
        _rep: Resource<Server>,
        id: String,
    ) -> wasmtime::Result<Option<pumpkin::plugin::advancement::AdvancementInfo>> {
        let Some(advancement) = crate::advancement::find_advancement(&id) else {
            return Ok(None);
        };
        crate::advancement::to_wasm_advancement_info(self, advancement).map(Some)
    }

    fn get_all_advancement_ids(&mut self, _rep: Resource<Server>) -> wasmtime::Result<Vec<String>> {
        let ids = pumpkin_data::Advancement::get_identifier_list()
            .iter()
            .map(ToString::to_string)
            .collect();
        Ok(ids)
    }

    fn get_enchantment_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitEnchantmentManager>> {
        let server = self.require_server()?;
        self.add(server.enchantment_manager.clone())
    }

    fn get_datapack_manager(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Resource<WitDatapackManager>> {
        let server = self.require_server()?;
        self.add(server.clone())
    }

    fn register_custom_biome(
        &mut self,
        _rep: Resource<Server>,
        config: pumpkin::plugin::server::CustomBiomeConfig,
    ) -> wasmtime::Result<Result<u8, String>> {
        let server = self.require_server()?;
        let id = config.id.trim().to_string();
        if id.len() > i16::MAX as usize {
            return Ok(Err(
                "custom biome ID is too long to send to clients".to_string()
            ));
        }
        let Some((namespace, _)) = id.split_once(':').filter(|(namespace, path)| {
            !namespace.is_empty()
                && !path.is_empty()
                && pumpkin_util::identifier::Identifier::is_valid_namespace(namespace)
                && pumpkin_util::identifier::Identifier::is_valid_path(path)
        }) else {
            return Ok(Err(
                "custom biome ID must be a valid namespaced ID (e.g. \"myplugin:crimson_highlands\")"
                    .to_string(),
            ));
        };
        if namespace == "minecraft" {
            return Ok(Err(
                "custom biome ID cannot use the \"minecraft\" namespace".to_string(),
            ));
        }

        let fmt_hex = |rgb: u32| format!("#{:06x}", rgb & 0x00FF_FFFF);

        let mut effects = pumpkin_nbt::compound::NbtCompound::new();
        effects.put_string("water_color", fmt_hex(config.water_color));
        if let Some(grass) = config.grass_color {
            effects.put_string("grass_color", fmt_hex(grass));
        }
        if let Some(foliage) = config.foliage_color {
            effects.put_string("foliage_color", fmt_hex(foliage));
        }

        let mut attributes = pumpkin_nbt::compound::NbtCompound::new();
        attributes.put_string("minecraft:visual/sky_color", fmt_hex(config.sky_color));
        if let Some(fog) = config.fog_color {
            attributes.put_string("minecraft:visual/fog_color", fmt_hex(fog));
        }
        if let Some(water_fog) = config.water_fog_color {
            attributes.put_string("minecraft:visual/water_fog_color", fmt_hex(water_fog));
        }

        let mut root = pumpkin_nbt::compound::NbtCompound::new();
        root.put_double("temperature", f64::from(config.temperature));
        root.put_double("downfall", f64::from(config.downfall));
        root.put_bool("has_precipitation", config.has_precipitation);
        root.put_compound("effects", effects);
        root.put_compound("attributes", attributes);
        root.put_list("carvers", Vec::new());
        root.put_list("features", Vec::new());

        let nbt_bytes = pumpkin_nbt::Nbt::from(root)
            .write_unnamed()
            .to_vec()
            .into_boxed_slice();

        // Chunks store biomes as `u8`, so the registry cannot grow past 256 entries.
        let raw_id = server.datapack_manager.register_dynamic_registry_entry(
            "minecraft:worldgen/biome",
            id,
            nbt_bytes,
            u32::from(u8::MAX),
        );
        let raw_id = match raw_id {
            Ok(raw_id) => u8::try_from(raw_id).ok(),
            // Clients only receive registries once, during configuration.
            Err(RegisterEntryError::SentToClient) => {
                return Ok(Err(
                    "custom biomes must be registered before any player joins".to_string(),
                ));
            }
            Err(RegisterEntryError::RawIdLimit) => None,
        };
        let Some(raw_id) = raw_id else {
            return Ok(Err("biome registry is full (256 biomes)".to_string()));
        };
        Ok(Ok(raw_id))
    }

    fn get_biome_raw_id(
        &mut self,
        _rep: Resource<Server>,
        id: String,
    ) -> wasmtime::Result<Option<u8>> {
        let server = self.require_server()?;
        Ok(server
            .datapack_manager
            .get_dynamic_registry_raw_id("minecraft:worldgen/biome", id.trim())
            .and_then(|raw| u8::try_from(raw).ok()))
    }

    fn set_server_links(
        &mut self,
        _rep: Resource<Server>,
        links: Vec<pumpkin::plugin::player::ServerLink>,
    ) -> wasmtime::Result<()> {
        let server = self.require_server().cloned()?;
        let mut converted = Vec::new();
        for link in links {
            converted.push(super::player::from_wit_server_link(self, link)?);
        }
        let protocol_links: Vec<pumpkin_protocol::Link<'_>> = converted
            .iter()
            .map(|(label, url)| pumpkin_protocol::Link::new(label.clone(), url))
            .collect();
        server.broadcast_server_links(&protocol_links);
        Ok(())
    }

    fn get_all_permissions(&mut self, _rep: Resource<Server>) -> wasmtime::Result<Vec<Permission>> {
        let registry = &self.require_server()?.permission_manager.registry;
        Ok(registry
            .get_permissions()
            .into_iter()
            .map(to_wit_permission)
            .collect())
    }

    fn get_java_ip(&mut self, _rep: Resource<Server>) -> wasmtime::Result<String> {
        let server = self.require_server()?;
        Ok(server
            .advanced_config
            .networking
            .java
            .address
            .ip()
            .to_string())
    }

    fn get_bedrock_ip(&mut self, _rep: Resource<Server>) -> wasmtime::Result<Option<String>> {
        let server = self.require_server()?;
        let bedrock = &server.advanced_config.networking.bedrock;
        Ok((bedrock.enabled && bedrock.nethernet.enabled)
            .then(|| bedrock.nethernet.address.ip().to_string()))
    }

    fn is_pvp_enabled(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        Ok(server.advanced_config.pvp.enabled)
    }

    fn is_whitelist_enforced(&mut self, _rep: Resource<Server>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        Ok(server.basic_config.enforce_whitelist)
    }

    fn get_op_permission_level(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<pumpkin::plugin::permission::PermissionLevel> {
        let server = self.require_server()?;
        Ok(super::player::to_wit_permission_level(
            server.basic_config.op_permission_level,
        ))
    }

    fn get_idle_timeout(&mut self, _rep: Resource<Server>) -> wasmtime::Result<i32> {
        let server = self.require_server()?;
        Ok(server
            .player_idle_timeout
            .load(std::sync::atomic::Ordering::Relaxed))
    }

    fn set_idle_timeout(&mut self, _rep: Resource<Server>, minutes: i32) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        server
            .player_idle_timeout
            .store(minutes, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    fn set_default_gamemode(
        &mut self,
        _rep: Resource<Server>,
        mode: pumpkin::plugin::common::GameMode,
    ) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        server.defaultgamemode.lock_ignore_poison().gamemode =
            super::events::from_wasm_game_mode(mode);
        Ok(())
    }

    fn get_tick_info(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<pumpkin::plugin::server::ServerTickInfo> {
        use std::sync::atomic::Ordering;
        let server = self.require_server()?;
        let tick_rate = server.tick_rate_manager.tickrate();
        let is_frozen = server.tick_rate_manager.is_frozen();
        let is_sprinting = server.tick_rate_manager.is_sprinting();
        let is_stepping = server.tick_rate_manager.is_stepping_forward();
        let tick_count = server.tick_count.load(Ordering::Relaxed);
        let average_tick_time = server.get_mspt();
        let tick_times_nanos = server.get_tick_times_nanos_copy().to_vec();
        Ok(pumpkin::plugin::server::ServerTickInfo {
            tick_rate,
            is_frozen,
            is_sprinting,
            is_stepping,
            average_tick_time,
            tick_count,
            tick_times_nanos,
        })
    }

    fn set_tick_rate(&mut self, _rep: Resource<Server>, tick_rate: f32) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        server.tick_rate_manager.set_tick_rate(server, tick_rate);
        Ok(())
    }

    fn set_tick_frozen(&mut self, _rep: Resource<Server>, frozen: bool) -> wasmtime::Result<()> {
        let server = self.require_server()?;
        server.tick_rate_manager.set_frozen(server, frozen);
        Ok(())
    }

    fn list_sounds(
        &mut self,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Vec<pumpkin::plugin::server::SoundEntry>> {
        Ok(pumpkin_data::sound::Sound::slice()
            .iter()
            .map(|s| pumpkin::plugin::server::SoundEntry {
                id: *s as u32,
                name: s.to_name().to_string(),
            })
            .collect())
    }

    fn drop(&mut self, rep: Resource<Server>) -> wasmtime::Result<()> {
        self.drop(rep)
    }
}

impl pumpkin::plugin::server::HostServerWithStore<PluginHostState> for HasSelf<PluginHostState> {
    async fn set_difficulty(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        difficulty: Difficulty,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;
        let internal_diff = match difficulty {
            Difficulty::Peaceful => pumpkin_util::Difficulty::Peaceful,
            Difficulty::Easy => pumpkin_util::Difficulty::Easy,
            Difficulty::Normal => pumpkin_util::Difficulty::Normal,
            Difficulty::Hard => pumpkin_util::Difficulty::Hard,
        };
        run_blocking(accessor, move || {
            server.set_difficulty(internal_diff, true);
        })
        .await
    }

    async fn set_combat_mode(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        mode: WitCombatMode,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;
        let mode = match mode {
            WitCombatMode::Modern => pumpkin_config::CombatMode::Modern,
            WitCombatMode::Legacy18 => pumpkin_config::CombatMode::Legacy1_8,
        };
        run_blocking(accessor, move || {
            server.set_combat_mode(mode);
        })
        .await
    }

    async fn set_difficulty_locked(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        locked: bool,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;
        run_blocking(accessor, move || {
            server.set_difficulty_locked(locked);
        })
        .await
    }

    async fn get_enchantment(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        id: String,
    ) -> wasmtime::Result<Option<WitCustomEnchantment>> {
        let server = accessor.server()?;

        if let Some(entry) = server.enchantment_manager.get(&id).await {
            let description = accessor.add_res(entry.description)?;
            return Ok(Some(WitCustomEnchantment {
                id: entry.id,
                description,
                max_level: entry.max_level,
                anvil_cost: entry.anvil_cost,
                supported_items: entry.supported_items,
                weight: entry.weight,
                slots: entry
                    .slots
                    .iter()
                    .map(super::enchantment::to_wit_slot)
                    .collect(),
                exclusive_set: entry.exclusive_set,
            }));
        }

        if let Some(vanilla) = super::enchantment::find_vanilla_enchantment(&id) {
            let description =
                accessor.add_res(TextComponent::translate(vanilla.description, []))?;
            return Ok(Some(WitCustomEnchantment {
                id: vanilla.name.to_string(),
                description,
                max_level: vanilla.max_level.max(1) as u32,
                anvil_cost: vanilla.anvil_cost,
                supported_items: vanilla
                    .supported_items
                    .0
                    .first()
                    .copied()
                    .unwrap_or("")
                    .to_string(),
                weight: vanilla.weight.max(1) as u32,
                slots: vanilla
                    .slots
                    .iter()
                    .map(super::enchantment::to_wit_slot)
                    .collect(),
                exclusive_set: vanilla.exclusive_set.map_or_else(Vec::new, |tag| {
                    tag.0.iter().map(|s| (*s).to_string()).collect()
                }),
            }));
        }

        Ok(None)
    }

    async fn get_all_enchantment_ids(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Vec<String>> {
        let server = accessor.server()?;
        let mut ids = server.enchantment_manager.get_all_ids().await;
        for enc in pumpkin_data::enchantment::Enchantment::ALL {
            ids.push(enc.name.to_string());
        }
        Ok(ids)
    }

    async fn create_world(
        accessor: &Accessor<PluginHostState, Self>,
        rep: Resource<Server>,
        name: String,
        dimension: Dimension,
    ) -> wasmtime::Result<Resource<pumpkin::plugin::world::World>> {
        Self::create_world_with_seed(accessor, rep, name, dimension, None).await
    }

    async fn create_world_with_seed(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        name: String,
        dimension: Dimension,
        seed: Option<i64>,
    ) -> wasmtime::Result<Resource<pumpkin::plugin::world::World>> {
        let server = accessor.server()?;

        let internal_dim = to_internal_dimension(dimension);
        let world = run_blocking(accessor, move || {
            server.try_create_world_with_seed(name, internal_dim, seed)
        })
        .await?
        .map_err(wasmtime::Error::msg)?;

        accessor
            .add_res(world)
            .map_err(|_| wasmtime::Error::msg("failed to add world resource"))
    }

    async fn create_void_world(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        name: String,
    ) -> wasmtime::Result<Result<Resource<pumpkin::plugin::world::World>, String>> {
        let server = accessor.server()?;
        let world = match run_blocking(accessor, move || server.try_create_void_world(name)).await?
        {
            Ok(world) => world,
            Err(err) => return Ok(Err(err)),
        };
        accessor
            .add_res(world)
            .map(Ok)
            .map_err(|_| wasmtime::Error::msg("failed to add world resource"))
    }

    async fn create_world_with_worker(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        name: String,
        dimension: Dimension,
        seed: Option<i64>,
        wasm_bytes: Vec<u8>,
        config: Vec<u8>,
        phases: pumpkin::plugin::world::GeneratorPhases,
    ) -> wasmtime::Result<Result<Resource<pumpkin::plugin::world::World>, String>> {
        let server = accessor.server()?;
        let internal_dim = to_internal_dimension(dimension);
        let cache_dir = accessor.with(|mut host| host.get().cache_dir.clone());

        let world = run_blocking(accessor, move || {
            server.create_world_with_generator(name, internal_dim, seed, |generator| {
                crate::world::build_hybrid_generator(
                    &wasm_bytes,
                    config,
                    cache_dir.as_deref(),
                    phases,
                    generator,
                )
            })
        })
        .await?;

        match world {
            Ok(world) => Ok(Ok(accessor
                .add_res(world)
                .map_err(|_| wasmtime::Error::msg("failed to add world resource"))?)),
            Err(err) => Ok(Err(err)),
        }
    }

    async fn unload_world(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        name: String,
    ) -> wasmtime::Result<Result<(), String>> {
        let server = accessor.server()?;

        in_active_context(accessor, server.unload_world(&name)).await
    }

    async fn save_all(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
    ) -> wasmtime::Result<Result<(), String>> {
        let server = accessor.server()?;

        in_active_context(accessor, server.save_all()).await
    }

    async fn broadcast_message(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        message: Resource<pumpkin::plugin::text::TextComponent>,
        sender: Resource<pumpkin::plugin::text::TextComponent>,
    ) -> wasmtime::Result<()> {
        let (server, message, sender) = accessor.with(|mut host| -> wasmtime::Result<_> {
            let state = host.get();
            let server = state.require_server()?.clone();
            let message = state.take(message)?;
            let sender = state.take(sender)?;
            Ok((server, message, sender))
        })?;
        run_blocking(accessor, move || {
            server.broadcast_message(&message, &sender, 0, None);
        })
        .await
    }

    async fn shutdown(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        save: bool,
    ) -> wasmtime::Result<Result<(), String>> {
        let (server, allowed) = accessor.with(|mut host| -> wasmtime::Result<_> {
            let state = host.get();
            let allowed = state
                .permissions
                .iter()
                .any(|p| p == pumpkin_core::plugin::permissions::SERVER_SHUTDOWN);
            Ok((state.require_server()?.clone(), allowed))
        })?;
        if !allowed {
            return Ok(Err(format!(
                "Plugin lacks required `{}` permission to shut down the server",
                pumpkin_core::plugin::permissions::SERVER_SHUTDOWN
            )));
        }
        if save && let Err(error) = in_active_context(accessor, server.save_all()).await? {
            return Ok(Err(error));
        }
        server.stop();
        Ok(Ok(()))
    }

    async fn execute_command(
        accessor: &Accessor<PluginHostState, Self>,
        _rep: Resource<Server>,
        command: String,
        sender: WasmCommandSender,
    ) -> wasmtime::Result<()> {
        let (server, native_sender) = accessor.with(|mut host| -> wasmtime::Result<_> {
            let state = host.get();
            let server = state.require_server().cloned()?;
            let native_sender = match sender {
                WasmCommandSender::Console => CommandSender::Console,
                WasmCommandSender::Player(player_res) => {
                    let player = state.take(player_res)?;
                    CommandSender::Player(player)
                }
            };
            Ok((server, native_sender))
        })?;

        run_blocking(accessor, move || {
            let dispatcher = server.command_dispatcher.load();
            dispatcher.handle_command(&native_sender.into_source(&server), &command);
        })
        .await
    }
}

impl pumpkin::plugin::server::HostOpManager for PluginHostState {
    fn is_op(&mut self, _res: Resource<WitOpManager>, id: WitUuid) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let ops = server.data.operator_config.read_ignore_poison();
        Ok(ops.get_entry(&uuid).is_some())
    }

    fn get_op(
        &mut self,
        _res: Resource<WitOpManager>,
        id: WitUuid,
    ) -> wasmtime::Result<Option<OpEntry>> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let ops = server.data.operator_config.read_ignore_poison();
        Ok(ops.get_entry(&uuid).map(|entry| OpEntry {
            uuid: WitUuid::to_wit(&entry.uuid),
            name: entry.name.clone(),
            level: to_wit_permission_level(entry.level),
            bypasses_player_limit: entry.bypasses_player_limit,
        }))
    }

    fn get_permission_level(
        &mut self,
        _res: Resource<WitOpManager>,
        id: WitUuid,
    ) -> wasmtime::Result<pumpkin::plugin::permission::PermissionLevel> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let ops = server.data.operator_config.read_ignore_poison();
        Ok(ops.get_entry(&uuid).map_or(
            pumpkin::plugin::permission::PermissionLevel::Zero,
            |entry| to_wit_permission_level(entry.level),
        ))
    }

    fn list_ops(&mut self, _res: Resource<WitOpManager>) -> wasmtime::Result<Vec<OpEntry>> {
        let server = self.require_server()?;
        let config = server.data.operator_config.read_ignore_poison();
        Ok(config
            .ops
            .iter()
            .map(|entry| OpEntry {
                uuid: WitUuid::to_wit(&entry.uuid),
                name: entry.name.clone(),
                level: to_wit_permission_level(entry.level),
                bypasses_player_limit: entry.bypasses_player_limit,
            })
            .collect())
    }

    fn drop(&mut self, rep: Resource<WitOpManager>) -> wasmtime::Result<()> {
        self.drop(rep)
    }
}

impl pumpkin::plugin::server::HostOpManagerWithStore<PluginHostState> for HasSelf<PluginHostState> {
    async fn op_player(
        accessor: &Accessor<PluginHostState, Self>,
        _res: Resource<WitOpManager>,
        name: String,
        id: WitUuid,
        level: pumpkin::plugin::permission::PermissionLevel,
        bypasses_player_limit: bool,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;
        let uuid = WitUuid::from_wit(&id);
        let internal_level = from_wit_permission_level(level);

        run_blocking(accessor, move || {
            let mut config = server.data.operator_config.write_ignore_poison();
            if let Some(existing) = config.ops.iter_mut().find(|o| o.uuid == uuid) {
                existing.level = internal_level;
                existing.name.clone_from(&name);
                existing.bypasses_player_limit = bypasses_player_limit;
            } else {
                let op_entry =
                    pumpkin_config::op::Op::new(uuid, name, internal_level, bypasses_player_limit);
                config.ops.push(op_entry);
            }
            config.save();
            drop(config);

            if let Some(player) = server.get_player_by_uuid(uuid) {
                let command_dispatcher = server.command_dispatcher.load();
                player.set_permission_lvl(&server, internal_level, &command_dispatcher);
            }
        })
        .await
    }

    async fn deop_player(
        accessor: &Accessor<PluginHostState, Self>,
        _res: Resource<WitOpManager>,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = accessor.server()?;
        let uuid = WitUuid::from_wit(&id);

        run_blocking(accessor, move || {
            let removed = {
                let mut config = server.data.operator_config.write_ignore_poison();
                config
                    .ops
                    .iter()
                    .position(|o| o.uuid == uuid)
                    .is_some_and(|op_index| {
                        config.ops.remove(op_index);
                        config.save();
                        true
                    })
            };

            if removed && let Some(player) = server.get_player_by_uuid(uuid) {
                let command_dispatcher = server.command_dispatcher.load();
                player.set_permission_lvl(
                    &server,
                    pumpkin_util::PermissionLvl::Zero,
                    &command_dispatcher,
                );
            }

            removed
        })
        .await
    }
}

impl pumpkin::plugin::server::HostBanManager for PluginHostState {
    fn is_player_banned(
        &mut self,
        _res: Resource<WitBanManager>,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_player_list.write().unwrap();
        list.banned_players
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list.banned_players.iter().any(|e| e.uuid == uuid))
    }

    fn get_player_ban(
        &mut self,
        _res: Resource<WitBanManager>,
        id: WitUuid,
    ) -> wasmtime::Result<Option<BannedPlayerEntry>> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_player_list.write().unwrap();
        list.banned_players
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list
            .banned_players
            .iter()
            .find(|e| e.uuid == uuid)
            .map(|e| BannedPlayerEntry {
                uuid: WitUuid::to_wit(&e.uuid),
                name: e.name.clone(),
                created: e
                    .created
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default(),
                source: e.source.clone(),
                expires: e.expires.and_then(|exp| {
                    exp.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                }),
                reason: e.reason.clone(),
            }))
    }

    fn unban_player(
        &mut self,
        _res: Resource<WitBanManager>,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let mut list = server.data.banned_player_list.write().unwrap();
        Ok(list
            .banned_players
            .iter()
            .position(|e| e.uuid == uuid)
            .is_some_and(|pos| {
                list.banned_players.remove(pos);
                list.save();
                true
            }))
    }

    fn list_player_bans(
        &mut self,
        _res: Resource<WitBanManager>,
    ) -> wasmtime::Result<Vec<BannedPlayerEntry>> {
        let server = self.require_server()?;
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_player_list.write().unwrap();
        list.banned_players
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list
            .banned_players
            .iter()
            .map(|e| BannedPlayerEntry {
                uuid: WitUuid::to_wit(&e.uuid),
                name: e.name.clone(),
                created: e
                    .created
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default(),
                source: e.source.clone(),
                expires: e.expires.and_then(|exp| {
                    exp.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                }),
                reason: e.reason.clone(),
            })
            .collect())
    }

    fn is_ip_banned(
        &mut self,
        _res: Resource<WitBanManager>,
        ip: String,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let ip_addr: std::net::IpAddr = ip
            .parse()
            .map_err(|_| wasmtime::Error::msg("Invalid IP address"))?;
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_ip_list.write().unwrap();
        list.banned_ips
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list.banned_ips.iter().any(|e| e.ip == ip_addr))
    }

    fn get_ip_ban(
        &mut self,
        _res: Resource<WitBanManager>,
        ip: String,
    ) -> wasmtime::Result<Option<BannedIpEntry>> {
        let server = self.require_server()?;
        let ip_addr: std::net::IpAddr = ip
            .parse()
            .map_err(|_| wasmtime::Error::msg("Invalid IP address"))?;
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_ip_list.write().unwrap();
        list.banned_ips
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list
            .banned_ips
            .iter()
            .find(|e| e.ip == ip_addr)
            .map(|e| BannedIpEntry {
                ip: e.ip.to_string(),
                created: e
                    .created
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default(),
                source: e.source.clone(),
                expires: e.expires.and_then(|exp| {
                    exp.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                }),
                reason: e.reason.clone(),
            }))
    }

    fn unban_ip(&mut self, _res: Resource<WitBanManager>, ip: String) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let ip_addr: std::net::IpAddr = ip
            .parse()
            .map_err(|_| wasmtime::Error::msg("Invalid IP address"))?;
        let mut list = server.data.banned_ip_list.write().unwrap();
        Ok(list
            .banned_ips
            .iter()
            .position(|e| e.ip == ip_addr)
            .is_some_and(|pos| {
                list.banned_ips.remove(pos);
                list.save();
                true
            }))
    }

    fn list_ip_bans(
        &mut self,
        _res: Resource<WitBanManager>,
    ) -> wasmtime::Result<Vec<BannedIpEntry>> {
        let server = self.require_server()?;
        let now = time::OffsetDateTime::now_utc();
        let mut list = server.data.banned_ip_list.write().unwrap();
        list.banned_ips
            .retain(|entry| entry.expires.is_none_or(|expires| expires > now));
        list.save();
        Ok(list
            .banned_ips
            .iter()
            .map(|e| BannedIpEntry {
                ip: e.ip.to_string(),
                created: e
                    .created
                    .format(&time::format_description::well_known::Rfc3339)
                    .unwrap_or_default(),
                source: e.source.clone(),
                expires: e.expires.and_then(|exp| {
                    exp.format(&time::format_description::well_known::Rfc3339)
                        .ok()
                }),
                reason: e.reason.clone(),
            })
            .collect())
    }

    fn drop(&mut self, rep: Resource<WitBanManager>) -> wasmtime::Result<()> {
        self.drop(rep)
    }
}

impl pumpkin::plugin::server::HostBanManagerWithStore<PluginHostState>
    for HasSelf<PluginHostState>
{
    async fn ban_player(
        accessor: &Accessor<PluginHostState, Self>,
        _res: Resource<WitBanManager>,
        name: String,
        id: WitUuid,
        options: BanPlayerOptions,
    ) -> wasmtime::Result<()> {
        let (server, reason_text) = accessor.with(|mut host| -> wasmtime::Result<_> {
            let state = host.get();
            let server = state.require_server().cloned()?;
            let reason_text = options
                .reason
                .map(|res| state.take(res))
                .transpose()?
                .map_or_else(
                    || "Banned by plugin.".to_string(),
                    pumpkin_util::text::TextComponent::to_pretty_console,
                );
            Ok((server, reason_text))
        })?;
        let uuid = WitUuid::from_wit(&id);
        let source_name = options.source.unwrap_or_else(|| "Plugin".to_string());
        let expires = parse_ban_expiry(options.expires_at_utc, options.duration_seconds);
        let kick_if_online = options.kick_if_online;
        let log_to_console = options.log_to_console;

        run_blocking(accessor, move || {
            let mut list = server.data.banned_player_list.write().unwrap();
            if let Some(existing) = list.banned_players.iter_mut().find(|e| e.uuid == uuid) {
                existing.name.clone_from(&name);
                existing.source = source_name;
                existing.expires = expires;
                existing.reason.clone_from(&reason_text);
            } else {
                let entry = pumpkin_core::data::banlist_serializer::BannedPlayerEntry {
                    uuid,
                    name: name.clone(),
                    created: time::OffsetDateTime::now_utc(),
                    source: source_name,
                    expires,
                    reason: reason_text.clone(),
                };
                list.banned_players.push(entry);
            }
            list.save();
            drop(list);

            if kick_if_online && let Some(player) = server.get_player_by_uuid(uuid) {
                player.kick(
                    pumpkin_core::net::DisconnectReason::Kicked,
                    &pumpkin_util::text::TextComponent::text(reason_text.clone()),
                );
            }

            if log_to_console {
                tracing::info!("Banned player {} ({}): {}", name, uuid, reason_text);
            }
        })
        .await
    }

    async fn ban_ip(
        accessor: &Accessor<PluginHostState, Self>,
        _res: Resource<WitBanManager>,
        ip: String,
        options: BanIpOptions,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;
        let ip_addr: std::net::IpAddr = ip
            .parse()
            .map_err(|_| wasmtime::Error::msg("Invalid IP address"))?;
        let reason_text = accessor.with(|mut host| -> wasmtime::Result<_> {
            let state = host.get();
            let reason_text = options
                .reason
                .map(|res| state.take(res))
                .transpose()?
                .map_or_else(
                    || "Banned by plugin.".to_string(),
                    pumpkin_util::text::TextComponent::to_pretty_console,
                );
            Ok(reason_text)
        })?;
        let source_name = options.source.unwrap_or_else(|| "Plugin".to_string());
        let expires = parse_ban_expiry(options.expires_at_utc, options.duration_seconds);
        let kick_matching_players = options.kick_matching_players;
        let log_to_console = options.log_to_console;

        run_blocking(accessor, move || {
            let mut list = server.data.banned_ip_list.write().unwrap();
            if let Some(existing) = list.banned_ips.iter_mut().find(|e| e.ip == ip_addr) {
                existing.source = source_name;
                existing.expires = expires;
                existing.reason.clone_from(&reason_text);
            } else {
                let entry = pumpkin_core::data::banlist_serializer::BannedIpEntry {
                    ip: ip_addr,
                    created: time::OffsetDateTime::now_utc(),
                    source: source_name,
                    expires,
                    reason: reason_text.clone(),
                };
                list.banned_ips.push(entry);
            }
            list.save();
            drop(list);

            if kick_matching_players {
                for player in server.get_all_players() {
                    if player.client.address().ip() == ip_addr {
                        player.kick(
                            pumpkin_core::net::DisconnectReason::Kicked,
                            &pumpkin_util::text::TextComponent::text(reason_text.clone()),
                        );
                    }
                }
            }

            if log_to_console {
                tracing::info!("Banned IP {}: {}", ip_addr, reason_text);
            }
        })
        .await
    }
}

impl pumpkin::plugin::server::HostWhitelistManager for PluginHostState {
    fn is_enabled(&mut self, _res: Resource<WitWhitelistManager>) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        Ok(server.white_list.load(std::sync::atomic::Ordering::Relaxed))
    }

    fn is_whitelisted(
        &mut self,
        _res: Resource<WitWhitelistManager>,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let whitelist = server.data.whitelist_config.read().unwrap();
        Ok(whitelist.whitelist.iter().any(|e| e.uuid == uuid))
    }

    fn add_player(
        &mut self,
        _res: Resource<WitWhitelistManager>,
        name: String,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let mut config = server.data.whitelist_config.write().unwrap();
        if config.whitelist.iter().any(|e| e.uuid == uuid) {
            Ok(false)
        } else {
            config
                .whitelist
                .push(pumpkin_config::whitelist::WhitelistEntry::new(uuid, name));
            config.save();
            Ok(true)
        }
    }

    fn remove_player(
        &mut self,
        _res: Resource<WitWhitelistManager>,
        id: WitUuid,
    ) -> wasmtime::Result<bool> {
        let server = self.require_server()?;
        let uuid = WitUuid::from_wit(&id);
        let mut config = server.data.whitelist_config.write().unwrap();
        Ok(config
            .whitelist
            .iter()
            .position(|e| e.uuid == uuid)
            .is_some_and(|pos| {
                config.whitelist.remove(pos);
                config.save();
                true
            }))
    }

    fn list_entries(
        &mut self,
        _res: Resource<WitWhitelistManager>,
    ) -> wasmtime::Result<Vec<WitWhitelistEntry>> {
        let server = self.require_server()?;
        let config = server.data.whitelist_config.read().unwrap();
        Ok(config
            .whitelist
            .iter()
            .map(|e| WitWhitelistEntry {
                uuid: WitUuid::to_wit(&e.uuid),
                name: e.name.clone(),
            })
            .collect())
    }

    fn drop(&mut self, rep: Resource<WitWhitelistManager>) -> wasmtime::Result<()> {
        self.drop(rep)
    }
}

impl pumpkin::plugin::server::HostWhitelistManagerWithStore<PluginHostState>
    for HasSelf<PluginHostState>
{
    async fn set_enabled(
        accessor: &Accessor<PluginHostState, Self>,
        _res: Resource<WitWhitelistManager>,
        enabled: bool,
    ) -> wasmtime::Result<()> {
        let server = accessor.server()?;

        run_blocking(accessor, move || {
            server
                .white_list
                .store(enabled, std::sync::atomic::Ordering::Relaxed);
            if enabled && server.basic_config.enforce_whitelist {
                let to_kick: Vec<_> = {
                    let whitelist = server.data.whitelist_config.read().unwrap();
                    server
                        .get_all_players()
                        .into_iter()
                        .filter(|player| !whitelist.is_whitelisted(&player.gameprofile))
                        .collect()
                };
                for player in to_kick {
                    player.kick(
                        pumpkin_core::net::DisconnectReason::Kicked,
                        &pumpkin_macros::translate_cross!(
                            pumpkin_data::translation::java::MULTIPLAYER_DISCONNECT_NOT_WHITELISTED,
                            pumpkin_data::translation::bedrock::DISCONNECT_KICKED
                        ),
                    );
                }
            }
        })
        .await
    }
}

/// CPU time (ms) and resident set size (bytes) of the server process.
fn current_process_usage() -> Option<(u64, u64)> {
    let pid = sysinfo::get_current_pid().ok()?;
    let mut sys = sysinfo::System::new().ok()?;
    sys.refresh_processes_specifics(
        sysinfo::ProcessesToUpdate::Some(&[pid]),
        false,
        sysinfo::ProcessRefreshKind::nothing()
            .with_cpu()
            .with_memory(),
    );
    let process = sys.process(pid)?;
    Some((process.accumulated_cpu_time(), process.memory()))
}

/// CPUs the process may use: cgroup v2 `cpu.max`, else cgroup v1 `cpu.cfs_quota_us` / `cpu.cfs_period_us`
/// (quota rounded up), else the number of logical CPUs.
fn available_cpus() -> u32 {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    read("/sys/fs/cgroup/cpu.max")
        .and_then(|max| parse_cpu_max(&max))
        .or_else(|| {
            let quota = read("/sys/fs/cgroup/cpu/cpu.cfs_quota_us")?;
            let period = read("/sys/fs/cgroup/cpu/cpu.cfs_period_us")?;
            cpu_quota(quota.trim().parse().ok()?, period.trim().parse().ok()?)
        })
        .unwrap_or_else(|| {
            std::thread::available_parallelism()
                .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX))
        })
}

/// cgroup v2 `cpu.max` (`"<quota> <period>"` or `"max <period>"`).
fn parse_cpu_max(content: &str) -> Option<u32> {
    let mut parts = content.split_whitespace();
    let quota = parts.next()?.parse().ok()?;
    let period = parts.next()?.parse().ok()?;
    cpu_quota(quota, period)
}

/// `ceil(quota / period)`, `None` without a positive quota (no limit).
fn cpu_quota(quota: i64, period: i64) -> Option<u32> {
    let quota = u64::try_from(quota).ok().filter(|&q| q > 0)?;
    let period = u64::try_from(period).ok().filter(|&p| p > 0)?;
    u32::try_from(quota.div_ceil(period)).ok()
}

/// Memory limit of the cgroup: v2 `memory.max`, else v1 `memory.limit_in_bytes`.
fn cgroup_memory_limit() -> Option<u64> {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    read("/sys/fs/cgroup/memory.max").map_or_else(
        || {
            read("/sys/fs/cgroup/memory/memory.limit_in_bytes")
                .and_then(|v1| parse_memory_limit(&v1))
        },
        |v2| parse_memory_limit(&v2),
    )
}

/// Working set of the cgroup: v2 `memory.current` - `inactive_file` (`memory.stat`), else
/// v1 `memory.usage_in_bytes` - `total_inactive_file`. `None` outside a cgroup.
fn cgroup_working_set() -> Option<u64> {
    let read = |path: &str| std::fs::read_to_string(path).ok();
    if let Some(usage) = read("/sys/fs/cgroup/memory.current") {
        return working_set(
            &usage,
            &read("/sys/fs/cgroup/memory.stat")?,
            "inactive_file",
        );
    }
    working_set(
        &read("/sys/fs/cgroup/memory/memory.usage_in_bytes")?,
        &read("/sys/fs/cgroup/memory/memory.stat")?,
        "total_inactive_file",
    )
}

/// `usage` minus the `inactive_key` line of a `memory.stat` (saturating at 0).
fn working_set(usage: &str, stat: &str, inactive_key: &str) -> Option<u64> {
    let usage = usage.trim().parse::<u64>().ok()?;
    let inactive = stat.lines().find_map(|line| {
        let (key, value) = line.split_once(' ')?;
        (key == inactive_key).then(|| value.trim().parse::<u64>().ok())?
    })?;
    Some(usage.saturating_sub(inactive))
}

/// A byte count; `max` (v2) and the huge "unlimited" value of v1 (about 2^63) mean no limit.
fn parse_memory_limit(content: &str) -> Option<u64> {
    content
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|&bytes| bytes < 1 << 60)
}

const fn to_internal_dimension(dimension: Dimension) -> pumpkin_data::dimension::Dimension {
    match dimension {
        Dimension::Overworld => pumpkin_data::dimension::Dimension::OVERWORLD,
        Dimension::Nether => pumpkin_data::dimension::Dimension::THE_NETHER,
        Dimension::End => pumpkin_data::dimension::Dimension::THE_END,
    }
}

#[cfg(test)]
mod tests {
    use super::{cpu_quota, parse_cpu_max, parse_memory_limit, working_set};

    #[test]
    fn cgroup_cpu_quota_is_rounded_up() {
        assert_eq!(parse_cpu_max("200000 100000\n"), Some(2));
        assert_eq!(parse_cpu_max("150000 100000"), Some(2));
        assert_eq!(parse_cpu_max("50000 100000"), Some(1));
        assert_eq!(parse_cpu_max("max 100000"), None);
        assert_eq!(parse_cpu_max(""), None);
        assert_eq!(cpu_quota(-1, 100_000), None);
    }

    #[test]
    fn cgroup_memory_limit_ignores_unlimited() {
        assert_eq!(parse_memory_limit("1073741824\n"), Some(1_073_741_824));
        assert_eq!(parse_memory_limit("max\n"), None);
        assert_eq!(parse_memory_limit("9223372036854771712"), None);
    }

    #[test]
    fn working_set_subtracts_inactive_file() {
        let v2 = "anon 100\nfile 900\ninactive_anon 5\ninactive_file 300\nactive_file 600\n";
        assert_eq!(working_set("1000\n", v2, "inactive_file"), Some(700));
        // `total_inactive_file` (v1) must not match the v2 key and vice versa.
        let v1 = "cache 900\ninactive_file 1\ntotal_inactive_file 250\n";
        assert_eq!(working_set("1000", v1, "total_inactive_file"), Some(750));
        assert_eq!(working_set("100", v2, "inactive_file"), Some(0));
        assert_eq!(working_set("1000", "anon 1\n", "inactive_file"), None);
        assert_eq!(working_set("max", v2, "inactive_file"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn current_process_usage_is_read() {
        let (_cpu_ms, rss) = super::current_process_usage().expect("process usage");
        assert!(rss > 0);
    }
}
