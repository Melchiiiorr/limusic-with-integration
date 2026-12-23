//! Integrations: a local server other programs drive Limusic with, compatible with YouTube Music
//! Desktop App's companion API v1 (<https://github.com/ytmdesktop/ytmdesktop>, GPL-3.0). Whatever
//! already talks to YTMDesktop, Macro Deck for one, talks to Limusic without knowing.
//!
//! Off by default, on `127.0.0.1:9863` only. Every app needs the user's approval once.
//!
//! - [`model`]: the player state in YTMDesktop's shape.
//! - [`command`]: reading and checking the commands.
//! - [`player`]: carrying them out with the functions the UI uses.
//! - [`auth`], [`limits`]: codes, tokens, request limits.
//! - [`server`], [`realtime`]: HTTP and Socket.IO.
//!
//! The rest of the app knows three things about it: `init` in lib.rs, its commands there, and the
//! [`notify`] calls in commands.rs for the changes no event announces.

mod auth;
mod command;
mod error;
mod limits;
mod model;
mod player;
mod realtime;
mod server;
#[cfg(test)]
mod tests;

use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Listener, Manager};
use tokio::sync::mpsc::UnboundedSender;

use crate::db::Db;
use crate::state::AppState;
use auth::{Auth, Authorized, Request};
use model::{public_playlist_id, Playlist};
pub use realtime::Change;
use server::{Server, StartError};

/// YTMDesktop's port: clients have it built in.
const PORT: u16 = 9863;
const ENABLED_KEY: &str = "companion_enabled";

/// [`PORT`], or in a debug build `LIMUSIC_COMPANION_PORT`: to try the app while YTMDesktop runs.
fn port() -> u16 {
    let other = cfg!(debug_assertions).then(|| std::env::var("LIMUSIC_COMPANION_PORT").ok());
    other.flatten().and_then(|p| p.parse().ok()).unwrap_or(PORT)
}

/// The windows' events after which the state may read differently.
const EVENTS: [&str; 8] = [
    "now-playing",
    "rating",
    "queue-changed",
    "queue-index",
    "queue-appended",
    "playback-state",
    "duration",
    "volume",
];

pub struct Companion {
    app: AppHandle,
    db: Arc<Db>,
    auth: Arc<Auth>,
    server: tokio::sync::Mutex<Option<Server>>,
    /// The running server's inbox. Its own lock, held for a push: events come from the player's
    /// thread, some with the queue locked.
    feed: Mutex<Option<UnboundedSender<Change>>>,
    /// Why the server isn't running while the switch is on.
    error: Mutex<Option<String>>,
}

/// What the Integrations tab and the approval prompt draw.
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    running: bool,
    port: u16,
    /// `port_in_use`, or the system's own words.
    error: Option<String>,
    /// Seconds before "allow new apps" goes off by itself, `None` when it is off.
    allow_new_secs: Option<u64>,
    apps: Vec<Authorized>,
    requests: Vec<Request>,
}

pub fn init(app: &AppHandle) {
    let db = app.state::<Arc<AppState>>().db.clone();
    let companion = Arc::new(Companion {
        app: app.clone(),
        auth: Arc::new(Auth::new(db.clone())),
        db,
        server: Default::default(),
        feed: Default::default(),
        error: Default::default(),
    });
    app.manage(companion.clone());

    for event in EVENTS {
        let companion = companion.clone();
        app.listen_any(event, move |_| companion.push(Change::State));
    }
    let ticks = companion.clone();
    app.listen_any("position", move |event| {
        let payload = serde_json::from_str::<serde_json::Value>(event.payload());
        if let Some(p) = payload.ok().and_then(|v| v["position"].as_f64()) {
            ticks.push(Change::Position(p));
        }
    });

    if companion.enabled() {
        tauri::async_runtime::spawn(async move { companion.start().await });
    }
}

/// Say that something moved that none of [`EVENTS`] covers.
pub fn notify(app: &AppHandle, change: Change) {
    if let Some(companion) = app.try_state::<Arc<Companion>>() {
        companion.push(change);
    }
}

