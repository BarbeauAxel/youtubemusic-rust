//! Window management. The main window is a bare, undecorated native window holding two
//! webviews: a local title bar (36 px) and the remote YouTube Music page below it.

use crate::home::{HomeLayout, HomeState};
use crate::player::YTM_LABEL;
use crate::settings::{self, Settings, SettingsState};
use tauri::webview::WebviewBuilder;
use tauri::window::WindowBuilder;
use tauri::{
    AppHandle, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Position,
    Size, WebviewUrl, WebviewWindowBuilder, WindowEvent,
};
use url::Url;

pub const MAIN: &str = "main";
pub const TITLEBAR: &str = "titlebar";
pub const TITLEBAR_HEIGHT: f64 = 36.0;
pub const HOME_URL: &str = "https://music.youtube.com/";

/// Google rejects sign-in from embedded Chromium webviews (WebView2 advertises itself in client
/// hints). A Firefox UA makes the sign-in page accept the session; YouTube Music works fine with it.
const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:142.0) Gecko/20100101 Firefox/142.0";

const INJECT_JS: &str = include_str!("../inject/ytmr.js");

/// Hosts that stay inside the webview (YouTube + Google sign-in flow).
pub fn is_internal_host(host: &str) -> bool {
    const SUFFIXES: &[&str] = &[
        "youtube.com",
        "google.com",
        "gstatic.com",
        "googleusercontent.com",
        "googleapis.com",
        "ggpht.com",
        "ytimg.com",
        "googlevideo.com",
        "youtube-nocookie.com",
    ];
    let host = host.to_ascii_lowercase();
    if SUFFIXES
        .iter()
        .any(|s| host == *s || host.ends_with(&format!(".{s}")))
    {
        return true;
    }
    // accounts.google.<tld> / consent.google.<tld>
    ["accounts.google.", "consent.google."].iter().any(|p| {
        host.strip_prefix(p).is_some_and(|rest| {
            let labels: Vec<&str> = rest.split('.').collect();
            let alpha =
                |l: &str| (2..=3).contains(&l.len()) && l.bytes().all(|b| b.is_ascii_lowercase());
            match labels.as_slice() {
                [tld] => alpha(tld),
                [sld @ ("co" | "com"), tld] => alpha(sld) && alpha(tld),
                _ => false,
            }
        })
    })
}

pub fn allow_navigation(url: &Url) -> bool {
    match url.scheme() {
        "https" => url.host_str().map(is_internal_host).unwrap_or(false),
        "about" | "blob" | "data" => true,
        _ => false,
    }
}

pub fn client_config_json(s: &Settings) -> String {
    serde_json::json!({ "blockAds": s.general.block_ads, "customCss": s.general.custom_css })
        .to_string()
}

/// Start page. `YTMR_START_URL` (debug aid) may override it, but only with an internal https URL.
fn start_url() -> tauri::Result<Url> {
    if let Some(u) = std::env::var("YTMR_START_URL")
        .ok()
        .and_then(|v| Url::parse(&v).ok())
        .filter(allow_navigation)
    {
        return Ok(u);
    }
    Url::parse(HOME_URL).map_err(|e| tauri::Error::Io(std::io::Error::other(e)))
}

fn init_script(s: &Settings, home: &HomeLayout) -> String {
    format!(
        "window.__YTMR_CFG__={};\nwindow.__YTMR_HOME__={};\n{}",
        client_config_json(s),
        serde_json::to_string(home).unwrap_or_else(|_| "null".to_owned()),
        INJECT_JS
    )
}

/// Re-sends config (ad blocking, custom CSS) to the live page.
pub fn push_client_config(app: &AppHandle) {
    let s = settings::current(app);
    crate::player::eval_in_ytm(
        app,
        &format!(
            "window.__ytmr&&window.__ytmr.configure({})",
            client_config_json(&s)
        ),
    );
}

pub fn create_main(app: &AppHandle) -> tauri::Result<()> {
    let s = settings::current(app);
    let g = &s.window;
    let mut wb = WindowBuilder::new(app, MAIN)
        .title("YouTube Music")
        .inner_size(g.width as f64, g.height as f64)
        .min_inner_size(720.0, 480.0)
        .decorations(false)
        .visible(false);
    if let Some(icon) = app.default_window_icon() {
        wb = wb.icon(icon.clone())?;
    }
    if let (Some(x), Some(y)) = (g.x, g.y) {
        wb = wb.position(x as f64, y as f64);
    } else {
        wb = wb.center();
    }
    let window = wb.build()?;

    let scale = window.scale_factor()?;
    let size = window.inner_size()?;
    let bar_h = (TITLEBAR_HEIGHT * scale).round() as u32;

    window.add_child(
        WebviewBuilder::new(TITLEBAR, WebviewUrl::App("titlebar.html".into())),
        LogicalPosition::new(0.0, 0.0),
        LogicalSize::new(size.width as f64 / scale, TITLEBAR_HEIGHT),
    )?;

    let ytm = WebviewBuilder::new(YTM_LABEL, WebviewUrl::External(start_url()?))
        .user_agent(USER_AGENT)
        .initialization_script(init_script(&s, &app.state::<HomeState>().layout()))
        .on_navigation({
            let app = app.clone();
            move |url| {
                tracing::debug!("navigation: {url}");
                if crate::signin::is_signin_url(url) {
                    // Google refuses sign-in in embedded webviews: use the real browser instead.
                    let app = app.clone();
                    tauri::async_runtime::spawn(async move {
                        let _ = crate::signin::start_signin(app).await;
                    });
                    return false;
                }
                if allow_navigation(url) {
                    true
                } else {
                    if matches!(url.scheme(), "http" | "https" | "mailto") {
                        use tauri_plugin_opener::OpenerExt;
                        if let Err(e) = app.opener().open_url(url.as_str(), None::<&str>) {
                            tracing::warn!("open external failed: {e}");
                        }
                    }
                    false
                }
            }
        });
    window.add_child(
        ytm,
        LogicalPosition::new(0.0, TITLEBAR_HEIGHT),
        LogicalSize::new(
            size.width as f64 / scale,
            (size.height - bar_h) as f64 / scale,
        ),
    )?;

    if g.maximized {
        let _ = window.maximize();
    }
    layout(app);

    let app2 = app.clone();
    window.on_window_event(move |ev| match ev {
        WindowEvent::Resized(_) => layout(&app2),
        WindowEvent::CloseRequested { api, .. } => {
            remember_geometry(&app2);
            if settings::current(&app2).general.close_to_tray {
                api.prevent_close();
                hide_main(&app2);
            } else {
                app2.exit(0);
            }
        }
        _ => {}
    });

    if !s.general.start_minimized {
        show_main(app);
    }
    Ok(())
}

