//! Central player state. One writer (the injected script, through `player_report`),
//! many readers (tray, OS media controls, Discord, Last.fm, companion server, mini player).
//! Readers never poll: they subscribe to the broadcast channel.

use serde::{Deserialize, Serialize};
use std::sync::RwLock;
use tokio::sync::broadcast;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LikeStatus {
    Like,
    Dislike,
    #[default]
    Indifferent,
}

impl LikeStatus {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_uppercase().as_str() {
            "LIKE" => Self::Like,
            "DISLIKE" => Self::Dislike,
            _ => Self::Indifferent,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerState {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub cover: String,
    /// Seconds.
    pub duration: f64,
    /// Seconds.
    pub position: f64,
    pub playing: bool,
    /// 0..=100
    pub volume: u8,
    pub like: LikeStatus,
}

impl PlayerState {
    pub fn has_track(&self) -> bool {
        !self.title.is_empty()
    }
}

/// What the injected script sends. Every field is optional so that a partial or
/// slightly malformed report never breaks the app (`null`/NaN from JS are tolerated).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlayerReport {
    pub video_id: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub cover: Option<String>,
    pub duration: Option<f64>,
    pub position: Option<f64>,
    pub playing: Option<bool>,
    pub volume: Option<f64>,
    pub like: Option<String>,
}

fn finite_non_negative(v: f64) -> f64 {
    if v.is_finite() && v > 0.0 {
        v
    } else {
        0.0
    }
}

impl PlayerState {
    /// Applies a report. Returns `true` if anything changed.
    pub fn apply(&mut self, r: PlayerReport) -> bool {
        let before = self.clone();
        if let Some(v) = r.video_id {
            self.video_id = v;
        }
        if let Some(v) = r.title {
            self.title = v.trim().to_owned();
        }
        if let Some(v) = r.artist {
            self.artist = v.trim().to_owned();
        }
        if let Some(v) = r.album {
            self.album = v.trim().to_owned();
        }
        if let Some(v) = r.cover {
            self.cover = v;
        }
        if let Some(v) = r.duration {
            self.duration = finite_non_negative(v);
        }
        if let Some(v) = r.position {
            self.position = finite_non_negative(v);
        }
        if let Some(v) = r.playing {
            self.playing = v;
        }
        if let Some(v) = r.volume {
            self.volume = if v.is_finite() {
                v.clamp(0.0, 100.0).round() as u8
            } else {
                self.volume
            };
        }
        if let Some(v) = r.like {
            self.like = LikeStatus::parse(&v);
        }
        *self != before
    }
}

pub struct Hub {
    state: RwLock<PlayerState>,
    tx: broadcast::Sender<PlayerState>,
}

impl Default for Hub {
    fn default() -> Self {
        Self::new()
    }
}

impl Hub {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(16);
        Self {
            state: RwLock::new(PlayerState::default()),
            tx,
        }
    }

    pub fn snapshot(&self) -> PlayerState {
        self.state.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn subscribe(&self) -> broadcast::Receiver<PlayerState> {
        self.tx.subscribe()
    }

    /// Applies a report and notifies subscribers if something changed.
    pub fn report(&self, r: PlayerReport) -> Option<PlayerState> {
        let snap = {
            let mut s = self.state.write().unwrap_or_else(|e| e.into_inner());
            if !s.apply(r) {
                return None;
            }
            s.clone()
        };
        // No receiver is not an error: integrations are optional.
        let _ = self.tx.send(snap.clone());
        Some(snap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_full_report() {
        let json = r#"{"videoId":"abc","title":" Song ","artist":"Me","album":"LP","cover":"https://x/y.jpg",
            "duration":200.5,"position":12.0,"playing":true,"volume":55.4,"like":"LIKE"}"#;
        let r: PlayerReport = serde_json::from_str(json).unwrap();
        let mut s = PlayerState::default();
        assert!(s.apply(r));
        assert_eq!(s.title, "Song");
        assert_eq!(s.volume, 55);
        assert_eq!(s.like, LikeStatus::Like);
        assert!(s.has_track());
    }

    #[test]
    fn tolerates_nulls_and_partial() {
        let r: PlayerReport =
            serde_json::from_str(r#"{"duration":null,"position":-3,"volume":null}"#).unwrap();
        let mut s = PlayerState {
            volume: 40,
            ..Default::default()
        };
        s.apply(r);
        assert_eq!(s.duration, 0.0);
        assert_eq!(s.position, 0.0);
        assert_eq!(s.volume, 40);
    }

    #[test]
    fn unchanged_report_is_not_a_change() {
        let hub = Hub::new();
        let r = PlayerReport {
            title: Some("A".into()),
            ..Default::default()
        };
        assert!(hub.report(r.clone()).is_some());
        assert!(hub.report(r).is_none());
    }

    #[test]
    fn broadcasts_changes() {
        let hub = Hub::new();
        let mut rx = hub.subscribe();
        hub.report(PlayerReport {
            playing: Some(true),
            ..Default::default()
        });
        assert!(rx.try_recv().unwrap().playing);
    }
}
