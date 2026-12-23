//! The server end to end over real sockets, with a stand-in for the player.
//!
//! `official_client` runs the same chain through the real `socket.io-client`, in Node. It needs an
//! `npm ci` in `scripts/companion-e2e`, so it is ignored by default.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::future::BoxFuture;
use futures_util::{SinkExt, StreamExt};
use innertube::Rating;
use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;

use super::auth::{tests::db, AppInfo, Auth};
use super::command::Command;
use super::error::ApiError;
use super::model::{tests::playing, tests::song, Playlist, Snapshot};
use super::realtime::Change;
use super::server::{self, Host, Server, StartError};

/// Holds a queue and does what the commands say to it, as Limusic would.
struct Fake {
    state: Mutex<Snapshot>,
    ran: Mutex<Vec<Command>>,
    feed: Mutex<Option<mpsc::UnboundedSender<Change>>>,
    /// Told once per app waiting for approval.
    asked: mpsc::UnboundedSender<()>,
}

impl Fake {
    fn edit(&self, change: impl FnOnce(&mut Snapshot)) {
        change(&mut self.state.lock().unwrap());
        self.say(Change::State);
    }

    fn say(&self, change: Change) {
        if let Some(feed) = &*self.feed.lock().unwrap() {
            let _ = feed.send(change);
        }
    }

    fn rate(&self, rating: Rating) {
        self.edit(|s| s.track.as_mut().unwrap().rating = Some(rating));
    }
}

impl Host for Fake {
    fn snapshot(&self) -> BoxFuture<'_, Snapshot> {
        Box::pin(async { self.state.lock().unwrap().clone() })
    }

    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, ApiError>> {
        Box::pin(async { Ok(vec![Playlist { id: "PLabc".into(), title: "Mix".into() }]) })
    }

    fn run(&self, command: Command) -> BoxFuture<'_, Result<(), ApiError>> {
        Box::pin(async move {
            self.ran.lock().unwrap().push(command.clone());
            match command {
                Command::ToggleLike => {
                    let liked = self.state.lock().unwrap().track.as_ref().unwrap().rating;
                    let on = liked == Some(Rating::Like);
                    self.rate(if on { Rating::Indifferent } else { Rating::Like });
                }
                Command::ToggleDislike => {
                    return Err(ApiError::command_failed("A local file can't be rated."))
                }
                Command::Pause => self.edit(|s| s.playing = false),
                Command::SetVolume(v) => self.edit(|s| s.volume = v),
                _ => {}
            }
            Ok(())
        })
    }

    fn changed(&self) {}

    fn asked(&self) {
        let _ = self.asked.send(());
    }
}

struct Rig {
    server: Server,
    auth: Arc<Auth>,
    fake: Arc<Fake>,
    asked: mpsc::UnboundedReceiver<()>,
    http: reqwest::Client,
    _dir: tempfile::TempDir,
}

struct Reply {
    status: u16,
    headers: reqwest::header::HeaderMap,
    body: Value,
}

impl Rig {
    async fn new() -> Self {
        Self::with_approval(Duration::from_secs(5)).await
    }

    async fn with_approval(approval: Duration) -> Self {
        let (dir, db) = db();
        let auth = Arc::new(Auth::new(db));
        let (tx, asked) = mpsc::unbounded_channel();
        let fake = Arc::new(Fake {
            state: Mutex::new(playing()),
            ran: Default::default(),
            feed: Default::default(),
            asked: tx,
        });
        let server = server::start_with(0, auth.clone(), fake.clone(), approval).await.unwrap();
        *fake.feed.lock().unwrap() = Some(server.feed.clone());
        let http = reqwest::Client::builder().no_proxy().build().unwrap();
        Self { server, auth, fake, asked, http, _dir: dir }
    }

    fn token(&self) -> String {
        self.token_of(&self.auth)
    }

