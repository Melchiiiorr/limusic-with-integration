//! `POST /api/v1/command`: reading the body, and the checks YTMDesktop makes before acting.

use serde_json::Value;

use super::error::ApiError;
use super::model::State;
use crate::state::RepeatMode;

/// What to play or to add: a track, a playlist, or a track within a playlist.
#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    Video(String),
    Playlist(String),
    VideoInPlaylist(String, String),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    PlayPause,
    Play,
    Pause,
    Next,
    Previous,
    VolumeUp,
    VolumeDown,
    SetVolume(i64),
    Mute,
    Unmute,
    /// Seconds.
    SeekTo(f64),
    Shuffle,
    Repeat(RepeatMode),
    PlayQueueIndex(usize),
    ToggleLike,
    ToggleDislike,
    ChangeVideo(Target),
    QueueAdd {
        target: Target,
        index: usize,
    },
    QueueRemove(usize),
    QueueMove {
        from: usize,
        to: usize,
    },
}

impl Command {
    /// Read `{"command": …, "data": …}` and check it against what is playing.
    pub fn parse(body: &Value, state: &State) -> Result<Self, ApiError> {
        let name = body.get("command").and_then(Value::as_str).unwrap_or_default();
        let data = body.get("data").unwrap_or(&Value::Null);
        Ok(match name {
            "playPause" => Self::PlayPause,
            "play" => Self::Play,
            "pause" => Self::Pause,
            "next" => Self::Next,
            "previous" => Self::Previous,
            "volumeUp" => Self::VolumeUp,
            "volumeDown" => Self::VolumeDown,
            "mute" => Self::Mute,
            "unmute" => Self::Unmute,
            "shuffle" => Self::Shuffle,
            "toggleLike" => Self::ToggleLike,
            "toggleDislike" => Self::ToggleDislike,
            "setVolume" => {
                let v = number(data, "data")?;
                if !(0.0..=100.0).contains(&v) {
                    return Err(ApiError::invalid_volume(v));
                }
                Self::SetVolume(v.round() as i64)
            }
            "seekTo" => {
                let v = number(data, "data")?;
                let end = state.video.as_ref().map_or(f64::MAX, |v| v.duration_seconds as f64);
                if v < 0.0 || v > end {
                    return Err(ApiError::invalid_seek(v));
                }
                Self::SeekTo(v)
            }
            "repeatMode" => {
                let v = number(data, "data")?;
                match v as i64 {
                    0 if v == 0.0 => Self::Repeat(RepeatMode::Off),
                    1 if v == 1.0 => Self::Repeat(RepeatMode::All),
                    2 if v == 2.0 => Self::Repeat(RepeatMode::One),
                    v => return Err(ApiError::invalid_repeat_mode(v)),
                }
            }
            "playQueueIndex" => Self::PlayQueueIndex(row(data, "data", state)?),
            "queueRemove" => {
                let index = row(data, "data", state)?;
                // Limusic never takes out the track that is playing.
                if index == current(state) {
                    return Err(ApiError::invalid_queue_index(index));
                }
                Self::QueueRemove(index)
            }
            "queueMove" => {
                let from = row(field(data, "fromIndex"), "data/fromIndex", state)?;
                let to = row(field(data, "toIndex"), "data/toIndex", state)?;
                // Nor does it reorder what already played: only the rows still to come move.
                for index in [from, to] {
                    if index <= current(state) {
                        return Err(ApiError::invalid_queue_index(index));
                    }
                }
                Self::QueueMove { from, to }
            }
            "changeVideo" => {
                Self::ChangeVideo(target(data).ok_or_else(ApiError::invalid_change_request)?)
            }
            "queueAdd" => {
                let target = match target(data) {
                    None | Some(Target::VideoInPlaylist(..)) => {
                        return Err(ApiError::invalid_queue_add())
                    }
                    Some(target) => target,
                };
                let raw = field(data, "index");
                let index = whole(number(raw, "data/index")?)?;
                let len = queue_len(state);
                // Before or on the playing track there is nowhere to put it.
                if index > len || (len > 0 && index <= current(state)) {
                    return Err(ApiError::invalid_queue_index(index));
                }
                Self::QueueAdd { target, index }
            }
            _ => return Err(ApiError::validation("body/command must be a known command")),
        })
    }
}

