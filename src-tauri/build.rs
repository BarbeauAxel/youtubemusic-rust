/// Every app command is declared here so Tauri generates one `allow-<command>`
/// permission per command. Remote pages get only what the capabilities list.
const COMMANDS: &[&str] = &[
    "player_report",
    "win_minimize",
    "win_toggle_maximize",
    "win_close",
    "win_is_maximized",
    "nav_back",
    "nav_forward",
    "nav_home",
    "open_settings",
    "settings_get",
    "settings_set",
    "state_get",
    "player_cmd",
    "lastfm_auth_start",
    "lastfm_auth_finish",
    "companion_pending",
    "companion_resolve",
    "miniplayer_toggle",
    "app_info",
    "home_layout_get",
    "home_layout_set",
    "home_registry_report",
    "home_view",
    "home_preset",
    "home_reset",
    "home_export",
    "home_import",
    "home_edit_toggle",
    "signin_external",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("failed to run tauri-build");
}
