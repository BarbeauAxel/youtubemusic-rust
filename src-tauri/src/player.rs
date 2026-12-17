//! Player commands. Rust never touches the DOM: it calls the tiny API
//! (`window.__ytmr.*`) exposed by the injected script, through `eval`.

use tauri::{AppHandle, Manager};

pub const YTM_LABEL: &str = "ytm";

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PlayerCmd {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Seek(f64),
    Volume(f64),
    VolumeDelta(f64),
    Like,
    Dislike,
}

impl PlayerCmd {
    pub fn parse(cmd: &str, arg: Option<f64>) -> Option<Self> {
        let num = arg.filter(|v| v.is_finite());
        Some(match cmd {
            "play" => Self::Play,
            "pause" => Self::Pause,
            "toggle" => Self::Toggle,
            "next" => Self::Next,
            "previous" => Self::Previous,
            "seek" => Self::Seek(num?.max(0.0)),
            "volume" => Self::Volume(num?.clamp(0.0, 100.0)),
            "volumeDelta" => Self::VolumeDelta(num?.clamp(-100.0, 100.0)),
            "like" => Self::Like,
            "dislike" => Self::Dislike,
            _ => return None,
        })
    }

    pub fn js(self) -> String {
        let call = match self {
            Self::Play => "play()".to_owned(),
            Self::Pause => "pause()".to_owned(),
            Self::Toggle => "toggle()".to_owned(),
            Self::Next => "next()".to_owned(),
            Self::Previous => "previous()".to_owned(),
            Self::Seek(v) => format!("seek({v})"),
            Self::Volume(v) => format!("setVolume({v})"),
            Self::VolumeDelta(v) => format!("changeVolume({v})"),
            Self::Like => "like()".to_owned(),
            Self::Dislike => "dislike()".to_owned(),
        };
        format!("window.__ytmr&&window.__ytmr.{call}")
    }
}

pub fn eval_in_ytm(app: &AppHandle, js: &str) {
    match app.get_webview(YTM_LABEL) {
        Some(w) => {
            if let Err(e) = w.eval(js) {
                tracing::warn!("eval failed: {e}");
            }
        }
        None => tracing::debug!("ytm webview not available"),
    }
}

pub fn run(app: &AppHandle, cmd: PlayerCmd) {
    eval_in_ytm(app, &cmd.js());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_commands() {
        assert_eq!(PlayerCmd::parse("toggle", None), Some(PlayerCmd::Toggle));
        assert_eq!(
            PlayerCmd::parse("seek", Some(12.5)),
            Some(PlayerCmd::Seek(12.5))
        );
        assert_eq!(PlayerCmd::parse("seek", None), None);
        assert_eq!(PlayerCmd::parse("seek", Some(f64::NAN)), None);
        assert_eq!(
            PlayerCmd::parse("volume", Some(500.0)),
            Some(PlayerCmd::Volume(100.0))
        );
        assert_eq!(PlayerCmd::parse("rm -rf", None), None);
    }

    #[test]
    fn generates_safe_js() {
        assert_eq!(PlayerCmd::Next.js(), "window.__ytmr&&window.__ytmr.next()");
        assert_eq!(
            PlayerCmd::Seek(3.0).js(),
            "window.__ytmr&&window.__ytmr.seek(3)"
        );
    }
}
