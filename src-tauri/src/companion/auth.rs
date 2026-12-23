//! Who may use the companion API: 4-digit codes, the user's approval, and tokens kept only as
//! their SHA-256, like YTMDesktop's `api-shared/auth.ts`.
//!
//! The rows live under one settings key that is on none of backup.rs's lists, so a backup leaves
//! them out; the diagnostics report names the settings it prints and this is not one of them.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use rand::{rngs::OsRng, Rng, RngCore};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::oneshot;

use super::error::ApiError;
use crate::db::Db;

pub const TOKENS_KEY: &str = "companion_tokens";

const CODE_TTL: Duration = Duration::from_secs(60);
/// How long "allow new apps" stays on by itself.
const WINDOW: Duration = Duration::from_secs(5 * 60);
const MAX_PENDING: usize = 5;

/// An app that asked to connect. What the user is shown, so nothing here is trusted beyond that.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub app_id: String,
    pub app_name: String,
    pub app_version: String,
}

/// One authorized app, as stored.
#[derive(Clone, Serialize, Deserialize)]
struct Grant {
    id: String,
    /// SHA-256 of the token, hex. The token itself is never written anywhere.
    hash: String,
    #[serde(flatten)]
    app: AppInfo,
}

/// One authorized app, for the settings tab: no hash.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Authorized {
    pub id: String,
    #[serde(flatten)]
    pub app: AppInfo,
}

/// A request waiting for the user.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Request {
    pub id: String,
    pub code: String,
    #[serde(flatten)]
    pub app: AppInfo,
}

struct Pending {
    request: Request,
    answer: oneshot::Sender<bool>,
}

#[derive(Default)]
struct Inner {
    codes: HashMap<String, (AppInfo, Instant)>,
    pending: Vec<Pending>,
    /// New apps may ask until then.
    open_until: Option<Instant>,
}

pub struct Auth {
    db: Arc<Db>,
    inner: Mutex<Inner>,
    /// One read-change-write of the stored grants at a time.
    store: Mutex<()>,
}

impl Auth {
    pub fn new(db: Arc<Db>) -> Self {
        Self { db, inner: Mutex::default(), store: Mutex::default() }
    }

    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    // --- the "allow new apps" switch ---

    pub fn set_open(&self, open: bool, now: Instant) {
        let mut inner = self.inner();
        inner.open_until = open.then(|| now + WINDOW);
        if !open {
            inner.codes.clear();
        }
    }

    /// Time left before the switch goes off by itself, `None` when it is off.
    pub fn open_for(&self, now: Instant) -> Option<Duration> {
        self.inner().open_until?.checked_duration_since(now).filter(|d| !d.is_zero())
    }

    // --- codes ---

    pub fn issue_code(&self, app: AppInfo, now: Instant) -> Result<String, ApiError> {
        if self.open_for(now).is_none() {
            return Err(ApiError::authorization_disabled());
        }
        let mut inner = self.inner();
        inner.codes.retain(|_, (_, until)| *until > now);
        // The request limit keeps a handful alive at most, so a free one turns up at once.
        for _ in 0..100 {
            let code = format!("{:04}", OsRng.gen_range(0..10_000));
            if !inner.codes.contains_key(&code) {
                inner.codes.insert(code.clone(), (app, now + CODE_TTL));
                return Ok(code);
            }
        }
        Err(ApiError::authorization_timed_out())
    }

    // --- approval ---

    /// Trade a code for a question to the user. The receiver gets their answer; dropping the
    /// ticket (the client went away, or nobody answered in time) takes the question back.
    pub fn ask(
        self: &Arc<Self>,
        app_id: &str,
        code: &str,
        now: Instant,
    ) -> Result<(Ticket, oneshot::Receiver<bool>), ApiError> {
        let open = self.open_for(now).is_some();
        let mut inner = self.inner();
        if inner.pending.len() >= MAX_PENDING {
            return Err(ApiError::authorization_too_many());
        }
        if !open {
            return Err(ApiError::authorization_disabled());
        }
        inner.codes.retain(|_, (_, until)| *until > now);
        if inner.codes.get(code).map_or(true, |(app, _)| app.app_id != app_id) {
            return Err(ApiError::authorization_invalid());
        }
        let Some((app, _)) = inner.codes.remove(code) else {
            return Err(ApiError::authorization_invalid());
        };
        let request = Request { id: random_hex(16), code: code.to_owned(), app };
        let (answer, answered) = oneshot::channel();
        inner.pending.push(Pending { request: request.clone(), answer });
        Ok((Ticket { auth: self.clone(), request }, answered))
    }

