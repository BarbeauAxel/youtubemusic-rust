//! User-configurable global shortcuts (the OS media keys go through `media.rs`).

use crate::player::{self, PlayerCmd};
use crate::settings::Shortcuts;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub fn register(app: &AppHandle, s: &Shortcuts) {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        tracing::warn!("unregister shortcuts: {e}");
    }
    let table = [
        (&s.play_pause, PlayerCmd::Toggle),
        (&s.next, PlayerCmd::Next),
        (&s.previous, PlayerCmd::Previous),
        (&s.volume_up, PlayerCmd::VolumeDelta(5.0)),
        (&s.volume_down, PlayerCmd::VolumeDelta(-5.0)),
        (&s.like, PlayerCmd::Like),
    ];
    for (accel, cmd) in table {
        let accel = accel.trim();
        if accel.is_empty() {
            continue;
        }
        let r = gs.on_shortcut(accel, move |app, _sc, ev| {
            if ev.state() == ShortcutState::Pressed {
                player::run(app, cmd);
            }
        });
        if let Err(e) = r {
            tracing::warn!("shortcut '{accel}' not registered: {e}");
        }
    }
}
