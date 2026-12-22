//! The error answers of the companion API: same codes, statuses and JSON shape as YTMDesktop.

use hyper::StatusCode;
use serde_json::{json, Value};

/// `{"statusCode", "code", "error", "message"}`, the way Fastify writes an error.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiError {
    pub status: StatusCode,
    pub code: Option<&'static str>,
    pub message: String,
}

impl ApiError {
    fn new(status: StatusCode, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code: Some(code), message: message.into() }
    }

    // --- YTMDesktop's own (`api-shared/errors.ts`) ---

    pub fn invalid_volume(v: f64) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "INVALID_VOLUME", format!("Volume '{v}' is invalid"))
    }

    pub fn invalid_repeat_mode(v: i64) -> Self {
        let message = format!("Repeat mode '{v}' cannot be set");
        Self::new(StatusCode::BAD_REQUEST, "INVALID_REPEAT_MODE", message)
    }

    pub fn invalid_seek(v: f64) -> Self {
        let message = format!("Seek position '{v}' is invalid");
        Self::new(StatusCode::BAD_REQUEST, "INVALID_SEEK_POSITION", message)
    }

    pub fn invalid_queue_index(v: impl std::fmt::Display) -> Self {
        let message = format!("'{v}' is an invalid queue index for the current queue");
        Self::new(StatusCode::BAD_REQUEST, "INVALID_QUEUE_INDEX", message)
    }

    pub fn invalid_change_request() -> Self {
        let message = "'videoId', 'playlistId', or both must be provided";
        Self::new(StatusCode::BAD_REQUEST, "INVALID_CHANGE_REQUEST", message)
    }

    pub fn invalid_queue_add() -> Self {
        let message = "'videoId' or 'playlistId', must be provided";
        Self::new(StatusCode::BAD_REQUEST, "INVALID_QUEUE_ADD_REQUEST", message)
    }

    pub fn authorization_disabled() -> Self {
        let message = "Authorization requests are disabled";
        Self::new(StatusCode::FORBIDDEN, "AUTHORIZATION_DISABLED", message)
    }

    pub fn authorization_invalid() -> Self {
        Self::new(StatusCode::BAD_REQUEST, "AUTHORIZATION_INVALID", "Authorization invalid")
    }

    pub fn authorization_timed_out() -> Self {
        Self::new(StatusCode::GATEWAY_TIMEOUT, "AUTHORIZATION_TIME_OUT", "Authorization timed out")
    }

    pub fn authorization_denied() -> Self {
        Self::new(StatusCode::FORBIDDEN, "AUTHORIZATION_DENIED", "Authorization request denied")
    }

    pub fn authorization_too_many() -> Self {
        let message = "Too many authorization requests currently active";
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "AUTHORIZATION_TOO_MANY", message)
    }

    /// The code's spelling is YTMDesktop's.
    pub fn unavailable(message: impl Into<String>) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, "YOUTUBE_MUSIC_UNVAILABLE", message)
    }

    pub fn timed_out() -> Self {
        let message = "Response from YouTube Music took too long";
        Self::new(StatusCode::GATEWAY_TIMEOUT, "YOUTUBE_MUSIC_TIME_OUT", message)
    }

    // --- Limusic's own ---

    /// A valid command that can't be carried out right now, such as liking a local file.
    pub fn command_failed(message: impl Into<String>) -> Self {
        Self::new(StatusCode::CONFLICT, "COMMAND_FAILED", message)
    }

    // --- Fastify's own ---

    pub fn validation(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, "FST_ERR_VALIDATION", message)
    }

    pub fn bad_json() -> Self {
        let message = "Body is not valid JSON but content-type is set to 'application/json'";
        Self::new(StatusCode::BAD_REQUEST, "FST_ERR_CTP_INVALID_JSON_BODY", message)
    }

    pub fn body_too_large() -> Self {
        let message = "Request body is too large";
        Self::new(StatusCode::PAYLOAD_TOO_LARGE, "FST_ERR_CTP_BODY_TOO_LARGE", message)
    }

    pub fn unsupported_media_type() -> Self {
        let status = StatusCode::UNSUPPORTED_MEDIA_TYPE;
        Self::new(status, "FST_ERR_CTP_INVALID_MEDIA_TYPE", "Unsupported Media Type")
    }

    pub fn internal() -> Self {
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            code: None,
            message: "An internal server error occurred".into(),
        }
    }

    pub fn body(&self) -> Value {
        let mut body = json!({
            "statusCode": self.status.as_u16(),
            "error": self.status.canonical_reason().unwrap_or("Error"),
            "message": self.message,
        });
        if let Some(code) = self.code {
            body["code"] = code.into();
        }
        body
    }
}
