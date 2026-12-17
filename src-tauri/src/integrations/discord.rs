//! Discord Rich Presence. Disabled by default; the application id is user-provided.

use crate::settings::Discord;
use crate::state::{Hub, PlayerState};
use discord_rich_presence::{activity, DiscordIpc, DiscordIpcClient};
use std::sync::Arc;
use tauri::async_runtime::JoinHandle;
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast::error::RecvError;

/// Pure description of what to display.
#[derive(Debug, Clone, PartialEq)]
pub struct Presence {
    pub details: String,
    pub state: String,
    pub image: Option<String>,
    /// Unix seconds; only while playing.
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub paused: bool,
}

/// Discord rejects fields shorter than 2 characters.
fn pad(s: &str) -> String {
    let t: String = s.chars().take(128).collect();
    if t.chars().count() < 2 {
        format!("{t} \u{200b}")
    } else {
        t
    }
}

pub fn presence_for(s: &PlayerState, now_unix: i64) -> Option<Presence> {
    if !s.has_track() {
        return None;
    }
    let (start, end) = if s.playing {
        let start = now_unix - s.position as i64;
        (
            Some(start),
            (s.duration > 0.0).then(|| start + s.duration as i64),
        )
    } else {
        (None, None)
    };
    Some(Presence {
        details: pad(&s.title),
        state: pad(&if s.artist.is_empty() {
            "Unknown artist".to_owned()
        } else {
            s.artist.clone()
        }),
        image: s.cover.starts_with("http").then(|| s.cover.clone()),
        start,
        end,
        paused: !s.playing,
    })
}

/// Should the presence be refreshed? Only on track / play-state change or a seek-like jump.
pub fn needs_update(prev: &PlayerState, new: &PlayerState) -> bool {
    prev.video_id != new.video_id
        || prev.title != new.title
        || prev.artist != new.artist
        || prev.playing != new.playing
        || prev.cover != new.cover
        || (new.playing
            && (new.position - prev.position - 1.0).abs() > 4.0
            && (new.position - prev.position).abs() > 4.0)
}

struct Client(DiscordIpcClient);
impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.0.clear_activity();
        let _ = self.0.close();
    }
}

pub fn start(app: &AppHandle, cfg: &Discord) -> Option<JoinHandle<()>> {
    if !cfg.enabled || cfg.app_id.is_empty() {
        return None;
    }
    let app_id = cfg.app_id.clone();
    let hub = app.state::<Arc<Hub>>().inner().clone();
    let mut rx = hub.subscribe();
    Some(tauri::async_runtime::spawn(async move {
        let mut client: Option<Client> = None;
        let mut prev = PlayerState::default();
        let mut first = true;
        loop {
            let s = match rx.recv().await {
                Ok(s) => s,
                Err(RecvError::Lagged(_)) => hub.snapshot(),
                Err(RecvError::Closed) => break,
            };
            if !first && !needs_update(&prev, &s) {
                continue;
            }
            first = false;
            prev = s.clone();
            // (Re)connect lazily; Discord may be started after us.
            if client.is_none() {
                let mut c = DiscordIpcClient::new(&app_id);
                match c.connect() {
                    Ok(()) => client = Some(Client(c)),
                    Err(e) => {
                        tracing::debug!("discord not reachable: {e}");
                        continue;
                    }
                }
            }
            let Some(c) = client.as_mut() else { continue };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);
            let result = match presence_for(&s, now) {
                Some(p) => {
                    let mut assets = activity::Assets::new().large_text(&p.details);
                    if let Some(img) = &p.image {
                        assets = assets.large_image(img);
                    }
                    if p.paused {
                        assets = assets.small_text("Paused");
                    }
                    let mut act = activity::Activity::new()
                        .details(&p.details)
                        .state(&p.state)
                        .assets(assets);
                    if let Some(st) = p.start {
                        let mut ts = activity::Timestamps::new().start(st);
                        if let Some(en) = p.end {
                            ts = ts.end(en);
                        }
                        act = act.timestamps(ts);
                    }
                    c.0.set_activity(act)
                }
                None => c.0.clear_activity(),
            };
            if let Err(e) = result {
                tracing::debug!("discord update failed, will reconnect: {e}");
                client = None;
            }
        }
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(playing: bool, pos: f64) -> PlayerState {
        PlayerState {
            video_id: "a".into(),
            title: "T".into(),
            artist: "Artist".into(),
            duration: 200.0,
            position: pos,
            playing,
            cover: "https://x/c.jpg".into(),
            ..Default::default()
        }
    }

    #[test]
    fn presence_has_timestamps_only_when_playing() {
        let p = presence_for(&st(true, 30.0), 1000).unwrap();
        assert_eq!(p.start, Some(970));
        assert_eq!(p.end, Some(1170));
        assert!(presence_for(&st(false, 30.0), 1000)
            .unwrap()
            .start
            .is_none());
        assert!(presence_for(&PlayerState::default(), 0).is_none());
    }

    #[test]
    fn pads_short_strings() {
        assert!(pad("T").chars().count() >= 2);
        assert_eq!(pad("Title"), "Title");
    }

    #[test]
    fn update_rules() {
        assert!(!needs_update(&st(true, 10.0), &st(true, 11.0)));
        assert!(needs_update(&st(true, 10.0), &st(false, 11.0)));
        assert!(needs_update(&st(true, 10.0), &st(true, 90.0)));
    }
}
