//! System tray icon + menu. Event driven: the tooltip task sleeps on the state channel.

use crate::player::{self, PlayerCmd};
use crate::state::Hub;
use crate::windows;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

const TRAY_ID: &str = "main";

pub fn init(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let toggle = item("toggle", "Play / Pause")?;
    let next = item("next", "Next")?;
    let prev = item("prev", "Previous")?;
    let show = item("show", "Show / Hide")?;
    let settings = item("settings", "Settings")?;
    let quit = item("quit", "Quit")?;
    let sep = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &toggle,
            &next,
            &prev,
            &sep()?,
            &show,
            &settings,
            &sep()?,
            &quit,
        ],
    )?;

    let mut b = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("YouTube Music")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "toggle" => player::run(app, PlayerCmd::Toggle),
            "next" => player::run(app, PlayerCmd::Next),
            "prev" => player::run(app, PlayerCmd::Previous),
            "show" => windows::toggle_main(app),
            "settings" => windows::open_settings(app),
            "quit" => quit_app(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                windows::toggle_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.build(app)?;

    // Tooltip follows the current track.
    let app2 = app.clone();
    let mut rx = app.state::<Arc<Hub>>().subscribe();
    tauri::async_runtime::spawn(async move {
        let mut last = String::new();
        loop {
            match rx.recv().await {
                Ok(s) => {
                    let tip = if s.has_track() {
                        format!("{} - {}", s.artist, s.title)
                    } else {
                        "YouTube Music".to_owned()
                    };
                    if tip != last {
                        if let Some(tray) = app2.tray_by_id(TRAY_ID) {
                            let _ = tray.set_tooltip(Some(&tip));
                        }
                        last = tip;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {}
                Err(_) => break,
            }
        }
    });
    Ok(())
}

pub fn quit_app(app: &AppHandle) {
    windows::remember_geometry(app);
    app.exit(0);
}
