//! The commands, carried out by the functions the UI and the hotkeys already use.

use std::future::Future;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

use futures_util::future::BoxFuture;
use innertube::{Rating, SongItem};
use tauri::{AppHandle, Emitter, Manager};

use super::command::{Command, Target};
use super::error::ApiError;
use super::model::{browse_id, public_playlist_id, Playlist, Snapshot};
use super::server::Host;
use crate::commands;
use crate::hotkeys::{change_volume, LAST_NONZERO_VOLUME};
use crate::state::{AppState, RepeatMode, Shuffle};

/// One press, YTMDesktop's.
const VOLUME_STEP: i64 = 10;
/// What a command that asks YouTube something is given to answer.
const YOUTUBE_TIMEOUT: Duration = Duration::from_secs(15);

pub struct Limusic(pub AppHandle);

impl Limusic {
    fn state(&self) -> Arc<AppState> {
        self.0.state::<Arc<AppState>>().inner().clone()
    }

    async fn song(&self, video_id: String) -> Result<SongItem, ApiError> {
        youtube(commands::song(self.0.state(), video_id)).await
    }

    /// A playlist's or a radio's tracks, its name, and the token of the pages after these.
    async fn playlist(
        &self,
        id: &str,
        video: Option<&str>,
    ) -> Result<(Vec<SongItem>, Option<String>, Option<String>), ApiError> {
        // A radio (`RDAMVM…`) is not a page, only something to play.
        if id.starts_with("RD") {
            let state = self.state();
            let next = async {
                let client = state.clients.get(innertube::METADATA_CLIENT);
                let client = client.ok_or_else(|| "metadata client missing".to_owned())?;
                state.it.next(client, video, Some(id)).await.map_err(|e| e.to_string())
            };
            return Ok((youtube(next).await?.items, None, None));
        }
        let page = commands::get_playlist(self.0.state(), browse_id(id), None, None);
        let page = youtube(page).await?;
        Ok((page.items, page.title, page.continuation))
    }

    async fn change_video(&self, target: Target) -> Result<(), ApiError> {
        let state = self.state();
        let (video, playlist) = match target {
            Target::Video(video) => {
                let song = self.song(video).await?;
                detach(async move { state.play_song(song).await });
                return Ok(());
            }
            Target::Playlist(playlist) => (None, playlist),
            Target::VideoInPlaylist(video, playlist) => (Some(video), playlist),
        };
        let (mut items, name, continuation) = self.playlist(&playlist, video.as_deref()).await?;
        let mut start = None;
        if let Some(video) = video {
            start = items.iter().position(|i| i.video_id == video);
            if start.is_none() {
                // On a later page of the playlist, or not in it at all: it still plays first.
                items.insert(0, self.song(video).await?);
                start = Some(0);
            }
        }
        if items.is_empty() {
            return Err(ApiError::command_failed("This playlist has nothing to play."));
        }
        let source = (!playlist.starts_with("RD")).then(|| browse_id(&playlist));
        detach(async move {
            state.play_tracks(items, start, source, name, false, continuation, None).await
        });
        Ok(())
    }

    async fn queue_add(&self, target: Target, index: usize) -> Result<(), ApiError> {
        let state = self.state();
        let shown = self.snapshot().await;
        let last = index >= shown.items.len();
        let next = index == shown.current + 1;
        match target {
            Target::Playlist(id) => {
                let (items, name, continuation) = self.playlist(&id, None).await?;
                if items.is_empty() {
                    return Err(ApiError::command_failed("This playlist has nothing to add."));
                }
                if last {
                    state.add_to_queue(items, name, continuation).await;
                } else if next {
                    state.play_next(items, name).await;
                } else {
                    return Err(ApiError::command_failed(
                        "Limusic adds a playlist right after the current track or at the end.",
                    ));
                }
            }
            Target::Video(id) | Target::VideoInPlaylist(id, _) => {
                let song = self.song(id.clone()).await?;
                if last {
                    state.add_to_queue(vec![song], None, None).await;
                    return Ok(());
                }
                state.play_next(vec![song], None).await;
                // Behind the earlier "Play next" tracks, from where it goes to the row asked for.
                // Not in a room or on another device: the row isn't there until they answer.
                if !state.showing_remote() && !state.lt.is_guest().await {
                    let now = self.snapshot().await;
                    let from = (now.current + 1..now.items.len())
                        .find(|&i| now.items[i].queued && now.items[i].video_id == id);
                    if let Some(from) = from {
                        state.move_in_queue(from, index.min(now.items.len() - 1)).await;
                    }
                }
            }
        }
        Ok(())
    }

    /// The thumbs. `wanted` is the button: pressing the one that is on turns it off.
    async fn rate(&self, wanted: Rating) -> Result<(), ApiError> {
        // One at a time: two quick presses are a like and then an unlike, not two likes.
        static LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
        let state = self.state();
        let pressed = state.shown_item().await;
        let _guard = LOCK.lock().await;
        let mut song =
            pressed.ok_or_else(|| ApiError::command_failed("Nothing is playing in Limusic."))?;
        // The rating as the press before this one left it, unless the track changed since.
        if let Some(now) = state.shown_item().await.filter(|now| now.video_id == song.video_id) {
            song = now;
        }
        if crate::local::is_local_song(&song.video_id) {
            return Err(ApiError::command_failed("A local file can't be rated."));
        }
        if !state.it.is_logged_in() {
            return Err(ApiError::command_failed("Sign in to Limusic to rate tracks."));
        }
        if wanted == Rating::Like {
            // The hotkey's own, which also moves the track in and out of Liked Music on screen.
            youtube(crate::hotkeys::toggle_liked_music(&self.0, &state, &song)).await?;
            return Ok(());
        }
        let rating = if song.rating == Some(wanted) { Rating::Indifferent } else { wanted };
        youtube(commands::write_rating(&state, &song.video_id, rating)).await?;
        let payload = serde_json::json!({ "videoId": song.video_id, "rating": rating });
        let _ = self.0.emit("rating", payload);
        Ok(())
    }