    fn token_of(&self, auth: &Auth) -> String {
        let app = AppInfo {
            app_id: "deck".into(),
            app_name: "Macro Deck".into(),
            app_version: "3.0.0".into(),
        };
        auth.grant(app).unwrap().0
    }

    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.server.addr)
    }

    async fn send(&self, req: reqwest::RequestBuilder) -> Reply {
        let res = req.send().await.unwrap();
        let (status, headers) = (res.status().as_u16(), res.headers().clone());
        let body = serde_json::from_slice(&res.bytes().await.unwrap()).unwrap_or(Value::Null);
        Reply { status, headers, body }
    }

    async fn get(&self, path: &str, token: &str) -> Reply {
        self.send(self.http.get(self.url(path)).header("authorization", token)).await
    }

    async fn post(&self, path: &str, token: &str, body: Value) -> Reply {
        let req = self.http.post(self.url(path)).header("authorization", token);
        self.send(req.header("content-type", "application/json").body(body.to_string())).await
    }

    async fn code(&self) -> String {
        let app = json!({ "appId": "deck", "appName": "Macro Deck", "appVersion": "3.0.0" });
        let reply = self.post("/api/v1/auth/requestcode", "", app).await;
        assert_eq!(reply.status, 200, "{}", reply.body);
        reply.body["code"].as_str().unwrap().to_owned()
    }

    async fn connect(&self, token: &str) -> Socket {
        connect(&self.server, token).await
    }
}

async fn connect(server: &Server, token: &str) -> Socket {
    let url = format!("ws://{}/socket.io/?EIO=4&transport=websocket", server.addr);
    let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
    let open = next(&mut ws).await;
    assert!(open.starts_with('0'), "engine.io open: {open}");
    let hello = format!("40/api/v1/realtime,{}", json!({ "token": token }));
    ws.send(Message::Text(hello)).await.unwrap();
    ws
}

type Socket =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

/// The next message, past the pings a client answers on its own. `None` once closed.
async fn read(ws: &mut Socket) -> Option<String> {
    loop {
        match ws.next().await {
            Some(Ok(Message::Text(text))) if text == "2" => {
                ws.send(Message::Text("3".into())).await.unwrap();
            }
            Some(Ok(Message::Text(text))) => return Some(text),
            _ => return None,
        }
    }
}

async fn next(ws: &mut Socket) -> String {
    let message = timeout(Duration::from_secs(5), read(ws)).await.expect("a message in time");
    message.expect("the socket is open")
}

/// The next event, as `(name, data)`.
async fn event(ws: &mut Socket) -> (String, Value) {
    let text = next(ws).await;
    let json = text.strip_prefix("42/api/v1/realtime,").unwrap_or_else(|| panic!("{text}"));
    let Value::Array(parts) = serde_json::from_str(json).unwrap() else { panic!("{json}") };
    assert_eq!(parts.len(), 2, "a name and one argument");
    (parts[0].as_str().unwrap().to_owned(), parts[1].clone())
}

/// Nothing more than what already came.
async fn silent(ws: &mut Socket, for_ms: u64) {
    let more = timeout(Duration::from_millis(for_ms), read(ws)).await;
    assert!(more.is_err(), "{more:?}");
}

#[tokio::test]
async fn metadata_is_open_and_the_rest_is_not() {
    let rig = Rig::new().await;
    let reply = rig.get("/metadata", "").await;
    assert_eq!((reply.status, reply.body), (200, json!({ "apiVersions": ["v1"] })));

    let token = rig.token();
    for bad in ["", "nope", &format!("Bearer {token}")] {
        for path in ["/api/v1/state", "/api/v1/playlists"] {
            let reply = rig.get(path, bad).await;
            assert_eq!((reply.status, reply.body), (401, json!({ "error": "UNAUTHORIZED" })));
        }
        let reply = rig.post("/api/v1/command", bad, json!({ "command": "play" })).await;
        assert_eq!((reply.status, reply.body), (401, json!({ "error": "UNAUTHORIZED" })));
    }
    assert!(rig.fake.ran.lock().unwrap().is_empty());

    let reply = rig.get("/nowhere", &token).await;
    assert_eq!((reply.status, &reply.body["error"]), (404, &json!("Not Found")));
    assert_eq!(rig.get("/api/v1/command", &token).await.status, 404, "POST only");
}

