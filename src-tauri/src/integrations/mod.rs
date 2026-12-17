//! Optional integrations. Each one only runs while enabled in the settings: disabled
//! integrations cost nothing (no task, no socket, no thread).

pub mod companion;
pub mod discord;
pub mod lastfm;
pub mod scrobble;

use crate::settings::Settings;
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::async_runtime::JoinHandle;
use tauri::AppHandle;

/// Running integration tasks, by name.
#[derive(Default)]
pub struct Tasks(Mutex<HashMap<&'static str, JoinHandle<()>>>);

impl Tasks {
    /// Stops the previous task of that name (if any) and stores the new one.
    pub fn replace(&self, name: &'static str, task: Option<JoinHandle<()>>) {
        let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(old) = g.remove(name) {
            old.abort();
        }
        if let Some(t) = task {
            g.insert(name, t);
        }
    }
}

pub fn apply(app: &AppHandle, old: &Settings, new: &Settings) {
    use tauri::Manager;
    let tasks = app.state::<Tasks>();
    if old.discord != new.discord {
        tasks.replace("discord", discord::start(app, &new.discord));
    }
    if old.lastfm != new.lastfm {
        tasks.replace("lastfm", lastfm::start(app, &new.lastfm));
    }
    if (old.companion.enabled, old.companion.port) != (new.companion.enabled, new.companion.port) {
        tasks.replace("companion", companion::start(app, &new.companion));
    }
}

pub fn start_all(app: &AppHandle, s: &Settings) {
    use tauri::Manager;
    let tasks = app.state::<Tasks>();
    tasks.replace("discord", discord::start(app, &s.discord));
    tasks.replace("lastfm", lastfm::start(app, &s.lastfm));
    tasks.replace("companion", companion::start(app, &s.companion));
}
