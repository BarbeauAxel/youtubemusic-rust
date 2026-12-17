//! OS media controls (SMTC on Windows, MPRIS on Linux, Now Playing on macOS) via `souvlaki`.
//! Runs on its own thread that blocks on the state channel (no polling).

use crate::player::{self, PlayerCmd};
use crate::state::{Hub, PlayerState};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::broadcast::error::RecvError;

fn on_event(app: &AppHandle, ev: MediaControlEvent) {
    let cmd = match ev {
        MediaControlEvent::Play => PlayerCmd::Play,
        MediaControlEvent::Pause => PlayerCmd::Pause,
        MediaControlEvent::Toggle => PlayerCmd::Toggle,
        MediaControlEvent::Next => PlayerCmd::Next,
        MediaControlEvent::Previous => PlayerCmd::Previous,
        MediaControlEvent::SetPosition(MediaPosition(d)) => PlayerCmd::Seek(d.as_secs_f64()),
        MediaControlEvent::SeekBy(dir, d) => {
            let pos = app.state::<Arc<Hub>>().snapshot().position;
            let delta = d.as_secs_f64();
            PlayerCmd::Seek(
                (if dir == SeekDirection::Forward {
                    pos + delta
                } else {
                    pos - delta
                })
                .max(0.0),
            )
        }
        MediaControlEvent::SetVolume(v) => PlayerCmd::Volume(v * 100.0),
        _ => return,
    };
    player::run(app, cmd);
}

pub fn start(app: &AppHandle) {
    #[cfg(target_os = "windows")]
    let hwnd: Option<usize> = app
        .get_window(crate::windows::MAIN)
        .and_then(|w| w.hwnd().ok())
        .map(|h| h.0 as usize);
    #[cfg(not(target_os = "windows"))]
    let hwnd: Option<usize> = None;

    let app = app.clone();
    let hub = app.state::<Arc<Hub>>().inner().clone();
    let spawned = std::thread::Builder::new()
        .name("media-controls".into())
        .spawn(move || {
            #[cfg(target_os = "windows")]
            let hwnd_ptr = hwnd.map(|h| h as *mut std::ffi::c_void);
            #[cfg(not(target_os = "windows"))]
            let hwnd_ptr = {
                let _ = hwnd;
                None
            };
            let mut controls = match MediaControls::new(PlatformConfig {
                dbus_name: "ytmr",
                display_name: "YouTube Music",
                hwnd: hwnd_ptr,
            }) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("media controls unavailable: {e:?}");
                    return;
                }
            };
            let app2 = app.clone();
            if let Err(e) = controls.attach(move |ev| on_event(&app2, ev)) {
                tracing::warn!("media controls attach: {e:?}");
                return;
            }

            let mut rx = hub.subscribe();
            let mut last = PlayerState::default();
            let mut have_meta = false;
            loop {
                let s = match rx.blocking_recv() {
                    Ok(s) => s,
                    Err(RecvError::Lagged(_)) => hub.snapshot(),
                    Err(RecvError::Closed) => break,
                };
                let track_changed = s.video_id != last.video_id
                    || s.title != last.title
                    || s.artist != last.artist
                    || s.cover != last.cover
                    || (s.duration - last.duration).abs() > 0.5;
                if track_changed && s.has_track() {
                    let md = MediaMetadata {
                        title: Some(&s.title),
                        artist: Some(&s.artist),
                        album: Some(&s.album),
                        cover_url: (!s.cover.is_empty()).then_some(s.cover.as_str()),
                        duration: (s.duration > 0.0).then(|| Duration::from_secs_f64(s.duration)),
                    };
                    if let Err(e) = controls.set_metadata(md) {
                        tracing::debug!("set_metadata: {e:?}");
                    }
                    have_meta = true;
                }
                // Playback info only when needed: play state change or a seek-like jump.
                let jump = (s.position - last.position).abs() > 3.0;
                if s.playing != last.playing || track_changed || jump {
                    let progress =
                        Some(MediaPosition(Duration::from_secs_f64(s.position.max(0.0))));
                    let pb = if !have_meta {
                        MediaPlayback::Stopped
                    } else if s.playing {
                        MediaPlayback::Playing { progress }
                    } else {
                        MediaPlayback::Paused { progress }
                    };
                    if let Err(e) = controls.set_playback(pb) {
                        tracing::debug!("set_playback: {e:?}");
                    }
                }
                last = s;
            }
        });
    if let Err(e) = spawned {
        tracing::warn!("cannot start media thread: {e}");
    }
}