#[tokio::test]
async fn only_this_computer_is_a_host_and_there_is_no_cors() {
    let rig = Rig::new().await;
    let port = rig.server.addr.port();
    let status = |host: String| {
        let req = rig.http.get(rig.url("/metadata")).header("host", host);
        async { rig.send(req).await.status }
    };
    assert_eq!(status(format!("127.0.0.1:{port}")).await, 200);
    assert_eq!(status(format!("localhost:{port}")).await, 200);
    assert_eq!(status("LocalHost".into()).await, 200);
    for host in ["evil.example", "localhost.evil.example", "127.0.0.1.nip.io:9863", "[::1]:9863"] {
        assert_eq!(status(host.into()).await, 403, "{host}");
    }
    // The websocket goes through the same door.
    let url = rig.url("/socket.io/?EIO=4&transport=websocket");
    assert_eq!(rig.send(rig.http.get(url).header("host", "evil.example")).await.status, 403);

    let url = rig.url("/api/v1/auth/requestcode");
    let origin = "https://evil.example";
    let ask = rig.http.request(reqwest::Method::OPTIONS, &url).header("origin", origin);
    let reply = rig.send(ask.header("access-control-request-method", "POST")).await;
    assert_eq!(reply.status, 404);
    assert!(reply.headers.keys().all(|k| !k.as_str().starts_with("access-control")));
    // What a page may send without asking is refused.
    let plain = rig.http.post(&url).header("origin", origin).body("{}");
    assert_eq!(rig.send(plain.header("content-type", "text/plain")).await.status, 415);
}

#[tokio::test]
async fn state_and_playlists() {
    let rig = Rig::new().await;
    let token = rig.token();
    let reply = rig.get("/api/v1/state", &token).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.headers["content-type"], "application/json; charset=utf-8");
    let want = serde_json::to_value(super::model::transform(&playing())).unwrap();
    assert_eq!(reply.body, want);
    let reply = rig.get("/api/v1/playlists", &token).await;
    assert_eq!((reply.status, reply.body), (200, json!([{ "id": "PLabc", "title": "Mix" }])));

    let again = rig.get("/api/v1/state", &token).await;
    assert_eq!((again.status, &again.body["statusCode"]), (429, &json!(429)));
    let wait: u64 = again.headers["retry-after"].to_str().unwrap().parse().unwrap();
    assert!((1..=5).contains(&wait), "{wait}");
}

#[tokio::test]
async fn commands() {
    let rig = Rig::new().await;
    let token = rig.token();
    let path = "/api/v1/command";
    let reply = rig.post(path, &token, json!({ "command": "setVolume", "data": 55 })).await;
    assert_eq!((reply.status, reply.body), (204, Value::Null));
    let reply = rig.post(path, &token, json!({ "command": "setVolume", "data": 150 })).await;
    assert_eq!(
        (reply.status, reply.body),
        (
            400,
            json!({ "statusCode": 400, "code": "INVALID_VOLUME", "error": "Bad Request",
                    "message": "Volume '150' is invalid" })
        )
    );
    assert_eq!(rig.post(path, &token, json!({ "command": "next" })).await.status, 429);
    tokio::time::sleep(Duration::from_millis(1050)).await;
    let reply = rig.post(path, &token, json!({ "command": "toggleDislike" })).await;
    assert_eq!((reply.status, &reply.body["code"]), (409, &json!("COMMAND_FAILED")));
    let req = rig.http.post(rig.url(path)).header("authorization", &token);
    let reply = rig.send(req.header("content-type", "application/json").body("{oops")).await;
    assert_eq!(reply.status, 400);
    let big = json!({ "command": "x".repeat(70_000) });
    assert_eq!(rig.post(path, &token, big).await.status, 413);
    assert_eq!(*rig.fake.ran.lock().unwrap(), [Command::SetVolume(55), Command::ToggleDislike]);
}

