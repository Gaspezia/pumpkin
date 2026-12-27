use crate::block::registry::BlockRegistry;
use crate::command::commands::default_dispatcher;
use crate::command::commands::defaultgamemode::DefaultGamemode;
use crate::data::VanillaData;
use crate::data::datapack::DatapackManager;
use crate::data::player_server::ServerPlayerData;
use crate::entity::NBTStorage;
use crate::entity::player::CustomScoreboard;
use crate::entity::player::simulated_player::SimulatedPlayer;
use crate::item::registry::ItemRegistry;
use crate::net::authentication::fetch_mojang_public_keys;
use crate::net::{ClientPlatform, DisconnectReason, EncryptionError, GameProfile, PlayerConfig};
use crate::plugin::PluginManager;
use crate::plugin::loader::PluginLoader;
use crate::plugin::player::player_login::PlayerLoginEvent;
use crate::plugin::server::server_broadcast::ServerBroadcastEvent;
use crate::server::tick_rate_manager::ServerTickRateManager;
use crate::world::WorldPortal;
use crate::world::custom_bossbar::CustomBossbars;
use crate::world::scoreboard::{Scoreboard, TrackedCriteria};
use crate::{
    command::node::dispatcher::CommandDispatcher, entity::player::Player, world::World,
    world::map::MapManager,
};
use arc_swap::ArcSwap;
use connection_cache::{CachedBranding, CachedStatus};
use key_store::KeyStore;
use pumpkin_config::{AdvancedConfiguration, BasicConfiguration, TelemetryConfig};
use pumpkin_data::dimension::Dimension;
use pumpkin_util::permission::PermissionManager;
use pumpkin_util::text::color::NamedColor;
use pumpkin_world::generation::generator::{GeneratorInit, WorldGenerator};
use pumpkin_world::level::{Level, LevelFolder};
use pumpkin_world::world::WorldPortalExt;
use pumpkin_world::world_info::data_files::{read_world_gen_settings, write_world_gen_settings};
use tracing::{debug, error, info, warn};

use pumpkin_protocol::java::client::login::CEncryptionRequest;
use pumpkin_protocol::java::client::play::{CChangeDifficulty, CPlayerInfoUpdate, CTabList};
use pumpkin_protocol::{BClientPacket, ClientPacket, java::client::config::CPluginMessage};
use pumpkin_util::Difficulty;
use pumpkin_util::GameMode;
use pumpkin_util::math::vector3::Vector3;
use pumpkin_util::text::TextComponent;
use pumpkin_util::world_seed::Seed;
use pumpkin_world::world_info::anvil::{
    AnvilLevelInfo, LEVEL_DAT_BACKUP_FILE_NAME, LEVEL_DAT_FILE_NAME,
};
use pumpkin_world::world_info::{
    DataPacks, Generator, GeneratorSettings, LevelData, WorldGenSettings, WorldInfoError,
    WorldInfoReader, WorldInfoWriter,
};
use rand::seq::IndexedRandom;
use rayon::prelude::*;
use rsa::PublicKey as RsaPublicKey;
use rustc_hash::FxHashSet;
use std::fs;
use std::net::IpAddr;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU32};
use std::{future::Future, sync::atomic::Ordering, time::Duration};
use tokio::sync::OnceCell;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

pub mod builtin_test_functions;
mod connection_cache;
pub(crate) mod debug_profiler;
pub mod enchantment;
mod key_store;
pub mod perf_profiler;
pub mod recipe;
pub mod scheduler;
pub mod seasonal_events;
pub mod server_test_manager;
pub mod session_key_exchange;
pub mod structure_editor;
mod test_environment;
pub mod tick_rate_manager;
pub mod ticker;

pub use pumpkin_gametest::{GameTestOutcome, GameTestOutcomeStatus, GameTestReporter};
pub use recipe::RecipeManager;
pub use server_test_manager::{GameTestBatchReport, GameTestRetryOptions, GameTestRunRequest};

use crate::data::advancement_data::AdvancementManager;

/// Keeps a player listed in [`Server::enter_transit`] until dropped, whatever way the transfer ends.
pub struct TransitGuard {
    server: Arc<Server>,
    player: Arc<Player>,
}

impl Drop for TransitGuard {
    fn drop(&mut self) {
        let mut transit = self.server.lock_transit();
        transit.retain(|player| !Arc::ptr_eq(player, &self.player));
        self.server.transit_epoch.fetch_add(1, Ordering::SeqCst);
    }
}

/// Spawn options for a simulated player.
#[derive(Clone, Copy, Debug)]
pub struct SimulatedPlayerOptions {
    /// Persistent players use a stable UUID based on their name and restore saved data, subject
    /// to the server's save settings. The supplied world and position are used on each spawn.
    pub persistent: bool,
    /// Whether the player counts toward the `players_sleeping_percentage` game rule.
    pub counts_toward_sleep: bool,
}

impl Default for SimulatedPlayerOptions {
    fn default() -> Self {
        Self {
            persistent: false,
            counts_toward_sleep: true,
        }
    }
}

/// The overworld of a flat world of air.
fn void_dimensions() -> pumpkin_world::world_info::Dimensions {
    let name = Dimension::OVERWORLD.minecraft_name.to_string();
    std::iter::once((
        name.clone(),
        pumpkin_world::world_info::Dimension {
            generator: Generator {
                settings: Some(GeneratorSettings::Compound(serde_json::json!({
                    "biome": "minecraft:the_void",
                    "layers": [{ "block": "minecraft:air", "height": 1 }],
                }))),
                biome_source: None,
                generator_type: "minecraft:flat".to_string(),
            },
            dimension_type: name,
        },
    ))
    .collect()
}

/// Counts a player in the world chosen for them until their join is over.
pub(crate) struct JoiningPlayer(Arc<World>);

impl JoiningPlayer {
    fn new(world: Arc<World>) -> Self {
        world.joining.fetch_add(1, Ordering::AcqRel);
        Self(world)
    }
}

impl Drop for JoiningPlayer {
    fn drop(&mut self) {
        self.0.joining.fetch_sub(1, Ordering::AcqRel);
    }
}

/// What a plugin asked for with [`Server::hold_logins`].
#[derive(Clone)]
struct LoginHold {
    timeout: Duration,
    message: TextComponent,
}

/// Represents a Minecraft server instance.
#[repr(C)]
pub struct Server {
    pub basic_config: BasicConfiguration,
    pub advanced_config: AdvancedConfiguration,
    pub telemetry_config: TelemetryConfig,
    /// Tracks active and completed player session durations for anonymous telemetry.
    pub telemetry_sessions: crate::telemetry::TelemetrySessionTracker,

    pub data: VanillaData,

    /// Plugin manager
    pub plugin_manager: Arc<PluginManager>,

    /// Permission manager for the server.
    pub permission_manager: Arc<PermissionManager>,

    /// Handles cryptographic keys for secure communication.
    key_store: OnceCell<Arc<KeyStore>>,
    /// Bedrock OIDC provider keys, fetched on startup for 1.26.10+ token validation.
    pub bedrock_oidc_keys: Arc<OnceCell<(String, pumpkin_auth::jwt::Jwks)>>,
    /// Cached Bedrock server private key (process-lifetime). Generated on first Bedrock login and reused.
    /// Manages server status information.
    listing: std::sync::Mutex<CachedStatus>,
    /// Saves server branding information.
    branding: CachedBranding,
    /// Saves and dispatches commands to appropriate handlers.
    pub command_dispatcher: ArcSwap<CommandDispatcher>,
    /// Block behaviour.
    pub block_registry: Arc<BlockRegistry>,
    /// Item behaviour.
    pub item_registry: Arc<ItemRegistry>,
    /// Manages multiple worlds within the server.
    pub worlds: ArcSwap<Vec<Arc<World>>>,
    /// Players in the middle of `Player::teleport_world`: already removed from the old world's list,
    /// not yet in the new one. Lookups fall back on it so an online player is never missing.
    transit_players: std::sync::Mutex<Vec<Arc<Player>>>,
    /// Bumped each time a player enters or leaves transit: a lookup that raced a transfer reads again.
    transit_epoch: std::sync::atomic::AtomicU64,
    /// Held from the loaded-world check until the new world is published.
    world_creation: std::sync::Mutex<()>,
    /// Orders logins choosing a world against changes of the default world and unloads.
    world_entry: std::sync::RwLock<()>,
    /// Set while new connections wait for the default world to be chosen.
    login_hold: tokio::sync::watch::Sender<Option<LoginHold>>,
    metadata_save: std::sync::Mutex<()>,
    /// All the dimensions that exist on the server.
    pub dimensions: Vec<Dimension>,
    /// Assigns unique IDs to containers.
    container_id: AtomicU32,
    pub recipe_manager: Arc<recipe::RecipeManager>,
    pub datapack_manager: Arc<crate::data::datapack::DatapackManager>,
    game_test_state: server_test_manager::GameTestServerState,
    game_test_driver: server_test_manager::GameTestDriver,
    pub enchantment_manager: Arc<enchantment::EnchantmentManager>,
    /// Mojang's public keys, used for chat session signing
    /// Pulled from Mojang API on startup
    pub mojang_public_keys: ArcSwap<Vec<RsaPublicKey>>,
    /// The server's custom bossbars
    pub bossbars: std::sync::Mutex<CustomBossbars>,
    /// The scoreboard of the whole server. Every world holds this one.
    pub scoreboard: Arc<std::sync::Mutex<Scoreboard>>,
    pub(crate) tracked_criteria: Arc<TrackedCriteria>,
    /// Scoreboard recipients, whichever world holds them. A player that changes worlds is in
    /// neither world's list for a moment, and scoreboard packets must still reach it, as
    /// vanilla sends them to every player of its `PlayerList`.
    pub(crate) players: ArcSwap<Vec<Arc<Player>>>,
    /// Manages all maps on the server
    pub map_manager: Arc<MapManager>,
    /// The default gamemode when a player joins the server (reset every restart)
    pub defaultgamemode: std::sync::Mutex<DefaultGamemode>,
    /// Manages player data storage
    pub player_data_storage: ServerPlayerData,
    /// Command storage for `/data` command
    pub command_storage:
        std::sync::Mutex<std::collections::HashMap<String, pumpkin_nbt::compound::NbtCompound>>,
    /// Global server stopwatches
    pub stopwatches: std::sync::Mutex<crate::world::stopwatches::Stopwatches>,
    /// Global server random sequences
    pub random_sequences: std::sync::Mutex<crate::world::random_sequences::RandomSequences>,
    // Manages player advancement
    pub advancement_manager: Arc<AdvancementManager>,
    // Whether the server whitelist is on or off
    pub white_list: AtomicBool,
    /// Manages the server's tick rate, freezing, and sprinting
    pub tick_rate_manager: Arc<ServerTickRateManager>,
    /// Stores the duration of the last 100 ticks for performance analysis
    pub tick_times_nanos: std::sync::Mutex<[i64; 100]>,
    /// Aggregated tick times for efficient rolling average calculation
    pub aggregated_tick_times_nanos: AtomicI64,
    /// Total number of ticks processed by the server
    pub tick_count: AtomicI32,
    /// Owns the server-wide tick profiling session used by `/debug`.
    pub(crate) debug_profiler: debug_profiler::DebugProfiler,
    /// The metrics recording session driven by `/perf`
    pub perf_profiler: perf_profiler::PerfProfiler,
    /// Random unique Server ID used by Bedrock Edition
    pub server_guid: u64,
    /// Player idle timeout in minutes (0 = disabled)
    pub player_idle_timeout: AtomicI32,
    /// Combat ruleset, from `[pvp] combat` at start and switchable with `/combat`. Read it
    /// through [`Server::combat_mode`] (never `advanced_config.pvp.combat`).
    combat_mode: crate::entity::combat_legacy::CombatModeCell,
    /// Manages scheduled tasks (e.g. from plugins)
    /// Manages scheduled datapack functions (`/schedule`)
    pub scheduled_functions: Arc<crate::server::scheduler::ScheduledFunctionQueue>,
    tasks: TaskTracker,
    pub runtime: tokio::runtime::Handle,
    /// Dedicated Rayon thread pool for synchronous world and entity simulation (ticks).
    #[cfg(not(test))]
    pub simulation_pool: Arc<rayon::ThreadPool>,
    #[cfg(test)]
    pub simulation_pool: std::sync::LazyLock<Arc<rayon::ThreadPool>>,
    /// Dedicated Rayon thread pool for background CPU computation (RSA, Bedrock crypto, compression).
    #[cfg(not(test))]
    pub compute_pool: Arc<rayon::ThreadPool>,
    #[cfg(test)]
    pub compute_pool: std::sync::LazyLock<Arc<rayon::ThreadPool>>,
    pub management_hub: Arc<crate::net::management::hub::ManagementHub>,
    /// Cancelled when this server should stop. A child of [`crate::STOP_INTERRUPT`], so a
    /// process-wide stop reaches it, while an integrated server can stop without ending the
    /// process.
    pub stop_token: CancellationToken,
    /// Set once shutdown closes admission, so the shutdown kick pass sees every admitted player.
    admission_closed: std::sync::RwLock<bool>,
    /// Stores the latest available Pumpkin release if the startup update checker found a newer version.
    pub available_update: std::sync::OnceLock<crate::update_checker::GitHubRelease>,

    // world stuff which maybe should be put into a struct
    pub level_info: Arc<ArcSwap<LevelData>>,
    world_info_writer: Arc<dyn WorldInfoWriter>,
}

fn worker_pool(
    name: &'static str,
    threads: usize,
) -> Result<Arc<rayon::ThreadPool>, WorldInfoError> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .thread_name(move |i| format!("{name}-{i}"))
        .build()
        .map(Arc::new)
        .map_err(|e| WorldInfoError::IoError(std::io::Error::other(e)))
}

