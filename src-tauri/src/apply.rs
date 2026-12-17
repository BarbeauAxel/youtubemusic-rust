//! Applies a settings change to the running app (side effects), and does the
//! initial application at startup.

use crate::settings::Settings;
use tauri::AppHandle;
use tauri_plugin_autostart::ManagerExt;

pub fn apply(app: &AppHandle, old: &Settings, new: &Settings) {
    if old.general.autostart != new.general.autostart {
        sync_autostart(app, new.general.autostart);
    }
    crate::integrations::apply(app, old, new);
    if old.shortcuts != new.shortcuts {
        crate::shortcuts::register(app, &new.shortcuts);
    }
    if old.general.block_ads != new.general.block_ads
        || old.general.custom_css != new.general.custom_css
    {
        crate::windows::push_client_config(app);
    }
}

fn sync_autostart(app: &AppHandle, want: bool) {
    let mgr = app.autolaunch();
    let r = if want { mgr.enable() } else { mgr.disable() };
    if let Err(e) = r {
        tracing::warn!("autostart: {e}");
    }
}

/// Startup: make the OS state match the settings.
pub fn apply_initial(app: &AppHandle, s: &Settings) {
    if let Ok(current) = app.autolaunch().is_enabled() {
        if current != s.general.autostart {
            sync_autostart(app, s.general.autostart);
        }
    }
}
