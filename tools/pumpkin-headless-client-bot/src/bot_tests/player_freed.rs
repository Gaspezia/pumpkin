use std::{
    sync::{Arc, Weak},
    time::Duration,
};

use pumpkin_core::{entity::player::Player, server::Server};

use crate::bot::{HeadlessBot, MAX_POLL_TICKS};

const BOT_NAME: &str = "FreedBot";

/// Once a Java connection ends, nothing keeps its `Player` alive. The client holds the player
/// since `Server::add_player`, so the disconnect path must break that `Arc` cycle; otherwise
/// every player who ever joined stays in memory (about 1 MiB each, mostly advancement progress).
pub async fn run_player_freed_test(
    server: &Arc<Server>,
    addr: std::net::SocketAddr,
    summary_lines: &mut Vec<String>,
) -> Result<(), String> {
    let bot = HeadlessBot::connect_and_join(addr, BOT_NAME).await?;

    let mut weak: Option<Weak<Player>> = None;
    for _ in 0..MAX_POLL_TICKS {
        server.tick();
        tokio::time::sleep(Duration::from_millis(5)).await;
        if let Some(player) = server.get_player_by_name(BOT_NAME) {
            weak = Some(Arc::downgrade(&player));
            break;
        }
    }
    let Some(weak) = weak else {
        return Err(format!("Could not find '{BOT_NAME}' on the server"));
    };

    // Closes the socket: the server ends the connection and runs its leave path.
    drop(bot);

    for _ in 0..MAX_POLL_TICKS {
        server.tick();
        tokio::time::sleep(Duration::from_millis(10)).await;
        if weak.strong_count() == 0 {
            summary_lines.push("[PASS] bot:player_freed_after_disconnect".to_string());
            return Ok(());
        }
    }
    Err(format!(
        "player_freed: '{BOT_NAME}' is still referenced {} time(s) after its connection ended",
        weak.strong_count()
    ))
}