impl Server {
    #[expect(clippy::too_many_lines)]
    pub async fn new(
        basic_config: BasicConfiguration,
        advanced_config: AdvancedConfiguration,
        telemetry_config: TelemetryConfig,
        vanilla_data: VanillaData,
        plugin_loaders: Vec<Arc<dyn PluginLoader>>,
    ) -> Result<Arc<Self>, WorldInfoError> {
        let permission_manager = Arc::new(PermissionManager::new());
        // First register the default commands. After that, plugins can put in their own.
        let command_dispatcher = ArcSwap::from_pointee(default_dispatcher(
            &permission_manager,
            &advanced_config.commands,
        ));

        crate::command::set_broadcast_console_to_ops(
            advanced_config.commands.broadcast_console_to_ops,
        );

        let combat_mode =
            crate::entity::combat_legacy::CombatModeCell::new(advanced_config.pvp.combat);
        combat_mode.set(advanced_config.pvp.combat);

        let world_path = basic_config.get_world_path();

        let block_registry = super::block::registry::default_registry();

        let level_info = match AnvilLevelInfo.read_world_info(&world_path) {
            Ok(mut level_info) => {
                DatapackManager::configure_world_packs(&world_path, &mut level_info, false);
                let dat_path = world_path.join(LEVEL_DAT_FILE_NAME);
                if dat_path.exists() {
                    let backup_path = world_path.join(LEVEL_DAT_BACKUP_FILE_NAME);
                    if let Err(err) = fs::copy(&dat_path, &backup_path) {
                        warn!("Failed to create backup {LEVEL_DAT_BACKUP_FILE_NAME}: {err}");
                    }
                }
                level_info
            }
            Err(WorldInfoError::InfoNotFound) => {
                // The settings alone describe the world: a map or a template may ship without
                // level.dat, and generating vanilla terrain here would overwrite them.
                let mut default_data = if let Some(settings) = read_world_gen_settings(&world_path)
                {
                    info!(
                        "Creating {LEVEL_DAT_FILE_NAME} in {} from its world_gen_settings.dat",
                        world_path.display()
                    );
                    let mut data = LevelData::default(Seed(settings.seed as u64));
                    data.world_gen_settings = settings;
                    data
                } else {
                    warn!(
                        "No {LEVEL_DAT_FILE_NAME} in {}, creating a new world with seed {}",
                        world_path.display(),
                        basic_config.seed.0 as i64
                    );
                    let overworld_gen = pumpkin_world::generation::generator::VanillaGenerator::new(
                        basic_config.seed,
                        Dimension::OVERWORLD,
                    );
                    LevelData::from_world_generator(basic_config.seed, &overworld_gen)
                };
                if basic_config.hardcore {
                    default_data.enable_hardcore();
                }
                default_data.data_packs = DataPacks {
                    enabled: basic_config.initial_enabled_packs.clone(),
                    disabled: basic_config.initial_disabled_packs.clone(),
                };
                DatapackManager::configure_world_packs(&world_path, &mut default_data, true);
                AnvilLevelInfo.write_world_info(&default_data, &world_path)?;
                default_data
            }
            Err(
                error @ (WorldInfoError::UnsupportedDataVersion(_)
                | WorldInfoError::UnsupportedLevelVersion(_)),
            ) => {
                error!("Failed to load world info!");
                error!("{error}");
                error!("Unsupported world version! See the logs for more info.");
                return Err(error);
            }
            Err(error) => {
                error!("Failed to load the world data in {}!", world_path.display());
                error!("{error}");
                error!(
                    "Refusing to continue: a default world would generate different terrain on top of the existing region files. Restore {LEVEL_DAT_FILE_NAME} from {LEVEL_DAT_BACKUP_FILE_NAME}, which also holds a copy of the world seed, or move the world folder aside to start a new world."
                );
                error!("Failed to load the world data! See the logs for more info.");
                return Err(error);
            }
        };

        let mut level_info = level_info;
        if basic_config.hardcore {
            level_info.enable_hardcore();
            if let Err(err) = AnvilLevelInfo.write_world_info(&level_info, &world_path) {
                error!("Failed to persist hardcore difficulty fix: {err}");
            }
        }

        let seed = level_info.world_gen_settings.seed;
        let level_info = Arc::new(ArcSwap::new(Arc::new(level_info)));

        let listing = std::sync::Mutex::new(CachedStatus::new(
            &basic_config,
            &advanced_config.networking.java.motd,
            advanced_config.networking.java.max_players,
        ));
        let defaultgamemode = std::sync::Mutex::new(DefaultGamemode {
            gamemode: basic_config.default_gamemode,
        });
        let players_dir = world_path.join("players");
        let player_data_storage = ServerPlayerData::new(
            players_dir.join("data"),
            Duration::from_secs(advanced_config.player_data.save_player_cron_interval),
            advanced_config.player_data.save_player_data,
        );
        let advancement_manager = Arc::new(AdvancementManager::new(
            players_dir.clone(),
            advanced_config.advancement.enabled,
            advanced_config.advancement.save_advancements,
        ));
        let white_list = AtomicBool::new(basic_config.white_list);

        let tick_rate_manager = Arc::new(ServerTickRateManager::new(basic_config.tps));

        let dimensions = {
            let mut dimensions = vec![Dimension::OVERWORLD];
            if basic_config.allow_nether {
                dimensions.push(Dimension::THE_NETHER);
            }
            if basic_config.allow_end {
                dimensions.push(Dimension::THE_END);
            }
            dimensions
        };
        info!(
            "Enabled dimensions: {:?}",
            dimensions
                .iter()
                .map(|d| d.minecraft_name)
                .collect::<Vec<_>>()
        );

        let management_settings = Arc::new(crate::net::management::hub::ManagementSettings::new(
            &basic_config,
            &advanced_config,
            &advanced_config.networking.management,
        ));
        let management_hub = Arc::new(crate::net::management::hub::ManagementHub::new(
            management_settings,
        ));

        #[cfg(not(test))]
        let (simulation_pool, compute_pool) = {
            let cpus = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
            (
                worker_pool("Simulation", cpus)?,
                worker_pool("Compute", (cpus / 2).clamp(2, 8))?,
            )
        };
        #[cfg(test)]
        let (simulation_pool, compute_pool) = {
            use crate::test_support::worker_count;
            use std::sync::LazyLock;

            // Create workers only on demand. Simulation carries thread-local tick state,
            // while independent compute jobs can share workers across test servers.
            static COMPUTE: LazyLock<Arc<rayon::ThreadPool>> = LazyLock::new(|| {
                worker_pool("Compute", worker_count()).expect("test compute pool")
            });
            let simulation: LazyLock<_> = LazyLock::new(|| {
                worker_pool("Simulation", worker_count()).expect("test simulation pool")
            });
            let compute: LazyLock<_> = LazyLock::new(|| Arc::clone(&COMPUTE));
            (simulation, compute)
        };

        let mut scoreboard =
            Scoreboard::load_or_set_aside(&world_path).track_displayed_objectives();
        let tracked_criteria = scoreboard.track_criteria();

        let server = Self {
            basic_config,
            advanced_config,
            telemetry_config,
            telemetry_sessions: crate::telemetry::TelemetrySessionTracker::default(),
            data: vanilla_data,
            plugin_manager: Arc::new(PluginManager::new(plugin_loaders)),
            permission_manager,
            container_id: 0.into(),
            recipe_manager: Arc::new(recipe::RecipeManager::new()),
            datapack_manager: Arc::new(crate::data::datapack::DatapackManager::new()),
            game_test_state: server_test_manager::GameTestServerState::default(),
            game_test_driver: server_test_manager::GameTestDriver::default(),
            enchantment_manager: Arc::new(enchantment::EnchantmentManager::new()),
            worlds: ArcSwap::from_pointee(vec![]),
            transit_players: std::sync::Mutex::new(Vec::new()),
            transit_epoch: std::sync::atomic::AtomicU64::new(0),
            world_creation: std::sync::Mutex::default(),
            world_entry: std::sync::RwLock::default(),
            login_hold: tokio::sync::watch::Sender::default(),
            metadata_save: std::sync::Mutex::default(),
            dimensions,
            command_dispatcher,
            block_registry: block_registry.clone(),
            item_registry: super::item::items::default_registry(),
            key_store: OnceCell::new(),
            bedrock_oidc_keys: Arc::new(OnceCell::new()),
            listing,
            branding: CachedBranding::new(),
            bossbars: std::sync::Mutex::new(CustomBossbars::new()),
            scoreboard: Arc::new(std::sync::Mutex::new(scoreboard)),
            tracked_criteria,
            players: ArcSwap::default(),
            map_manager: Arc::new(MapManager::new(
                world_path.clone(),
                level_info.load().map_id,
            )),
            defaultgamemode,
            player_data_storage,
            command_storage: std::sync::Mutex::new(std::collections::HashMap::new()),
            stopwatches: std::sync::Mutex::new(crate::world::stopwatches::Stopwatches::new()),
            random_sequences: std::sync::Mutex::new(
                crate::world::random_sequences::RandomSequences::new(),
            ),
            advancement_manager,
            white_list,
            tick_rate_manager,
            tick_times_nanos: std::sync::Mutex::new([0; 100]),
            aggregated_tick_times_nanos: AtomicI64::new(0),
            tick_count: AtomicI32::new(0),
            debug_profiler: debug_profiler::DebugProfiler::new(),
            perf_profiler: perf_profiler::PerfProfiler::default(),
            tasks: TaskTracker::new(),
            stop_token: crate::STOP_INTERRUPT.child_token(),
            admission_closed: std::sync::RwLock::new(false),
            runtime: tokio::runtime::Handle::current(),
            simulation_pool,
            compute_pool,
            scheduled_functions: Arc::new(crate::server::scheduler::ScheduledFunctionQueue::new()),
            server_guid: rand::random(),
            player_idle_timeout: AtomicI32::new(0),
            combat_mode,
            mojang_public_keys: ArcSwap::from_pointee(Vec::new()),
            world_info_writer: Arc::new(AnvilLevelInfo),
            level_info,
            management_hub,
            available_update: std::sync::OnceLock::new(),
        };
        let server = Arc::new(server);

        // Fetch / generate keys in background tasks to avoid blocking startup
        // Unit tests that need a key store initialize it through the login path.
        #[cfg(not(test))]
        server.spawn_task({
            let server = Arc::clone(&server);
            async move {
                server.get_or_init_key_store().await;
            }
        });

        if server.basic_config.allow_chat_reports {
            let server_clone = server.clone();
            server.spawn_task(async move {
                let auth_config = server_clone
                    .advanced_config
                    .networking
                    .java
                    .authentication
                    .clone();
                let keys = fetch_mojang_public_keys(&auth_config)
                    .await
                    .unwrap_or_else(|e| {
                        error!("Failed to fetch Mojang keys: {e}");
                        Vec::new()
                    });
                server_clone.mojang_public_keys.store(Arc::new(keys));
            });
        }

        if server.advanced_config.networking.bedrock.online_mode
            && server
                .advanced_config
                .networking
                .bedrock
                .authentication
                .enabled
        {
            let server_clone = server.clone();
            server.spawn_task(async move {
                let auth = server_clone
                    .advanced_config
                    .networking
                    .bedrock
                    .authentication
                    .clone();
                let keys = match pumpkin_auth::jwt::fetch_oidc_jwks(
                    auth.url.as_deref(),
                    auth.connect_timeout,
                    auth.read_timeout,
                )
                .await
                {
                    Ok(keys) => keys,
                    Err(error) => {
                        error!("Failed to fetch Bedrock OIDC keys: {error}");
                        (String::new(), pumpkin_auth::jwt::Jwks { keys: Vec::new() })
                    }
                };
                let _ = server_clone.bedrock_oidc_keys.set(keys);
            });
        }

        let level_data = server.level_info.load_full();
        let mut dimension_definitions = std::collections::HashMap::new();
        server.datapack_manager.load_all_with_dimensions(
            &world_path,
            &level_data.data_packs.enabled,
            &server.recipe_manager,
            Some(&mut dimension_definitions),
        );
        let dimensions = DatapackManager::resolve_dimensions(
            level_data.world_gen_settings.dimensions.clone(),
            dimension_definitions,
            &server.dimensions,
        )?;

        let mut worlds_vec = Vec::new();
        for dim in &server.dimensions {
            info!(
                "Loading {}",
                TextComponent::text(dim.minecraft_name.to_string())
                    .color_named(NamedColor::DarkGreen)
                    .to_pretty_console()
            );
            let config = Arc::new(server.advanced_config.world.clone());
            let dim = server
                .datapack_manager
                .with_dimension_type_attributes(dim.clone());
            let generator = dimensions
                .get(dim.minecraft_name)
                .map(|definition| &definition.generator);
            let level = Level::from_root_folder_with_generator(
                &config,
                world_path.clone(),
                seed,
                dim.clone(),
                generator,
            )
            .map_err(|err| match err {
                pumpkin_world::chunk::io::converter::ChunkConversionError::Read(
                    pumpkin_world::chunk::ChunkReadingError::ParsingError(
                        pumpkin_world::chunk::ChunkParsingError::UnsupportedDataVersion(version),
                    ),
                ) => WorldInfoError::UnsupportedDataVersion(version),
                pumpkin_world::chunk::io::converter::ChunkConversionError::Io(err) => {
                    WorldInfoError::IoError(err)
                }
                other => WorldInfoError::DeserializationError(other.to_string()),
            })?;
            let world = World::load(
                level,
                server.level_info.clone(),
                dim,
                block_registry.clone(),
                Arc::downgrade(&server),
            );
            let world = Self::prepare_world(world, &worlds_vec);
            worlds_vec.push(world);
        }

        // TODO: Refactor startup to share the resolved Overworld generator with these callbacks
        // while keeping world publication after them. Until then, Nether and End callbacks can
        // see the saved generator's flatness when a datapack overrides the Overworld.
        for world in &worlds_vec {
            let mut world_init_event =
                crate::plugin::api::events::world::world_init::WorldInitEvent::new(world.clone());
            world_init_event = server.plugin_manager.fire(&server, world_init_event).await;

            let mut world_load_event =
                crate::plugin::api::events::world::world_load::WorldLoadEvent::new(world.clone());
            world_load_event = server.plugin_manager.fire(&server, world_load_event).await;
        }

        server.worlds.store(Arc::new(worlds_vec));

        info!("All worlds loaded successfully.");

        let source = crate::command::CommandSender::Console.into_source(&server);
        let _ = server
            .datapack_manager
            .execute_function(&server, &source, "#minecraft:load");

        Ok(server)
    }

    /// Spawns a task associated with this server. All tasks spawned with this method are awaited
    /// when the server stops. This means tasks should complete in a reasonable (no looping) amount of time.
    pub fn spawn_task<F>(&self, task: F) -> JoinHandle<F::Output>
    where
        F: Future + Send + 'static,
        F::Output: Send + 'static,
    {
        self.tasks.spawn_on(task, &self.runtime)
    }

    /// Finds the loaded dimension without falling back to the default world.
    pub fn get_loaded_world(&self, dimension: &Dimension) -> Option<Arc<World>> {
        self.worlds
            .load()
            .iter()
            .find(|world| world.dimension.minecraft_name == dimension.minecraft_name)
            .cloned()
    }

    pub fn get_world_from_dimension(&self, dimension: &Dimension) -> Arc<World> {
        self.world_for_dimension_name(dimension.minecraft_name)
    }

    fn world_for_dimension_name(&self, name: &str) -> Arc<World> {
        let worlds = self.worlds.load();
        worlds
            .iter()
            .find(|w| w.dimension.minecraft_name == name)
            .cloned()
            .or_else(|| worlds.first().cloned())
            .unwrap_or_else(|| {
                error!("No default world exists");
                std::process::exit(1);
            })
    }

    /// Fixes the key clients know `world` by, once: the first world of a dimension keeps the
    /// dimension's own name; the others are named after their folder (`minecraft:<lowercase
    /// name>`, like Paper) and unique among `existing`, so the client rebuilds its world when
    /// moving between two worlds of one dimension.
    fn assign_world_key(world: &World, existing: &[Arc<World>]) {
        let dimension = world.dimension.minecraft_name;
        let key = if existing
            .iter()
            .all(|other| other.dimension.minecraft_name != dimension)
        {
            dimension.to_string()
        } else {
            let name: String = world
                .get_world_name()
                .to_lowercase()
                .chars()
                .map(|c| {
                    if c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.')
                    {
                        c
                    } else {
                        '_'
                    }
                })
                .collect();
            let base = format!("minecraft:{name}");
            let mut key = base.clone();
            let mut n = 2;
            while existing.iter().any(|other| other.world_key() == key) {
                key = format!("{base}_{n}");
                n += 1;
            }
            key
        };
        world.set_world_key(key);
    }

    /// Returns the world holding the shared world spawn, falling back to the overworld.
    pub fn find_respawn_dimension(&self) -> Arc<World> {
        let level_info = self.level_info.load();
        self.worlds
            .load()
            .iter()
            .find(|w| w.dimension.minecraft_name == level_info.spawn_dimension)
            .cloned()
            .unwrap_or_else(|| self.get_world_from_dimension(&Dimension::OVERWORLD))
    }

