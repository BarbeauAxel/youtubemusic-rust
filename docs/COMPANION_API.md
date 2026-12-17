# Companion API (v1)

Local HTTP + WebSocket server to read the player state and send commands (for Stream Deck plugins, widgets, scripts…).

- **Off by default.** Enable it in *Settings → Integrations → Companion server*.
- Listens on `127.0.0.1:<port>` only (default port `9863`). Requests whose `Host` header is not `127.0.0.1:<port>`, `localhost:<port>` or `[::1]:<port>` are rejected (DNS-rebinding protection).
- Every endpoint except the two `auth` ones needs a token: `Authorization: Bearer <token>` (for WebSocket clients that cannot set headers: `?token=<token>`).
- Authorized apps are listed in the settings, where they can be revoked at any time (effective immediately for HTTP; open sockets are closed when the server is disabled).

## Authorization flow

1. `POST /api/v1/auth/requestcode`
   ```json
   { "appId": "my-app", "appName": "My App" }
   ```
   `appId`: 1–64 chars of `[A-Za-z0-9._-]`. Response `200`: `{ "code": "0421" }`. A window opens in the application showing `appName` and the code; the user compares codes and clicks **Authorize** (or **Deny**). Only one request can be pending at a time (`429` otherwise).
2. `POST /api/v1/auth/request`
   ```json
   { "appId": "my-app", "code": "0421" }
   ```
   - `202 {"status":"pending"}`: the user has not decided yet — poll again.
   - `200 {"token":"…"}`: authorized. The token is shown only once; store it.
   - `403`: denied, or wrong `appId`/`code`.

## Endpoints

### `GET /api/v1/state`
```json
{
  "videoId": "dQw4w9WgXcQ",
  "title": "Song", "artist": "Artist", "album": "Album",
  "cover": "https://…",
  "duration": 212.0, "position": 12.0,
  "playing": true, "volume": 55, "like": "indifferent"
}
```
`like` is `like`, `dislike` or `indifferent`. Times are in seconds, `volume` is 0–100.

### `POST /api/v1/command`
```json
{ "command": "seek", "value": 42.5 }
```
Commands: `play`, `pause`, `toggle`, `next`, `previous`, `seek` (seconds), `volume` (0–100), `volumeDelta` (−100..100), `like`, `dislike`. Returns `204`, `400` for an unknown command, `401` without a valid token.

### `GET /api/v1/realtime` (WebSocket)
On connect the server sends the current state, then a message at each change (track, play/pause, volume, like, and the position about once per second while playing):
```json
{ "type": "state", "state": { …same object as /state… } }
```
The client may send commands as text frames using the same body as `POST /command`: `{"command":"next"}`.
