//! Control cues of the one cue list: start, stop, pause or resume another cue
//! (named by its number). Pure data: the engine only times them (they are
//! instant) and returns them in `Fired`; the desktop shell hands them to the
//! media player, which acts on the target media cue.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ControlOp {
    Start,
    Stop,
    Pause,
    Resume,
}

impl ControlOp {
    pub fn text(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Stop => "stop",
            Self::Pause => "pause",
            Self::Resume => "resume",
        }
    }

    pub fn parse(t: &str) -> Option<Self> {
        match t {
            "start" => Some(Self::Start),
            "stop" => Some(Self::Stop),
            "pause" => Some(Self::Pause),
            "resume" => Some(Self::Resume),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ControlCue {
    pub op: ControlOp,
    /// Number of the cue it acts on.
    pub target: String,
    /// Stop only: fade the sound and picture out over this long.
    pub fade_ms: i64,
}

impl Default for ControlCue {
    fn default() -> Self {
        Self {
            op: ControlOp::Stop,
            target: String::new(),
            fade_ms: 0,
        }
    }
}

impl ControlCue {
    pub fn new(op: ControlOp, target: &str) -> Self {
        Self {
            op,
            target: target.trim().into(),
            fade_ms: 0,
        }
    }

    /// Why this cue cannot run, in French.
    pub fn problem(&self) -> Option<String> {
        if self.target.trim().is_empty() {
            return Some("indiquez le num\u{e9}ro de la cue cible".into());
        }
        if self.fade_ms < 0 {
            return Some("fondu n\u{e9}gatif".into());
        }
        if self.fade_ms > 0 && self.op != ControlOp::Stop {
            return Some("seul Arr\u{ea}ter accepte un fondu".into());
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_target_or_a_fade_on_start_is_refused() {
        assert!(ControlCue::default().problem().is_some());
        let mut c = ControlCue::new(ControlOp::Start, " 3 ");
        assert_eq!(c.target, "3");
        assert!(c.problem().is_none());
        c.fade_ms = 500;
        assert!(c.problem().is_some());
        c.op = ControlOp::Stop;
        assert!(c.problem().is_none());
    }

    #[test]
    fn it_round_trips_and_reads_a_short_payload() {
        let c = ControlCue::new(ControlOp::Pause, "2");
        let back: ControlCue = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(back, c);
        let s: ControlCue = serde_json::from_str(r#"{"op":"resume","target":"4"}"#).unwrap();
        assert_eq!((s.op, s.fade_ms), (ControlOp::Resume, 0));
        assert_eq!(ControlOp::parse("stop"), Some(ControlOp::Stop));
    }
}
