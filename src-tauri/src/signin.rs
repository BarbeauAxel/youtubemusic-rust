//! Sign-in through the user's real browser.
//!
//! Google refuses to sign in inside an embedded WebView2. So we open Edge/Chrome with a
//! throw-away profile owned by this app, let the user sign in there, read the Google/YouTube
//! cookies of that profile through the Chrome DevTools Protocol (local debugging port), copy
//! them into the app's webview, then close the browser and delete the temporary profile.
//! The user's own browser profile is never touched.

use crate::player::YTM_LABEL;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::webview::cookie::time::OffsetDateTime;
use tauri::webview::cookie::{Cookie, SameSite};
use tauri::{AppHandle, Emitter, Manager};
use tokio_tungstenite::tungstenite::Message;

const LOGIN_URL: &str = "https://accounts.google.com/ServiceLogin?ltmpl=music&service=youtube&continue=https%3A%2F%2Fmusic.youtube.com%2F";
const TIMEOUT: Duration = Duration::from_secs(600);

/// Cookie as reported by `Storage.getCookies`.
#[derive(Debug, Clone, PartialEq)]
pub struct CdpCookie {
    pub name: String,
    pub value: String,
    pub domain: String,
    pub path: String,
    /// Unix seconds, `None` for session cookies.
    pub expires: Option<i64>,
    pub secure: bool,
    pub http_only: bool,
    pub same_site: Option<String>,
}

pub fn parse_cookies(v: &Value) -> Vec<CdpCookie> {
    let Some(arr) = v.get("cookies").and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|c| {
            let s = |k: &str| c.get(k).and_then(Value::as_str).map(str::to_owned);
            let expires = c
                .get("expires")
                .and_then(Value::as_f64)
                .filter(|e| *e > 0.0)
                .map(|e| e as i64);
            Some(CdpCookie {
                name: s("name")?,
                value: s("value")?,
                domain: s("domain")?,
                path: s("path").unwrap_or_else(|| "/".into()),
                expires,
                secure: c.get("secure").and_then(Value::as_bool).unwrap_or(false),
                http_only: c.get("httpOnly").and_then(Value::as_bool).unwrap_or(false),
                same_site: s("sameSite"),
            })
        })
        .collect()
}

fn domain_matches(domain: &str) -> bool {
    let d = domain.trim_start_matches('.').to_ascii_lowercase();
    ["google.com", "youtube.com"]
        .iter()
        .any(|s| d == *s || d.ends_with(&format!(".{s}")))
}

/// Cookies worth copying (Google / YouTube only).
pub fn relevant(cookies: Vec<CdpCookie>) -> Vec<CdpCookie> {
    cookies
        .into_iter()
        .filter(|c| domain_matches(&c.domain))
        .collect()
}

/// The sign-in is complete once the long-lived YouTube auth cookie exists.
pub fn signed_in(cookies: &[CdpCookie]) -> bool {
    cookies.iter().any(|c| {
        c.name == "SAPISID" && domain_matches(&c.domain) && c.domain.contains("youtube.com")
    })
}

#[cfg_attr(target_os = "windows", allow(dead_code))]
fn to_tauri_cookie(c: &CdpCookie) -> Cookie<'static> {
    let mut b = Cookie::build((c.name.clone(), c.value.clone()))
        .domain(c.domain.clone())
        .path(c.path.clone())
        .secure(c.secure)
        .http_only(c.http_only);
    b = match c.same_site.as_deref() {
        Some("Strict") => b.same_site(SameSite::Strict),
        Some("Lax") => b.same_site(SameSite::Lax),
        Some("None") => b.same_site(SameSite::None),
        _ => b,
    };
    if let Some(e) = c
        .expires
        .and_then(|e| OffsetDateTime::from_unix_timestamp(e).ok())
    {
        b = b.expires(e);
    }
    b.build()
}

