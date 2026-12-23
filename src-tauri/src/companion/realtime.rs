//! The Socket.IO side: `state-update` on `/api/v1/realtime`, as YTMDesktop emits it.
//!
//! The app only says that something moved. This reads the state again, compares it with what the
//! clients were last sent and tells them when it differs, so an event too many costs nothing.

use std::sync::Arc;
use std::time::Duration;

use socketioxide::extract::SocketRef;
use socketioxide::SocketIo;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::time::{sleep, sleep_until, Instant};

use super::model::{transform, Playlist, State};
use super::server::Shared;

pub const NAMESPACE: &str = "/api/v1/realtime";

/// The position alone goes out once a second; everything else at once.
const POSITION_EVERY: Duration = Duration::from_secs(1);
/// Farther than this from where playback should be is a seek, and doesn't wait.
const JUMP: f64 = 1.5;
/// A track change is several events in a row. Reading the state after the last one sends one
/// update instead of five.
const SETTLE: Duration = Duration::from_millis(30);
/// Some events leave just before the value they announce is written (`playback-state` in
/// `spawn_event_pump`), so the state is read once more a little later.
const RECHECK: Duration = Duration::from_millis(400);

#[derive(Clone, Debug)]
pub enum Change {
    /// The track, the queue, a setting or the rating.
    State,
    /// Seconds.
    Position(f64),
    PlaylistCreated(Playlist),
    PlaylistDeleted(String),
}

/// A client passed the token check. It joins the room of its grant, which is how revoking the
/// grant finds it, and gets the state without waiting for the next change.
pub async fn connected(s: SocketRef, token: &str, shared: &Shared) {
    let Some(grant) = shared.auth.check(token) else {
        let _ = s.disconnect();
        return;
    };
    s.join(grant.clone());
    let _ = s.emit("state-update", &transform(&shared.host.snapshot().await));
    // Revoked between the check and the join: the room was still empty then.
    if !shared.auth.is_granted(&grant) {
        let _ = s.disconnect();
    }
}

/// Runs for as long as the server does.
pub async fn broadcast(shared: Arc<Shared>, io: SocketIo, mut changes: UnboundedReceiver<Change>) {
    let mut sent: Option<State> = None;
    let mut sent_at = Instant::now();
    let mut position = None;
    let mut recheck = None;
    loop {
        let flush = position.map(|_| sent_at + POSITION_EVERY);
        let mut rechecking = false;
        let first = tokio::select! {
            change = changes.recv() => match change {
                Some(change) => Some(change),
                None => return,
            },
            _ = sleep_until(flush.unwrap_or_else(Instant::now)), if flush.is_some() => None,
            _ = sleep_until(recheck.unwrap_or_else(Instant::now)), if recheck.is_some() => {
                (recheck, rechecking) = (None, true);
                Some(Change::State)
            }
        };

        let mut moved = false;
        let mut next = first;
        if matches!(next, Some(Change::State)) {
            sleep(SETTLE).await;
        }
        while let Some(change) = next {
            match change {
                Change::State => moved = true,
                Change::Position(p) => position = Some(p),
                Change::PlaylistCreated(p) => emit(&io, "playlist-created", &p).await,
                Change::PlaylistDeleted(id) => emit(&io, "playlist-deleted", &id).await,
            }
            next = changes.try_recv().ok();
        }

        if listeners(&io) == 0 {
            // Nobody to tell. The next client gets the state as it connects.
            (sent, position, recheck) = (None, None, None);
            continue;
        }

        let now = Instant::now();
        let elapsed = now.duration_since(sent_at);
        if moved || (sent.is_none() && position.is_some()) {
            let state = transform(&shared.host.snapshot().await);
            position = None;
            let new = match &sent {
                None => true,
                Some(old) => {
                    let mut old = old.clone();
                    let from = old.player.video_progress;
                    old.player.video_progress = state.player.video_progress;
                    old != state || due(from, state.player.video_progress, elapsed)
                }
            };
            if new {
                emit(&io, "state-update", &state).await;
                (sent, sent_at) = (Some(state), now);
            }
            if !rechecking {
                recheck = Some(now + RECHECK);
            }
        } else if let (Some(state), Some(p)) = (sent.as_mut(), position) {
            if due(state.player.video_progress, p, elapsed) {
                state.player.video_progress = p.max(0.0);
                emit(&io, "state-update", state).await;
                (sent_at, position) = (now, None);
            } else if elapsed >= POSITION_EVERY {
                position = None; // where it already was
            }
        }
    }
}

/// Whether a position is worth an update: a second went by, or it is not where playing on would
/// have led.
fn due(from: f64, to: f64, elapsed: Duration) -> bool {
    from != to
        && (elapsed >= POSITION_EVERY
            || to < from - 0.5
            || to > from + elapsed.as_secs_f64() + JUMP)
}

fn listeners(io: &SocketIo) -> usize {
    io.of(NAMESPACE).map_or(0, |ns| ns.sockets().len())
}

async fn emit(io: &SocketIo, event: &str, data: &(impl serde::Serialize + ?Sized)) {
    if let Some(ns) = io.of(NAMESPACE) {
        // Fails for a client that stopped reading; the others got it.
        let _ = ns.emit(event, data).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_wait_a_second_unless_they_jump() {
        let ms = Duration::from_millis;
        assert!(!due(10.0, 10.25, ms(250)));
        assert!(due(10.0, 11.0, ms(1000)));
        assert!(due(10.0, 60.0, ms(100)), "a seek forward");
        assert!(due(10.0, 2.0, ms(100)), "a seek back");
        assert!(!due(10.0, 10.0, ms(5000)), "paused");
    }
}