    async fn all_playlists(&self) -> Result<Vec<Playlist>, ApiError> {
        let mut items = youtube(commands::get_library(self.0.state())).await?;
        items.extend(youtube(commands::local_playlists(self.0.state())).await?);
        let row =
            |i: innertube::BrowseItem| Playlist { id: public_playlist_id(&i.id), title: i.title };
        Ok(items.into_iter().map(row).collect())
    }

    async fn execute(&self, command: Command) -> Result<(), ApiError> {
        let state = self.state();
        let app = &self.0;
        match command {
            // Starting a track waits on YouTube for its stream, for seconds on a bad day. Like
            // YTMDesktop, the answer says the press was taken, not that the sound is there.
            Command::PlayPause => detach(async move { state.resume_or_toggle().await }),
            Command::Play | Command::Pause => {
                let playing = self.snapshot().await.playing;
                if playing != (command == Command::Play) {
                    detach(async move { state.resume_or_toggle().await });
                }
            }
            Command::Next => detach(async move { state.next_in_queue().await }),
            Command::Previous => detach(async move { state.prev_in_queue().await }),
            Command::PlayQueueIndex(i) => detach(async move { state.play_index(i).await }),
            Command::VolumeUp => change_volume(&state, app, |v| v + VOLUME_STEP),
            Command::VolumeDown => change_volume(&state, app, |v| v - VOLUME_STEP),
            Command::SetVolume(volume) => change_volume(&state, app, |_| volume),
            Command::Mute => change_volume(&state, app, |v| {
                if v > 0 {
                    LAST_NONZERO_VOLUME.store(v, Ordering::Relaxed);
                }
                0
            }),
            Command::Unmute => change_volume(&state, app, |v| match v {
                0 => LAST_NONZERO_VOLUME.load(Ordering::Relaxed),
                v => v,
            }),
            Command::SeekTo(position) => {
                state.user_seek(position).await.map_err(ApiError::command_failed)?
            }
            // On and off, as YouTube Music's own: Limusic's third mode stays a press in the app.
            Command::Shuffle => {
                let on = self.snapshot().await.shuffle;
                let mode = if on { Shuffle::Off } else { Shuffle::On };
                detach(async move { state.set_shuffle_mode(mode).await });
            }
            Command::Repeat(mode) => detach(async move { state.set_repeat(mode).await }),
            Command::ToggleLike => self.rate(Rating::Like).await?,
            Command::ToggleDislike => self.rate(Rating::Dislike).await?,
            Command::ChangeVideo(target) => self.change_video(target).await?,
            Command::QueueAdd { target, index } => self.queue_add(target, index).await?,
            Command::QueueRemove(i) => detach(async move { state.remove_from_queue(i).await }),
            Command::QueueMove { from, to } => {
                detach(async move { state.move_in_queue(from, to).await })
            }
        }
        Ok(())
    }
}

impl Host for Limusic {
    fn snapshot(&self) -> BoxFuture<'_, Snapshot> {
        Box::pin(async {
            let state = self.state();
            let playback = state.playback_snapshot().await;
            let mut queue = state.queue_snapshot().await;
            let items = queue["items"].take();
            Snapshot {
                track: state.shown_item().await,
                items: serde_json::from_value(items).unwrap_or_default(),
                current: queue["currentIndex"].as_u64().unwrap_or(0) as usize,
                playing: playback["paused"] == false,
                position: playback["position"].as_f64().unwrap_or(0.0),
                duration: playback["duration"].as_f64().unwrap_or(0.0),
                // Not the snapshot's, which is the saved level: a drag saves only when it ends.
                volume: state.player.volume(),
                live: playback["now"]["live"] == true,
                shuffle: queue["shuffle"] == true,
                repeat: serde_json::from_value(queue["repeat"].take()).unwrap_or(RepeatMode::Off),
                autoplay: queue["autoplay"] == true,
                source_id: queue["sourceId"].as_str().map(str::to_owned),
            }
        })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, ApiError>> {
        Box::pin(self.all_playlists())
    }

    fn run(&self, command: Command) -> BoxFuture<'_, Result<(), ApiError>> {
        Box::pin(self.execute(command))
    }

    fn changed(&self) {
        super::emit_status(&self.0);
    }

    fn asked(&self) {
        crate::tray::show_main(&self.0);
        super::emit_status(&self.0);
    }
}

fn detach(work: impl Future<Output = ()> + Send + 'static) {
    tauri::async_runtime::spawn(work);
}

/// Wait on something that asks YouTube, with YTMDesktop's codes for no answer and a late one.
async fn youtube<T>(work: impl Future<Output = Result<T, String>>) -> Result<T, ApiError> {
    match tokio::time::timeout(YOUTUBE_TIMEOUT, work).await {
        Ok(Ok(value)) => Ok(value),
        Ok(Err(e)) => {
            tracing::warn!(error = %e, "companion: YouTube request failed");
            Err(ApiError::unavailable(e))
        }
        Err(_) => Err(ApiError::timed_out()),
    }
}
