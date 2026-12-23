//! The HTTP and Socket.IO server: YTMDesktop's companion API v1, on loopback only.
//!
//! Routes, answers and order of checks follow YTMDesktop's
//! `src/main/integrations/companion-server/api/v1/index.ts`. Two things are stricter on purpose:
//! it listens on 127.0.0.1 rather than on every interface, and it refuses a `Host` that is not
//! this computer, so a web page can't reach it through a DNS name that resolves here.

use std::convert::Infallible;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures_util::future::BoxFuture;
use http_body_util::{combinators::UnsyncBoxBody, BodyExt, Full, Limited};
use hyper::body::{Body, Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::{service_fn, Service};
use hyper::{header, HeaderMap, Method, Request, Response, StatusCode};
use hyper_util::rt::{TokioIo, TokioTimer};
use serde::Deserialize;
use serde_json::{json, Value};
use socketioxide::extract::{SocketRef, TryData};
use socketioxide::handler::ConnectHandler;
use socketioxide::{SocketIo, TransportType};
use tokio::net::{TcpListener, TcpSocket};
use tokio::sync::mpsc;
use tokio::task::{JoinHandle, JoinSet};

use super::auth::{AppInfo, Auth, Ticket};
use super::command::Command;
use super::error::ApiError;
use super::limits::{Limits, Route};
use super::model::{transform, Playlist, Snapshot};
use super::realtime::{self, Change, NAMESPACE};

/// How long the user has to answer an app, YTMDesktop's.
const APPROVAL: Duration = Duration::from_secs(30);
const MAX_BODY: usize = 64 * 1024;

type Answer = Response<UnsyncBoxBody<Bytes, Infallible>>;

/// What the server needs from the app. A trait so the tests can stand in for the player.
pub trait Host: Send + Sync + 'static {
    fn snapshot(&self) -> BoxFuture<'_, Snapshot>;
    fn playlists(&self) -> BoxFuture<'_, Result<Vec<Playlist>, ApiError>>;
    fn run(&self, command: Command) -> BoxFuture<'_, Result<(), ApiError>>;
    /// Something the settings tab shows moved: a request came or went, an app was authorized.
    fn changed(&self);
    /// An app waits for the user's approval.
    fn asked(&self);
}

pub struct Shared {
    pub auth: Arc<Auth>,
    pub host: Arc<dyn Host>,
    limits: Limits,
    approval: Duration,
}

#[derive(Debug)]
pub enum StartError {
    /// Another program has the port, YTMDesktop itself most of the time.
    PortInUse,
    Io(io::Error),
}

impl From<io::Error> for StartError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::AddrInUse => Self::PortInUse,
            _ => Self::Io(e),
        }
    }
}

pub struct Server {
    pub addr: SocketAddr,
    pub feed: mpsc::UnboundedSender<Change>,
    io: SocketIo,
    tasks: [JoinHandle<()>; 2],
}

/// Start on `127.0.0.1:port` (0 picks a free one, for the tests).
pub async fn start(port: u16, auth: Arc<Auth>, host: Arc<dyn Host>) -> Result<Server, StartError> {
    start_with(port, auth, host, APPROVAL).await
}

pub async fn start_with(
    port: u16,
    auth: Arc<Auth>,
    host: Arc<dyn Host>,
    approval: Duration,
) -> Result<Server, StartError> {
    let listener = listen(port)?;
    let addr = listener.local_addr()?;
    let shared = Arc::new(Shared { auth, host, limits: Limits::default(), approval });
    let (svc, io) = SocketIo::builder().transports([TransportType::Websocket]).build_svc();

    // Nothing lives on the default namespace; YTMDesktop drops whoever joins it.
    io.ns("/", |s: SocketRef| async move {
        let _ = s.disconnect();
    });
    let (on_connect, gate) = (shared.clone(), shared.clone());
    let connected = move |s: SocketRef, TryData(auth): TryData<SocketAuth>| {
        let shared = on_connect.clone();
        async move { realtime::connected(s, &auth.unwrap_or_default().token, &shared).await }
    };
    let authenticated = move |TryData(auth): TryData<SocketAuth>| {
        let shared = gate.clone();
        async move {
            let token = auth.unwrap_or_default().token;
            shared.auth.check(&token).map(|_| ()).ok_or(Unauthenticated)
        }
    };
    io.ns(NAMESPACE, connected.with(authenticated));

    let (feed, changes) = mpsc::unbounded_channel();
    let tasks = [
        tokio::spawn(accept(listener, shared.clone(), svc, io.clone())),
        tokio::spawn(realtime::broadcast(shared, io.clone(), changes)),
    ];
    Ok(Server { addr, feed, io, tasks })
}

