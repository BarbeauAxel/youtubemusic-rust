//! Last.fm: web auth flow (token), "now playing" and scrobbling.
//! API key / secret are user-provided settings; nothing is embedded in the app.

use super::scrobble::{Action, TrackInfo, Tracker};
use crate::settings::{self, LastFm, SettingsState};
use crate::state::Hub;
use md5::{Digest, Md5};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast::error::RecvError;

const API: &str = "https://ws.audioscrobbler.com/2.0/";

/// Pending auth token between `lastfm_auth_start` and `lastfm_auth_finish`.
#[derive(Default)]
pub struct PendingAuth(pub Mutex<Option<String>>);

/// `api_sig`: md5 of the params sorted by name, concatenated as name+value, followed by the secret.
/// `format` and `callback` are excluded by the caller.
pub fn sign(params: &[(&str, String)], secret: &str) -> String {
    let mut sorted: Vec<&(&str, String)> = params.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(b.0));
    let mut s = String::new();
    for (k, v) in sorted {
        s.push_str(k);
        s.push_str(v);
    }
    s.push_str(secret);
    let digest = Md5::digest(s.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

async fn call(
    http: &reqwest::Client,
    cfg: &LastFm,
    mut params: Vec<(&'static str, String)>,
    post: bool,
) -> Result<serde_json::Value, String> {
    params.push(("api_key", cfg.api_key.clone()));
    let sig = sign(&params, &cfg.api_secret);
    params.push(("api_sig", sig));
    params.push(("format", "json".to_owned()));
    let req = if post {
        http.post(API).form(&params)
    } else {
        http.get(API).query(&params)
    };
    let resp = req.send().await.map_err(|e| e.to_string())?;
    let v: serde_json::Value = resp.json().await.map_err(|e| e.to_string())?;
    if let Some(err) = v.get("error") {
        return Err(format!(
            "Last.fm error {err}: {}",
            v.get("message").and_then(|m| m.as_str()).unwrap_or("")
        ));
    }
    Ok(v)
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!("youtubemusic-rust/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())
}

async fn send_now_playing(
    http: &reqwest::Client,
    cfg: &LastFm,
    t: &TrackInfo,
) -> Result<(), String> {
    let mut p = vec![
        ("method", "track.updateNowPlaying".to_owned()),
        ("artist", t.artist.clone()),
        ("track", t.title.clone()),
        ("sk", cfg.session_key.clone()),
    ];
    if !t.album.is_empty() {
        p.push(("album", t.album.clone()));
    }
    if t.duration > 0 {
        p.push(("duration", t.duration.to_string()));
    }
    call(http, cfg, p, true).await.map(|_| ())
}

async fn send_scrobble(
    http: &reqwest::Client,
    cfg: &LastFm,
    t: &TrackInfo,
    ts: i64,
) -> Result<(), String> {
    let mut p = vec![
        ("method", "track.scrobble".to_owned()),
        ("artist[0]", t.artist.clone()),
        ("track[0]", t.title.clone()),
        ("timestamp[0]", ts.to_string()),
        ("sk", cfg.session_key.clone()),
    ];
    if !t.album.is_empty() {
        p.push(("album[0]", t.album.clone()));
    }
    call(http, cfg, p, true).await.map(|_| ())
}

pub fn start(app: &AppHandle, cfg: &LastFm) -> Option<JoinHandle<()>> {
    if !cfg.enabled
        || cfg.api_key.is_empty()
        || cfg.api_secret.is_empty()
        || cfg.session_key.is_empty()
    {
        return None;
    }
    let cfg = cfg.clone();
    let hub = app.state::<Arc<Hub>>().inner().clone();
    let mut rx = hub.subscribe();
    Some(tauri::async_runtime::spawn(async move {
        let http = match client() {
            Ok(c) => c,
            Err(e) => {
                tracing::error!("lastfm http client: {e}");
                return;
            }
        };
        let epoch = Instant::now();
        let mut tracker = Tracker::default();
        loop {
            let s = match rx.recv().await {
                Ok(s) => s,
                Err(RecvError::Lagged(_)) => hub.snapshot(),
                Err(RecvError::Closed) => break,
            };
            let unix = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            for action in tracker.update(&s, epoch.elapsed().as_secs_f64(), unix) {
                let r = match &action {
                    Action::NowPlaying(t) => send_now_playing(&http, &cfg, t).await,
                    Action::Scrobble(t, ts) => send_scrobble(&http, &cfg, t, *ts).await,
                };
                match r {
                    Ok(()) => tracing::info!("lastfm: {action:?} ok"),
                    Err(e) => tracing::warn!("lastfm: {e}"),
                }
            }
        }
    }))
}

// ---- auth commands ----

#[tauri::command]
pub async fn lastfm_auth_start(app: AppHandle) -> Result<(), String> {
    let cfg = settings::current(&app).lastfm;
    if cfg.api_key.is_empty() || cfg.api_secret.is_empty() {
        return Err("Enter your Last.fm API key and secret first".into());
    }
    let http = client()?;
    let v = call(
        &http,
        &cfg,
        vec![("method", "auth.getToken".to_owned())],
        false,
    )
    .await?;
    let token = v
        .get("token")
        .and_then(|t| t.as_str())
        .ok_or("no token in response")?
        .to_owned();
    let url = format!(
        "https://www.last.fm/api/auth/?api_key={}&token={}",
        cfg.api_key, token
    );
    *app.state::<PendingAuth>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(token);
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn lastfm_auth_finish(app: AppHandle) -> Result<settings::Settings, String> {
    let token = app
        .state::<PendingAuth>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or("Start the connection first")?;
    let cfg = settings::current(&app).lastfm;
    let http = client()?;
    let v = call(
        &http,
        &cfg,
        vec![("method", "auth.getSession".to_owned()), ("token", token)],
        false,
    )
    .await?;
    let session = v.get("session").ok_or("no session in response")?;
    let key = session
        .get("key")
        .and_then(|k| k.as_str())
        .ok_or("no session key")?
        .to_owned();
    let name = session
        .get("name")
        .and_then(|k| k.as_str())
        .unwrap_or("")
        .to_owned();
    *app.state::<PendingAuth>()
        .0
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;

    let state = app.state::<SettingsState>();
    let old = state.get();
    let new = state.update(|s| {
        s.lastfm.session_key = key;
        s.lastfm.username = name;
    });
    settings::save(&app, &new);
    crate::apply::apply(&app, &old, &new);
    Ok(new)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_sorts_params_and_appends_secret() {
        // md5("api_keyxxxmethodauth.getTokensecret") computed independently
        let p = [
            ("method", "auth.getToken".to_owned()),
            ("api_key", "xxx".to_owned()),
        ];
        let expected: String = Md5::digest(b"api_keyxxxmethodauth.getTokensecret")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sign(&p, "secret"), expected);
        assert_eq!(sign(&p, "secret").len(), 32);
    }

    #[test]
    fn md5_known_vector() {
        let h: String = Md5::digest(b"")
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(h, "d41d8cd98f00b204e9800998ecf8427e");
    }
}
