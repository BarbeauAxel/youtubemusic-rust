//! Companion server: local HTTP + WebSocket API (state in real time, commands).
//! Off by default, bound to 127.0.0.1, every call needs a token obtained through an
//! authorization the user confirms inside the app. See docs/COMPANION_API.md.

use crate::player::{self, PlayerCmd};
use crate::settings::{self, AuthorizedClient, Companion, SettingsState};
use crate::state::{Hub, PlayerState};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};
use tokio::sync::{broadcast::error::RecvError, watch};

struct Pending {
    app_id: String,
    app_name: String,
    code: String,
    decision: Option<bool>,
    token: Option<String>,
}

/// Pending authorization request (at most one at a time).
#[derive(Default)]
pub struct PendingAuthz(Mutex<Option<Pending>>);

#[derive(Clone)]
struct Ctx {
    app: AppHandle,
    hub: Arc<Hub>,
    port: u16,
    shutdown: watch::Receiver<bool>,
}

/// Sender dropped (task aborted) => every WebSocket loop sees the channel close and stops.
struct ShutdownGuard(#[allow(dead_code)] watch::Sender<bool>);

pub fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    if getrandom::fill(&mut buf).is_err() {
        // Extremely unlikely; fall back to something non-guessable enough for a refusal path.
        return String::new();
    }
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

fn random_code() -> String {
    let mut b = [0u8; 4];
    let _ = getrandom::fill(&mut b);
    format!("{:04}", u32::from_le_bytes(b) % 10_000)
}

/// Constant-time-ish equality for tokens.
fn ct_eq(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)?
        .to_str()
        .ok()?
        .strip_prefix("Bearer ")
}

fn authorized(ctx: &Ctx, token: Option<&str>) -> bool {
    let Some(token) = token.filter(|t| !t.is_empty()) else {
        return false;
    };
    settings::current(&ctx.app)
        .companion
        .clients
        .iter()
        .any(|c| ct_eq(&c.token, token))
}