const CHROMIUM_EXES: &[&str] = &[
    "chrome",
    "chrome.exe",
    "msedge",
    "msedge.exe",
    "opera",
    "opera.exe",
    "brave",
    "brave.exe",
    "vivaldi",
    "vivaldi.exe",
    "chromium",
    "chromium.exe",
    "chromium-browser",
    "google-chrome",
    "google-chrome-stable",
    "microsoft-edge",
    "microsoft-edge-stable",
    "brave-browser",
    "Google Chrome",
    "Microsoft Edge",
    "Brave Browser",
];

/// Only Chromium-based browsers expose the DevTools protocol we rely on.
pub fn is_chromium(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| CHROMIUM_EXES.iter().any(|e| e.eq_ignore_ascii_case(n)))
}

/// Executable path from a registry "open command" such as `"C:\\x\\chrome.exe" --single-argument %1`.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn parse_command_path(cmd: &str) -> Option<PathBuf> {
    let cmd = cmd.trim();
    let exe = if let Some(rest) = cmd.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        cmd.split_whitespace().next()?
    };
    (!exe.is_empty()).then(|| PathBuf::from(exe))
}

#[cfg(target_os = "windows")]
fn reg_value(key: &str, value_arg: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new("reg")
        .arg("query")
        .arg(key)
        .args(value_arg)
        .creation_flags(0x0800_0000) // CREATE_NO_WINDOW
        .output()
        .ok()?;
    let text = String::from_utf8_lossy(&out.stdout);
    // "    Name    REG_SZ    data"
    let line = text
        .lines()
        .find(|l| l.contains("REG_SZ") || l.contains("REG_EXPAND_SZ"))?;
    let (_, data) = line
        .split_once("REG_SZ")
        .or_else(|| line.split_once("REG_EXPAND_SZ"))?;
    Some(data.trim().to_owned())
}

/// The user's default web browser, if it can be found.
fn default_browser() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        let prog = reg_value(
            r"HKCU\Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice",
            &["/v", "ProgId"],
        )?;
        let cmd = reg_value(&format!(r"HKCR\{prog}\shell\open\command"), &["/ve"])?;
        parse_command_path(&cmd).filter(|p| p.is_file())
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let out = std::process::Command::new("xdg-settings")
            .args(["get", "default-web-browser"])
            .output()
            .ok()?;
        let desktop = String::from_utf8_lossy(&out.stdout)
            .trim()
            .trim_end_matches(".desktop")
            .to_owned();
        let paths = std::env::var_os("PATH")?;
        std::env::split_paths(&paths)
            .map(|p| p.join(&desktop))
            .find(|p| p.is_file())
    }
    #[cfg(target_os = "macos")]
    {
        None
    }
}

// The list is filled per platform, which clippy reads as a plain literal on macOS.
#[cfg_attr(target_os = "macos", allow(clippy::vec_init_then_push))]
fn chrome_path() -> Option<PathBuf> {
    let mut c: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    for var in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            c.push(PathBuf::from(base).join(r"Google\Chrome\Application\chrome.exe"));
        }
    }
    #[cfg(target_os = "macos")]
    c.push("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome".into());
    #[cfg(all(unix, not(target_os = "macos")))]
    for name in ["google-chrome", "google-chrome-stable"] {
        if let Some(paths) = std::env::var_os("PATH") {
            c.extend(std::env::split_paths(&paths).map(|p| p.join(name)));
        }
    }
    c.into_iter().find(|p| p.is_file())
}

