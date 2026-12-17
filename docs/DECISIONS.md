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