#[tokio::test]
async fn authorizing_an_app() {
    let mut rig = Rig::new().await;
    let app = json!({ "appId": "deck", "appName": "Macro Deck", "appVersion": "3.0.0" });
    let reply = rig.post("/api/v1/auth/requestcode", "", app).await;
    assert_eq!((reply.status, &reply.body["code"]), (403, &json!("AUTHORIZATION_DISABLED")));

    rig.auth.set_open(true, Instant::now());
    let code = rig.code().await;
    let auth = rig.auth.clone();
    let user = async {
        rig.asked.recv().await.unwrap();
        let shown = auth.pending().remove(0);
        assert_eq!((shown.app.app_name.as_str(), &shown.code), ("Macro Deck", &code));
        assert!(auth.answer(&shown.id, true));
    };
    let url = format!("http://{}/api/v1/auth/request", rig.server.addr);
    let body = json!({ "appId": "deck", "code": code }).to_string();
    let ask = rig.http.post(url).header("content-type", "application/json").body(body).send();
    let (reply, ()) = tokio::join!(ask, user);
    let reply: Value = serde_json::from_slice(&reply.unwrap().bytes().await.unwrap()).unwrap();
    let token = reply["token"].as_str().unwrap();
    assert_eq!(rig.get("/api/v1/state", token).await.status, 200);
    assert_eq!(rig.auth.open_for(Instant::now()), None, "the switch went off");
}

#[tokio::test]
async fn refused_expired_or_wrong_requests() {
    let mut rig = Rig::with_approval(Duration::from_millis(300)).await;
    rig.auth.set_open(true, Instant::now());
    let path = "/api/v1/auth/request";

    let reply = rig.post(path, "", json!({ "appId": "deck", "code": "12a4" })).await;
    assert_eq!((reply.status, &reply.body["code"]), (400, &json!("FST_ERR_VALIDATION")));

    // Nobody answers.
    let code = rig.code().await;
    let reply = rig.post(path, "", json!({ "appId": "deck", "code": code })).await;
    assert_eq!((reply.status, &reply.body["code"]), (403, &json!("AUTHORIZATION_DENIED")));
    assert_eq!(rig.auth.pending(), vec![]);
    rig.asked.recv().await.unwrap();

    // The code was used up.
    let reply = rig.post(path, "", json!({ "appId": "deck", "code": code })).await;
    assert_eq!((reply.status, &reply.body["code"]), (400, &json!("AUTHORIZATION_INVALID")));

    // The user says no.
    let code = rig.code().await;
    let auth = rig.auth.clone();
    let body = json!({ "appId": "deck", "code": code }).to_string();
    let req = rig.http.post(rig.url(path)).header("content-type", "application/json").body(body);
    let deny = async {
        rig.asked.recv().await.unwrap();
        auth.answer(&auth.pending()[0].id, false);
    };
    let (reply, ()) = tokio::join!(req.send(), deny);
    assert_eq!(reply.unwrap().status().as_u16(), 403);
    assert_eq!(rig.auth.apps(), vec![]);
}