/// Blocks DNS-rebinding: only accept `Host: 127.0.0.1:<port>` / `localhost:<port>`.
async fn host_guard(State(ctx): State<Ctx>, req: Request, next: Next) -> Response {
    let ok = req
        .headers()
        .get(header::HOST)
        .and_then(|h| h.to_str().ok())
        .is_some_and(|h| host_allowed(h, ctx.port));
    if ok {
        next.run(req).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

pub fn host_allowed(host: &str, port: u16) -> bool {
    let host = host.to_ascii_lowercase();
    host == format!("127.0.0.1:{port}")
        || host == format!("localhost:{port}")
        || host == format!("[::1]:{port}")
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CodeReq {
    app_id: String,
    app_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TokenReq {
    app_id: String,
    code: String,
}

#[derive(Deserialize)]
struct CmdReq {
    command: String,
    value: Option<f64>,
}

#[derive(Deserialize)]
struct TokenQuery {
    token: Option<String>,
}

fn valid_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

async fn request_code(State(ctx): State<Ctx>, Json(req): Json<CodeReq>) -> Response {
    if !valid_id(&req.app_id) || req.app_name.is_empty() || req.app_name.len() > 64 {
        return (StatusCode::BAD_REQUEST, "invalid appId/appName").into_response();
    }
    let authz = ctx.app.state::<PendingAuthz>();
    let code = random_code();
    {
        let mut g = authz.0.lock().unwrap_or_else(|e| e.into_inner());
        // A pending request blocks new ones only while its prompt window is still open.
        if g.as_ref().is_some_and(|p| p.decision.is_none())
            && ctx.app.get_webview_window("authorize").is_some()
        {
            return (
                StatusCode::TOO_MANY_REQUESTS,
                "an authorization is already pending",
            )
                .into_response();
        }
        *g = Some(Pending {
            app_id: req.app_id,
            app_name: req.app_name.chars().filter(|c| !c.is_control()).collect(),
            code: code.clone(),
            decision: None,
            token: None,
        });
    }
    crate::windows::open_authorize(&ctx.app);
    Json(serde_json::json!({ "code": code })).into_response()
}

async fn request_token(State(ctx): State<Ctx>, Json(req): Json<TokenReq>) -> Response {
    let authz = ctx.app.state::<PendingAuthz>();
    let mut g = authz.0.lock().unwrap_or_else(|e| e.into_inner());
    let Some(p) = g.as_mut() else {
        return (StatusCode::NOT_FOUND, "no request").into_response();
    };
    if p.app_id != req.app_id || !ct_eq(&p.code, &req.code) {
        return (StatusCode::FORBIDDEN, "wrong appId or code").into_response();
    }
    match p.decision {
        None => (
            StatusCode::ACCEPTED,
            Json(serde_json::json!({ "status": "pending" })),
        )
            .into_response(),
        Some(false) => {
            *g = None;
            (StatusCode::FORBIDDEN, "denied").into_response()
        }
        Some(true) => {
            let token = p.token.take().unwrap_or_default();
            *g = None;
            Json(serde_json::json!({ "token": token })).into_response()
        }
    }
}

async fn get_state(State(ctx): State<Ctx>, headers: HeaderMap) -> Response {
    if !authorized(&ctx, bearer(&headers)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Json(ctx.hub.snapshot()).into_response()
}

async fn post_command(
    State(ctx): State<Ctx>,
    headers: HeaderMap,
    Json(req): Json<CmdReq>,
) -> Response {
    if !authorized(&ctx, bearer(&headers)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    match PlayerCmd::parse(&req.command, req.value) {
        Some(cmd) => {
            player::run(&ctx.app, cmd);
            StatusCode::NO_CONTENT.into_response()
        }
        None => (StatusCode::BAD_REQUEST, "unknown command").into_response(),
    }
}

async fn realtime(
    State(ctx): State<Ctx>,
    headers: HeaderMap,
    Query(q): Query<TokenQuery>,
    ws: WebSocketUpgrade,
) -> Response {
    let token = bearer(&headers).map(str::to_owned).or(q.token);
    if !authorized(&ctx, token.as_deref()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    ws.on_upgrade(move |socket| ws_loop(ctx, socket))
}

#[derive(Serialize)]
struct StateMsg<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    state: &'a PlayerState,
}

async fn ws_send(socket: &mut WebSocket, s: &PlayerState) -> bool {
    match serde_json::to_string(&StateMsg {
        kind: "state",
        state: s,
    }) {
        Ok(txt) => socket.send(Message::Text(txt.into())).await.is_ok(),
        Err(_) => false,
    }
}

async fn ws_loop(ctx: Ctx, mut socket: WebSocket) {
    let mut rx = ctx.hub.subscribe();
    let mut shutdown = ctx.shutdown.clone();
    if !ws_send(&mut socket, &ctx.hub.snapshot()).await {
        return;
    }
    loop {
        tokio::select! {
            _ = shutdown.changed() => break,
            s = rx.recv() => match s {
                Ok(s) => if !ws_send(&mut socket, &s).await { break },
                Err(RecvError::Lagged(_)) => { if !ws_send(&mut socket, &ctx.hub.snapshot()).await { break } }
                Err(RecvError::Closed) => break,
            },
            msg = socket.recv() => match msg {
                Some(Ok(Message::Text(t))) => {
                    if let Ok(c) = serde_json::from_str::<CmdReq>(&t) {
                        if let Some(cmd) = PlayerCmd::parse(&c.command, c.value) {
                            player::run(&ctx.app, cmd);
                        }
                    }
                }
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => break,
                Some(Ok(_)) => {}
            },
        }
    }
}

pub fn start(app: &AppHandle, cfg: &Companion) -> Option<JoinHandle<()>> {
    if !cfg.enabled {
        return None;
    }
    let port = cfg.port;
    let app = app.clone();
    Some(tauri::async_runtime::spawn(async move {
        let (tx, rx) = watch::channel(false);
        let _guard = ShutdownGuard(tx);
        let ctx = Ctx {
            hub: app.state::<Arc<Hub>>().inner().clone(),
            app,
            port,
            shutdown: rx,
        };
        let router = Router::new()
            .route("/api/v1/auth/requestcode", post(request_code))
            .route("/api/v1/auth/request", post(request_token))
            .route("/api/v1/state", get(get_state))
            .route("/api/v1/command", post(post_command))
            .route("/api/v1/realtime", get(realtime))
            .layer(middleware::from_fn_with_state(ctx.clone(), host_guard))
            .with_state(ctx);
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                tracing::error!("companion server cannot bind {addr}: {e}");
                return;
            }
        };
        tracing::info!("companion server listening on {addr}");
        if let Err(e) = axum::serve(listener, router).await {
            tracing::error!("companion server: {e}");
        }
    }))
}

// ---- commands used by the authorization window ----

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingInfo {
    app_name: String,
    code: String,
}

#[tauri::command]
pub fn companion_pending(app: AppHandle) -> Option<PendingInfo> {
    let authz = app.state::<PendingAuthz>();
    let g = authz.0.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref()
        .filter(|p| p.decision.is_none())
        .map(|p| PendingInfo {
            app_name: p.app_name.clone(),
            code: p.code.clone(),
        })
}

#[tauri::command]
pub fn companion_resolve(app: AppHandle, allow: bool) {
    let client = {
        let authz = app.state::<PendingAuthz>();
        let mut g = authz.0.lock().unwrap_or_else(|e| e.into_inner());
        let Some(p) = g.as_mut().filter(|p| p.decision.is_none()) else {
            return;
        };
        p.decision = Some(allow);
        if allow {
            let token = random_hex(32);
            if token.is_empty() {
                p.decision = Some(false);
                None
            } else {
                p.token = Some(token.clone());
                Some(AuthorizedClient {
                    id: p.app_id.clone(),
                    name: p.app_name.clone(),
                    token,
                })
            }
        } else {
            None
        }
    };
    if let Some(client) = client {
        let state = app.state::<SettingsState>();
        let new = state.update(|s| {
            s.companion.clients.retain(|c| c.id != client.id);
            s.companion.clients.push(client);
        });
        settings::save(&app, &new);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_guard_rules() {
        assert!(host_allowed("127.0.0.1:9863", 9863));
        assert!(host_allowed("LOCALHOST:9863", 9863));
        assert!(!host_allowed("evil.com:9863", 9863));
        assert!(!host_allowed("127.0.0.1.evil.com:9863", 9863));
        assert!(!host_allowed("127.0.0.1:1234", 9863));
    }

    #[test]
    fn ids_and_tokens() {
        assert!(valid_id("my-app_1.0"));
        assert!(!valid_id(""));
        assert!(!valid_id("a b"));
        assert_eq!(random_hex(32).len(), 64);
        assert!(ct_eq("abc", "abc") && !ct_eq("abc", "abd") && !ct_eq("abc", "ab"));
        assert_eq!(random_code().len(), 4);
    }
}
