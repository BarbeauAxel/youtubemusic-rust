# Progress

## Prerequisites
- Rust (stable, installed through winget during this session), Node 23, npm 10, git, VS 2022 Build Tools, WebView2: OK.

## Phase status
| Phase | Status |
|---|---|
| 1. Foundation (window, YTM, titlebar, single instance, window geometry) | done, built and launched (not logged in) |
| 2. Player state + commands | done (injected script, Hub, `player_cmd`), untested against a logged-in session |
| 3. System integration (tray, SMTC/MPRIS via souvlaki, global shortcuts) | done, compiles; not tested with a playing track |
| 4. Settings window | done (UI + persistence), launched from the title bar |
| 5. Discord Rich Presence | done, unit-tested logic; not tested against Discord |
| 6. Last.fm (web auth, now playing, scrobble rules) | done, unit-tested rules/signature; not tested against Last.fm |
| 7. Companion server (axum HTTP+WS, code authorization) | done; smoke-tested locally (401 without token, 403 bad Host); full auth flow + WS not exercised end-to-end |
| 8. Mini player | done (always on top, cover/title/controls, progress); not visually checked |
| 9. CI + tests + README | pending |

## Notes
- First launch shows YouTube's consent page: the site loads in the webview.
