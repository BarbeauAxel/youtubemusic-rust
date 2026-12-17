//! `#[tauri::command]`s. Only `player_report` is reachable from the remote page
//! (see capabilities/ytm-remote.json); everything else is for local windows.

use crate::player::{self, PlayerCmd};
use crate::settings::{self, Settings, SettingsState};
use crate::state::{Hub, PlayerReport, PlayerState};
use crate::{apply, windows};
use serde::Serialize;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager, State, Window};

type CmdResult<T> = Result<T, String>;

#[tauri::command]
pub fn player_report(app: AppHandle, hub: State<'_, Arc<Hub>>, report: PlayerReport) {
    if let Some(snapshot) = hub.report(report) {
        tracing::debug!(
            "player: {} - {} | playing={} pos={:.0}/{:.0} vol={} like={:?} cover={}",
            snapshot.artist,
            snapshot.title,
            snapshot.playing,
            snapshot.position,
            snapshot.duration,
            snapshot.volume,
            snapshot.like,
            !snapshot.cover.is_empty()
        );
        // Only the mini player listens; skip the work if it is not open.
        if app.get_webview_window("miniplayer").is_some() {
            let _ = app.emit_to("miniplayer", "player-state", snapshot);
        }
    }
}

#[tauri::command]
pub fn state_get(hub: State<'_, Arc<Hub>>) -> PlayerState {
    hub.snapshot()
}

#[tauri::command]
pub fn player_cmd(app: AppHandle, cmd: String, arg: Option<f64>) -> CmdResult<()> {
    let parsed = PlayerCmd::parse(&cmd, arg).ok_or_else(|| format!("unknown command: {cmd}"))?;
    player::run(&app, parsed);
    Ok(())
}

#[tauri::command]
pub fn win_minimize(window: Window) {
    let _ = window.minimize();
}

#[tauri::command]
pub fn win_toggle_maximize(window: Window) {
    let r = if window.is_maximized().unwrap_or(false) {
        window.unmaximize()
    } else {
        window.maximize()
    };
    if let Err(e) = r {
        tracing::warn!("maximize: {e}");
    }
}

#[tauri::command]
pub fn win_is_maximized(window: Window) -> bool {
    window.is_maximized().unwrap_or(false)
}

#[tauri::command]
pub fn win_close(window: Window) {
    let _ = window.close();
}

#[tauri::command]
pub fn nav_back(app: AppHandle) {
    player::eval_in_ytm(&app, "history.back()");
}

#[tauri::command]
pub fn nav_forward(app: AppHandle) {
    player::eval_in_ytm(&app, "history.forward()");
}

#[tauri::command]
pub fn nav_home(app: AppHandle) {
    player::eval_in_ytm(&app, &format!("location.href={:?}", windows::HOME_URL));
}

#[tauri::command]
pub fn open_settings(app: AppHandle) {
    windows::open_settings(&app);
}

#[tauri::command]
pub fn miniplayer_toggle(app: AppHandle) {
    windows::toggle_miniplayer(&app);
}

#[tauri::command]
pub fn settings_get(state: State<'_, SettingsState>) -> Settings {
    state.get()
}

#[tauri::command]
pub fn settings_set(
    app: AppHandle,
    state: State<'_, SettingsState>,
    mut new: Settings,
) -> Settings {
    let old = state.get();
    // Server-managed fields are never taken from the UI.
    new.window = old.window.clone();
    new.companion.clients = new
        .companion
        .clients
        .iter()
        .filter_map(|c| old.companion.clients.iter().find(|o| o.id == c.id).cloned())
        .collect();
    new.sanitize();
    state.set(new.clone());
    settings::save(&app, &new);
    apply::apply(&app, &old, &new);
    new
}

#[derive(Serialize)]
pub struct AppInfo {
    pub name: &'static str,
    pub version: &'static str,
}

#[tauri::command]
pub fn app_info() -> AppInfo {
    AppInfo {
        name: "YouTube Music Rust",
        version: env!("CARGO_PKG_VERSION"),
    }
}
