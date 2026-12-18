# Progress

Last update: 2026-12-18, home customization (mission 2). See "Home customization" at the end.

## Prerequisites (this machine)
Rust stable was missing and was installed with `winget install Rustlang.Rustup` (see DECISIONS). Node 23, npm 10, git, VS 2022 Build Tools and WebView2 were present. Nothing else was downloaded outside cargo / npm / winget / official GitHub Actions.

## Commands to run the app
```powershell
npm install
npm run tauri dev        # dev (builds the injected script, starts Vite, launches the app)
npm run tauri build      # release exe + installers -> src-tauri/target/release
```
Quality: `cd src-tauri; cargo fmt --check; cargo clippy --all-targets -- -D warnings; cargo test` (all clean).
Set `RUST_LOG=ytmr_lib=debug` to see logs.

## What to test first (I could not log in to anything)
1. **Google sign-in** — SOLVED differently: Google refuses sign-in inside WebView2 (Chrome/Edge/Firefox UA, client-hint flags and a JS facade all failed or were unreliable). The app now intercepts any sign-in navigation and signs in through the real browser instead (see DECISIONS). **Verified by the user on Windows with Chrome.** Not verified: macOS/Linux, other browsers (Opera GX default browser untested), cookie lifetime.
2. **Player state / IPC from the remote page** (VERIFIED on a live signed-in session via the debug log: title, artist, cover, position once per second, pause detection; set `RUST_LOG=ytmr_lib=debug` to see it. Commands, like and volume not yet verified): play a track, then open the mini player (title bar icon) â€” title, artist, cover and progress should follow. If empty, the remote IPC (`capabilities/ytm-remote.json`) or a DOM selector (`src/inject/selectors.ts`) is the first suspect. After editing selectors: `npm run build:inject`.
3. Windows media overlay (volume flyout / lock screen) showing title + cover; hardware media keys.
4. Tray menu, "close = minimize to tray", window position/size memory, single instance (launch twice).
5. Settings window (title bar gear): toggles persist; global shortcuts register (click a field, press the combo).
6. Discord (enter an application id, enable), Last.fm (key + secret, Connect â†’ browser â†’ "Finish connection"), companion server (see docs/COMPANION_API.md).

## Status by phase
| Phase | Status |
|---|---|
| 1. Foundation: window loading YTM, custom title bar, single instance, geometry, icon, README | done; app launched and the YouTube consent page loaded in the webview (not signed in) |
| 2. Player state: injected script, central state, commands | done; compiled + unit-tested parsing; **untested on a live logged-in page** |
| 3. System integration: tray, souvlaki media controls, global shortcuts | done; compiles; not tested with a playing track |
| 4. Settings window + persistence (plugin-store), autostart, start minimized, CSS, ad block | done; not clicked through |
| 5. Discord Rich Presence | done; logic unit-tested; not tested against Discord |
| 6. Last.fm (token auth, now playing, scrobble rules) | done; rules + signature unit-tested; not tested against Last.fm |
| 7. Companion server (HTTP + WS, in-app code authorization) | done; smoke-tested for real: server listens on 127.0.0.1, 401 without token, 403 on a bad Host header. Full authorization + WebSocket flow not exercised |
| 8. Mini player | done; not visually checked |
| 9. CI, tests, README | done; CI runs fmt / clippy / test / build on win+linux+macOS (CI run on the CI commit: green on Windows, Ubuntu 22.04 and macOS — fmt, clippy, tests and build; runtime behaviour on Linux/macOS is untested) |

## Measurements (Windows, release build, not signed in, consent page loaded)
- Executable: **8.8 MB** (`youtubemusic-rust.exe`, LTO + strip).
- Rust process private memory at idle: **~6 MB**.
- Whole process tree (app + 7 WebView2 processes) working set: ~430 MB. This counts pages shared between WebView2 processes and the YouTube page itself; it is dominated by the web page, not by the app. Not compared with ytmdesktop here.

## Remaining / ideas
- Verify everything in "What to test first"; expect to adjust DOM selectors and possibly the UA.
- Ad blocking is CSS + ad skipping only (WebView2 request filtering is not exposed by Tauri 2).
- Possible stale metadata for a few ms right after a track change (title can lag behind the video id); Last.fm "now playing" could in theory carry the previous title.
- No installer/release workflow yet; no auto-update; no custom font (system UI font used instead of ytmdesktop's Work Sans).
- Companion tokens are stored in clear text in the local settings file.
- Window state is saved on close/quit only (not on crash).

## Home customization (mission 2)
- [x] Phase 1: DOM analysis (docs/HOME_CUSTOMIZATION.md), `HomeLayout` model, storage, validation, IPC, unit tests.
- [x] Phases 2-3: marking, hide, reorder, continuation and SPA navigation. Checked on the real signed-out home with a headless Chrome harness (fake IPC).
- [x] Phase 4: settings tab "Accueil" (sections, tags, presets, custom rows, add by URL, export/import, reset). Checked on the built front with a fake IPC.
- [x] Phase 5: in-page edit mode, "Personnaliser" title bar button (home only), Ctrl+Shift+E.
- [x] Phase 6: presets "YouTube default", "Minimal", "Complete"; any change makes it "custom"; JSON export/import; reset.
- [x] Phase 7: pinned rows (button on playlist/album/artist pages, or URL in settings).
- [x] Phase 8: live playlist rows, experimental, off by default.
- [x] Phase 9: `window.__ytmr.debugHome()`, docs, README, checklist below.

### Checked automatically
- Rust unit tests (order merge, validation, migration, presets, import/export).
- Headless Chrome on the real signed-out home: hide, reorder, rename, tags, scroll continuation, navigation away and back, no hidden section painted at load, edit mode, pins, live rows and their fallback.
- Real app (debug build, separate test identifier, signed out): section report, title bar button, edit mode, settings tab, preset applied live, custom row, refused `home_reset` and hostile URL from the remote page, settings and mini player windows.

### Done but not tested
- Anything on a **signed-in** home.
- A release build with these changes; macOS and Linux.
- Export and file import dialog in the real app (tested with a fake IPC only).
- Tray menu "Settings" (same window code as the tested button).

### Manual checklist (signed in, start here)
1. Home: `window.__ytmr.debugHome()` in devtools, or Settings → Accueil: every visible section is listed with the right title.
2. Hide a section, restart the app: it must **never flash** before disappearing.
3. Reorder sections (edit mode and settings), scroll to the bottom: order and hidden sections hold as more load.
4. Go to Explore / a playlist and back (also with the browser Back button).
5. Rename a section; restart; the name is still there.
6. Tags: hide one, move one, hide the bar. Click a tag: the filtered home must stay usable.
7. Presets: "Minimal" must keep "Écouter à nouveau" / "Sélection rapide"; "YouTube par défaut" restores everything.
8. Pin a playlist, an album and an artist; click the cards while music plays (playback must not stop).
9. Enable live playlist rows with a private playlist: tracks, or the shortcuts if the API refuses.
10. Export, reset, import the file.
11. The next day: check which sections changed title and reappeared as new.

### Known limits
- A pin added by URL has no cover and a generic title unless you type one.
- See docs/HOME_CUSTOMIZATION.md, "Limits".
