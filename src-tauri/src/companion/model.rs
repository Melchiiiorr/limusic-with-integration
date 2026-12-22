//! The player state as YTMDesktop's companion API writes it: its `transformPlayerState` and
//! `src/shared/playerstatestore/types.ts`, fed from what Limusic's own windows show.
//!
//! Every count, index and enum is an integer on purpose: strict clients (Macro Deck reads them
//! with `TryGetInt32`) refuse `215.0`.

use innertube::{Rating, SongItem};
use serde::Serialize;

use crate::state::RepeatMode;

/// What Limusic plays right now, whichever device the windows show.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub track: Option<SongItem>,
    pub items: Vec<SongItem>,
    pub current: usize,
    pub playing: bool,
    /// Seconds.
    pub position: f64,
    /// Seconds. 0 when unknown, or for a broadcast.
    pub duration: f64,
    /// 0 to 100.
    pub volume: i64,
    pub live: bool,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub autoplay: bool,
    pub source_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub player: PlayerInfo,
    pub video: Option<Video>,
    pub playlist_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerInfo {
    /// -1 unknown, 0 paused, 1 playing, 2 buffering.
    pub track_state: i8,
    pub video_progress: f64,
    pub volume: i64,
    pub muted: bool,
    pub ad_playing: bool,
    pub queue: Option<Queue>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    pub autoplay: bool,
    pub items: Vec<QueueItem>,
    /// Always empty: Limusic keeps autoplay's tracks in the queue itself, so they are in `items`
    /// and one index means the same row on both sides.
    pub automix_items: Vec<QueueItem>,
    pub is_generating: bool,
    pub is_infinite: bool,
    /// -1 unknown, 0 none, 1 all, 2 one.
    pub repeat_mode: i8,
    pub selected_item_index: usize,
    pub shuffle_enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueItem {
    pub thumbnails: Vec<Thumbnail>,
    pub title: String,
    pub author: String,
    pub duration: String,
    pub selected: bool,
    pub video_id: String,
    pub counterparts: Option<Vec<QueueItem>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Video {
    pub author: String,
    pub channel_id: String,
    pub title: String,
    pub album: Option<String>,
    pub album_id: Option<String>,
    /// -1 unknown, 0 dislike, 1 neutral, 2 like.
    pub like_status: i8,
    pub thumbnails: Vec<Thumbnail>,
    pub duration_seconds: i64,
    pub id: String,
    pub is_live: bool,
    /// -1 unknown, 0 audio, 1 music video, 2 uploaded, 3 podcast episode.
    pub video_type: i8,
    pub metadata_filled: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Thumbnail {
    pub url: String,
    pub width: i64,
    pub height: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Playlist {
    pub id: String,
    pub title: String,
}

/// YTMDesktop's `transformPlayerState`.
pub fn transform(s: &Snapshot) -> State {
    let queue = (!s.items.is_empty()).then(|| Queue {
        autoplay: s.autoplay,
        items: s.items.iter().enumerate().map(|(i, it)| queue_item(it, i == s.current)).collect(),
        automix_items: Vec::new(),
        is_generating: false,
        is_infinite: false,
        repeat_mode: repeat_code(s.repeat),
        selected_item_index: s.current,
        shuffle_enabled: s.shuffle,
    });
    State {
        player: PlayerInfo {
            track_state: match (&s.track, s.playing) {
                (None, _) => -1,
                (Some(_), false) => 0,
                (Some(_), true) => 1,
            },
            video_progress: s.position.max(0.0),
            volume: s.volume,
            muted: s.volume == 0,
            ad_playing: false,
            queue,
        },
        video: s.track.as_ref().map(|t| video(t, s)),
        playlist_id: s.source_id.as_deref().map(public_playlist_id),
    }
}

fn video(t: &SongItem, s: &Snapshot) -> Video {
    Video {
        author: t.artists.clone(),
        channel_id: t.artist_id.clone().unwrap_or_default(),
        title: t.title.clone(),
        album: t.album.clone(),
        album_id: t.album_id.clone(),
        like_status: like_code(t.rating),
        thumbnails: thumbnails(t.thumbnail.as_deref()),
        duration_seconds: s.duration.max(0.0) as i64,
        id: t.video_id.clone(),
        is_live: s.live,
        video_type: match t {
            _ if t.is_episode => 3,
            _ if t.is_upload => 2,
            _ if t.is_video => 1,
            _ => 0,
        },
        metadata_filled: true,
    }
}

fn queue_item(t: &SongItem, selected: bool) -> QueueItem {
    QueueItem {
        thumbnails: thumbnails(t.thumbnail.as_deref()),
        title: t.title.clone(),
        author: t.artists.clone(),
        duration: t.duration.clone().unwrap_or_default(),
        selected,
        video_id: t.video_id.clone(),
        counterparts: None,
    }
}

/// No rating is "unknown", never "neutral": YouTube states the real one a moment after the track
/// starts (`AppState::refresh_from_next`), and guessing would flash the wrong button until then.
pub fn like_code(rating: Option<Rating>) -> i8 {
    match rating {
        None => -1,
        Some(Rating::Dislike) => 0,
        Some(Rating::Indifferent) => 1,
        Some(Rating::Like) => 2,
    }
}

pub fn repeat_code(mode: RepeatMode) -> i8 {
    match mode {
        RepeatMode::Off => 0,
        RepeatMode::All => 1,
        RepeatMode::One => 2,
    }
}

/// One cover, at the size Limusic already asks for in media widgets. A local file's cover is a
/// path on this computer: no client could load it, so it is left out.
fn thumbnails(url: Option<&str>) -> Vec<Thumbnail> {
    let Some(url) = url.filter(|u| u.starts_with("https://") || u.starts_with("http://")) else {
        return Vec::new();
    };
    let sized = crate::media::cover_url(url);
    let (width, height) = if sized.contains("=w512-h512") || sized.contains("=s512") {
        (512, 512)
    } else {
        ytimg_size(&sized)
    };
    vec![Thumbnail { url: sized, width, height }]
}

/// A video still's size, which its file name says. 480x360 is what `hqdefault` is, the usual one.
fn ytimg_size(url: &str) -> (i64, i64) {
    let file = url.split('?').next().and_then(|u| u.rsplit('/').next()).unwrap_or_default();
    match file.split('.').next().unwrap_or_default() {
        "default" => (120, 90),
        "mqdefault" => (320, 180),
        "sddefault" => (640, 480),
        "hq720" => (1280, 720),
        "maxresdefault" => (1920, 1080),
        _ => (480, 360),
    }
}

/// A playlist's browse id (`VLPL…`) as the id YouTube Music puts in its URLs (`PL…`).
pub fn public_playlist_id(browse_id: &str) -> String {
    browse_id.strip_prefix("VL").unwrap_or(browse_id).to_owned()
}

/// And back. Albums (`MPRE…`) and the playlists only Limusic has keep their id.
pub fn browse_id(playlist_id: &str) -> String {
    let own = playlist_id == crate::state::ON_REPEAT_ID
        || crate::state::is_local_playlist(playlist_id)
        || playlist_id.starts_with("MPRE")
        || playlist_id.starts_with("VL");
    if own {
        playlist_id.to_owned()
    } else {
        format!("VL{playlist_id}")
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    pub fn song(id: &str, title: &str) -> SongItem {
        serde_json::from_value(json!({
            "video_id": id,
            "title": title,
            "artists": "Daft Punk",
            "artist_id": "UCartist",
            "album": "Discovery",
            "album_id": "MPREalbum",
            "duration": "3:44",
            "thumbnail": "https://lh3.googleusercontent.com/abc=w120-h120-l90-rj",
        }))
        .unwrap()
    }

    pub fn playing() -> Snapshot {
        Snapshot {
            track: Some(song("vid1", "One More Time")),
            items: vec![song("vid1", "One More Time"), song("vid2", "Aerodynamic")],
            current: 0,
            playing: true,
            position: 12.5,
            duration: 224.7,
            volume: 40,
            autoplay: true,
            source_id: Some("VLPLabc".into()),
            ..Snapshot::default()
        }
    }

    /// The whole document, field by field: a renamed or missing key breaks clients silently.
    #[test]
    fn state_matches_ytmdesktop() {
        let thumbs = json!([{ "url": "https://lh3.googleusercontent.com/abc=w512-h512-l90-rj", "width": 512, "height": 512 }]);
        assert_eq!(
            serde_json::to_value(transform(&playing())).unwrap(),
            json!({
                "player": {
                    "trackState": 1,
                    "videoProgress": 12.5,
                    "volume": 40,
                    "muted": false,
                    "adPlaying": false,
                    "queue": {
                        "autoplay": true,
                        "items": [
                            { "thumbnails": thumbs, "title": "One More Time", "author": "Daft Punk",
                              "duration": "3:44", "selected": true, "videoId": "vid1", "counterparts": null },
                            { "thumbnails": thumbs, "title": "Aerodynamic", "author": "Daft Punk",
                              "duration": "3:44", "selected": false, "videoId": "vid2", "counterparts": null },
                        ],
                        "automixItems": [],
                        "isGenerating": false,
                        "isInfinite": false,
                        "repeatMode": 0,
                        "selectedItemIndex": 0,
                        "shuffleEnabled": false,
                    },
                },
                "video": {
                    "author": "Daft Punk",
                    "channelId": "UCartist",
                    "title": "One More Time",
                    "album": "Discovery",
                    "albumId": "MPREalbum",
                    "likeStatus": -1,
                    "thumbnails": thumbs,
                    "durationSeconds": 224,
                    "id": "vid1",
                    "isLive": false,
                    "videoType": 0,
                    "metadataFilled": true,
                },
                "playlistId": "PLabc",
            })
        );
    }

    #[test]
    fn nothing_playing_is_null_not_missing() {
        assert_eq!(
            serde_json::to_value(transform(&Snapshot::default())).unwrap(),
            json!({
                "player": {
                    "trackState": -1, "videoProgress": 0.0, "volume": 0, "muted": true,
                    "adPlaying": false, "queue": null,
                },
                "video": null,
                "playlistId": null,
            })
        );
    }

    #[test]
    fn enums_use_ytmdesktop_numbers() {
        assert_eq!(like_code(None), -1, "unknown is not neutral");
        assert_eq!(like_code(Some(Rating::Dislike)), 0);
        assert_eq!(like_code(Some(Rating::Indifferent)), 1);
        assert_eq!(like_code(Some(Rating::Like)), 2);
        assert_eq!(repeat_code(RepeatMode::Off), 0);
        assert_eq!(repeat_code(RepeatMode::All), 1);
        assert_eq!(repeat_code(RepeatMode::One), 2);

        let mut s = playing();
        s.playing = false;
        assert_eq!(transform(&s).player.track_state, 0);
        let kind = |f: fn(&mut SongItem)| {
            let mut s = playing();
            f(s.track.as_mut().unwrap());
            transform(&s).video.unwrap().video_type
        };
        assert_eq!(kind(|t| t.is_video = true), 1);
        assert_eq!(kind(|t| t.is_upload = true), 2);
        assert_eq!(kind(|t| t.is_episode = true), 3);
    }

    #[test]
    fn covers() {
        assert_eq!(thumbnails(None), vec![]);
        assert_eq!(thumbnails(Some("C:\\Users\\me\\cover.jpg")), vec![], "a local path stays here");
        assert_eq!(thumbnails(Some("file:///home/me/cover.jpg")), vec![]);
        let still = thumbnails(Some("https://i.ytimg.com/vi/x/hq720.jpg?sqp=a"));
        assert_eq!((still[0].width, still[0].height), (1280, 720));
    }

    #[test]
    fn playlist_ids_round_trip() {
        for id in ["VLPLabc", "VLLM", "MPREalbum", "LOCALPLAYLIST:3", "LIMUSIC_ON_REPEAT"] {
            assert_eq!(browse_id(&public_playlist_id(id)), id);
        }
        assert_eq!(browse_id("PLabc"), "VLPLabc");
    }
}