impl Server {
    pub async fn stop(self) {
        self.io.close().await;
        for task in &self.tasks {
            task.abort();
        }
        // The port is free once the listener is dropped, which aborting only asks for.
        for task in self.tasks {
            let _ = task.await;
        }
    }

    /// Close the live connections of a revoked app.
    pub async fn disconnect(&self, grant: &str) {
        disconnect(&self.io, grant).await;
    }
}

async fn disconnect(io: &SocketIo, grant: &str) {
    if let Some(ns) = io.of(NAMESPACE) {
        let _ = ns.within(grant.to_owned()).disconnect().await;
    }
}

/// YTMDesktop listens on `0.0.0.0`, and Windows lets a second program take `127.0.0.1` on the same
/// port: both would run, each getting some of the requests. Binding every interface first, without
/// ever listening on it, is what tells that the port is taken.
fn listen(port: u16) -> Result<TcpListener, StartError> {
    if port != 0 {
        TcpSocket::new_v4()?.bind((Ipv4Addr::UNSPECIFIED, port).into())?;
    }
    let socket = TcpSocket::new_v4()?;
    // A restart right after a stop finds its old connections in TIME_WAIT. On Windows the same
    // option means something else (sharing the port), and isn't needed.
    #[cfg(not(windows))]
    socket.set_reuseaddr(true)?;
    socket.bind((Ipv4Addr::LOCALHOST, port).into())?;
    Ok(socket.listen(64)?)
}

#[derive(Default, Deserialize)]
struct SocketAuth {
    #[serde(default)]
    token: String,
}

/// The connect error. Clients look for the code (Macro Deck) or show the sentence.
#[derive(Debug)]
struct Unauthenticated;

impl std::fmt::Display for Unauthenticated {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("UNAUTHENTICATED: Authentication not provided or invalid")
    }
}

impl std::error::Error for Unauthenticated {}

