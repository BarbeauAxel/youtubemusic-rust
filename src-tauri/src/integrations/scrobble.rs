//! Last.fm scrobbling rules (pure logic, no I/O):
//! - "now playing" when a track starts playing;
//! - scrobble when the track is longer than 30 s and was played for at least
//!   half of its duration or 4 minutes, whichever comes first.

use crate::state::PlayerState;

#[derive(Debug, Clone, PartialEq)]
pub struct TrackInfo {
    pub artist: String,
    pub title: String,
    pub album: String,
    pub duration: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    NowPlaying(TrackInfo),
    /// The track and its start time (unix seconds).
    Scrobble(TrackInfo, i64),
}

pub const MIN_TRACK_SECS: f64 = 30.0;
pub const MAX_THRESHOLD_SECS: f64 = 240.0;

pub fn threshold(duration: f64) -> f64 {
    (duration / 2.0).min(MAX_THRESHOLD_SECS)
}

struct Current {
    key: String,
    info: TrackInfo,
    started_unix: i64,
    duration: f64,
    played: f64,
    last_tick: Option<f64>,
    last_pos: f64,
    now_playing_sent: bool,
    scrobbled: bool,
}

#[derive(Default)]
pub struct Tracker {
    current: Option<Current>,
}

fn key_of(s: &PlayerState) -> String {
    if s.video_id.is_empty() {
        format!("{}\u{0}{}", s.artist, s.title)
    } else {
        s.video_id.clone()
    }
}

impl Tracker {
    /// Feed every state change. `now` is a monotonic clock in seconds, `unix` the wall clock.
    pub fn update(&mut self, s: &PlayerState, now: f64, unix: i64) -> Vec<Action> {
        let mut out = Vec::new();
        if !s.has_track() {
            self.current = None;
            return out;
        }
        let key = key_of(s);
        // A scrobbled track that restarts from the beginning counts as a new listen.
        let replay = self
            .current
            .as_ref()
            .is_some_and(|c| c.key == key && c.scrobbled && s.position + 5.0 < c.last_pos);
        let is_new = replay || self.current.as_ref().map(|c| c.key != key).unwrap_or(true);
        if is_new {
            self.current = Some(Current {
                key,
                info: TrackInfo {
                    artist: s.artist.clone(),
                    title: s.title.clone(),
                    album: s.album.clone(),
                    duration: s.duration as u32,
                },
                started_unix: unix - s.position as i64,
                duration: s.duration,
                played: 0.0,
                last_tick: None,
                last_pos: s.position,
                now_playing_sent: false,
                scrobbled: false,
            });
        }
        let Some(c) = self.current.as_mut() else {
            return out;
        };

        if let Some(t) = c.last_tick {
            c.played += (now - t).max(0.0);
        }
        c.last_tick = s.playing.then_some(now);
        c.last_pos = s.position;
        if s.duration > 0.0 && c.duration <= 0.0 {
            c.duration = s.duration;
            c.info.duration = s.duration as u32;
        }
        // Metadata may arrive slightly after the track id.
        if c.info.title != s.title || c.info.artist != s.artist {
            c.info.title = s.title.clone();
            c.info.artist = s.artist.clone();
            c.info.album = s.album.clone();
        }

        if s.playing && !c.now_playing_sent && c.duration > 0.0 {
            c.now_playing_sent = true;
            out.push(Action::NowPlaying(c.info.clone()));
        }
        if !c.scrobbled && c.duration > MIN_TRACK_SECS && c.played >= threshold(c.duration) {
            c.scrobbled = true;
            out.push(Action::Scrobble(c.info.clone(), c.started_unix));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(id: &str, dur: f64, pos: f64, playing: bool) -> PlayerState {
        PlayerState {
            video_id: id.into(),
            title: "T".into(),
            artist: "A".into(),
            duration: dur,
            position: pos,
            playing,
            ..Default::default()
        }
    }

    #[test]
    fn threshold_is_half_or_four_minutes() {
        assert_eq!(threshold(100.0), 50.0);
        assert_eq!(threshold(300.0), 150.0);
        assert_eq!(threshold(1200.0), 240.0);
    }

    #[test]
    fn now_playing_then_scrobble_at_half() {
        let mut t = Tracker::default();
        let a = t.update(&st("x", 100.0, 0.0, true), 0.0, 1000);
        assert!(matches!(a.as_slice(), [Action::NowPlaying(_)]));
        assert!(t.update(&st("x", 100.0, 40.0, true), 40.0, 1040).is_empty());
        let a = t.update(&st("x", 100.0, 50.0, true), 50.0, 1050);
        assert!(matches!(a.as_slice(), [Action::Scrobble(_, 1000)]));
        // never twice
        assert!(t.update(&st("x", 100.0, 60.0, true), 60.0, 1060).is_empty());
    }

    #[test]
    fn short_tracks_never_scrobble() {
        let mut t = Tracker::default();
        t.update(&st("x", 25.0, 0.0, true), 0.0, 0);
        assert!(t
            .update(&st("x", 25.0, 24.0, true), 24.0, 24)
            .iter()
            .all(|a| !matches!(a, Action::Scrobble(..))));
    }

    #[test]
    fn paused_time_does_not_count() {
        let mut t = Tracker::default();
        t.update(&st("x", 100.0, 0.0, true), 0.0, 0);
        t.update(&st("x", 100.0, 10.0, false), 10.0, 10); // paused at 10 s
                                                          // 500 s later, resumes: no credit for the pause
        assert!(t.update(&st("x", 100.0, 10.0, true), 510.0, 510).is_empty());
        let a = t.update(&st("x", 100.0, 50.0, true), 550.0, 550);
        assert!(matches!(a.as_slice(), [Action::Scrobble(..)]));
    }

    #[test]
    fn skipping_before_threshold_does_not_scrobble() {
        let mut t = Tracker::default();
        t.update(&st("x", 200.0, 0.0, true), 0.0, 0);
        t.update(&st("x", 200.0, 20.0, true), 20.0, 20);
        let a = t.update(&st("y", 200.0, 0.0, true), 21.0, 21);
        assert!(matches!(a.as_slice(), [Action::NowPlaying(i)] if i.title == "T"));
    }

    #[test]
    fn replay_scrobbles_again() {
        let mut t = Tracker::default();
        t.update(&st("x", 60.0, 0.0, true), 0.0, 0);
        assert_eq!(t.update(&st("x", 60.0, 30.0, true), 30.0, 30).len(), 1);
        t.update(&st("x", 60.0, 59.0, true), 59.0, 59);
        let a = t.update(&st("x", 60.0, 0.0, true), 60.0, 60);
        assert!(matches!(a.as_slice(), [Action::NowPlaying(_)]));
    }
}