    pub fn create_world(self: &Arc<Self>, name: String, dimension: Dimension) -> Arc<World> {
        self.create_world_with_seed(name, dimension, None)
    }

    pub fn create_world_with_seed(
        self: &Arc<Self>,
        name: String,
        dimension: Dimension,
        seed: Option<i64>,
    ) -> Arc<World> {
        let dimension_name = dimension.minecraft_name;
        self.try_create_world_with_seed(name, dimension, seed)
            .unwrap_or_else(|err| {
                error!("Failed to create world: {err}");
                self.world_for_dimension_name(dimension_name)
            })
    }

    pub fn try_create_world_with_seed(
        self: &Arc<Self>,
        name: String,
        dimension: Dimension,
        seed: Option<i64>,
    ) -> Result<Arc<World>, String> {
        let name = PathBuf::from(name);
        let world = {
            let _creating = self.lock_world_creation();
            let path = world_storage_path(&self.basic_config.get_world_path(), &name)
                .ok_or_else(|| format!("invalid world name '{}'", name.display()))?;
            if let Some(world) = self.find_world(&path, &dimension) {
                return Ok(world);
            }
            let info = if let Some(info) = self.level_info_for_root(&path)? {
                let saved = info.load().world_gen_settings.seed;
                if let Some(custom_seed) = seed
                    && saved != custom_seed
                {
                    warn!(
                        "Ignoring conflicting custom seed {custom_seed} for world at {}; keeping persisted seed {saved}",
                        path.display()
                    );
                }
                info
            } else {
                let primary = self.level_info.load();
                let mut info = LevelData::default(Seed(primary.world_gen_settings.seed as u64));
                if self.basic_config.hardcore {
                    info.enable_hardcore();
                }
                if let Some(custom_seed) = seed {
                    if std::fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_some()) {
                        warn!(
                            "Ignoring custom seed {custom_seed} for existing world at {}; keeping server seed {}",
                            path.display(),
                            primary.world_gen_settings.seed
                        );
                    } else {
                        info.world_gen_settings
                            .clone_from(&primary.world_gen_settings);
                        info.world_gen_settings.seed = custom_seed;
                        write_world_gen_settings(
                            &path,
                            &info.world_gen_settings,
                            primary.data_version,
                        )
                        .map_err(|err| {
                            format!(
                                "failed to persist custom seed for {}: {err}",
                                path.display()
                            )
                        })?;
                    }
                }
                Arc::new(ArcSwap::from_pointee(info))
            };
            let seed = info.load().world_gen_settings.seed;
            let dimension = self
                .datapack_manager
                .with_dimension_type_attributes(dimension);
            let level =
                Level::from_root_folder(&self.advanced_config.world, path, seed, dimension.clone())
                    .map_err(|err| format!("failed to open world storage: {err}"))?;
            self.publish_world(level, dimension, info)
        };
        self.fire_world_init(&world);
        Ok(world)
    }

    /// Whether `name` is a loaded overworld or has a world folder. Loading a name that is
    /// neither would create it.
    pub fn world_exists(&self, name: &str) -> bool {
        world_storage_path(&self.basic_config.get_world_path(), Path::new(name)).is_some_and(
            |path| self.find_world(&path, &Dimension::OVERWORLD).is_some() || path.is_dir(),
        )
    }

    /// Loads the overworld of `name` without ever generating terrain the folder did not ask for:
    /// a folder with world generation settings keeps them, any other one gets those of a flat
    /// world of air.
    pub fn try_create_void_world(self: &Arc<Self>, name: String) -> Result<Arc<World>, String> {
        let path = world_storage_path(&self.basic_config.get_world_path(), Path::new(&name))
            .ok_or_else(|| format!("invalid world name '{name}'"))?;
        // Already loaded (a single map is the default world): the same world, its files untouched.
        if let Some(world) = self.find_world(&path, &Dimension::OVERWORLD) {
            return Ok(world);
        }
        if read_world_gen_settings(&path).is_none() {
            let primary = self.level_info.load();
            // A level.dat without generation settings still says which seed the folder has.
            let seed = self.level_info_for_root(&path)?.map_or_else(
                || primary.world_gen_settings.seed,
                |info| info.load().world_gen_settings.seed,
            );
            write_world_gen_settings(
                &path,
                &WorldGenSettings {
                    seed,
                    dimensions: void_dimensions(),
                },
                primary.data_version,
            )
            .map_err(|err| format!("failed to write the settings of '{name}': {err}"))?;
        }
        self.try_create_world_with_seed(name, Dimension::OVERWORLD, None)
    }

    /// Creates a world with a worker using the saved generator and seed, if present.
    ///
    /// An explicit seed overrides the saved seed. A loaded world cannot be replaced.
    pub fn create_world_with_generator(
        self: &Arc<Self>,
        name: String,
        dimension: Dimension,
        seed_override: Option<i64>,
        build_generator: impl FnOnce(&WorldGenerator) -> Result<Arc<WorldGenerator>, String>,
    ) -> Result<Arc<World>, String> {
        let name = PathBuf::from(name);
        let world = {
            let _creating = self.lock_world_creation();
            let path = world_storage_path(&self.basic_config.get_world_path(), &name)
                .ok_or_else(|| format!("invalid world name '{}'", name.display()))?;
            if self.find_world(&path, &dimension).is_some() {
                return Err(format!("world '{}' is already loaded", name.display()));
            }
            let dimension = self
                .datapack_manager
                .with_dimension_type_attributes(dimension);
            let existing = self.level_info_for_root(&path)?;
            let saved = existing.as_ref().map(|info| info.load_full());
            let seed = seed_override
                .or_else(|| saved.as_ref().map(|info| info.world_gen_settings.seed))
                .unwrap_or_else(|| self.level_info.load().world_gen_settings.seed);
            let changing_seed = saved
                .as_ref()
                .is_some_and(|info| info.world_gen_settings.seed != seed);
            if changing_seed
                && self
                    .worlds
                    .load()
                    .iter()
                    .any(|world| same_folder(&world.level.level_folder.root_folder, &path))
            {
                return Err("cannot change the seed while another dimension is loaded".into());
            }
            let generator = saved
                .as_ref()
                .and_then(|info| {
                    info.world_gen_settings
                        .dimensions
                        .get(dimension.minecraft_name)
                })
                .map(|settings| &settings.generator);
            let default_generator =
                Level::configured_generator(Seed(seed as u64), dimension.clone(), generator);
            let world_gen = build_generator(&default_generator)?;
            if world_gen.dimension().minecraft_name != dimension.minecraft_name {
                return Err("worker generator dimension mismatch".into());
            }
            let initialize = existing.is_none()
                && (!path.exists()
                    || std::fs::read_dir(&path).is_ok_and(|mut entries| entries.next().is_none()));
            let folder = LevelFolder::open(path, &dimension, &self.advanced_config.world.chunk)
                .map_err(|err| format!("failed to open world storage: {err}"))?;
            let info = if let Some(info) = existing {
                if changing_seed {
                    let mut updated = (**info.load()).clone();
                    updated.world_gen_settings.seed = seed;
                    AnvilLevelInfo::write_seed(&updated, &folder.root_folder)
                        .map_err(|err| err.to_string())?;
                    info.store(Arc::new(updated));
                }
                info
            } else {
                let mut info = LevelData::default(Seed(seed as u64));
                if self.basic_config.hardcore {
                    info.enable_hardcore();
                }
                if initialize {
                    let spawn = world_gen.find_spawn_position();
                    info.spawn_dimension = dimension.minecraft_name.to_string();
                    info.spawn_x = spawn.0.x;
                    info.spawn_y = spawn.0.y;
                    info.spawn_z = spawn.0.z;
                    self.world_info_writer
                        .write_world_info(&info, &folder.root_folder)
                        .map_err(|err| err.to_string())?;
                }
                Arc::new(ArcSwap::from_pointee(info))
            };
            let level = Level::from_folder_with_world_generator(
                &self.advanced_config.world,
                folder,
                world_gen,
            );
            self.publish_world(level, dimension, info)
        };
        self.fire_world_init(&world);
        Ok(world)
    }

    fn lock_world_creation(&self) -> std::sync::MutexGuard<'_, ()> {
        self.world_creation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // Dimensions share level.dat, but each has its own chunk storage.
    fn level_info_for_root(&self, path: &Path) -> Result<Option<Arc<ArcSwap<LevelData>>>, String> {
        if let Some(world) = self
            .worlds
            .load()
            .iter()
            .find(|world| same_folder(&world.level.level_folder.root_folder, path))
        {
            return Ok(Some(world.level_info.clone()));
        }
        let info = match AnvilLevelInfo.read_world_info(path) {
            Ok(info) => info,
            Err(WorldInfoError::InfoNotFound) => {
                let Some(settings) = read_world_gen_settings(path) else {
                    return Ok(None);
                };
                let mut info = LevelData::default(Seed(settings.seed as u64));
                if self.basic_config.hardcore {
                    info.enable_hardcore();
                }
                info.world_gen_settings = settings;
                info
            }
            Err(err) => {
                return Err(format!(
                    "failed to read level.dat in {}: {err}",
                    path.display()
                ));
            }
        };
        Ok(Some(Arc::new(ArcSwap::from_pointee(info))))
    }

    fn find_world(&self, path: &Path, dimension: &Dimension) -> Option<Arc<World>> {
        let folder = Level::dimension_folder(path, dimension);
        self.worlds
            .load()
            .iter()
            .find(|world| same_folder(&world.level.level_folder.dim_folder, &folder))
            .cloned()
    }

    fn prepare_world(world: World, existing: &[Arc<World>]) -> Arc<World> {
        // A ring search can outlive a short-lived test world. Tests start it on first lookup.
        #[cfg(not(test))]
        if let Some(cache) = world.level.world_gen().global_structure_cache() {
            cache.ensure_strongholds_generated();
        }

        let world = Arc::new(world);
        let portal: Arc<dyn WorldPortalExt> = Arc::new(WorldPortal(world.clone()));
        world.level.world_portal.store(Arc::new(Some(portal)));
        Self::assign_world_key(&world, existing);
        world.attach_level_hooks();
        world
    }

    /// Publishes a world under the creation lock. Fire `WorldInitEvent` after releasing it.
    fn publish_world(
        self: &Arc<Self>,
        level: Arc<Level>,
        dimension: Dimension,
        l_info: Arc<ArcSwap<LevelData>>,
    ) -> Arc<World> {
        let registry = self.block_registry.clone();
        let weak = Arc::downgrade(self);
        let mut world = World::load(level, l_info, dimension, registry, weak);
        if let Some(sibling) = self
            .worlds
            .load()
            .iter()
            .find(|other| Arc::ptr_eq(&other.level_info, &world.level_info))
        {
            world.metadata_save = sibling.metadata_save.clone();
            // A dimension loaded later shares the running clock, not the startup snapshot.
            world
                .level_time
                .get_mut()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .world_age = sibling.get_world_age();
        }
        let world = Self::prepare_world(world, &self.worlds.load());
        self.worlds.rcu(|worlds| {
            let mut new_worlds = (**worlds).clone();
            new_worlds.push(world.clone());
            new_worlds
        });
        world
    }

    fn fire_world_init(self: &Arc<Self>, world: &Arc<World>) {
        let event =
            crate::plugin::api::events::world::world_init::WorldInitEvent::new(world.clone());
        self.plugin_manager.fire_blocking(self, event);
    }

    /// Finds loaded worlds by storage path, dimension, or an unambiguous short name.
    #[must_use]
    pub fn get_world_by_name(&self, name: &str) -> Option<Arc<World>> {
        let worlds = self.worlds.load();
        if let Some(world) = worlds
            .iter()
            .find(|world| world.dimension.minecraft_name == name)
        {
            return Some(Arc::clone(world));
        }
        if let Some(path) = world_storage_path(&self.basic_config.get_world_path(), Path::new(name))
            && let Some(world) = worlds
                .iter()
                .find(|world| world.level.level_folder.root_folder == path)
        {
            return Some(Arc::clone(world));
        }
        let mut matching = worlds.iter().filter(|world| world.get_world_name() == name);
        let first = matching.next()?;
        matching
            .all(|world| {
                world.level.level_folder.root_folder == first.level.level_folder.root_folder
            })
            .then(|| Arc::clone(first))
    }

    /// Holds every new connection, before its login succeeds, until [`Self::set_default_world`]
    /// succeeds. A connection still held after `timeout` is refused with `message`.
    pub fn hold_logins(&self, timeout: Duration, message: TextComponent) {
        self.login_hold
            .send_replace(Some(LoginHold { timeout, message }));
    }

    /// Waits until logins are not held. `Err` carries the refusal of a hold that lasted too long.
    pub(crate) async fn wait_for_login_release(&self) -> Result<(), TextComponent> {
        let mut hold = self.login_hold.subscribe();
        let Some(LoginHold { timeout, message }) = hold.borrow_and_update().clone() else {
            return Ok(());
        };
        match tokio::time::timeout(timeout, hold.wait_for(Option::is_none)).await {
            Ok(Ok(_)) => Ok(()),
            _ => Err(message),
        }
    }

    /// Makes a loaded overworld the default one, `worlds.first()`: players join and respawn
    /// there, and the former default can be unloaded once empty. Players already in the
    /// former default stay there until they are moved or die.
    pub fn set_default_world(&self, name: &str) -> Result<(), String> {
        let world = self
            .get_world_by_name(name)
            .ok_or_else(|| format!("World '{name}' not found"))?;
        if world.dimension != Dimension::OVERWORLD {
            return Err(format!("World '{name}' is not an overworld"));
        }
        let _entry = self
            .world_entry
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let previous = self.worlds.load().first().cloned();
        let Some(previous) = previous else {
            return Err("No world is loaded".to_string());
        };
        if world.unloading.load(Ordering::Relaxed)
            || !self.worlds.load().iter().any(|w| Arc::ptr_eq(w, &world))
        {
            return Err(format!("World '{name}' is being unloaded"));
        }
        if Arc::ptr_eq(&previous, &world) {
            self.login_hold.send_replace(None);
            return Ok(());
        }
        previous.replaced_as_default.store(true, Ordering::Relaxed);
        world.replaced_as_default.store(false, Ordering::Relaxed);
        self.worlds.rcu(|list| {
            let mut new_list = vec![world.clone()];
            new_list.extend(list.iter().filter(|w| !Arc::ptr_eq(w, &world)).cloned());
            new_list
        });
        self.login_hold.send_replace(None);
        Ok(())
    }

    pub async fn unload_world(&self, name: &str) -> Result<(), String> {
        let world_to_unload = self
            .get_world_by_name(name)
            .ok_or_else(|| format!("World '{name}' not found"))?;
        {
            let _entry = self
                .world_entry
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some(first_world) = self.worlds.load().first()
                && Arc::ptr_eq(first_world, &world_to_unload)
            {
                return Err("Cannot unload the primary/default world".to_string());
            }
            if world_to_unload.unloading.load(Ordering::Relaxed) {
                return Err(format!("World '{name}' is already being unloaded"));
            }

            // A player still joining is counted twice once listed, which only matters here as
            // "not empty".
            let player_count = world_to_unload.players.load().len()
                + world_to_unload.players_in_credits.load().len();
            let player_count = player_count.max(world_to_unload.joining.load(Ordering::Acquire));
            if player_count > 0 {
                return Err(format!(
                    "Cannot unload world '{name}': {player_count} players are still in this world"
                ));
            }
            world_to_unload.unloading.store(true, Ordering::Relaxed);
        };

        // A live unload can be requested from inside an arena callback. Leave
        // the world usable if the final snapshot cannot be taken yet.
        world_to_unload.save_for_shutdown().await.map_err(|err| {
            world_to_unload.unloading.store(false, Ordering::Relaxed);
            format!("Cannot unload world '{name}': {err}")
        })?;
        world_to_unload.close_storage().await;
        world_to_unload.unload().await;
        // Unload handlers can reopen regions after shutdown flushed them.
        world_to_unload.level.flush_all_regions().await;
        if !Arc::ptr_eq(&world_to_unload.level_info, &self.level_info)
            && let Err(err) = self.save_world_spawn(&world_to_unload)
        {
            error!("Failed to save level.dat for {name}: {err}");
        }
        // Break the Level-to-World reference after the last unload callback.
        world_to_unload.level.world_portal.store(Arc::new(None));

        self.worlds.rcu(|w_list| {
            let mut new_list = (**w_list).clone();
            new_list.retain(|w| !Arc::ptr_eq(w, &world_to_unload));
            new_list
        });

        Ok(())
    }

    pub(crate) fn save_world_spawn(&self, world: &World) -> Result<(), WorldInfoError> {
        if Arc::ptr_eq(&world.level_info, &self.level_info) {
            return self.save_world_info();
        }
        let _save = world
            .metadata_save
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut info = (**world.level_info.load()).clone();
        info.time = world.get_world_age();
        AnvilLevelInfo::write_spawn(&info, &world.level.level_folder.root_folder)
    }

    fn save_all_world_info(&self) -> Result<(), WorldInfoError> {
        let mut result = self.save_world_info();
        let mut saved = std::collections::HashSet::new();
        saved.insert(Arc::as_ptr(&self.level_info));
        for world in self.worlds.load().iter() {
            if saved.insert(Arc::as_ptr(&world.level_info)) {
                result = result.and(self.save_world_spawn(world));
            }
        }
        result
    }

    pub fn save_world_info(&self) -> Result<(), WorldInfoError> {
        let _save = self
            .metadata_save
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut level_data = (**self.level_info.load()).clone();
        if let Some(world) = self.worlds.load().iter().find(|world| {
            world.dimension == Dimension::OVERWORLD
                && Arc::ptr_eq(&world.level_info, &self.level_info)
        }) {
            let time = world
                .level_time
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            level_data.day_time = time.time_of_day;
            level_data.time = time.world_age;
        }
        self.world_info_writer
            .write_world_info(&level_data, &self.basic_config.get_world_path())
    }

    pub fn reload_datapacks(&self, server: &Arc<Self>) {
        let enabled_packs = self.level_info.load().data_packs.enabled.clone();
        let world_path = self.basic_config.get_world_path();
        self.datapack_manager
            .load_all(&world_path, &enabled_packs, &self.recipe_manager);

        let source = crate::command::CommandSender::Console.into_source(server);
        let _ = self
            .datapack_manager
            .execute_function(server, &source, "#minecraft:load");

        let dynamic_recipes = self.recipe_manager.get_dynamic_recipes_internal();
        for player in self.get_all_players() {
            if let crate::net::ClientPlatform::Java(java_client) = player.client.as_ref() {
                let add_packet = pumpkin_protocol::java::client::play::CRecipeBookAdd::new(
                    true,
                    &dynamic_recipes,
                );
                if let Ok(data) = java_client.serialize_packet(&add_packet) {
                    java_client.try_enqueue_packet(data);
                }
            }
        }
    }

    #[must_use]
    pub fn get_known_packs<'a>(
        &self,
        server_version: &'a str,
        loaded_packs: &'a [crate::data::datapack::LoadedDatapack],
    ) -> Vec<pumpkin_protocol::KnownPack<'a>> {
        self.datapack_manager
            .get_known_packs(self, server_version, loaded_packs)
    }

    #[must_use]
    pub fn get_enabled_features(&self) -> Vec<&'static str> {
        DatapackManager::get_enabled_features(self)
    }

    #[must_use]
    pub fn is_feature_enabled(&self, feature: &str) -> bool {
        DatapackManager::is_feature_enabled(self, feature)
    }

    pub async fn save_all(&self) -> Result<(), String> {
        self.management_hub.broadcast_server_saving();

        let mut result = Ok(());
        if let Err(err) = self.save_all_world_info() {
            error!("Failed to save world info: {err}");
            result = result.and(Err(format!("Failed to save world info: {err}")));
        }

        let map_manager = self.map_manager.clone();
        match tokio::task::spawn_blocking(move || map_manager.save_all()).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                error!("Failed to save maps: {err}");
                result = result.and(Err(format!("Failed to save maps: {err}")));
            }
            Err(err) => {
                error!("Failed to join map save task: {err}");
                result = result.and(Err(format!("Failed to join map save task: {err}")));
            }
        }

        if let Err(err) = self.player_data_storage.save_all_players(self) {
            error!("Failed to save player data: {err}");
            result = result.and(Err(format!("Failed to save player data: {err}")));
        }

        if let Err(err) = self
            .advancement_manager
            .save_all_players(&self.get_all_players())
            .await
        {
            error!("Failed to save player advancements: {err}");
            result = result.and(Err(format!("Failed to save player advancements: {err}")));
        }

        for world in self.worlds.load().iter() {
            if let Err(err) = world.save().await {
                error!("{err}");
                result = result.and(Err(err));
            }
        }

        let overworld = self.get_world_from_dimension(&Dimension::OVERWORLD);
        match tokio::task::spawn_blocking(move || overworld.save_scoreboard()).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                error!("Failed to save scoreboard: {err}");
                result = result.and(Err(format!("Failed to save scoreboard: {err}")));
            }
            Err(err) => {
                error!("Failed to join scoreboard save task: {err}");
                result = result.and(Err(format!("Failed to join scoreboard save task: {err}")));
            }
        }

        if result.is_ok() {
            self.management_hub.broadcast_server_saved();
        }

        result
    }

    /// Adds a new player to the server.
    ///
    /// This function takes an `Arc<Client>` representing the connected client and performs the following actions:
    ///
    /// 1. Generates a new entity ID for the player.
    /// 2. Determines the player's gamemode (defaulting to Survival if not specified in configuration).
    /// 3. **(TODO: Select default from config)** Selects the world for the player (currently uses the first world).
    /// 4. Creates a new `Player` instance using the provided information.
    /// 5. Adds the player to the chosen world.
    /// 6. **(TODO: Config if we want increase online)** Optionally updates server listing information based on the player's configuration.
    ///
    /// # Arguments
    ///
    /// * `client`: An `Arc<Client>` representing the connected client.
    ///
    /// # Returns
    ///
    /// A tuple containing:
    ///
    /// - `Arc<Player>`: A reference to the newly created player object.
    /// - `Arc<World>`: A reference to the world the player was added to.
    ///
    /// # Note
    ///
    /// You still have to spawn the `Player` in a `World` to let them join and make them visible.
    fn load_player_world(
        &self,
        id: &uuid::Uuid,
    ) -> Option<(Arc<World>, Option<pumpkin_nbt::compound::NbtCompound>)> {
        if self.worlds.load().is_empty() {
            return None;
        }
        let respawn_world = self.find_respawn_dimension();
        let Ok(Some(data)) = self.player_data_storage.load_data(id) else {
            return Some((respawn_world, None));
        };
        let Some(dimension_key) = data.get_string("Dimension") else {
            return Some((respawn_world, Some(data)));
        };
        let Some(dimension) = Dimension::from_name(dimension_key) else {
            warn!("Invalid dimension key in player data: {dimension_key}");
            return Some((respawn_world, Some(data)));
        };
        Some((self.get_world_from_dimension(dimension), Some(data)))
    }

    pub fn add_player(
        self: &Arc<Self>,
        client: Arc<ClientPlatform>,
        profile: GameProfile,
        config: Option<PlayerConfig>,
    ) -> Option<(Arc<Player>, Arc<World>)> {
        let gamemode = self
            .defaultgamemode
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .gamemode;

        let (world, nbt, joining) = {
            let _entry = self
                .world_entry
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let (world, nbt) = self.load_player_world(&profile.id)?;
            // Held until the join is over, so the chosen world stays loaded.
            let joining = JoiningPlayer::new(world.clone());
            (world, nbt, joining)
        };

        let mut player = Player::new(
            client,
            profile,
            config.clone().unwrap_or_default(),
            &world,
            gamemode,
        );

        if let Some(mut nbt_data) = nbt {
            player.read_nbt(&mut nbt_data);
            // The data file itself proves this is a returning player. Older Bedrock
            // sessions could persist HasPlayedBefore as false and mask a valid Pos.
            player.has_played_before.store(true, Ordering::Relaxed);
        }

        player.start_joining(joining);

        // Wrap in Arc after data is loaded
        let player = Arc::new(player);
        // Joining already sends play packets, which must reach `PacketSentEvent` for translation.
        player.client.set_player(player.clone());
        let player_clone = player.clone();
        self.spawn_task(async move {
            let properties = player_clone.gameprofile.properties.load().clone();
            if let Some(mut skin) = Player::fetch_skin(&properties).await {
                if skin.skin_id == "Standard_Custom" {
                    let skin_id = format!("pumpkin:{}", player_clone.gameprofile.id);
                    skin.skin_id.clone_from(&skin_id);
                    skin.full_id = skin_id;
                }
                player_clone.bedrock_skin.store(Arc::new(skin));
            }
        });
        {
            let mut advancements = player
                .advancements
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Err(e) = advancements.load() {
                warn!("Error loading player {}: {e}", player.gameprofile.id);
            }
            advancements.player = Arc::downgrade(&player);
        };

        self.admit_new_player(player, world, config)
    }

    fn admit_new_player(
        self: &Arc<Self>,
        player: Arc<Player>,
        world: Arc<World>,
        config: Option<PlayerConfig>,
    ) -> Option<(Arc<Player>, Arc<World>)> {
        send_cancellable_blocking! {{
            self;
            &mut PlayerLoginEvent::new(player.clone(), TextComponent::text("You have been kicked from the server"));
            'after: {
                player.screen_handler_sync_handler.store_player(player.clone());
                if !self.admit_player(&world, &player) {
                    player.kick(DisconnectReason::Shutdown, &TextComponent::text("Server stopped"));
                    player.client.clear_player();
                    player.finish_joining();
                    return None;
                }
                Some({
                    if player.client.should_persist_player_data() {
                        let mut user_cache = self
                            .data
                            .user_cache
                            .write()
                            .unwrap_or_else(std::sync::PoisonError::into_inner);
                        user_cache.upsert(player.gameprofile.id, player.gameprofile.name.clone());
                    }

                    // TODO: Config if we want increase online
                    if let Some(config) = config {
                        // TODO: Config so we can also just ignore this hehe
                        if config.server_listing {
                            self.listing
                                .lock()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .add_player(&player);
                        }
                    }

                    let player_dto = crate::net::management::dto::PlayerDto::new(
                        Some(player.gameprofile.id),
                        Some(player.gameprofile.name.clone()),
                    );
                    self.management_hub.broadcast_player_joined(&player_dto);
                    if self.telemetry_config.enabled
                        && !matches!(player.client.as_ref(), ClientPlatform::SimulatedPlayer(_))
                    {
                        self.telemetry_sessions.record_join(player.gameprofile.id);
                    }

                    (player, world)
                })
            }

            'cancelled: {
                player.kick(DisconnectReason::Kicked, &event.kick_message);
                player.client.clear_player();
                player.finish_joining();
                None
            }
        }}
    }

    /// Admits a simulated player whose profile and state are discarded on disconnect.
    pub async fn spawn_simulated_player(
        self: &Arc<Self>,
        world: &Arc<World>,
        name: &str,
        position: Vector3<f64>,
        gamemode: GameMode,
    ) -> Result<Arc<SimulatedPlayer>, String> {
        self.spawn_simulated_player_with_persistence(world, name, position, gamemode, false)
            .await
    }

    /// Admits a simulated player with optional persistence.
    pub async fn spawn_simulated_player_with_persistence(
        self: &Arc<Self>,
        world: &Arc<World>,
        name: &str,
        position: Vector3<f64>,
        gamemode: GameMode,
        persistent: bool,
    ) -> Result<Arc<SimulatedPlayer>, String> {
        let options = SimulatedPlayerOptions {
            persistent,
            ..SimulatedPlayerOptions::default()
        };
        self.spawn_simulated_player_with_options(world, name, position, gamemode, options)
            .await
    }

    /// Admits a simulated player with the given spawn options.
    pub async fn spawn_simulated_player_with_options(
        self: &Arc<Self>,
        world: &Arc<World>,
        name: &str,
        position: Vector3<f64>,
        gamemode: GameMode,
        options: SimulatedPlayerOptions,
    ) -> Result<Arc<SimulatedPlayer>, String> {
        let SimulatedPlayerOptions {
            persistent,
            counts_toward_sleep,
        } = options;
        if name.is_empty() || name.len() > 16 || name.chars().any(char::is_control) {
            return Err("Invalid simulated player name".to_string());
        }
        if !position.x.is_finite() || !position.y.is_finite() || !position.z.is_finite() {
            return Err("Invalid simulated player position".to_string());
        }
        if !self
            .worlds
            .load()
            .iter()
            .any(|candidate| Arc::ptr_eq(candidate, world))
        {
            return Err("Simulated player world is not loaded by this server".to_string());
        }
        let id = if persistent {
            uuid::Uuid::new_v3(
                &uuid::Uuid::NAMESPACE_OID,
                format!("pumpkin:simulated_player:{}", name.to_ascii_lowercase()).as_bytes(),
            )
        } else {
            uuid::Uuid::new_v4()
        };
        let profile = GameProfile {
            id,
            name: name.to_string(),
            properties: ArcSwap::new(Arc::new(Vec::new())),
            profile_actions: None,
        };
        let config = PlayerConfig {
            server_listing: false,
            ..PlayerConfig::default()
        };
        let mut player = Player::new(
            Arc::new(ClientPlatform::simulated_player(persistent)),
            profile,
            config.clone(),
            world,
            gamemode,
        );
        if persistent {
            let server = self.clone();
            player = self
                .runtime
                .spawn_blocking(move || {
                    if let Ok(Some(mut data)) = server.player_data_storage.load_data(&id) {
                        player.read_nbt(&mut data);
                    }
                    let mut advancements = player
                        .advancements
                        .lock()
                        .unwrap_or_else(std::sync::PoisonError::into_inner);
                    if let Err(error) = advancements.load() {
                        warn!("Error loading player {id}: {error}");
                    }
                    drop(advancements);
                    player
                })
                .await
                .map_err(|error| format!("Failed to load simulated player: {error}"))?;
        }
        if self.get_player_by_name(name).is_some() {
            return Err(format!("Player '{name}' is already online"));
        }
        let player = Arc::new(player);
        player.tab_list_listed.store(false, Ordering::Relaxed);
        player
            .sleeping_ignored
            .store(!counts_toward_sleep, Ordering::Relaxed);
        player.living_entity.entity.set_pos(position);
        player.has_played_before.store(true, Ordering::Relaxed);
        player.on_screen_handler_opened(&player.player_screen_handler);
        player
            .advancements
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .player = Arc::downgrade(&player);

        let Some((player, world)) = self.admit_new_player(player, world.clone(), Some(config))
        else {
            return Err("Simulated player login was cancelled".to_string());
        };
        world.announce_player_join(&player, self).await;
        Ok(Arc::new(SimulatedPlayer::new(player, Arc::downgrade(self))))
    }

    pub fn remove_player(&self, player: &Player) {
        if self.telemetry_config.enabled {
            self.telemetry_sessions.record_leave(player);
        }
        let player_dto = crate::net::management::dto::PlayerDto::new(
            Some(player.gameprofile.id),
            Some(player.gameprofile.name.clone()),
        );
        self.management_hub.broadcast_player_left(&player_dto);

        // TODO: Config if we want decrease online
        self.listing
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove_player(player);
        self.forget_player(player);
        // Break the Arc cycle between the player and its client.
        player.client.clear_player();
    }

    /// Counts an arrival in `world` for as long as the guard lives, which keeps the world
    /// loaded. `None` once the world is being unloaded.
    pub(crate) fn enter_world(&self, world: &Arc<World>) -> Option<JoiningPlayer> {
        let _entry = self
            .world_entry
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        (!world.unloading.load(Ordering::Relaxed)).then(|| JoiningPlayer::new(world.clone()))
    }

    /// Adds the player to `world` unless shutdown already closed admission or the world is
    /// being unloaded.
    pub(crate) fn admit_player(&self, world: &World, player: &Arc<Player>) -> bool {
        let closed = self
            .admission_closed
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Held while the player is listed: an unload can't start in between.
        let _entry = self
            .world_entry
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        !*closed && !world.unloading.load(Ordering::Relaxed) && world.add_player(player).is_ok()
    }

    pub(crate) fn has_scoreboard_recipient(&self, player: &Player) -> bool {
        self.players
            .load()
            .iter()
            .any(|other| std::ptr::eq(other.as_ref(), player))
    }

    /// Enqueues the first scoreboard snapshot once the client can receive play packets.
    pub(crate) fn initialize_scoreboard(&self, player: &Arc<Player>) {
        let shared = self
            .scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let custom = player
            .custom_scoreboard
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if player.client.closed() || self.has_scoreboard_recipient(player) {
            return;
        }

        match (player.client.as_ref(), custom.as_ref()) {
            (ClientPlatform::Java(_), Some(CustomScoreboard::Java(board))) => {
                board.send_to_player(player);
            }
            (ClientPlatform::Bedrock(_), Some(CustomScoreboard::Bedrock(board))) => {
                board.send_to_player(player);
            }
            _ => shared.send_to_player(player),
        }
        // Subscribe before releasing either lock, so a change is in the snapshot or follows it.
        self.track_scoreboard_player(player);
    }

    fn track_scoreboard_player(&self, player: &Arc<Player>) {
        self.players.rcu(|players| {
            let mut players = (**players).clone();
            if !player.client.closed() {
                players.push(player.clone());
            }
            players
        });
    }

    /// Takes `player` out of the server's players.
    pub(crate) fn forget_player(&self, player: &Player) {
        self.players.rcu(|players| {
            players
                .iter()
                .filter(|other| !std::ptr::eq(other.as_ref(), player))
                .cloned()
                .collect::<Vec<_>>()
        });
    }

    /// Refuses all later joins. Returns once every join in progress is in a world
    pub fn close_admission(&self) {
        *self
            .admission_closed
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = true;
    }

    /// Asks this server to stop: the ticker ends and a standalone server stops accepting
    /// connections and shuts down.
    pub fn stop(&self) {
        self.stop_token.cancel();
    }

    pub async fn shutdown(&self) {
        self.stop();
        self.management_hub.broadcast_server_stopping();

        server_test_manager::stop_game_tests(self);
        self.game_test_driver.shutdown().await;

        self.tasks.close();
        debug!("Awaiting tasks for server");
        self.tasks.wait().await;
        debug!("Done awaiting tasks for server");

        info!("Starting worlds");
        for world in self.worlds.load().iter() {
            if let Err(err) = world.shutdown().await {
                error!("Failed to save dimension during shutdown: {err}");
            }
        }
        let map_manager = self.map_manager.clone();
        match tokio::task::spawn_blocking(move || map_manager.save_all()).await {
            Ok(Ok(())) => {}
            Ok(Err(err)) => error!("Failed to save maps during shutdown: {err}"),
            Err(err) => error!("Failed to join map save task during shutdown: {err}"),
        }
        if let Err(err) = self.save_all_world_info() {
            error!("Failed to save level.dat: {err}");
        }
        info!("Completed worlds");
    }

    /// Broadcasts a packet to all players in all worlds.
    ///
    /// This function sends the specified packet to every connected player in every world managed by the server.
    ///
    /// # Arguments
    ///
    /// * `packet`: A reference to the packet to be broadcast. The packet must implement the `ClientPacket` trait.
    pub fn broadcast_packet_all<P: ClientPacket>(&self, packet: &P) {
        for world in self.worlds.load().iter() {
            World::broadcast_java_players(
                packet,
                world
                    .players
                    .load()
                    .iter()
                    .chain(world.players_in_credits.load().iter()),
            );
        }
    }

    pub(crate) fn broadcast_player_info(&self, packet: &CPlayerInfoUpdate<'_>) {
        World::broadcast_java_players(packet, self.player_list().iter());
    }

    pub(crate) fn broadcast_editioned<J: ClientPacket, B: BClientPacket>(
        &self,
        java: &J,
        bedrock: &B,
    ) {
        World::broadcast_editioned_to(java, bedrock, self.player_list().iter());
    }

    /// Broadcasts custom server links to all players on the server.
    pub fn broadcast_server_links(&self, links: &[pumpkin_protocol::Link<'_>]) {
        let packet = pumpkin_protocol::java::client::play::CPlayServerLinks::new(links);
        self.broadcast_packet_all(&packet);
    }

    pub fn broadcast_tab_list_header_footer(&self, header: &TextComponent, footer: &TextComponent) {
        let packet = CTabList::new(header, footer);
        self.for_each_player(|player| {
            *player
                .tab_list_header
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = header.clone();
            *player
                .tab_list_footer
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = footer.clone();
        });
        self.broadcast_packet_all(&packet);
    }

    /// Current combat ruleset.
    #[must_use]
    pub fn combat_mode(&self) -> pumpkin_config::CombatMode {
        self.combat_mode.get()
    }

    /// Switches the combat ruleset live: the mode, the sword components on the wire, then every
    /// online player (attributes and inventory). Not persisted.
    pub fn set_combat_mode(&self, mode: pumpkin_config::CombatMode) {
        self.combat_mode.set(mode);
        for player in self.get_all_players() {
            player.apply_combat_mode(mode);
        }
    }

    /// Broadcasts a message to all worlds.
    ///
    /// Returns the message and sender that plugins accepted, or [`None`] if a
    /// plugin cancelled the broadcast through [`ServerBroadcastEvent`].
    pub fn broadcast_message(
        self: &Arc<Self>,
        message: &TextComponent,
        sender_name: &TextComponent,
        chat_type: u8,
        target_name: Option<&TextComponent>,
    ) -> Option<(TextComponent, TextComponent)> {
        let mut event = ServerBroadcastEvent::new(message.clone(), sender_name.clone());
        event = self.plugin_manager.fire_blocking(self, event);
        if event.cancelled {
            return None;
        }
        for world in self.worlds.load().iter() {
            world.broadcast_message(&event.message, &event.sender, chat_type, target_name);
        }
        Some((event.message, event.sender))
    }

    pub fn broadcast_chat_message(
        self: &Arc<Self>,
        message: &crate::net::chat::PlayerChatMessage,
        is_filtered: impl Fn(&crate::entity::player::Player) -> bool,
        sender_player: Option<&Arc<crate::entity::player::Player>>,
        chat_type: pumpkin_protocol::codec::var_int::VarInt,
        sender_name: &TextComponent,
        target_name: Option<&TextComponent>,
    ) {
        World::send_chat_message_to(
            self.player_list().iter(),
            message,
            is_filtered,
            sender_player,
            chat_type,
            sender_name,
            target_name,
        );
    }

    /// Gets the current difficulty of the server.
    pub fn get_difficulty(&self) -> Difficulty {
        self.level_info.load().difficulty
    }

    /// Sets the difficulty of the server.
    ///
    /// This function updates the difficulty level of the server and broadcasts the change to all players.
    /// It also iterates through all worlds to ensure the difficulty is applied consistently.
    /// If `force_update` is `Some(true)`, the difficulty will be set regardless of the current state.
    /// If `force_update` is `Some(false)` or `None`, the difficulty will only be updated if it is not locked.
    ///
    /// # Arguments
    ///
    /// * `difficulty`: The new difficulty level to set. This should be one of the variants of the `Difficulty` enum.
    /// * `force_update`: An optional boolean that, if set to `Some(true)`, forces the difficulty to be updated even if it is currently locked.
    ///
    /// # Note
    ///
    /// This function does not handle the actual mob spawn options update, which is a TODO item for future implementation.
    pub fn set_difficulty(&self, difficulty: Difficulty, force_update: bool) {
        let current_info = self.level_info.load();
        if current_info.difficulty_locked && !force_update {
            return;
        }

        let new_difficulty = if self.basic_config.hardcore {
            Difficulty::Hard
        } else {
            difficulty
        };

        let mut new_info = (**current_info).clone();

        new_info.difficulty = new_difficulty;
        let locked = new_info.difficulty_locked;
        self.level_info.store(Arc::new(new_info));

        for world in self.worlds.load().iter() {
            world.set_difficulty(new_difficulty);
            world.broadcast_editioned(
                &CChangeDifficulty::new(new_difficulty as u8, locked),
                &pumpkin_protocol::bedrock::client::CSetDifficulty {
                    difficulty: (new_difficulty as u32).into(),
                },
            );
        }
    }

    /// Sets the difficulty lock status of the server and broadcasts the update to all players.
    pub fn set_difficulty_locked(&self, locked: bool) {
        let current_info = self.level_info.load();
        let mut new_info = (**current_info).clone();
        new_info.difficulty_locked = locked;
        let difficulty = new_info.difficulty;
        self.level_info.store(Arc::new(new_info));

        for world in self.worlds.load().iter() {
            world.broadcast_editioned(
                &CChangeDifficulty::new(difficulty as u8, locked),
                &pumpkin_protocol::bedrock::client::CSetDifficulty {
                    difficulty: (difficulty as u32).into(),
                },
            );
        }
    }

    /// Searches for a player by their username across all worlds.
    ///
    /// This function iterates through each world managed by the server and attempts to find a player with the specified username.
    /// If a player is found in any world, it returns an `Arc<Player>` reference to that player. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `name`: The username of the player to search for.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<Player>>` containing the player if found, or `None` if not found.
    pub fn get_player_by_name(&self, name: &str) -> Option<Arc<Player>> {
        self.read_consistently(
            || {
                self.worlds
                    .load()
                    .iter()
                    .find_map(|world| world.get_player_by_name(name))
                    .or_else(|| {
                        self.players_in_credits()
                            .chain(self.transit_snapshot())
                            .find(|player| player.gameprofile.name.eq_ignore_ascii_case(name))
                    })
            },
            Option::is_some,
        )
    }

    /// Marks `player` as in transit between two worlds until the returned guard is dropped, so the
    /// server lookups keep finding it while it belongs to no world's list.
    pub fn enter_transit(self: &Arc<Self>, player: &Arc<Player>) -> TransitGuard {
        let mut transit = self.lock_transit();
        transit.push(player.clone());
        self.transit_epoch.fetch_add(1, Ordering::SeqCst);
        drop(transit);
        TransitGuard {
            server: self.clone(),
            player: player.clone(),
        }
    }

    fn lock_transit(&self) -> std::sync::MutexGuard<'_, Vec<Arc<Player>>> {
        self.transit_players
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn transit_snapshot(&self) -> Vec<Arc<Player>> {
        self.lock_transit().clone()
    }

    /// Reads the world lists, again if a transfer started or ended meanwhile and the read did not find
    /// what it looked for: scanning world after world is not atomic against a player moving between them.
    fn read_consistently<T>(&self, read: impl Fn() -> T, found: impl Fn(&T) -> bool) -> T {
        loop {
            let epoch = self.transit_epoch.load(Ordering::SeqCst);
            let value = read();
            if found(&value) || self.transit_epoch.load(Ordering::SeqCst) == epoch {
                return value;
            }
        }
    }

    pub fn get_players_by_ip(&self, ip: IpAddr) -> Vec<Arc<Player>> {
        let mut players = Vec::<Arc<Player>>::new();

        for world in self.worlds.load().iter() {
            for player in world.players.load().iter() {
                if player.client.remote_ip() == Some(ip) {
                    players.push(player.clone());
                }
            }
        }
        players.extend(
            self.players_in_credits()
                .filter(|player| player.client.remote_ip() == Some(ip)),
        );

        players
    }

    /// Returns all players from all worlds, also those watching the end credits.
    pub fn get_all_players(&self) -> Vec<Arc<Player>> {
        self.read_consistently(
            || {
                let mut players = Vec::<Arc<Player>>::new();
                for world in self.worlds.load().iter() {
                    players.extend(world.players.load().iter().cloned());
                }
                players.extend(self.players_in_credits());
                // A player mid-transfer can sit in two lists of this read, or in none and in transit.
                players.extend(self.transit_snapshot());
                let mut seen = FxHashSet::default();
                players.retain(|player| seen.insert(player.gameprofile.id));
                players
            },
            |_| false,
        )
    }

    pub(crate) fn player_list(&self) -> Vec<Arc<Player>> {
        let mut players = self.get_all_players();
        let mut seen = FxHashSet::default();
        // Scoreboard recipients remain registered while a dimension change detaches them.
        players.extend(self.players.load().iter().cloned());
        players.retain(|player| !player.client.closed() && seen.insert(player.gameprofile.id));
        players
    }

    pub(crate) fn is_player_list_entry_current(&self, player: &Player) -> bool {
        !player.client.closed()
            && (self.has_scoreboard_recipient(player)
                || player
                    .world()
                    .get_online_player_by_uuid(player.gameprofile.id)
                    .is_some_and(|online| std::ptr::eq(online.as_ref(), player)))
    }

    /// Players out of every level while they watch the end credits, but still online
    /// (vanilla `PlayerList`).
    fn players_in_credits(&self) -> impl Iterator<Item = Arc<Player>> {
        let mut players = Vec::new();
        for world in self.worlds.load().iter() {
            players.extend(world.players_in_credits.load().iter().cloned());
        }
        players.into_iter()
    }

    pub fn for_each_player<F>(&self, mut f: F)
    where
        F: FnMut(&Arc<Player>),
    {
        let worlds = self.worlds.load();

        for world in worlds.iter() {
            let players = world.players.load();
            for player in players.iter() {
                f(player);
            }
        }
        for player in self.players_in_credits() {
            f(&player);
        }
    }

    /// Returns a random player from any of the worlds, or `None` if all worlds are empty.
    pub fn get_random_player(&self) -> Option<Arc<Player>> {
        let players = self.get_all_players();
        players.choose(&mut rand::rng()).map(Arc::<_>::clone)
    }

    /// Searches for a player by their UUID across all worlds.
    ///
    /// This function iterates through each world managed by the server and attempts to find a player with the specified UUID.
    /// If a player is found in any world, it returns an `Arc<Player>` reference to that player. Otherwise, it returns `None`.
    ///
    /// # Arguments
    ///
    /// * `id`: The UUID of the player to search for.
    ///
    /// # Returns
    ///
    /// An `Option<Arc<Player>>` containing the player if found, or `None` if not found.
    pub fn get_player_by_uuid(&self, id: uuid::Uuid) -> Option<Arc<Player>> {
        self.read_consistently(
            || {
                self.worlds
                    .load()
                    .iter()
                    .find_map(|world| world.get_online_player_by_uuid(id))
                    .or_else(|| {
                        self.transit_snapshot()
                            .into_iter()
                            .find(|player| player.gameprofile.id == id)
                    })
            },
            Option::is_some,
        )
    }

    /// Counts connected players across all worlds, excluding simulated players.
    ///
    /// This function iterates through each world and counts connected network players.
    ///
    /// # Returns
    ///
    /// The number of connected network players.
    pub fn get_player_count(&self) -> usize {
        self.get_all_players()
            .iter()
            .filter(|player| !matches!(player.client.as_ref(), ClientPlatform::SimulatedPlayer(_)))
            .count()
    }

    /// Similar to [`Server::get_player_count`] >= n, but may be more efficient since it stops its iteration through all worlds as soon as n players were found.
    pub fn has_n_players(&self, n: usize) -> bool {
        let mut count = 0;
        for world in self.worlds.load().iter() {
            count += world
                .players
                .load()
                .iter()
                .filter(|player| {
                    !matches!(player.client.as_ref(), ClientPlatform::SimulatedPlayer(_))
                })
                .count();
            if count >= n {
                return true;
            }
        }
        count + self.players_in_credits().count() >= n
    }

    /// Returns the maximum number of players allowed on the server.
    #[must_use]
    pub const fn max_players(&self) -> u32 {
        self.advanced_config.networking.java.max_players
    }

    /// Starts the background telemetry task if enabled in configuration.
    pub fn start_telemetry(self: &Arc<Self>) {
        crate::telemetry::start_telemetry(self.clone());
    }

    /// Starts the background update checker task if enabled in configuration.
    pub fn start_update_checker(self: &Arc<Self>) {
        crate::update_checker::start_update_checker(self);
    }

    /// Notifies a joining player in chat if they are an operator and a Pumpkin update is available.
    pub fn notify_update_if_op(&self, player: &Player) {
        crate::update_checker::notify_update_if_op(self, player);
    }

    /// Generates a new container id.
    pub fn new_container_id(&self) -> u32 {
        self.container_id.fetch_add(1, Ordering::SeqCst)
    }

    /// Generates a new map id.
    pub fn next_map_id(&self) -> i32 {
        self.map_manager.next_map_id()
    }

    pub const fn get_branding(&self) -> CPluginMessage<'_> {
        self.branding.get_branding()
    }

    pub const fn get_status(&self) -> &std::sync::Mutex<CachedStatus> {
        &self.listing
    }

    async fn get_or_init_key_store(&self) -> &Arc<KeyStore> {
        self.key_store
            .get_or_init(|| async {
                let (tx, rx) = tokio::sync::oneshot::channel();
                self.compute_pool.spawn(move || {
                    let _ = tx.send(Arc::new(KeyStore::new()));
                });
                rx.await.unwrap_or_else(|_| Arc::new(KeyStore::new()))
            })
            .await
    }

    pub async fn encryption_request<'a>(
        &'a self,
        verification_token: &'a [u8; 4],
        should_authenticate: bool,
    ) -> CEncryptionRequest<'a> {
        self.get_or_init_key_store().await.encryption_request(
            "",
            verification_token,
            should_authenticate,
        )
    }

    pub async fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>, EncryptionError> {
        let key_store = self.get_or_init_key_store().await.clone();
        let data = data.to_vec();
        let (tx, rx) = tokio::sync::oneshot::channel();
        self.compute_pool.spawn(move || {
            let _ = tx.send(key_store.decrypt(&data));
        });
        rx.await.map_err(|_| EncryptionError::FailedDecrypt)?
    }

    pub fn digest_secret(&self, secret: &[u8]) -> String {
        self.key_store.get().map_or_else(
            || KeyStore::new().get_digest(secret),
            |key_store| key_store.get_digest(secret),
        )
    }

    /// Vanilla `ServerCommonPacketListenerImpl.suspendFlushing`. Returns the suspended players.
    fn suspend_player_flushes(&self) -> Vec<Arc<Player>> {
        let mut suspended = Vec::new();
        self.for_each_player(|player| {
            if let Some(java) = player.client.java() {
                java.suspend_flushing();
                suspended.push(player.clone());
            }
        });
        suspended
    }

    /// Vanilla `resumeFlushing` / `Connection.flushChannel` at tick end (~50ms).
    /// Resumes the suspended set, not a fresh world scan
    /// off-tick respawn or world change can leave a player in no world's list at tick end.
    fn resume_player_flushes(suspended: &[Arc<Player>]) {
        for player in suspended {
            if let Some(java) = player.client.java() {
                java.resume_flushing();
            }
        }
    }

    /// Main server tick method. This now handles both player/network ticking (which always runs)
    /// and world/game logic ticking (which is affected by freeze state).
    pub fn tick(self: &Arc<Self>) {
        self.simulation_pool.install(|| {
            // Do not flush mid-tick; `Flush` is `flushChannel`.
            let suspended = self.suspend_player_flushes();
            if self.tick_rate_manager.runs_game_elements() {
                self.tick_worlds();
                // Always run player and network ticking, even when game is frozen
            } else {
                self.sync_game_time();
                self.tick_players_and_network();
            }
            self.flush_pending_block_updates();
            Self::resume_player_flushes(&suspended);
        });
    }

    fn flush_pending_block_updates(&self) {
        for world in self.worlds.load().iter() {
            world.flush_block_updates();
        }
    }

    /// Ticks essential server functions that must run even when the game is frozen.
    /// This includes player ticking (network, keep-alives) and flushing world updates to clients.
    pub fn tick_players_and_network(self: &Arc<Self>) {
        let worlds = self.worlds.load();

        for world in worlds.iter() {
            world.flush_block_updates();

            let players = world.players.load();
            players.par_iter().for_each(|player| {
                player.process_inbound_packets();
            });
            for player in world.players_in_credits.load().iter() {
                player.process_inbound_packets();
            }
            players.par_iter().for_each(|player| {
                player.tick(self);
            });
        }
    }

    /// Ticks the game logic for all worlds. This is the part that is affected by `/tick freeze`.
    pub fn tick_worlds(self: &Arc<Self>) {
        let source = crate::command::CommandSender::Console
            .into_source(self)
            .with_silent();
        let _ = self
            .datapack_manager
            .execute_function(self, &source, "#minecraft:tick");

        self.plugin_manager.tick_loaders(self);
        self.scheduled_functions.tick(
            self,
            self.tick_count.load(std::sync::atomic::Ordering::Relaxed) as u64,
        );

        self.sync_game_time();

        let worlds = self.worlds.load();
        worlds.par_iter().for_each(|world| {
            world.tick(self);
        });

        // Global tasks
        self.player_data_storage.tick(self);
    }

    /// Vanilla `tickChildren` "timeSync": every 20 ticks, also while frozen.
    /// Sync before `tickTime()`. `tick_count + 1` is this vanilla tick.
    fn sync_game_time(&self) {
        if self.tick_count.load(Ordering::Relaxed).wrapping_add(1) % 20 == 0
            && let Some(overworld) =
                self.worlds.load().iter().find(|world| {
                    world.dimension.minecraft_name == Dimension::OVERWORLD.minecraft_name
                })
        {
            overworld.force_game_time_synchronization(self);
        }
    }

    /// Updates the tick time statistics with the duration of the last tick.
    pub fn update_tick_times(&self, tick_duration_nanos: i64) {
        let tick_count = self.tick_count.fetch_add(1, Ordering::Relaxed);
        let index = (tick_count % 100) as usize;

        let mut tick_times = self
            .tick_times_nanos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let old_time = tick_times[index];
        tick_times[index] = tick_duration_nanos;
        drop(tick_times);

        self.aggregated_tick_times_nanos
            .fetch_add(tick_duration_nanos - old_time, Ordering::Relaxed);

        let target_tick_nanos = self.tick_rate_manager.nanoseconds_per_tick();
        let idle_nanos = target_tick_nanos.saturating_sub(tick_duration_nanos);

        let sample_slice = [
            tick_duration_nanos.max(target_tick_nanos),
            tick_duration_nanos,
            0,
            idle_nanos,
        ];
        let packet = pumpkin_protocol::java::client::play::CDebugSample::new(
            &sample_slice,
            pumpkin_protocol::codec::var_int::VarInt(0),
        );
        for world in self.worlds.load().iter() {
            let players = world.players.load();
            let recipients = players
                .iter()
                .filter(|player| {
                    player.subscribed_debug_sample.load(Ordering::Relaxed)
                        && player.permission_lvl.load() >= pumpkin_util::PermissionLvl::Two
                })
                .filter_map(|player| player.client.java());
            World::broadcast_java_clients(&packet, recipients);
        }
    }

    /// Gets the rolling average tick time over the last 100 ticks, in nanoseconds.
    pub fn get_average_tick_time_nanos(&self) -> i64 {
        let tick_count = self.tick_count.load(Ordering::Relaxed);
        let sample_size = (tick_count as usize).min(100);
        if sample_size == 0 {
            return 0;
        }
        self.aggregated_tick_times_nanos.load(Ordering::Relaxed) / sample_size as i64
    }

    /// Returns the average Milliseconds Per Tick (MSPT).
    pub fn get_mspt(&self) -> f64 {
        let avg_nanos = self.get_average_tick_time_nanos();
        // Convert nanoseconds to decimal milliseconds
        avg_nanos as f64 / 1_000_000.0
    }

    /// Returns the Ticks Per Second (TPS).
    pub fn get_tps(&self) -> f64 {
        let mspt = self.get_mspt();
        if mspt <= 0.0 {
            return 0.0;
        }
        1000.0 / mspt
    }

    /// Returns a copy of the last 100 tick times.
    pub fn get_tick_times_nanos_copy(&self) -> [i64; 100] {
        *self
            .tick_times_nanos
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub async fn register_service(self: &Arc<Self>, service_name: String) {
        let service_event =
            crate::plugin::api::events::server::service_register::ServiceRegisterEvent::new(
                service_name,
            );
        self.plugin_manager.fire(self, service_event).await;
    }

    pub async fn unregister_service(self: &Arc<Self>, service_name: String) {
        let service_event =
            crate::plugin::api::events::server::service_unregister::ServiceUnregisterEvent::new(
                service_name,
            );
        self.plugin_manager.fire(self, service_event).await;
    }

    pub async fn tab_complete(self: &Arc<Self>, buffer: String, completions: Vec<String>) {
        let tab_event = crate::plugin::api::events::server::tab_complete::TabCompleteEvent::new(
            buffer,
            completions,
        );
        self.plugin_manager.fire(self, tab_event).await;
    }

    pub async fn enable_plugin(self: &Arc<Self>, plugin_name: String) {
        let enable_event =
            crate::plugin::api::events::server::plugin_enable::PluginEnableEvent::new(plugin_name);
        self.plugin_manager.fire(self, enable_event).await;
    }

    pub async fn disable_plugin(self: &Arc<Self>, plugin_name: String) {
        let disable_event =
            crate::plugin::api::events::server::plugin_disable::PluginDisableEvent::new(
                plugin_name,
            );
        self.plugin_manager.fire(self, disable_event).await;
    }
}