pub fn playlist_created(app: &AppHandle, id: &str, title: &str) {
    let playlist = Playlist { id: public_playlist_id(id), title: title.to_owned() };
    notify(app, Change::PlaylistCreated(playlist));
}

pub fn playlist_deleted(app: &AppHandle, id: &str) {
    notify(app, Change::PlaylistDeleted(public_playlist_id(id)));
}

fn emit_status(app: &AppHandle) {
    if let Some(companion) = app.try_state::<Arc<Companion>>() {
        let _ = app.emit("companion-status", companion.status());
    }
}

impl Companion {
    fn push(&self, change: Change) {
        if let Some(feed) = &*self.feed.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = feed.send(change);
        }
    }

    fn enabled(&self) -> bool {
        self.db.get_setting(ENABLED_KEY).as_deref() == Some("true")
    }

    fn status(&self) -> Status {
        let running = self.feed.lock().unwrap_or_else(|e| e.into_inner()).is_some();
        Status {
            enabled: self.enabled(),
            running,
            port: port(),
            error: self.error.lock().unwrap_or_else(|e| e.into_inner()).clone(),
            allow_new_secs: self.auth.open_for(Instant::now()).map(|d| d.as_secs().max(1)),
            apps: self.auth.apps(),
            requests: self.auth.pending(),
        }
    }

    async fn start(&self) {
        let mut server = self.server.lock().await;
        // The switch may have moved again while this waited.
        if server.is_some() || !self.enabled() {
            return;
        }
        let host = Arc::new(player::Limusic(self.app.clone()));
        let error = match server::start(port(), self.auth.clone(), host).await {
            Ok(started) => {
                tracing::info!(addr = %started.addr, "companion server listening");
                *self.feed.lock().unwrap_or_else(|e| e.into_inner()) = Some(started.feed.clone());
                *server = Some(started);
                None
            }
            Err(StartError::PortInUse) => Some("port_in_use".to_owned()),
            Err(StartError::Io(e)) => Some(e.to_string()),
        };
        if let Some(error) = &error {
            tracing::warn!(error, port = port(), "companion server did not start");
        }
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = error;
        emit_status(&self.app);
    }

    async fn stop(&self) {
        let mut server = self.server.lock().await;
        if self.enabled() {
            return;
        }
        self.auth.set_open(false, Instant::now());
        self.auth.deny_all();
        *self.feed.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self.error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(server) = server.take() {
            server.stop().await;
        }
        emit_status(&self.app);
    }
}

type Companions<'a> = tauri::State<'a, Arc<Companion>>;

#[tauri::command]
pub async fn companion_status(companion: Companions<'_>) -> Result<Status, String> {
    Ok(companion.status())
}

/// The switch. Turning it on again while it is on is the retry after a taken port.
#[tauri::command]
pub async fn companion_set_enabled(
    companion: Companions<'_>,
    enabled: bool,
) -> Result<Status, String> {
    let value = if enabled { "true" } else { "false" };
    companion.db.try_set_setting(ENABLED_KEY, value).map_err(|e| e.to_string())?;
    if enabled {
        companion.start().await;
    } else {
        companion.stop().await;
    }
    Ok(companion.status())
}

/// "Allow new apps". Off again by itself after five minutes or one approval.
#[tauri::command]
pub async fn companion_allow_new(companion: Companions<'_>, allow: bool) -> Result<Status, String> {
    let now = Instant::now();
    companion.auth.set_open(allow && companion.enabled(), now);
    if let Some(left) = companion.auth.open_for(now) {
        let app = companion.app.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(left).await;
            emit_status(&app);
        });
    }
    emit_status(&companion.app);
    Ok(companion.status())
}

/// The user's answer to an app's request. False when it had already given up.
#[tauri::command]
pub async fn companion_answer(
    companion: Companions<'_>,
    id: String,
    allow: bool,
) -> Result<bool, String> {
    Ok(companion.auth.answer(&id, allow))
}

#[tauri::command]
pub async fn companion_revoke(companion: Companions<'_>, id: String) -> Result<Status, String> {
    companion.auth.revoke(&id)?;
    if let Some(server) = &*companion.server.lock().await {
        server.disconnect(&id).await;
    }
    emit_status(&companion.app);
    Ok(companion.status())
}