fn field<'a>(data: &'a Value, name: &str) -> &'a Value {
    data.get(name).unwrap_or(&Value::Null)
}

/// Fastify coerces a numeric string to a number, so `"50"` is accepted there and here.
fn number(v: &Value, at: &str) -> Result<f64, ApiError> {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .filter(|n: &f64| n.is_finite())
        .ok_or_else(|| ApiError::validation(format!("body/{at} must be number")))
}

fn whole(v: f64) -> Result<usize, ApiError> {
    if v < 0.0 || v.fract() != 0.0 || v > u32::MAX as f64 {
        return Err(ApiError::invalid_queue_index(v));
    }
    Ok(v as usize)
}

/// The index of a row the queue has.
fn row(v: &Value, at: &str, state: &State) -> Result<usize, ApiError> {
    let index = whole(number(v, at)?)?;
    if index >= queue_len(state) {
        return Err(ApiError::invalid_queue_index(index));
    }
    Ok(index)
}

fn queue_len(state: &State) -> usize {
    state.player.queue.as_ref().map_or(0, |q| q.items.len())
}

fn current(state: &State) -> usize {
    state.player.queue.as_ref().map_or(0, |q| q.selected_item_index)
}

fn target(data: &Value) -> Option<Target> {
    let id = |name| {
        let id = data.get(name).and_then(Value::as_str).filter(|s| !s.is_empty());
        id.map(str::to_owned)
    };
    match (id("videoId"), id("playlistId")) {
        (Some(v), Some(p)) => Some(Target::VideoInPlaylist(v, p)),
        (Some(v), None) => Some(Target::Video(v)),
        (None, Some(p)) => Some(Target::Playlist(p)),
        (None, None) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::model::{
        tests::{playing, song},
        transform, Snapshot,
    };
    use super::*;
    use serde_json::json;

    /// Three rows, the middle one playing.
    fn state() -> State {
        let mut s = playing();
        s.items.push(song("vid3", "Digital Love"));
        s.current = 1;
        transform(&s)
    }

    fn parse(body: Value) -> Result<Command, ApiError> {
        Command::parse(&body, &state())
    }

    fn code(body: Value) -> &'static str {
        parse(body).unwrap_err().code.unwrap()
    }

    #[test]
    fn plain_commands() {
        for (name, want) in [
            ("playPause", Command::PlayPause),
            ("play", Command::Play),
            ("pause", Command::Pause),
            ("next", Command::Next),
            ("previous", Command::Previous),
            ("volumeUp", Command::VolumeUp),
            ("volumeDown", Command::VolumeDown),
            ("mute", Command::Mute),
            ("unmute", Command::Unmute),
            ("shuffle", Command::Shuffle),
            ("toggleLike", Command::ToggleLike),
            ("toggleDislike", Command::ToggleDislike),
        ] {
            assert_eq!(parse(json!({ "command": name })), Ok(want));
        }
        assert_eq!(code(json!({ "command": "explode" })), "FST_ERR_VALIDATION");
        assert_eq!(code(json!({})), "FST_ERR_VALIDATION");
        assert_eq!(code(json!([1])), "FST_ERR_VALIDATION");
    }

    #[test]
    fn values() {
        let ok = |name, data| parse(json!({ "command": name, "data": data })).unwrap();
        assert_eq!(ok("setVolume", json!(0)), Command::SetVolume(0));
        assert_eq!(ok("setVolume", json!(100)), Command::SetVolume(100));
        assert_eq!(ok("setVolume", json!("55")), Command::SetVolume(55));
        assert_eq!(ok("seekTo", json!(61.5)), Command::SeekTo(61.5));
        assert_eq!(ok("repeatMode", json!(0)), Command::Repeat(RepeatMode::Off));
        assert_eq!(ok("repeatMode", json!(1)), Command::Repeat(RepeatMode::All));
        assert_eq!(ok("repeatMode", json!(2)), Command::Repeat(RepeatMode::One));

        let bad = |name, data| code(json!({ "command": name, "data": data }));
        assert_eq!(bad("setVolume", json!(101)), "INVALID_VOLUME");
        assert_eq!(bad("setVolume", json!(-1)), "INVALID_VOLUME");
        assert_eq!(bad("setVolume", json!(null)), "FST_ERR_VALIDATION");
        assert_eq!(bad("seekTo", json!(225)), "INVALID_SEEK_POSITION");
        assert_eq!(bad("seekTo", json!(-3)), "INVALID_SEEK_POSITION");
        assert_eq!(bad("repeatMode", json!(-1)), "INVALID_REPEAT_MODE");
        assert_eq!(bad("repeatMode", json!(3)), "INVALID_REPEAT_MODE");
        assert_eq!(bad("repeatMode", json!(0.5)), "INVALID_REPEAT_MODE");
    }

    #[test]
    fn queue_rows() {
        let run = |name, data| parse(json!({ "command": name, "data": data }));
        assert_eq!(run("playQueueIndex", json!(2)), Ok(Command::PlayQueueIndex(2)));
        assert_eq!(run("playQueueIndex", json!(3)), Err(ApiError::invalid_queue_index(3)));
        assert_eq!(run("playQueueIndex", json!(0.5)), Err(ApiError::invalid_queue_index(0.5)));
        assert_eq!(run("queueRemove", json!(0)), Ok(Command::QueueRemove(0)));
        assert_eq!(run("queueRemove", json!(1)), Err(ApiError::invalid_queue_index(1)), "playing");
        let mv = |from, to| run("queueMove", json!({ "fromIndex": from, "toIndex": to }));
        assert_eq!(mv(2, 2), Ok(Command::QueueMove { from: 2, to: 2 }));
        assert_eq!(mv(0, 2), Err(ApiError::invalid_queue_index(0)), "already played");
        assert_eq!(mv(2, 9), Err(ApiError::invalid_queue_index(9)));
    }

    #[test]
    fn targets() {
        let video = || Target::Video("v".into());
        let run = |name, data| parse(json!({ "command": name, "data": data }));
        assert_eq!(
            run("changeVideo", json!({ "videoId": "v" })),
            Ok(Command::ChangeVideo(video()))
        );
        assert_eq!(
            run("changeVideo", json!({ "videoId": "v", "playlistId": "p" })),
            Ok(Command::ChangeVideo(Target::VideoInPlaylist("v".into(), "p".into())))
        );
        assert_eq!(
            run("changeVideo", json!({ "videoId": null, "playlistId": null })),
            Err(ApiError::invalid_change_request())
        );
        assert_eq!(
            run("queueAdd", json!({ "videoId": "v", "index": 3 })),
            Ok(Command::QueueAdd { target: video(), index: 3 })
        );
        let both = json!({ "videoId": "v", "playlistId": "p", "index": 3 });
        assert_eq!(run("queueAdd", both), Err(ApiError::invalid_queue_add()));
        assert_eq!(run("queueAdd", json!({ "index": 3 })), Err(ApiError::invalid_queue_add()));
        for index in [0, 1, 4] {
            let data = json!({ "videoId": "v", "index": index });
            assert_eq!(run("queueAdd", data), Err(ApiError::invalid_queue_index(index)));
        }
    }

    #[test]
    fn an_empty_queue_takes_a_first_track_only() {
        let empty = transform(&Snapshot::default());
        let add = |index| {
            let body = json!({ "command": "queueAdd", "data": { "videoId": "v", "index": index } });
            Command::parse(&body, &empty)
        };
        assert!(add(0).is_ok());
        assert_eq!(add(1), Err(ApiError::invalid_queue_index(1)));
        let play = json!({ "command": "playQueueIndex", "data": 0 });
        assert_eq!(Command::parse(&play, &empty), Err(ApiError::invalid_queue_index(0)));
    }
}