/// Positions the title bar and the YouTube Music view inside the window.
pub fn layout(app: &AppHandle) {
    let Some(window) = app.get_window(MAIN) else {
        return;
    };
    let (Ok(size), Ok(scale)) = (window.inner_size(), window.scale_factor()) else {
        return;
    };
    let bar_h = (TITLEBAR_HEIGHT * scale).round() as u32;
    let body_h = size.height.saturating_sub(bar_h);
    if let Some(bar) = app.get_webview(TITLEBAR) {
        let _ = bar.set_position(Position::Physical(PhysicalPosition::new(0, 0)));
        let _ = bar.set_size(Size::Physical(PhysicalSize::new(size.width, bar_h)));
    }
    if let Some(ytm) = app.get_webview(YTM_LABEL) {
        let _ = ytm.set_position(Position::Physical(PhysicalPosition::new(0, bar_h as i32)));
        let _ = ytm.set_size(Size::Physical(PhysicalSize::new(size.width, body_h)));
    }
}

pub fn remember_geometry(app: &AppHandle) {
    let Some(w) = app.get_window(MAIN) else {
        return;
    };
    let maximized = w.is_maximized().unwrap_or(false);
    let minimized = w.is_minimized().unwrap_or(false);
    if minimized {
        return;
    }
    let state = app.state::<SettingsState>();
    let updated = state.update(|s| {
        s.window.maximized = maximized;
        // Keep the restored (non-maximized) bounds when maximized.
        if !maximized {
            if let (Ok(size), Ok(pos)) = (w.inner_size(), w.outer_position()) {
                s.window.width = size.width;
                s.window.height = size.height;
                s.window.x = Some(pos.x);
                s.window.y = Some(pos.y);
            }
        }
    });
    settings::save(app, &updated);
}

pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_window(MAIN) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub fn hide_main(app: &AppHandle) {
    if let Some(w) = app.get_window(MAIN) {
        let _ = w.hide();
    }
}

pub fn toggle_main(app: &AppHandle) {
    match app.get_window(MAIN) {
        Some(w) if w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(false) => {
            hide_main(app)
        }
        _ => show_main(app),
    }
}

/// Opens (or focuses) a small local window backed by `<page>.html`.
/// The window is built on its own thread: on Windows, creating a webview from a synchronous
/// command or an event handler deadlocks the app.
fn open_local(
    app: &AppHandle,
    label: &str,
    title: &str,
    size: (f64, f64),
    configure: impl FnOnce(
            WebviewWindowBuilder<'_, tauri::Wry, AppHandle>,
        ) -> WebviewWindowBuilder<'_, tauri::Wry, AppHandle>
        + Send
        + 'static,
) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }
    let (app, label, title) = (app.clone(), label.to_owned(), title.to_owned());
    std::thread::spawn(move || {
        let b = WebviewWindowBuilder::new(
            &app,
            &label,
            WebviewUrl::App(format!("{label}.html").into()),
        )
        .title(&title)
        .inner_size(size.0, size.1)
        .decorations(false)
        .center();
        if let Err(e) = configure(b).build() {
            tracing::error!("cannot open {label}: {e}");
        }
    });
}

pub fn open_settings(app: &AppHandle) {
    open_local(app, "settings", "Settings", (760.0, 600.0), |b| {
        b.min_inner_size(560.0, 420.0)
    });
}

pub fn open_authorize(app: &AppHandle) {
    open_local(
        app,
        "authorize",
        "Authorize companion",
        (420.0, 300.0),
        |b| b.resizable(false).always_on_top(true),
    );
}

pub fn toggle_miniplayer(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("miniplayer") {
        let _ = w.close();
        return;
    }
    open_local(app, "miniplayer", "Mini player", (340.0, 170.0), |b| {
        b.resizable(false).always_on_top(true).skip_taskbar(true)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(u: &str) -> bool {
        allow_navigation(&Url::parse(u).unwrap())
    }

    #[test]
    fn keeps_google_and_youtube_inside() {
        assert!(ok("https://music.youtube.com/watch?v=x"));
        assert!(ok("https://accounts.google.com/v3/signin"));
        assert!(ok("https://accounts.google.fr/ServiceLogin"));
        assert!(ok("https://consent.youtube.com/m"));
    }

    #[test]
    fn sends_everything_else_out() {
        assert!(!ok("https://example.com/"));
        assert!(!ok("https://evilgoogle.com/"));
        assert!(!ok("https://accounts.google.evil.io/"));
        assert!(!ok("https://google.com.evil.io/"));
        assert!(!ok("http://music.youtube.com/"));
        assert!(!ok("file:///c:/windows/win.ini"));
    }
}
