//! Request limits, per route and per client: YTMDesktop's own numbers (fixed windows, as
//! `@fastify/rate-limit` counts them), so a client tuned for it never hits a stricter wall here.

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Route {
    RequestCode,
    RequestToken,
    Playlists,
    State,
    Command,
}

impl Route {
    fn limit(self) -> (u32, Duration) {
        match self {
            Self::RequestCode | Self::RequestToken => (5, Duration::from_secs(60)),
            Self::Playlists => (1, Duration::from_secs(30)),
            Self::State => (1, Duration::from_secs(5)),
            Self::Command => (2, Duration::from_secs(1)),
        }
    }
}

#[derive(Default)]
pub struct Limits(Mutex<HashMap<(Route, String), (Instant, u32)>>);

impl Limits {
    /// Count one request. `Err` is how long to wait before the next one is taken.
    pub fn take(&self, route: Route, client: &str, now: Instant) -> Result<(), Duration> {
        let (max, window) = route.limit();
        let mut seen = self.0.lock().unwrap_or_else(|e| e.into_inner());
        // Rows of clients that went quiet: there are only ever a handful of keys.
        seen.retain(|(route, _), (start, _)| now.duration_since(*start) < route.limit().1);
        let (start, count) = seen.entry((route, client.to_owned())).or_insert((now, 0));
        if *count >= max {
            return Err(window.saturating_sub(now.duration_since(*start)));
        }
        *count += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_ytmdesktops() {
        for (route, max, secs) in [
            (Route::RequestCode, 5, 60),
            (Route::RequestToken, 5, 60),
            (Route::Playlists, 1, 30),
            (Route::State, 1, 5),
            (Route::Command, 2, 1),
        ] {
            let limits = Limits::default();
            let t0 = Instant::now();
            for _ in 0..max {
                assert_eq!(limits.take(route, "a", t0), Ok(()));
            }
            let window = Duration::from_secs(secs);
            assert_eq!(limits.take(route, "a", t0), Err(window), "{route:?}");
            assert_eq!(limits.take(route, "b", t0), Ok(()), "clients don't share a count");
            assert_eq!(limits.take(route, "a", t0 + window), Ok(()), "a new window");
        }
    }
}