/// Google Chrome first (most reliable for this flow), then the default browser when it is
/// Chromium-based, then any other installed Chromium-based browser.
fn find_browser() -> Option<PathBuf> {
    if let Some(p) = chrome_path() {
        return Some(p);
    }
    if let Some(p) = default_browser().filter(|p| is_chromium(p)) {
        return Some(p);
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    #[cfg(target_os = "windows")]
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let base = PathBuf::from(base);
            candidates.push(base.join(r"Microsoft\Edge\Application\msedge.exe"));
            candidates.push(base.join(r"Google\Chrome\Application\chrome.exe"));
            candidates.push(base.join(r"BraveSoftware\Brave-Browser\Application\brave.exe"));
            candidates.push(base.join(r"Vivaldi\Application\vivaldi.exe"));
        }
    }
    #[cfg(target_os = "macos")]
    {
        for app in ["Google Chrome", "Microsoft Edge", "Brave Browser"] {
            candidates.push(format!("/Applications/{app}.app/Contents/MacOS/{app}").into());
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    for name in [
        "google-chrome",
        "google-chrome-stable",
        "chromium",
        "chromium-browser",
        "microsoft-edge",
        "brave-browser",
    ] {
        if let Some(paths) = std::env::var_os("PATH") {
            candidates.extend(std::env::split_paths(&paths).map(|p| p.join(name)));
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

fn free_port() -> Result<u16, String> {
    let l = std::net::TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    l.local_addr().map(|a| a.port()).map_err(|e| e.to_string())
}

type Ws =
    tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

async fn cdp(ws: &mut Ws, id: u64, method: &str) -> Result<Value, String> {
    ws.send(Message::Text(
        json!({ "id": id, "method": method }).to_string().into(),
    ))
    .await
    .map_err(|e| e.to_string())?;
    while let Some(msg) = ws.next().await {
        if let Message::Text(t) = msg.map_err(|e| e.to_string())? {
            let v: Value = serde_json::from_str(&t).map_err(|e| e.to_string())?;
            if v.get("id").and_then(Value::as_u64) == Some(id) {
                return v
                    .get("result")
                    .cloned()
                    .ok_or_else(|| format!("CDP error: {v}"));
            }
        }
    }
    Err("browser connection closed".into())
}

async fn connect(port: u16, child: &mut tokio::process::Child) -> Result<Ws, String> {
    let http = reqwest::Client::new();
    for _ in 0..60 {
        if child.try_wait().map_err(|e| e.to_string())?.is_some() {
            return Err("the browser exited before sign-in".into());
        }
        if let Ok(r) = http
            .get(format!("http://127.0.0.1:{port}/json/version"))
            .send()
            .await
        {
            if let Ok(v) = r.json::<Value>().await {
                if let Some(url) = v.get("webSocketDebuggerUrl").and_then(Value::as_str) {
                    let (ws, _) = tokio_tungstenite::connect_async(url)
                        .await
                        .map_err(|e| e.to_string())?;
                    return Ok(ws);
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    Err("cannot reach the browser debugging port".into())
}

async fn run(app: &AppHandle, profile: &Path) -> Result<usize, String> {
    let browser = find_browser()
        .ok_or("No Chromium-based browser (Edge, Chrome, Brave, Vivaldi, Chromium) found")?;
    let port = free_port()?;
    let mut child = tokio::process::Command::new(browser)
        .arg(format!("--user-data-dir={}", profile.display()))
        .arg(format!("--remote-debugging-port={port}"))
        .args(["--no-first-run", "--no-default-browser-check", LOGIN_URL])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("cannot start the browser: {e}"))?;

    let result = async {
        let mut ws = connect(port, &mut child).await?;
        let deadline = tokio::time::Instant::now() + TIMEOUT;
        let mut id = 1;
        let mut failures = 0;
        loop {
            // A dropped debugging connection is not fatal while the browser is still running.
            let polled = cdp(&mut ws, id, "Storage.getCookies").await;
            id += 1;
            match polled {
                Ok(v) => {
                    failures = 0;
                    let cookies = parse_cookies(&v);
                    if signed_in(&cookies) {
                        // Let the sign-in redirects finish so that every cookie is written.
                        tokio::time::sleep(Duration::from_secs(3)).await;
                        let v = match cdp(&mut ws, id, "Storage.getCookies").await {
                            Ok(v) => v,
                            Err(_) => {
                                ws = connect(port, &mut child).await?;
                                cdp(&mut ws, 1, "Storage.getCookies").await?
                            }
                        };
                        let _ = cdp(&mut ws, id + 1, "Browser.close").await;
                        return Ok(relevant(parse_cookies(&v)));
                    }
                }
                Err(e) => {
                    failures += 1;
                    tracing::debug!("cdp poll failed ({failures}): {e}");
                    if failures > 20 {
                        return Err(format!("lost the connection to the browser: {e}"));
                    }
                    if child.try_wait().map_err(|e| e.to_string())?.is_none() {
                        if let Ok(new_ws) = connect(port, &mut child).await {
                            ws = new_ws;
                        }
                    }
                }
            }
            if tokio::time::Instant::now() > deadline {
                return Err("sign-in timed out".to_owned());
            }
            if child.try_wait().map_err(|e| e.to_string())?.is_some() {
                return Err("the browser was closed before the sign-in finished".to_owned());
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    }
    .await;

    let _ = child.kill().await;
    let cookies = result?;
    let ytm = app
        .get_webview(YTM_LABEL)
        .ok_or("main webview not available")?;
    import_cookies(&ytm, &cookies)
}

/// Windows: `Network.setCookies` through WebView2's DevTools protocol keeps the exact domain
/// (a leading dot means "domain cookie"), which the generic `set_cookie` API would drop.
#[cfg(target_os = "windows")]
fn import_cookies(ytm: &tauri::Webview, cookies: &[CdpCookie]) -> Result<usize, String> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows::core::HSTRING;

    let list: Vec<Value> = cookies
        .iter()
        .map(|c| {
            let mut v = json!({
                "name": c.name, "value": c.value, "domain": c.domain, "path": c.path,
                "secure": c.secure, "httpOnly": c.http_only,
            });
            if let Some(e) = c.expires {
                v["expires"] = json!(e);
            }
            if let Some(s) = c
                .same_site
                .as_deref()
                .filter(|s| ["Strict", "Lax", "None"].contains(s))
            {
                v["sameSite"] = json!(s);
            }
            v
        })
        .collect();
    let params = json!({ "cookies": list }).to_string();
    let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
    ytm.with_webview(move |wv| {
        let result = unsafe {
            wv.controller().CoreWebView2().and_then(|core| {
                let tx2 = tx.clone();
                let handler =
                    CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |res, _| {
                        let _ = tx2.send(res.map_err(|e| e.to_string()));
                        Ok(())
                    }));
                core.CallDevToolsProtocolMethod(
                    &HSTRING::from("Network.setCookies"),
                    &HSTRING::from(params),
                    &handler,
                )
            })
        };
        if let Err(e) = result {
            let _ = tx.send(Err(e.to_string()));
        }
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(Duration::from_secs(15))
        .map_err(|_| "timeout while importing cookies".to_owned())??;
    Ok(cookies.len())
}

#[cfg(not(target_os = "windows"))]
fn import_cookies(ytm: &tauri::Webview, cookies: &[CdpCookie]) -> Result<usize, String> {
    let mut n = 0;
    for c in cookies {
        match ytm.set_cookie(to_tauri_cookie(c)) {
            Ok(()) => n += 1,
            Err(e) => tracing::debug!("cookie {} not set: {e}", c.name),
        }
    }
    Ok(n)
}

static RUNNING: AtomicBool = AtomicBool::new(false);

/// Does this navigation start a Google sign-in? (Intercepted: we sign in through the real browser.)
pub fn is_signin_url(url: &url::Url) -> bool {
    let host = url.host_str().unwrap_or("").to_ascii_lowercase();
    let path = url.path();
    let google_accounts = host.starts_with("accounts.google.");
    let yt = host == "www.youtube.com" || host == "youtube.com";
    (google_accounts
        && [
            "/v3/signin",
            "/ServiceLogin",
            "/signin",
            "/AccountChooser",
            "/InteractiveLogin",
        ]
        .iter()
        .any(|p| path.starts_with(p)))
        || (yt && (path == "/signin" || path == "/signin_prompt"))
}

fn notify(app: &AppHandle, state: &str, message: &str) {
    let _ = app.emit_to(
        "titlebar",
        "signin-state",
        json!({ "state": state, "message": message }),
    );
}

/// Runs the whole flow once at a time. Returns an error message if it fails or is already running.
pub async fn start_signin(app: AppHandle) -> Result<usize, String> {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Err("A sign-in is already in progress".into());
    }
    notify(
        &app,
        "running",
        "Sign in in the browser window that just opened",
    );
    let result = signin_flow(&app).await;
    RUNNING.store(false, Ordering::SeqCst);
    match &result {
        Ok(_) => notify(&app, "done", "Signed in"),
        Err(e) => {
            tracing::warn!("sign-in: {e}");
            notify(&app, "error", e);
        }
    }
    result
}

async fn signin_flow(app: &AppHandle) -> Result<usize, String> {
    let profile = app
        .path()
        .app_local_data_dir()
        .map_err(|e| e.to_string())?
        .join("signin-profile");
    let _ = std::fs::remove_dir_all(&profile);
    let result = run(app, &profile).await;
    // Give the browser a moment to release its files, then drop the temporary profile.
    tokio::time::sleep(Duration::from_secs(1)).await;
    let _ = std::fs::remove_dir_all(&profile);
    let n = result?;
    if n == 0 {
        return Err("no cookie could be imported".into());
    }
    crate::player::eval_in_ytm(
        app,
        &format!("location.href={:?}", crate::windows::HOME_URL),
    );
    Ok(n)
}

#[tauri::command]
pub async fn signin_external(app: AppHandle) -> Result<usize, String> {
    start_signin(app).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Value {
        json!({"cookies":[
            {"name":"SAPISID","value":"x","domain":".youtube.com","path":"/","expires":1900000000.5,"secure":true,"httpOnly":false,"sameSite":"None"},
            {"name":"SID","value":"y","domain":".google.com","path":"/","expires":-1,"secure":true,"httpOnly":true},
            {"name":"other","value":"z","domain":".example.com","path":"/"}
        ]})
    }

    #[test]
    fn parses_and_filters() {
        let all = parse_cookies(&sample());
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].expires, Some(1_900_000_000));
        assert_eq!(all[1].expires, None);
        let rel = relevant(all);
        assert_eq!(rel.len(), 2);
    }

    #[test]
    fn detects_sign_in() {
        let all = parse_cookies(&sample());
        assert!(signed_in(&all));
        assert!(!signed_in(&all[1..]));
    }

    #[test]
    fn browser_helpers() {
        assert_eq!(
            parse_command_path(
                r#""C:\Program Files\Google\Chrome\Application\chrome.exe" --single-argument %1"#
            ),
            Some(PathBuf::from(
                r"C:\Program Files\Google\Chrome\Application\chrome.exe"
            ))
        );
        assert_eq!(
            parse_command_path("/usr/bin/brave --x"),
            Some(PathBuf::from("/usr/bin/brave"))
        );
        // `/` separates components on every OS.
        assert!(is_chromium(Path::new("/a/msedge.exe")));
        assert!(!is_chromium(Path::new("/Mozilla Firefox/firefox.exe")));
    }

    #[test]
    fn detects_signin_urls() {
        let u = |s: &str| url::Url::parse(s).unwrap();
        assert!(is_signin_url(&u(
            "https://accounts.google.com/v3/signin/identifier?x=1"
        )));
        assert!(is_signin_url(&u(
            "https://accounts.google.fr/ServiceLogin?a=b"
        )));
        assert!(is_signin_url(&u("https://www.youtube.com/signin?next=x")));
        assert!(!is_signin_url(&u("https://music.youtube.com/")));
        assert!(!is_signin_url(&u("https://accounts.google.com/Logout")));
        assert!(!is_signin_url(&u("https://myaccount.google.com/")));
    }

    #[test]
    fn domain_rules() {
        assert!(domain_matches(".youtube.com"));
        assert!(domain_matches("accounts.google.com"));
        assert!(!domain_matches("evilgoogle.com"));
        assert!(!domain_matches("google.com.evil.io"));
    }

    #[test]
    fn converts_cookie() {
        let c = to_tauri_cookie(&parse_cookies(&sample())[0]);
        assert_eq!(c.name(), "SAPISID");
        assert_eq!(c.domain(), Some("youtube.com"));
        assert_eq!(c.secure(), Some(true));
    }
}
