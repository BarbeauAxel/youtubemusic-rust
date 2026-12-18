# Decisions

- **Rust installed via winget (`Rustlang.Rustup`)**: Rust was missing on the machine; winget is the standard Windows package manager and the installer hash is verified. Nothing else was downloaded outside cargo/npm.
- **Two webviews in one window** (Tauri `unstable` multiwebview): a local 36 px title bar + the remote `ytm` webview, like ytmdesktop. Keeps the remote page untouched (no DOM hacks to make room for a bar) and lets capabilities target the webviews separately.
- **Remote IPC is one command**: `build.rs` declares all app commands (`AppManifest`), so Tauri generates `allow-<cmd>` permissions; `capabilities/ytm-remote.json` grants only `allow-player-report` to `https://music.youtube.com/*`. Local windows use `webviews: [...]` (not `windows`) so the capability never leaks to the `ytm` webview.
- **Window state handled by hand** (settings store) instead of `tauri-plugin-window-state`: the main window is built in code with child webviews, and restoring size before the layout is computed is simpler and deterministic.
- **Injected script is TypeScript built to a committed `src-tauri/inject/ytmr.js`** (Vite lib/IIFE, ~4 kB) so `cargo build` works without Node. Rebuild with `npm run build:inject` (also part of `npm run build`).
- **No `<video>` lookup / no polling**: media events are captured on `document` (capture phase); one `MutationObserver` on `ytmusic-player-bar`; a 500 ms retry only until the bar exists at startup.
- **Ad blocking = CSS hiding + auto-skip of in-player ads**: Tauri 2 does not expose WebView2 `WebResourceRequested`, so network filtering is not feasible cleanly. Documented as basic.
- **Navigation filter**: only https hosts under youtube/google/gstatic/etc. stay in the webview (Google sign-in must stay inside to keep the session); the rest opens in the default browser.
- **Persistent session**: relies on the default WebView2 user-data folder (`%LOCALAPPDATA%\io.github.barbeauaxel.ytmr`), persistent across launches.
- **GPL-3.0**: `LICENSE` copied from ytmdesktop (same license text), project is GPL-3.0-only.
- **Firefox User-Agent**: with a Chrome/Edge UA Google answered "this browser may not be secure" on sign-in (WebView2 leaks itself through client hints). A Firefox UA worked once in a manual test but was not reliable afterwards (see PROGRESS, open problem). Same UA on all OSes.
- **Sign-in through the real browser (`signin.rs`)**: any navigation to a Google/YouTube sign-in URL is blocked in the webview and starts the flow: launch Chrome (else the default browser if Chromium-based, else Edge/Brave/Vivaldi/Chromium) with a temporary app-owned profile and `--remote-debugging-port`; the user signs in there; cookies of google.com/youtube.com are read with `Storage.getCookies` (CDP) and written into the webview (Windows: `Network.setCookies` via WebView2 DevTools to keep domain cookies; other OS: `set_cookie`); browser closed, profile deleted. The user's real profile cannot be used (Chrome 136+ blocks debugging on the default profile; cookies are app-bound encrypted). The Firefox UA is kept, it is harmless.
- `YTMR_START_URL` env var: debug aid to override the start page (internal https hosts only).
- **Home layout model (`home.rs`)**: Rust owns `HomeLayout` (schema 1) and validates every write (strict serde with `deny_unknown_fields`, size limits). Visibility = not in `hiddenSections` and (`newSections = show` or in `shownSections`), so reordering never changes visibility under the "hide new sections" policy.
- **Pinned URLs** must be `https://music.youtube.com/`; **cover images** are allowed from Google image hosts only (covers are not served by music.youtube.com).
- **Remote IPC** gains three commands only (`home_layout_get/set`, `home_registry_report`); changes reach the page through `eval`, so the remote page needs no event permission.
- **Presets** never delete pinned rows: "YouTube default" hides them, "Complete" puts them on top, "Minimal" hides tags and all sections except a few known titles (FR/EN).

- Settings "Accueil" tab is written in French like the in-page edit mode; the rest of the settings stays in English.
- The tab imports the pure helpers of `src/inject/home/model.ts`, so both editors reorder and hide the same way.
- Reset asks for a second click instead of `window.confirm`, which not every webview implements.
- "Personnaliser" is shown from the page's registry report (`home-page` event): the title bar never inspects the page.
- **Section keys are normalized titles** (plus renderer type when untitled): the only thing that survives reloads. See the limits in HOME_CUSTOMIZATION.md.
- **"Pin to home" is a floating button of ours**, not an element inserted in the page header: no dependency on its structure.
- **Internal navigation** uses the site's `yt-navigate` event, so playback continues.
- **Live playlist rows** call `youtubei/v1/browse` with the page's own context, isolated in `innertube.ts`, cached 5 minutes, off by default.
- **Never an empty home**: when the "hide new sections" policy matches nothing, everything is shown again after 4 s.
- **Secondary windows are built on their own thread** (`open_local`): creating a webview from a synchronous command deadlocked WebView2, so the settings button and mini player froze the app.
