//! YouTube Music desktop client: Tauri 2 shell around https://music.youtube.com.

mod apply;
mod commands;
mod home;
mod integrations;
mod media;
mod player;
mod settings;
mod shortcuts;
mod signin;
mod state;
mod tray;
mod windows;

use settings::SettingsState;
use state::Hub;
use std::sync::Arc;
use tauri::Manager;

pub fn run() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("warn,ytmr_lib=info")),
        )
        .init();

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            windows::show_main(app);
        }))
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .manage(Arc::new(Hub::new()))
        .manage(SettingsState::default())
        .manage(home::HomeState::default())
        .manage(integrations::Tasks::default())
        .manage(integrations::lastfm::PendingAuth::default())
        .manage(integrations::companion::PendingAuthz::default())
        .invoke_handler(tauri::generate_handler![
            commands::player_report,
            commands::state_get,
            commands::player_cmd,
            commands::win_minimize,
            commands::win_toggle_maximize,
            commands::win_is_maximized,
            commands::win_close,
            commands::nav_back,
            commands::nav_forward,
            commands::nav_home,
            commands::open_settings,
            commands::miniplayer_toggle,
            commands::settings_get,
            commands::settings_set,
            commands::app_info,
            home::home_layout_get,
            home::home_layout_set,
            home::home_registry_report,
            home::home_view,
            home::home_preset,
            home::home_reset,
            home::home_export,
            home::home_import,
            home::home_edit_toggle,
            signin::signin_external,
            integrations::lastfm::lastfm_auth_start,
            integrations::lastfm::lastfm_auth_finish,
            integrations::companion::companion_pending,
            integrations::companion::companion_resolve,
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            let mut s = settings::load(&handle);
            if std::env::args().any(|a| a == "--minimized") {
                s.general.start_minimized = true;
            }
            app.state::<SettingsState>().set(s.clone());
            apply::apply_initial(&handle, &s);
            home::load(&handle);
            windows::create_main(&handle)?;
            tray::init(&handle)?;
            media::start(&handle);
            shortcuts::register(&handle, &s.shortcuts);
            integrations::start_all(&handle, &s);
            Ok(())
        })
        .run(tauri::generate_context!());

    if let Err(e) = result {
        tracing::error!("fatal: {e}");
        std::process::exit(1);
    }
}