#[tokio::test]
async fn a_client_that_hangs_up_takes_its_question_with_it() {
    let mut rig = Rig::new().await;
    rig.auth.set_open(true, Instant::now());
    let code = rig.code().await;
    let body = json!({ "appId": "deck", "code": code }).to_string();
    let req = rig.http.post(rig.url("/api/v1/auth/request")).body(body);
    let ask = tokio::spawn(req.header("content-type", "application/json").send());
    rig.asked.recv().await.unwrap();
    assert_eq!(rig.auth.pending().len(), 1);
    ask.abort();
    for _ in 0..100 {
        if rig.auth.pending().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("the question is still there");
}

#[tokio::test]
async fn codes_are_limited_to_five_a_minute() {
    let rig = Rig::new().await;
    rig.auth.set_open(true, Instant::now());
    for _ in 0..5 {
        rig.code().await;
    }
    let app = json!({ "appId": "deck", "appName": "Macro Deck", "appVersion": "3.0.0" });
    assert_eq!(rig.post("/api/v1/auth/requestcode", "", app).await.status, 429);
}

#[tokio::test]
async fn app_details_are_checked() {
    let rig = Rig::new().await;
    rig.auth.set_open(true, Instant::now());
    for (id, name, version) in [
        ("Deck!", "Macro Deck", "3.0.0"),
        ("d", "Macro Deck", "3.0.0"),
        ("deck", "M", "3.0.0"),
        ("deck", "Macro Deck", "3.0"),
        ("deck", "Macro Deck", "v3.0.0"),
    ] {
        let app = json!({ "appId": id, "appName": name, "appVersion": version });
        let reply = rig.post("/api/v1/auth/requestcode", "", app).await;
        assert_eq!((reply.status, &reply.body["code"]), (400, &json!("FST_ERR_VALIDATION")));
    }
}

#[tokio::test]
async fn a_socket_needs_a_token() {
    let rig = Rig::new().await;
    for token in ["", "nope"] {
        let mut ws = rig.connect(token).await;
        let refusal = next(&mut ws).await;
        assert!(refusal.starts_with("44/api/v1/realtime,"), "{refusal}");
        assert!(refusal.contains("UNAUTHENTICATED"), "{refusal}");
        rig.fake.say(Change::State);
        silent(&mut ws, 200).await;
    }
    // Long polling is off, as in YTMDesktop.
    let polling = rig.get("/socket.io/?EIO=4&transport=polling", "").await;
    assert_eq!(polling.status, 400);
}

#[tokio::test]
async fn a_like_in_limusic_reaches_the_client() {
    let rig = Rig::new().await;
    let mut ws = rig.connect(&rig.token()).await;
    assert!(next(&mut ws).await.starts_with("40/api/v1/realtime,"));
    let (name, state) = event(&mut ws).await;
    assert_eq!((name.as_str(), &state["video"]["likeStatus"]), ("state-update", &json!(-1)));

    rig.fake.rate(Rating::Like);
    let (name, state) = event(&mut ws).await;
    assert_eq!((name.as_str(), &state["video"]["likeStatus"]), ("state-update", &json!(2)));

    // And from the client.
    let body = json!({ "command": "toggleLike" });
    let token = rig.token();
    assert_eq!(rig.post("/api/v1/command", &token, body).await.status, 204);
    assert_eq!(event(&mut ws).await.1["video"]["likeStatus"], 1);
    silent(&mut ws, 600).await;
}

#[tokio::test]
async fn updates_say_what_changed_once() {
    let rig = Rig::new().await;
    let mut ws = rig.connect(&rig.token()).await;
    next(&mut ws).await;
    event(&mut ws).await;

    // A track change is a burst of events: one update.
    rig.fake.edit(|s| {
        s.current = 1;
        s.track = Some(song("vid2", "Aerodynamic"));
        s.position = 0.0;
    });
    for _ in 0..5 {
        rig.fake.say(Change::State);
    }
    let state = event(&mut ws).await.1;
    assert_eq!(
        (&state["video"]["id"], &state["player"]["queue"]["selectedItemIndex"]),
        (&json!("vid2"), &json!(1))
    );
    silent(&mut ws, 600).await;

    for (edit, at, want) in [
        ((|s| s.playing = false) as fn(&mut Snapshot), "/player/trackState", json!(0)),
        (|s| s.volume = 0, "/player/muted", json!(true)),
        (|s| s.repeat = crate::state::RepeatMode::One, "/player/queue/repeatMode", json!(2)),
        (|s| s.shuffle = true, "/player/queue/shuffleEnabled", json!(true)),
        (|s| s.items.truncate(1), "/player/queue/items/1", Value::Null),
    ] {
        rig.fake.edit(edit);
        let state = event(&mut ws).await.1;
        assert_eq!(state.pointer(at).unwrap_or(&Value::Null), &want, "{at}");
    }
}

/// An event that leaves before the value it announces is written still ends in the right state.
#[tokio::test]
async fn a_value_written_after_its_event_is_not_missed() {
    let rig = Rig::new().await;
    let mut ws = rig.connect(&rig.token()).await;
    next(&mut ws).await;
    event(&mut ws).await;
    rig.fake.edit(|s| s.volume = 41);
    event(&mut ws).await;
    rig.fake.say(Change::State);
    tokio::time::sleep(Duration::from_millis(150)).await;
    rig.fake.state.lock().unwrap().playing = false;
    assert_eq!(event(&mut ws).await.1["player"]["trackState"], 0);
}

#[tokio::test]
async fn positions_are_slowed_down_but_seeks_are_not() {
    let rig = Rig::new().await;
    let mut ws = rig.connect(&rig.token()).await;
    next(&mut ws).await;
    event(&mut ws).await;
    rig.fake.edit(|s| s.volume = 41);
    event(&mut ws).await;
    let (start, t0) = (12.5, Instant::now());
    let mut updates = 0;
    while t0.elapsed() < Duration::from_millis(2500) {
        let at = start + t0.elapsed().as_secs_f64();
        rig.fake.state.lock().unwrap().position = at;
        rig.fake.say(Change::Position(at));
        if timeout(Duration::from_millis(100), read(&mut ws)).await.is_ok() {
            updates += 1;
        }
    }
    assert!((2..=3).contains(&updates), "{updates} updates in 2.5 s");
    rig.fake.say(Change::Position(120.0));
    let t0 = Instant::now();
    assert_eq!(event(&mut ws).await.1["player"]["videoProgress"], 120.0);
    assert!(t0.elapsed() < Duration::from_millis(300), "{:?}", t0.elapsed());
}

#[tokio::test]
async fn playlist_events() {
    let rig = Rig::new().await;
    let mut ws = rig.connect(&rig.token()).await;
    next(&mut ws).await;
    event(&mut ws).await;
    let playlist = Playlist { id: "PLnew".into(), title: "New".into() };
    rig.fake.say(Change::PlaylistCreated(playlist));
    let want = json!({ "id": "PLnew", "title": "New" });
    assert_eq!(event(&mut ws).await, ("playlist-created".into(), want));
    rig.fake.say(Change::PlaylistDeleted("PLnew".into()));
    assert_eq!(event(&mut ws).await, ("playlist-deleted".into(), json!("PLnew")));
}

#[tokio::test]
async fn revoking_an_app_closes_its_socket() {
    let rig = Rig::new().await;
    let token = rig.token();
    let mut ws = rig.connect(&token).await;
    next(&mut ws).await;
    event(&mut ws).await;
    let id = rig.auth.check(&token).unwrap();
    rig.auth.revoke(&id).unwrap();
    rig.server.disconnect(&id).await;
    assert!(next(&mut ws).await.starts_with("41/api/v1/realtime"));
    rig.fake.rate(Rating::Like);
    silent(&mut ws, 300).await;
    assert_eq!(rig.get("/api/v1/state", &token).await.status, 401);
}

#[tokio::test]
async fn a_taken_port_is_an_error_and_a_stopped_server_frees_it() {
    // As YTMDesktop does it: every interface.
    let other = std::net::TcpListener::bind("0.0.0.0:0").unwrap();
    let port = other.local_addr().unwrap().port();
    let (_dir, db) = db();
    let auth = Arc::new(Auth::new(db));
    let rig = Rig::new().await;
    let start = || server::start(port, auth.clone(), rig.fake.clone());
    assert!(matches!(start().await, Err(StartError::PortInUse)));
    drop(other);
    let first = start().await.expect("the port is free now");
    assert!(first.addr.ip().is_loopback());
    assert!(matches!(start().await, Err(StartError::PortInUse)));

    let token = rig.token_of(&auth);
    let mut ws = connect(&first, &token).await;
    next(&mut ws).await;
    event(&mut ws).await;
    first.stop().await;
    let end = timeout(Duration::from_secs(5), async { while read(&mut ws).await.is_some() {} });
    end.await.expect("stopping closes the sockets");
    start().await.expect("and the port can be taken again").stop().await;
}

/// The chain a real client goes through, driven by the official `socket.io-client`.
#[tokio::test]
#[ignore = "needs node and an npm ci in scripts/companion-e2e"]
async fn official_client() {
    let mut rig = Rig::new().await;
    rig.auth.set_open(true, Instant::now());
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/companion-e2e/client.mjs");
    let mut node = tokio::process::Command::new("node");
    let node = node.arg(script).arg(rig.server.addr.to_string()).kill_on_drop(true);
    let mut child = node.spawn().expect("node");
    timeout(Duration::from_secs(20), rig.asked.recv()).await.expect("the client asks").unwrap();
    assert!(rig.auth.answer(&rig.auth.pending()[0].id, true));

    // The script pauses once it is connected: that is the cue for the like in Limusic.
    let paused = || rig.fake.ran.lock().unwrap().contains(&Command::Pause);
    for _ in 0..200 {
        if paused() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(paused(), "the client's first command");
    rig.fake.rate(Rating::Like);
    let status = timeout(Duration::from_secs(20), child.wait()).await.expect("the script ends");
    assert!(status.unwrap().success());
}