    pub fn pending(&self) -> Vec<Request> {
        self.inner().pending.iter().map(|p| p.request.clone()).collect()
    }

    /// The user's answer. False when the request is gone already.
    pub fn answer(&self, id: &str, allow: bool) -> bool {
        let mut inner = self.inner();
        let Some(at) = inner.pending.iter().position(|p| p.request.id == id) else { return false };
        let pending = inner.pending.remove(at);
        drop(inner);
        pending.answer.send(allow).is_ok()
    }

    /// Deny whatever is waiting (the server is stopping).
    pub fn deny_all(&self) {
        self.inner().pending.clear();
    }

    // --- tokens ---

    /// Create the token of an approved app, replacing the one it had, and close the switch.
    /// Returns `(token, id of the replaced grant)`.
    pub fn grant(&self, app: AppInfo) -> Result<(String, Option<String>), ApiError> {
        let token = random_hex(256);
        let grant = Grant { id: random_hex(16), hash: hash(&token), app };
        let _guard = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut grants = self.grants();
        let old = grants.iter().position(|g| g.app.app_id == grant.app.app_id);
        let old = old.map(|i| grants.remove(i).id);
        grants.push(grant);
        // An app holding a token that was not saved would be locked out without a reason.
        self.save(&grants).map_err(|_| ApiError::internal())?;
        self.set_open(false, Instant::now());
        Ok((token, old))
    }

    /// The grant a token belongs to.
    pub fn check(&self, token: &str) -> Option<String> {
        if token.is_empty() {
            return None;
        }
        let hash = hash(token);
        self.grants().into_iter().find(|g| g.hash == hash).map(|g| g.id)
    }

    pub fn is_granted(&self, id: &str) -> bool {
        self.grants().iter().any(|g| g.id == id)
    }

    pub fn apps(&self) -> Vec<Authorized> {
        self.grants().into_iter().map(|g| Authorized { id: g.id, app: g.app }).collect()
    }

    pub fn revoke(&self, id: &str) -> Result<(), String> {
        let _guard = self.store.lock().unwrap_or_else(|e| e.into_inner());
        let mut grants = self.grants();
        grants.retain(|g| g.id != id);
        self.save(&grants)
    }

    fn grants(&self) -> Vec<Grant> {
        let json = self.db.get_setting(TOKENS_KEY);
        json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default()
    }

    fn save(&self, grants: &[Grant]) -> Result<(), String> {
        let json = serde_json::to_string(grants).map_err(|e| e.to_string())?;
        self.db.try_set_setting(TOKENS_KEY, &json).map_err(|e| e.to_string())
    }
}

/// A question on the user's screen. Gone when dropped.
pub struct Ticket {
    auth: Arc<Auth>,
    pub request: Request,
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.auth.inner().pending.retain(|p| p.request.id != self.request.id);
    }
}