fn same_folder(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

/// Resolves a portable world name below `root`. The primary world also accepts its own name.
/// Returns `None` for empty or dot-only names (e.g. `""`, `"."`, `".."`).
fn world_storage_path(root: &Path, name: &Path) -> Option<PathBuf> {
    let folder = world_folder(name);
    if folder.as_os_str().is_empty() {
        return None;
    }
    if root
        .file_name()
        .is_some_and(|name| folder == Path::new(name))
    {
        Some(root.to_path_buf())
    } else {
        Some(root.join(folder))
    }
}

/// `name` as a folder below the world path. `.` and `..` are resolved so every spelling of a
/// folder gives the same path, and the result can't leave the world path.
fn world_folder(name: &Path) -> PathBuf {
    let mut folder = PathBuf::new();
    for component in name.components() {
        match component {
            Component::Normal(part) => folder.push(part),
            Component::ParentDir => {
                folder.pop();
            }
            _ => {}
        }
    }
    folder
}

#[cfg(test)]
mod worldgen_tests {
    use super::{Path, world_folder};

    #[tokio::test]
    async fn worker_world_creation_uses_storage_identity_and_saved_generator()
    -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::ai::test_support;
        use pumpkin_data::{dimension::Dimension, noise_settings::NoiseSettings};
        use pumpkin_util::world_seed::Seed;
        use pumpkin_world::world_info::{
            GeneratorSettings, MAXIMUM_SUPPORTED_WORLD_DATA_VERSION, WorldGenSettings,
            data_files::write_world_gen_settings,
        };
        use std::sync::Arc;

        let folder = tempfile::tempdir()?;
        let server = test_support::server(&folder).await?;
        let dimension = Dimension::OVERWORLD;
        let seed = Seed(125);
        let mut settings = WorldGenSettings::new(seed);
        settings
            .dimensions
            .get_mut(dimension.minecraft_name)
            .ok_or("missing saved Overworld generator")?
            .generator
            .settings = Some(GeneratorSettings::Reference(
            "minecraft:floating_islands".into(),
        ));
        let nested_path = folder.path().join("maps/arena");
        write_world_gen_settings(
            &nested_path,
            &settings,
            MAXIMUM_SUPPORTED_WORLD_DATA_VERSION,
        )?;

        let (nested, top) = tokio::task::spawn_blocking({
            let server = server.clone();
            move || {
                assert!(
                    server
                        .create_world_with_generator("bad".into(), dimension.clone(), None, |_| {
                            Err("worker failed to compile".to_string())
                        })
                        .is_err()
                );

                let nested = server.create_world_with_generator(
                    "maps/arena".into(),
                    dimension.clone(),
                    None,
                    |generator| {
                        let noise = generator.vanilla().ok_or("missing saved noise generator")?;
                        assert_eq!(noise.settings, &NoiseSettings::FLOATING_ISLANDS);
                        assert_eq!(generator.seed(), seed.0);
                        Ok(Arc::new(
                            pumpkin_world::generation::generator::WorldGenerator::Noise(
                                noise.clone(),
                            ),
                        ))
                    },
                )?;
                let alias = "maps/arena/dimensions/minecraft/overworld";
                let existing = server.create_world(alias.into(), dimension.clone());
                assert!(Arc::ptr_eq(&existing, &nested));
                let mut built = false;
                assert!(
                    server
                        .create_world_with_generator(alias.into(), dimension.clone(), None, |_| {
                            built = true;
                            Err("unexpected generator construction".into())
                        })
                        .is_err()
                );
                assert!(!built);
                let top = server.create_world("./arena".into(), dimension.clone());
                let same = server.create_world("maps/../maps/arena".into(), dimension);
                assert!(Arc::ptr_eq(&same, &nested));
                Ok::<_, String>((nested, top))
            }
        })
        .await??;

        assert_eq!(nested.level.level_folder.root_folder, nested_path);
        assert_eq!(
            top.level.level_folder.root_folder,
            folder.path().join("arena")
        );
        assert_eq!(nested.level.seed.0, seed.0);
        let found = server
            .get_world_by_name("maps/arena")
            .ok_or("missing nested world")?;
        assert!(Arc::ptr_eq(&found, &nested));
        let found = server
            .get_world_by_name("arena")
            .ok_or("missing top-level world")?;
        assert!(Arc::ptr_eq(&found, &top));
        assert!(!folder.path().join("bad").exists());
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn worker_seed_override_preserves_imported_settings()
    -> Result<(), Box<dyn std::error::Error>> {
        use pumpkin_data::dimension::Dimension;
        use pumpkin_util::world_seed::Seed;
        use pumpkin_world::generation::generator::WorldGenerator;
        use pumpkin_world::world_info::{
            MAXIMUM_SUPPORTED_WORLD_DATA_VERSION, WorldGenSettings,
            data_files::{read_world_gen_settings, write_world_gen_settings},
        };
        use std::sync::Arc;

        let folder = tempfile::tempdir()?;
        let server = crate::entity::ai::test_support::server(&folder).await?;
        let path = folder.path().join("imported");
        let original = WorldGenSettings::new(Seed(125));
        write_world_gen_settings(&path, &original, MAXIMUM_SUPPORTED_WORLD_DATA_VERSION)?;
        let reopened = tokio::task::spawn_blocking({
            let server = server.clone();
            move || {
                server.create_world_with_generator(
                    "imported".into(),
                    Dimension::OVERWORLD,
                    Some(1234),
                    |generator| {
                        let noise = generator.vanilla().ok_or("missing saved noise generator")?;
                        Ok(Arc::new(WorldGenerator::Noise(noise.clone())))
                    },
                )
            }
        })
        .await??;
        assert_eq!(reopened.level.seed.0, 1234);
        assert_eq!(reopened.level_info.load().world_gen_settings.seed, 1234);
        let settings = read_world_gen_settings(&path).ok_or("missing settings")?;
        assert_eq!(settings.seed, 1234);
        assert_eq!(settings.dimensions, original.dimensions);
        let blocked_root = folder.path().join("blocked");
        write_world_gen_settings(
            &blocked_root,
            &original,
            MAXIMUM_SUPPORTED_WORLD_DATA_VERSION,
        )?;
        let blocked = blocked_root.join("dimensions/minecraft/overworld");
        std::fs::create_dir_all(&blocked)?;
        std::fs::write(blocked.join("poi"), b"not a directory")?;
        assert!(
            server
                .try_create_world_with_seed("blocked".into(), Dimension::OVERWORLD, None)
                .is_err()
        );
        assert!(
            server
                .create_world_with_generator(
                    "blocked".into(),
                    Dimension::OVERWORLD,
                    Some(1234),
                    |generator| {
                        let noise = generator.vanilla().ok_or("missing saved noise generator")?;
                        Ok(Arc::new(WorldGenerator::Noise(noise.clone())))
                    },
                )
                .is_err()
        );
        assert_eq!(
            read_world_gen_settings(&blocked_root)
                .ok_or("missing settings")?
                .seed,
            125
        );
        assert!(server.get_world_by_name("blocked").is_none());
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test]
    async fn worker_world_has_its_own_saved_seed_and_spawn()
    -> Result<(), Box<dyn std::error::Error>> {
        use pumpkin_data::dimension::Dimension;
        use pumpkin_util::math::position::BlockPos;
        use pumpkin_world::generation::generator::{CustomChunkGenerator, WorldGenerator};
        use pumpkin_world::world_info::{
            WorldInfoReader, anvil::AnvilLevelInfo, data_files::read_world_gen_settings,
        };
        use std::sync::Arc;

        struct Worker;
        impl CustomChunkGenerator for Worker {
            fn dimension(&self) -> &Dimension {
                &Dimension::THE_NETHER
            }
            fn seed(&self) -> u64 {
                1234
            }
            fn find_spawn_position(&self) -> Option<BlockPos> {
                Some(BlockPos::new(42, 80, -10))
            }
        }
        let folder = tempfile::tempdir()?;
        let server = crate::entity::ai::test_support::server(&folder).await?;
        let primary = server.level_info.load_full();
        let world = tokio::task::spawn_blocking({
            let server = server.clone();
            move || {
                server.create_world_with_generator(
                    "worker".into(),
                    Dimension::THE_NETHER,
                    Some(1234),
                    |_| Ok(Arc::new(WorldGenerator::Custom(Arc::new(Worker)))),
                )
            }
        })
        .await??;
        assert_eq!(world.get_spawn_location().0, BlockPos::new(42, 80, -10));
        assert!(Arc::ptr_eq(&primary, &server.level_info.load_full()));
        let path = folder.path().join("worker");
        assert_eq!(
            read_world_gen_settings(&path).ok_or("missing seed")?.seed,
            1234
        );
        let saved = AnvilLevelInfo.read_world_info(&path)?;
        assert_eq!((saved.spawn_x, saved.spawn_y, saved.spawn_z), (42, 80, -10));
        assert_eq!(saved.spawn_dimension, Dimension::THE_NETHER.minecraft_name);
        world
            .level_time
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .tick(false);
        let overworld = tokio::task::spawn_blocking({
            let server = server.clone();
            move || server.create_world("worker".into(), Dimension::OVERWORLD)
        })
        .await?;
        assert!(Arc::ptr_eq(&overworld.level_info, &world.level_info));
        assert_eq!(overworld.get_world_age(), 1);
        let conflict = server.create_world_with_generator(
            "worker".into(),
            Dimension::THE_END,
            Some(125),
            |_| Err("unexpected generator construction".into()),
        );
        assert_eq!(
            conflict.err().as_deref(),
            Some("cannot change the seed while another dimension is loaded")
        );
        assert_eq!(
            AnvilLevelInfo
                .read_world_info(&path)?
                .world_gen_settings
                .seed,
            1234
        );
        let mut changed = (*world.level_info.load_full()).clone();
        changed.spawn_x = 100;
        changed.game_rules.mob_griefing = false;
        world.level_info.store(Arc::new(changed));
        server.save_all_world_info()?;
        let saved = AnvilLevelInfo.read_world_info(&path)?;
        assert_eq!(saved.spawn_x, 100);
        assert_eq!(saved.time, 1);
        let mut changed = (*world.level_info.load_full()).clone();
        changed.spawn_x = 101;
        changed.spawn_dimension = Dimension::OVERWORLD.minecraft_name.to_string();
        world.level_info.store(Arc::new(changed));
        server.unload_world("worker").await?;
        let saved = AnvilLevelInfo.read_world_info(&path)?;
        assert_eq!(saved.spawn_x, 101);
        assert_eq!(saved.spawn_dimension, Dimension::OVERWORLD.minecraft_name);
        assert!(!saved.game_rules.mob_griefing);
        assert_eq!(server.level_info.load().spawn_x, primary.spawn_x);
        server.shutdown().await;
        Ok(())
    }

    #[test]
    fn aliases_resolve_to_one_folder_inside_the_world_path() {
        assert_eq!(
            world_folder(Path::new("maps/../maps/arena")),
            world_folder(Path::new("maps/arena"))
        );
        assert_eq!(
            world_folder(Path::new("./maps//arena/")),
            world_folder(Path::new("maps/arena"))
        );
        assert_eq!(
            world_folder(Path::new("../../etc")),
            world_folder(Path::new("etc"))
        );
        assert_eq!(
            world_folder(Path::new("/abs/arena")),
            world_folder(Path::new("abs/arena"))
        );
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::{
        AdvancedConfiguration, BasicConfiguration, Dimension, Server, TelemetryConfig, VanillaData,
    };
    use crate::plugin::{
        BoxFuture, EventRoHandler,
        api::events::{EventPriority, world::world_load::WorldUnloadEvent},
    };
    use pumpkin_config::chunk::{AnvilChunkConfig, ChunkConfig};
    use pumpkin_util::math::vector2::Vector2;
    use pumpkin_world::chunk::{ChunkData, io::Dirtiable};
    use std::{
        fs,
        path::Path,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
    };

    #[tokio::test]
    async fn disconnect_releases_player_and_inventory() -> Result<(), Box<dyn std::error::Error>> {
        use crate::entity::ai::test_support::{java_sound_recipient, server};

        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = server
            .worlds
            .load()
            .first()
            .cloned()
            .ok_or("missing overworld")?;
        let (player, _peer) = java_sound_recipient(&server, &world, "disconnect")?;
        player
            .screen_handler_sync_handler
            .store_player(player.clone());
        let weak = Arc::downgrade(&player);
        let client = player.client.java().ok_or("expected Java client")?;
        client.close();
        client.await_tasks().await;
        player.remove().await;
        server.remove_player(&player);
        drop(player);
        assert!(weak.upgrade().is_none());
        for world in server.worlds.load().iter() {
            world.shutdown().await?;
        }
        Ok(())
    }

    struct ReopenRegionOnUnload {
        pos: Vector2<i32>,
        ran: AtomicBool,
    }

    impl EventRoHandler<WorldUnloadEvent> for ReopenRegionOnUnload {
        fn handle<'a>(
            &'a self,
            _server: &'a Arc<Server>,
            event: &'a WorldUnloadEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                let level = &event.world.level;
                let root = &level.level_folder.root_folder;
                assert_eq!(open_regions(root), 0);
                assert!(!level.is_chunk_loaded(&self.pos));
                assert!(level.is_chunk_generated(self.pos).await);
                assert_eq!(open_regions(root), 1);
                self.ran.store(true, Ordering::Relaxed);
            })
        }
    }

    fn open_regions(world: &Path) -> usize {
        fs::read_dir("/proc/self/fd")
            .unwrap()
            .filter_map(|entry| fs::read_link(entry.ok()?.path()).ok())
            .filter(|path| {
                path.starts_with(world) && path.extension().is_some_and(|ext| ext == "mca")
            })
            .count()
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn unloading_world_closes_anvil_regions() {
        let folder = tempfile::tempdir().unwrap();
        let basic = BasicConfiguration {
            default_level_name: folder.path().to_string_lossy().into_owned(),
            ..Default::default()
        };
        let mut advanced = AdvancedConfiguration::default();
        advanced.world.chunk = ChunkConfig::Anvil(AnvilChunkConfig::default());
        let server = Server::new(
            basic,
            advanced,
            TelemetryConfig::default(),
            VanillaData::default(),
            vec![],
        )
        .await
        .unwrap();

        let pos = Vector2::new(64, 64);
        let reopen = Arc::new(ReopenRegionOnUnload {
            pos,
            ran: AtomicBool::new(false),
        });
        server
            .plugin_manager
            .register_nonblocking::<WorldUnloadEvent, _>(
                reopen.clone(),
                EventPriority::Normal,
                None,
            );

        for retain_world in [false, true] {
            let world = server.create_world("arena".to_owned(), Dimension::OVERWORLD);
            let root = world.level.level_folder.root_folder.clone();
            let chunk = ChunkData::empty_sync(pos.x, pos.y);
            chunk.mark_dirty(true);
            world.level.write_chunks(vec![(pos, chunk)]).await;

            let entities = world.level.get_entity_chunk(pos).await;
            entities.mark_dirty(true);
            world.level.write_entity_chunks(vec![(pos, entities)]).await;

            assert_eq!(open_regions(&root), 2);
            let weak = Arc::downgrade(&world);
            let retained = retain_world.then_some(world);
            server.unload_world("arena").await.unwrap();

            assert!(reopen.ran.swap(false, Ordering::Relaxed));
            assert_eq!(open_regions(&root), 0);
            drop(retained);
            assert!(weak.upgrade().is_none());
            fs::remove_dir_all(&root).unwrap();
        }
        server.shutdown().await;
    }
}