async fn accept<S, B>(listener: TcpListener, shared: Arc<Shared>, svc: S, io: SocketIo)
where
    S: Service<Request<Incoming>, Response = Response<B>, Error = Infallible>,
    S: Clone + Send + Sync + 'static,
    S::Future: Send,
    B: Body<Data = Bytes> + Send + 'static,
{
    // Dropped with this task, which closes the plain HTTP connections with the server.
    let mut connections = JoinSet::new();
    loop {
        while connections.try_join_next().is_some() {}
        let stream = match listener.accept().await {
            Ok((stream, _)) => stream,
            Err(e) => {
                tracing::warn!(error = %e, "companion server: accept failed");
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let (shared, svc, io) = (shared.clone(), svc.clone(), io.clone());
        connections.spawn(async move {
            let service = service_fn(move |req: Request<Incoming>| {
                let (shared, svc, io) = (shared.clone(), svc.clone(), io.clone());
                async move {
                    if !local_host(req.headers()) {
                        return Ok::<_, Infallible>(refused());
                    }
                    if req.uri().path().starts_with("/socket.io") {
                        // Its body is empty or a short error, and can't fail once built.
                        let Ok(answer) = svc.call(req).await;
                        return Ok(answer.map(|b| {
                            b.map_err(|_| -> Infallible { unreachable!("in-memory body") })
                                .boxed_unsync()
                        }));
                    }
                    Ok(route(req, &shared, &io).await)
                }
            });
            let _ = http1::Builder::new()
                .timer(TokioTimer::new())
                .header_read_timeout(Duration::from_secs(15))
                .serve_connection(TokioIo::new(stream), service)
                .with_upgrades()
                .await;
        });
    }
}

/// Whether the request names this computer. A page on `evil.example` that made its own name
/// resolve to 127.0.0.1 still sends `Host: evil.example`.
fn local_host(headers: &HeaderMap) -> bool {
    let mut hosts = headers.get_all(header::HOST).iter();
    let (Some(host), None) = (hosts.next(), hosts.next()) else { return false };
    let Ok(host) = host.to_str() else { return false };
    let name = match host.rsplit_once(':') {
        Some((name, port)) if port.parse::<u16>().is_ok() => name,
        Some(_) => return false,
        None => host,
    };
    name == "127.0.0.1" || name.eq_ignore_ascii_case("localhost")
}

fn refused() -> Answer {
    json_answer(
        StatusCode::FORBIDDEN,
        &json!({ "statusCode": 403, "error": "Forbidden", "message": "Host not allowed" }),
    )
}

// --- routes ----------------------------------------------------------------------------------

async fn route(req: Request<Incoming>, shared: &Arc<Shared>, io: &SocketIo) -> Answer {
    let path = req.uri().path().to_owned();
    let result = match (req.method(), path.as_str()) {
        (&Method::GET, "/metadata") => ok(&json!({ "apiVersions": ["v1"] })),
        (&Method::POST, "/api/v1/auth/requestcode") => request_code(req, shared).await,
        (&Method::POST, "/api/v1/auth/request") => request_token(req, shared, io).await,
        (&Method::GET, "/api/v1/playlists") => playlists(req, shared).await,
        (&Method::GET, "/api/v1/state") => state(req, shared).await,
        (&Method::POST, "/api/v1/command") => command(req, shared).await,
        (method, path) => {
            let message = format!("Route {method}:{path} not found");
            let body = json!({ "message": message, "error": "Not Found", "statusCode": 404 });
            return json_answer(StatusCode::NOT_FOUND, &body);
        }
    };
    result.unwrap_or_else(|refusal| match refusal {
        Refusal::Error(e) => json_answer(e.status, &e.body()),
        Refusal::Unauthorized => {
            json_answer(StatusCode::UNAUTHORIZED, &json!({ "error": "UNAUTHORIZED" }))
        }
        Refusal::TooMany(wait) => too_many(wait),
    })
}

enum Refusal {
    Error(ApiError),
    /// A missing or unknown token.
    Unauthorized,
    TooMany(Duration),
}

impl From<ApiError> for Refusal {
    fn from(e: ApiError) -> Self {
        Self::Error(e)
    }
}

type Outcome = Result<Answer, Refusal>;

async fn request_code(req: Request<Incoming>, shared: &Arc<Shared>) -> Outcome {
    shared.limits.take(Route::RequestCode, "", Instant::now()).map_err(Refusal::TooMany)?;
    let body = read_json(req).await?;
    let app = AppInfo {
        app_id: text(&body, "appId", valid_app_id)?,
        app_name: text(&body, "appName", |s| (2..=48).contains(&s.encode_utf16().count()))?,
        app_version: text(&body, "appVersion", valid_version)?,
    };
    let code = shared.auth.issue_code(app, Instant::now())?;
    ok(&json!({ "code": code }))
}

/// Takes the question back when the handler ends, answered or not: hyper drops the handler when
/// the client hangs up, and the prompt has to go with it.
struct Asking {
    ticket: Option<Ticket>,
    shared: Arc<Shared>,
}

impl Drop for Asking {
    fn drop(&mut self) {
        self.ticket = None;
        self.shared.host.changed();
    }
}

async fn request_token(req: Request<Incoming>, shared: &Arc<Shared>, io: &SocketIo) -> Outcome {
    shared.limits.take(Route::RequestToken, "", Instant::now()).map_err(Refusal::TooMany)?;
    let body = read_json(req).await?;
    let app_id = text(&body, "appId", valid_app_id)?;
    let code = text(&body, "code", |s| s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit()))?;

    let (ticket, answered) = shared.auth.ask(&app_id, &code, Instant::now())?;
    let app = ticket.request.app.clone();
    let asking = Asking { ticket: Some(ticket), shared: shared.clone() };
    shared.host.asked();
    let allowed = matches!(tokio::time::timeout(shared.approval, answered).await, Ok(Ok(true)));
    if !allowed {
        return Err(ApiError::authorization_denied().into());
    }
    let (token, replaced) = shared.auth.grant(app)?;
    drop(asking);
    if let Some(old) = replaced {
        disconnect(io, &old).await;
    }
    ok(&json!({ "token": token }))
}

async fn playlists(req: Request<Incoming>, shared: &Arc<Shared>) -> Outcome {
    let client = authorize(&req, shared)?;
    shared.limits.take(Route::Playlists, &client, Instant::now()).map_err(Refusal::TooMany)?;
    ok(&shared.host.playlists().await?)
}

async fn state(req: Request<Incoming>, shared: &Arc<Shared>) -> Outcome {
    let client = authorize(&req, shared)?;
    shared.limits.take(Route::State, &client, Instant::now()).map_err(Refusal::TooMany)?;
    ok(&transform(&shared.host.snapshot().await))
}

async fn command(req: Request<Incoming>, shared: &Arc<Shared>) -> Outcome {
    let client = authorize(&req, shared)?;
    let body = read_json(req).await?;
    shared.limits.take(Route::Command, &client, Instant::now()).map_err(Refusal::TooMany)?;
    let state = transform(&shared.host.snapshot().await);
    shared.host.run(Command::parse(&body, &state)?).await?;
    let mut answer = Response::new(Full::default().boxed_unsync());
    *answer.status_mut() = StatusCode::NO_CONTENT;
    Ok(answer)
}

// --- requests --------------------------------------------------------------------------------

/// The grant behind the `Authorization` header: the token as it is, with no `Bearer`.
fn authorize(req: &Request<Incoming>, shared: &Shared) -> Result<String, Refusal> {
    let token = req.headers().get(header::AUTHORIZATION).and_then(|v| v.to_str().ok());
    token.and_then(|t| shared.auth.check(t)).ok_or(Refusal::Unauthorized)
}

/// Only `application/json`: a web page can't send that to another origin without asking first,
/// and nothing here answers such a question (no CORS).
async fn read_json(req: Request<Incoming>) -> Result<Value, ApiError> {
    let kind = req.headers().get(header::CONTENT_TYPE).and_then(|v| v.to_str().ok());
    let kind = kind.and_then(|k| k.split(';').next()).unwrap_or_default().trim();
    if !kind.eq_ignore_ascii_case("application/json") {
        return Err(ApiError::unsupported_media_type());
    }
    let body = Limited::new(req.into_body(), MAX_BODY).collect().await;
    let body = body.map_err(|_| ApiError::body_too_large())?.to_bytes();
    let body: Value = serde_json::from_slice(&body).map_err(|_| ApiError::bad_json())?;
    if !body.is_object() {
        return Err(ApiError::validation("body must be object"));
    }
    Ok(body)
}

fn text(body: &Value, name: &str, valid: impl Fn(&str) -> bool) -> Result<String, ApiError> {
    let Some(value) = body.get(name) else {
        let message = format!("body must have required property '{name}'");
        return Err(ApiError::validation(message));
    };
    match value.as_str() {
        Some(s) if valid(s) => Ok(s.to_owned()),
        _ => Err(ApiError::validation(format!("body/{name} must match pattern"))),
    }
}

fn valid_app_id(s: &str) -> bool {
    let ok = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-';
    (2..=32).contains(&s.len()) && s.bytes().all(ok)
}

/// Semantic versioning, with the regular expression semver.org publishes and YTMDesktop uses.
fn valid_version(s: &str) -> bool {
    static SEMVER: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(concat!(
            r"^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)",
            r"(?:-((?:0|[1-9][0-9]*|[0-9]*[a-zA-Z-][0-9a-zA-Z-]*)",
            r"(?:\.(?:0|[1-9][0-9]*|[0-9]*[a-zA-Z-][0-9a-zA-Z-]*))*))?",
            r"(?:\+([0-9a-zA-Z-]+(?:\.[0-9a-zA-Z-]+)*))?$",
        ))
        .expect("static regex")
    });
    s.len() <= 128 && SEMVER.is_match(s)
}

// --- answers ---------------------------------------------------------------------------------

fn ok(body: &impl serde::Serialize) -> Outcome {
    Ok(json_answer(StatusCode::OK, body))
}

fn json_answer(status: StatusCode, body: &impl serde::Serialize) -> Answer {
    let body = serde_json::to_vec(body).unwrap_or_default();
    let mut answer = Response::new(Full::new(Bytes::from(body)).boxed_unsync());
    *answer.status_mut() = status;
    let json = header::HeaderValue::from_static("application/json; charset=utf-8");
    answer.headers_mut().insert(header::CONTENT_TYPE, json);
    answer
}

fn too_many(wait: Duration) -> Answer {
    // Rounded up, so a client that waits exactly this long is let through.
    let secs = wait.as_millis().div_ceil(1000).max(1) as u64;
    let unit = if secs == 1 { "second" } else { "seconds" };
    let message = format!("Rate limit exceeded, retry in {secs} {unit}");
    let body = json!({ "statusCode": 429, "error": "Too Many Requests", "message": message });
    let mut answer = json_answer(StatusCode::TOO_MANY_REQUESTS, &body);
    answer.headers_mut().insert(header::RETRY_AFTER, secs.into());
    answer
}