fn hash(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    OsRng.fill_bytes(&mut buf);
    hex(&buf)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::collections::BTreeMap;

    pub fn db() -> (tempfile::TempDir, Arc<Db>) {
        let dir = tempfile::tempdir().unwrap();
        let db = Db::open(&dir.path().join("test.db")).unwrap();
        (dir, Arc::new(db))
    }

    fn app(id: &str) -> AppInfo {
        AppInfo { app_id: id.into(), app_name: "Macro Deck".into(), app_version: "3.0.0".into() }
    }

    fn code_of(e: ApiError) -> &'static str {
        e.code.unwrap()
    }

    #[test]
    fn codes_need_the_switch_and_last_a_minute() {
        let (_dir, db) = db();
        let auth = Arc::new(Auth::new(db));
        let t0 = Instant::now();
        let off = auth.issue_code(app("deck"), t0).unwrap_err();
        assert_eq!(code_of(off), "AUTHORIZATION_DISABLED");

        auth.set_open(true, t0);
        let code = auth.issue_code(app("deck"), t0).unwrap();
        assert!(code.len() == 4 && code.bytes().all(|b| b.is_ascii_digit()), "{code}");

        let other = auth.ask("other", &code, t0).err().unwrap();
        assert_eq!(code_of(other), "AUTHORIZATION_INVALID", "another app's code");
        let late = auth.ask("deck", &code, t0 + Duration::from_secs(61)).err().unwrap();
        assert_eq!(code_of(late), "AUTHORIZATION_INVALID", "expired");

        let code = auth.issue_code(app("deck"), t0).unwrap();
        let (ticket, _rx) = auth.ask("deck", &code, t0 + Duration::from_secs(59)).unwrap();
        assert_eq!(ticket.request.code, code);
        assert_eq!(auth.pending(), vec![ticket.request.clone()]);
        let again = auth.ask("deck", &code, t0).err().unwrap();
        assert_eq!(code_of(again), "AUTHORIZATION_INVALID", "a code works once");
        drop(ticket);
        assert_eq!(auth.pending(), vec![], "the question goes with its client");
    }

    #[test]
    fn the_switch_goes_off_by_itself() {
        let (_dir, db) = db();
        let auth = Arc::new(Auth::new(db));
        let t0 = Instant::now();
        assert_eq!(auth.open_for(t0), None);
        auth.set_open(true, t0);
        assert!(auth.open_for(t0 + Duration::from_secs(299)).is_some());
        assert_eq!(auth.open_for(t0 + Duration::from_secs(300)), None);
        let late = auth.issue_code(app("deck"), t0 + Duration::from_secs(301)).unwrap_err();
        assert_eq!(code_of(late), "AUTHORIZATION_DISABLED");
    }

    #[test]
    fn five_questions_at_most() {
        let (_dir, db) = db();
        let auth = Arc::new(Auth::new(db));
        let now = Instant::now();
        auth.set_open(true, now);
        let mut open = Vec::new();
        for i in 0..5 {
            let id = format!("app{i}");
            let code = auth.issue_code(app(&id), now).unwrap();
            open.push(auth.ask(&id, &code, now).unwrap());
        }
        let code = auth.issue_code(app("sixth"), now).unwrap();
        let e = auth.ask("sixth", &code, now).err().unwrap();
        assert_eq!(code_of(e), "AUTHORIZATION_TOO_MANY");
    }

    #[test]
    fn only_the_hash_is_stored() {
        let (_dir, db) = db();
        let auth = Auth::new(db.clone());
        auth.set_open(true, Instant::now());
        let (token, old) = auth.grant(app("deck")).unwrap();
        assert_eq!((token.len(), old), (512, None));
        assert_eq!(auth.open_for(Instant::now()), None, "one approval closes the switch");

        let stored = db.get_setting(TOKENS_KEY).unwrap();
        assert!(!stored.contains(&token));
        assert!(stored.contains(&hash(&token)));

        let id = auth.check(&token).expect("the token works");
        assert_eq!(auth.check(""), None);
        assert_eq!(auth.check(&hash(&token)), None, "the stored hash is not a key");
        assert_eq!(auth.apps(), vec![Authorized { id: id.clone(), app: app("deck") }]);

        let (second, old) = auth.grant(app("deck")).unwrap();
        assert_eq!(old, Some(id), "asking again replaces the app's token");
        assert_eq!(auth.check(&token), None);
        let id = auth.check(&second).unwrap();
        assert_eq!(auth.apps().len(), 1);

        auth.revoke(&id).unwrap();
        assert_eq!(auth.check(&second), None);
        assert!(!auth.is_granted(&id));
    }

    #[test]
    fn a_backup_has_no_trace_of_it() {
        let (_dir, db) = db();
        let auth = Auth::new(db.clone());
        let (token, _) = auth.grant(app("deck")).unwrap();
        db.set_setting(super::super::ENABLED_KEY, "true");
        db.set_setting("volume", "42");
        // Every section there is, the one with the sign-ins included.
        let kinds = crate::backup::KINDS.map(str::to_owned);
        let backup = crate::backup::export(&db, &kinds, BTreeMap::new()).unwrap();
        let text = serde_json::to_string(&backup).unwrap();
        assert!(text.contains("\"volume\":\"42\""), "the backup does hold the settings: {text}");
        assert!(!text.contains("companion"), "{text}");
        assert!(!text.contains(&hash(&token)));
    }
}
