//! Persistent settings (one JSON document in the Tauri store).
//! Third-party credentials (Last.fm key/secret, Discord app id) are ALWAYS user-provided
//! and empty by default: nothing secret ever lives in the repository.

use serde::{Deserialize, Serialize};
use std::sync::RwLock;
use tauri::{AppHandle, Manager};
use tauri_plugin_store::StoreExt;

pub const STORE_FILE: &str = "settings.json";
const KEY: &str = "settings";
const MAX_CSS_BYTES: usize = 200_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct General {
    pub autostart: bool,
    pub start_minimized: bool,
    pub close_to_tray: bool,
    pub block_ads: bool,
    pub custom_css: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            autostart: false,
            start_minimized: false,
            close_to_tray: true,
            block_ads: true,
            custom_css: String::new(),
        }
    }
}

/// Accelerator strings ("CommandOrControl+Alt+P"); empty = disabled.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Shortcuts {
    pub play_pause: String,
    pub next: String,
    pub previous: String,
    pub volume_up: String,
    pub volume_down: String,
    pub like: String,
}

impl Default for Shortcuts {
    fn default() -> Self {
        Self {
            play_pause: String::new(),
            next: String::new(),
            previous: String::new(),
            volume_up: String::new(),
            volume_down: String::new(),
            like: String::new(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Discord {
    pub enabled: bool,
    pub app_id: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LastFm {
    pub enabled: bool,
    pub api_key: String,
    pub api_secret: String,
    pub session_key: String,
    pub username: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct AuthorizedClient {
    pub id: String,
    pub name: String,
    pub token: String,
}

impl Default for AuthorizedClient {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            token: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Companion {
    pub enabled: bool,
    pub port: u16,
    pub clients: Vec<AuthorizedClient>,
}

impl Default for Companion {
    fn default() -> Self {
        Self {
            enabled: false,
            port: 9863,
            clients: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct WindowGeometry {
    pub width: u32,
    pub height: u32,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub maximized: bool,
}

impl Default for WindowGeometry {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 800,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub general: General,
    pub shortcuts: Shortcuts,
    pub discord: Discord,
    pub lastfm: LastFm,
    pub companion: Companion,
    pub window: WindowGeometry,
}

impl Settings {
    /// Clamps/cleans user input. Never trusts the UI.
    pub fn sanitize(&mut self) {
        if self.general.custom_css.len() > MAX_CSS_BYTES {
            let mut cut = MAX_CSS_BYTES;
            while !self.general.custom_css.is_char_boundary(cut) {
                cut -= 1;
            }
            self.general.custom_css.truncate(cut);
        }
        if self.companion.port < 1024 {
            self.companion.port = 9863;
        }
        self.discord.app_id = self.discord.app_id.trim().to_owned();
        self.lastfm.api_key = self.lastfm.api_key.trim().to_owned();
        self.lastfm.api_secret = self.lastfm.api_secret.trim().to_owned();
        self.window.width = self.window.width.clamp(400, 10_000);
        self.window.height = self.window.height.clamp(300, 10_000);
    }
}

/// Managed state: the live settings.
#[derive(Default)]
pub struct SettingsState(RwLock<Settings>);

impl SettingsState {
    pub fn get(&self) -> Settings {
        self.0.read().unwrap_or_else(|e| e.into_inner()).clone()
    }
    pub fn set(&self, s: Settings) {
        *self.0.write().unwrap_or_else(|e| e.into_inner()) = s;
    }
    pub fn update<F: FnOnce(&mut Settings)>(&self, f: F) -> Settings {
        let mut g = self.0.write().unwrap_or_else(|e| e.into_inner());
        f(&mut g);
        g.clone()
    }
}

pub fn load(app: &AppHandle) -> Settings {
    let loaded = app
        .store(STORE_FILE)
        .ok()
        .and_then(|st| st.get(KEY))
        .and_then(|v| serde_json::from_value::<Settings>(v).ok())
        .unwrap_or_default();
    let mut s = loaded;
    s.sanitize();
    s
}

pub fn save(app: &AppHandle, s: &Settings) {
    match app.store(STORE_FILE) {
        Ok(st) => {
            match serde_json::to_value(s) {
                Ok(v) => st.set(KEY, v),
                Err(e) => tracing::error!("settings serialize: {e}"),
            }
            if let Err(e) = st.save() {
                tracing::error!("settings save: {e}");
            }
        }
        Err(e) => tracing::error!("settings store: {e}"),
    }
}

/// Convenience: current settings from an app handle.
pub fn current(app: &AppHandle) -> Settings {
    app.state::<SettingsState>().get()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe() {
        let s = Settings::default();
        assert!(!s.discord.enabled && !s.lastfm.enabled && !s.companion.enabled);
        assert!(s.discord.app_id.is_empty() && s.lastfm.api_key.is_empty());
        assert!(s.general.block_ads && s.general.close_to_tray);
    }

    #[test]
    fn partial_json_fills_defaults() {
        let s: Settings = serde_json::from_str(r#"{"general":{"startMinimized":true}}"#).unwrap();
        assert!(s.general.start_minimized);
        assert!(s.general.block_ads);
        assert_eq!(s.companion.port, 9863);
    }

    #[test]
    fn sanitize_clamps() {
        let mut s = Settings::default();
        s.companion.port = 80;
        s.window.width = 5;
        s.discord.app_id = "  123 ".into();
        s.general.custom_css = "é".repeat(MAX_CSS_BYTES);
        s.sanitize();
        assert_eq!(s.companion.port, 9863);
        assert_eq!(s.window.width, 400);
        assert_eq!(s.discord.app_id, "123");
        assert!(s.general.custom_css.len() <= MAX_CSS_BYTES);
    }
}