#[cfg(test)]
mod default_world_tests {
    use super::{Arc, Dimension, Ordering, Server};
    use crate::entity::ai::test_support::{java_sound_recipient, server};
    use crate::entity::player::Player;
    use crate::net::PacketHandlerResult;
    use crate::net::{
        ClientPlatform, GameProfile, PacketRateLimiter, PlayerConfig,
        java::{JavaClient, pending::PendingConnection},
    };
    use crate::world::World;
    use arc_swap::ArcSwap;
    use pumpkin_data::Block;
    use pumpkin_data::packet::CURRENT_MC_VERSION;
    use pumpkin_nbt::{compound::NbtCompound, tag::NbtTag};
    use pumpkin_protocol::ConnectionState;
    use pumpkin_util::math::vector2::Vector2;
    use pumpkin_util::math::vector3::Vector3;
    use pumpkin_util::text::TextComponent;
    use pumpkin_util::version::JavaMinecraftVersion;
    use pumpkin_world::chunk::ChunkData;
    use std::time::Duration;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn default_world(server: &Server) -> Result<Arc<World>, &'static str> {
        server.worlds.load().first().cloned().ok_or("no world")
    }

    fn map(server: &Arc<Server>) -> Arc<World> {
        let world = server.create_world("arena".into(), Dimension::OVERWORLD);
        world
            .level
            .loaded_chunks
            .insert(Vector2::new(0, 0), ChunkData::empty_sync(0, 0));
        world
    }

    /// A login as the network does it, up to the point where the join packets would start.
    #[expect(clippy::type_complexity)]
    fn log_in(
        server: &Arc<Server>,
        id: uuid::Uuid,
    ) -> Result<(Arc<Player>, Arc<World>, tokio::io::DuplexStream), Box<dyn std::error::Error>>
    {
        let (transport, peer) = tokio::io::duplex(1 << 20);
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
            id,
            name: "Joiner".into(),
            properties: ArcSwap::from_pointee(vec![]),
            profile_actions: None,
        };
        let mut client =
            JavaClient::from_pending(pending, profile.clone(), PlayerConfig::default());
        client.connection_state.store(ConnectionState::Play);
        client.start_outgoing_packet_task();
        let (player, world) = server
            .add_player(Arc::new(ClientPlatform::Java(client)), profile, None)
            .ok_or("login refused")?;
        Ok((player, world, peer))
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_new_default_world_comes_first_and_the_old_one_is_freed() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let old_name = old.get_world_name().to_string();
        let arena = map(&server);
        assert!(server.unload_world(&old_name).await.is_err());

        server.set_default_world("arena")?;

        assert!(Arc::ptr_eq(&default_world(&server)?, &arena));
        assert!(Arc::ptr_eq(
            &server.get_world_from_dimension(&Dimension::OVERWORLD),
            &arena
        ));
        assert!(Arc::ptr_eq(&server.find_respawn_dimension(), &arena));
        let freed = Arc::downgrade(&old);
        drop(old);
        server.unload_world(&old_name).await?;
        assert_eq!(server.worlds.load().len(), 1);
        assert!(freed.upgrade().is_none());
        assert!(server.unload_world("arena").await.is_err());
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_a_loaded_overworld_can_become_the_default() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let first = default_world(&server)?;
        server.create_world("hell".into(), Dimension::THE_NETHER);
        assert!(server.set_default_world("missing").is_err());
        assert!(server.set_default_world("hell").is_err());
        assert!(Arc::ptr_eq(&default_world(&server)?, &first));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_login_under_way_ends_in_a_loaded_world() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let old_name = old.get_world_name().to_string();
        let id = uuid::Uuid::new_v4();
        let (player, world, _peer) = log_in(&server, id)?;
        assert!(Arc::ptr_eq(&world, &old));
        let arena = map(&server);
        server.set_default_world("arena")?;

        // Still joining the old world: it stays, and the player is not moved mid-join.
        player
            .teleport_world(arena.clone(), Vector3::new(0.5, 80.0, 0.5), None, None)
            .await;
        assert!(Arc::ptr_eq(&player.world(), &old));
        assert!(server.unload_world(&old_name).await.is_err());

        player.finish_joining();
        player
            .teleport_world(arena.clone(), Vector3::new(0.5, 80.0, 0.5), None, None)
            .await;
        assert!(Arc::ptr_eq(&player.world(), &arena));
        server.unload_world(&old_name).await?;
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_login_between_choice_and_listing_keeps_its_world() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let old_name = old.get_world_name().to_string();
        map(&server);
        let joining = super::JoiningPlayer::new(old.clone());
        server.set_default_world("arena")?;
        assert!(server.unload_world(&old_name).await.is_err());
        drop(joining);
        server.unload_world(&old_name).await?;
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_saved_player_of_the_unloaded_world_arrives_in_the_default_one() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let old_name = old.get_world_name().to_string();
        let arena = map(&server);

        let id = uuid::Uuid::new_v4();
        let (player, world, _peer) = log_in(&server, id)?;
        player.finish_joining();
        assert!(Arc::ptr_eq(&world, &old));
        server
            .player_data_storage
            .extract_data_and_save_player(&player)?;
        assert_eq!(
            server
                .player_data_storage
                .load_data(&id)?
                .and_then(|data| data.get_string("Dimension").map(str::to_string)),
            Some(Dimension::OVERWORLD.minecraft_name.to_string())
        );
        old.remove_player(&player, true).await;
        server.remove_player(&player);
        drop(player);

        server.set_default_world("arena")?;
        server.unload_world(&old_name).await?;

        let (player, world, _peer) = log_in(&server, id)?;
        assert!(player.has_played_before.load(Ordering::Relaxed));
        assert!(Arc::ptr_eq(&world, &arena));
        assert!(Arc::ptr_eq(&player.world(), &arena));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_death_in_the_former_default_respawns_in_the_new_one() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let arena = map(&server);
        let (player, _peer) = java_sound_recipient(&server, &old, "Dead")?;
        server.set_default_world("arena")?;

        old.respawn_player(&player, false).await;

        assert!(Arc::ptr_eq(&player.world(), &arena));
        assert!(old.players.load().is_empty());
        assert_eq!(arena.players.load().len(), 1);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_death_in_a_side_world_still_respawns_there() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let arena = map(&server);
        let (player, _peer) = java_sound_recipient(&server, &arena, "Arena")?;

        arena.respawn_player(&player, false).await;

        assert!(Arc::ptr_eq(&player.world(), &arena));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_death_in_the_new_default_respawns_in_it() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let old_name = old.get_world_name().to_string();
        let arena = map(&server);
        server.set_default_world("arena")?;
        server.unload_world(&old_name).await?;
        let (player, _peer) = java_sound_recipient(&server, &arena, "Home")?;

        arena.respawn_player(&player, false).await;

        assert!(Arc::ptr_eq(&player.world(), &arena));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_void_world_keeps_its_own_settings_and_otherwise_generates_only_air() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let solid = |world: Arc<World>| async move {
            world
                .level
                .get_or_fetch_chunk(Vector2::new(30, 30), |chunk| {
                    chunk
                        .section
                        .block_sections
                        .read()
                        .unwrap()
                        .iter()
                        .flat_map(|section| section.iter())
                        .filter(|state| *state != Block::AIR.default_state.id)
                        .count()
                })
                .await
        };
        let empty = server.try_create_void_world("bare".into())?;
        assert_eq!(solid(empty).await, 0);

        // Asked for explicitly: a map whose settings generate the usual terrain keeps them.
        let normal = server.create_world("normal".into(), Dimension::OVERWORLD);
        assert!(solid(normal.clone()).await > 0);
        let settings = pumpkin_world::world_info::data_files::read_world_gen_settings(
            &normal.level.level_folder.root_folder,
        );
        if settings.is_some() {
            let kept = server.try_create_void_world("normal".into())?;
            assert!(Arc::ptr_eq(&kept, &normal));
        }
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_default_world_asked_by_its_name_is_not_loaded_twice() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let first = server.worlds.load()[0].clone();
        let name = first.get_world_name().to_string();

        assert!(Arc::ptr_eq(
            &server.try_create_void_world(name.clone())?,
            &first
        ));
        assert!(Arc::ptr_eq(
            &server.create_world(name, Dimension::OVERWORLD),
            &first
        ));
        assert_eq!(server.worlds.load().len(), 1);
        server.shutdown().await;
        Ok(())
    }

    use crate::plugin::api::events::player::{
        player_change_world::PlayerChangeWorldEvent, player_login::PlayerLoginEvent,
    };
    use crate::plugin::{BoxFuture, Cancellable, EventPriority, EventRwHandler};
    use pumpkin_world::world_info::{WorldInfoWriter, anvil::AnvilLevelInfo};

    /// Unloads the arena while a transfer towards it is running its events.
    struct UnloadArena;
    impl EventRwHandler<PlayerChangeWorldEvent> for UnloadArena {
        fn handle<'a>(
            &'a self,
            server: &'a Arc<Server>,
            _event: &'a mut PlayerChangeWorldEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                let _ = server.unload_world("arena").await;
            })
        }
    }

    /// Disconnects the player while their transfer is running its events.
    struct Disconnect;
    impl EventRwHandler<PlayerChangeWorldEvent> for Disconnect {
        fn handle<'a>(
            &'a self,
            server: &'a Arc<Server>,
            event: &'a mut PlayerChangeWorldEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                if let ClientPlatform::Java(client) = event.player.client.as_ref() {
                    client.close();
                }
                event.player.remove().await;
                server.remove_player(&event.player);
            })
        }
    }

    /// Refuses a login while keeping the refused player alive.
    struct Refuse(std::sync::Mutex<Vec<Arc<Player>>>);
    impl EventRwHandler<PlayerLoginEvent> for Refuse {
        fn handle<'a>(
            &'a self,
            _server: &'a Arc<Server>,
            event: &'a mut PlayerLoginEvent,
        ) -> BoxFuture<'a, ()> {
            Box::pin(async move {
                self.0
                    .lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .push(event.player.clone());
                event.set_cancelled(true);
            })
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_transfer_into_a_world_unloaded_by_its_events_is_refused() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let old = default_world(&server)?;
        let (player, _world, _peer) = log_in(&server, uuid::Uuid::new_v4())?;
        player.finish_joining();
        let arena = map(&server);
        server
            .plugin_manager
            .register_blocking(Arc::new(UnloadArena), EventPriority::Normal, None);

        player
            .teleport_world(arena.clone(), Vector3::new(0.5, 80.0, 0.5), None, None)
            .await;

        assert!(server.get_world_by_name("arena").is_none());
        assert!(Arc::ptr_eq(&player.world(), &old));
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_disconnect_in_the_middle_of_an_arrival_releases_the_world() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let (player, _world, _peer) = log_in(&server, uuid::Uuid::new_v4())?;
        player.finish_joining();
        let arena = map(&server);
        server
            .plugin_manager
            .register_blocking(Arc::new(Disconnect), EventPriority::Normal, None);

        player
            .teleport_world(arena.clone(), Vector3::new(0.5, 80.0, 0.5), None, None)
            .await;

        assert_eq!(arena.joining.load(Ordering::Acquire), 0);
        assert!(arena.players.load().is_empty());
        server.unload_world("arena").await?;
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_world_being_unloaded_is_not_unloaded_twice() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let arena = map(&server);
        arena.unloading.store(true, Ordering::Relaxed);
        assert!(server.unload_world("arena").await.is_err());
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_refused_login_releases_its_world_at_once() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let world = default_world(&server)?;
        let refused = Arc::new(Refuse(std::sync::Mutex::new(Vec::new())));
        server
            .plugin_manager
            .register_blocking(refused.clone(), EventPriority::Normal, None);

        assert!(log_in(&server, uuid::Uuid::new_v4()).is_err());

        assert_eq!(world.joining.load(Ordering::Acquire), 0);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_void_world_keeps_the_seed_of_its_level_dat() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let dated = server.basic_config.get_world_path().join("dated");
        std::fs::create_dir_all(&dated)?;
        let data =
            pumpkin_world::world_info::LevelData::default(pumpkin_util::world_seed::Seed(42));
        AnvilLevelInfo.write_world_info(&data, &dated)?;
        std::fs::remove_dir_all(dated.join("data"))?;

        let world = server.try_create_void_world("dated".into())?;

        assert_eq!(world.level.seed.0, 42);
        server.shutdown().await;
        Ok(())
    }

    /// A login about to be accepted. `true` once it is let through, on to the choice of its
    /// world.
    fn logging_in(
        server: &Arc<Server>,
        state: ConnectionState,
        version: JavaMinecraftVersion,
    ) -> Result<(tokio::task::JoinHandle<bool>, tokio::io::DuplexStream), Box<dyn std::error::Error>>
    {
        let (transport, peer) = tokio::io::duplex(1 << 20);
        let (read, write) = tokio::io::split(transport);
        let mut pending = PendingConnection::from_transport(
            Box::new(read),
            Box::new(write),
            "127.0.0.1:25565".parse()?,
            0,
            PacketRateLimiter::new(false, 0.0, 0.0),
            Arc::downgrade(server),
        );
        let profile = GameProfile {
            id: uuid::Uuid::new_v4(),
            name: "Waiting".into(),
            properties: ArcSwap::from_pointee(vec![]),
            profile_actions: None,
        };
        pending.gameprofile = Some(profile.clone());
        pending.connection_state.store(state);
        pending.version.store(version);
        let server = server.clone();
        let join = tokio::spawn(async move {
            !matches!(
                pending.finish_login(&server, &profile).await,
                Some(PacketHandlerResult::Stop)
            )
        });
        Ok((join, peer))
    }

    fn modern(
        server: &Arc<Server>,
    ) -> Result<(tokio::task::JoinHandle<bool>, tokio::io::DuplexStream), Box<dyn std::error::Error>>
    {
        logging_in(server, ConnectionState::Login, CURRENT_MC_VERSION)
    }

    /// Nothing has reached the client: it has not been told its login succeeded.
    async fn silent(peer: &mut tokio::io::DuplexStream) -> bool {
        tokio::time::timeout(
            Duration::from_millis(100),
            tokio::io::AsyncReadExt::read_u8(peer),
        )
        .await
        .is_err()
    }

    async fn still_waiting(join: &tokio::task::JoinHandle<bool>) -> bool {
        tokio::time::sleep(Duration::from_millis(300)).await;
        !join.is_finished()
    }

    async fn outcome(
        join: tokio::task::JoinHandle<bool>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        Ok(tokio::time::timeout(Duration::from_secs(5), join).await??)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn held_logins_go_on_once_the_default_world_is_chosen() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        server.hold_logins(Duration::from_secs(60), TextComponent::text("no map"));
        let (first, mut first_peer) = modern(&server)?;
        let (second, _second_peer) = modern(&server)?;
        assert!(still_waiting(&first).await);
        assert!(silent(&mut first_peer).await);
        map(&server);
        assert!(still_waiting(&second).await);

        server.set_default_world("arena")?;

        assert!(outcome(first).await?);
        assert!(outcome(second).await?);
        let (late, _late_peer) = modern(&server)?;
        assert!(outcome(late).await?);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn choosing_the_current_default_world_releases_the_held_logins() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        let name = default_world(&server)?.get_world_name().to_string();
        server.hold_logins(Duration::from_secs(60), TextComponent::text("no map"));
        let (join, _peer) = modern(&server)?;
        assert!(still_waiting(&join).await);

        server.set_default_world(&name)?;

        assert!(outcome(join).await?);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_login_held_too_long_is_refused_with_the_message() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        server.hold_logins(
            Duration::from_millis(500),
            TextComponent::text("the map is late"),
        );
        // A transferred client is in the login state too.
        for state in [ConnectionState::Login, ConnectionState::Transfer] {
            let (join, mut peer) = logging_in(&server, state, CURRENT_MC_VERSION)?;

            assert!(!outcome(join).await?);

            let mut sent = Vec::new();
            tokio::time::timeout(
                Duration::from_secs(5),
                tokio::io::AsyncReadExt::read_to_end(&mut peer, &mut sent),
            )
            .await??;
            // The login disconnect, packet 0 after the frame length: a proxy keeps the
            // player where they are.
            assert_eq!(sent.get(1), Some(&0));
            assert!(sent.windows(15).any(|bytes| bytes == b"the map is late"));
        }
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_old_client_is_held_before_its_login_succeeds() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        server.hold_logins(Duration::from_secs(60), TextComponent::text("no map"));
        let (join, mut peer) = logging_in(
            &server,
            ConnectionState::Login,
            JavaMinecraftVersion::V_1_20,
        )?;
        assert!(still_waiting(&join).await);
        assert!(silent(&mut peer).await);
        map(&server);

        server.set_default_world("arena")?;

        assert!(outcome(join).await?);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_held_login_that_leaves_ends_at_once() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        server.hold_logins(Duration::from_secs(60), TextComponent::text("no map"));
        let (join, peer) = modern(&server)?;
        assert!(still_waiting(&join).await);

        drop(peer);

        assert!(!outcome(join).await?);
        assert_eq!(default_world(&server)?.joining.load(Ordering::Acquire), 0);
        server.shutdown().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_world_is_known_by_its_folder() -> TestResult {
        let folder = tempfile::tempdir()?;
        let server = server(&folder).await?;
        assert!(!server.world_exists("missing"));
        assert!(!server.world_exists("../outside"));
        std::fs::create_dir_all(server.basic_config.get_world_path().join("present"))?;
        assert!(server.world_exists("present"));
        map(&server);
        assert!(server.world_exists("arena"));
        assert!(
            !server
                .basic_config
                .get_world_path()
                .join("missing")
                .exists()
        );
        server.shutdown().await;
        Ok(())
    }

    /// The template of the Gaspezia images: settings for a flat world of air, no level.dat.
    fn write_void_settings(folder: &std::path::Path) -> TestResult {
        let mut layer = NbtCompound::new();
        layer.put_string("block", "minecraft:air".to_string());
        layer.put_int("height", 1);
        let mut settings = NbtCompound::new();
        settings.put_string("biome", "minecraft:the_void".to_string());
        settings.put_list("layers", vec![NbtTag::Compound(layer)]);
        let mut generator = NbtCompound::new();
        generator.put_string("type", "minecraft:flat".to_string());
        generator.put_compound("settings", settings);
        let mut overworld = NbtCompound::new();
        overworld.put_string("type", "minecraft:overworld".to_string());
        overworld.put_compound("generator", generator);
        let mut dimensions = NbtCompound::new();
        dimensions.put_compound("minecraft:overworld", overworld);
        let mut data = NbtCompound::new();
        data.put_int("DataVersion", 5023);
        data.put_long("seed", 0);
        data.put_compound("dimensions", dimensions);
        let mut root = NbtCompound::new();
        root.put_compound("data", data);
        let dir = folder.join("data").join("minecraft");
        std::fs::create_dir_all(&dir)?;
        pumpkin_nbt::nbt_compress::write_gzip_compound_tag(
            root,
            std::fs::File::create(dir.join("world_gen_settings.dat"))?,
        )?;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_void_template_without_level_dat_generates_only_air() -> TestResult {
        let folder = tempfile::tempdir()?;
        write_void_settings(folder.path())?;

        // The second start reads what the first one wrote.
        for start in 0..2 {
            let server = server(&folder).await?;
            let world = default_world(&server)?;
            let pos = Vector2::new(40 + start, -7);
            let solid = world
                .level
                .get_or_fetch_chunk(pos, |chunk| {
                    chunk
                        .section
                        .block_sections
                        .read()
                        .unwrap()
                        .iter()
                        .flat_map(|section| section.iter())
                        .filter(|state| *state != Block::AIR.default_state.id)
                        .count()
                })
                .await;
            assert_eq!(solid, 0, "start {start}");
            assert!(folder.path().join("level.dat").is_file());
            server.shutdown().await;
        }
        Ok(())
    }
}
