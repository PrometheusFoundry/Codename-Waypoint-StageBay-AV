//! Text, timer, fade and group cues of the one cue list. Pure data. Text, timer
//! and fade are played by the media player's own cue types (fields follow
//! `crates/showplayer/web/model.js`); a group is sequenced by the list engine.

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// Words on the picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TextCue {
    pub text: String,
    /// The player's size: percent of the picture height.
    pub size: f64,
    /// `#rrggbb`.
    pub colour: String,
    pub output: String,
    pub layer: u32,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerMode {
    /// Counts down from a length.
    #[default]
    Down,
    /// Counts down to a time of day.
    Until,
    /// Stopwatch.
    Up,
}

/// What a countdown does when it reaches zero.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimerEnd {
    #[default]
    Hold,
    Overtime,
    Message,
    Stop,
}

/// A clock drawn on the picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TimerCue {
    pub mode: TimerMode,
    pub from_ms: i64,
    /// `HH:MM` or `HH:MM:SS`, for [`TimerMode::Until`].
    pub until: String,
    pub at_end: TimerEnd,
    pub end_text: String,
    /// What is written; `{t}` is the time.
    pub text: String,
    pub size: f64,
    pub colour: String,
    pub output: String,
    pub layer: u32,
}

/// Moves the level or the picture of another cue over time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FadeCue {
    /// Number of the cue it fades.
    pub target: String,
    pub duration_ms: i64,
    /// Level to reach, dB; `None` leaves the sound alone.
    pub volume_db: Option<f64>,
    /// Opacity to reach, 0 to 1; `None` leaves the picture alone.
    pub opacity: Option<f64>,
    pub stop_when_done: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum GroupMode {
    /// All cues of the group start together.
    #[default]
    Parallel,
    /// Each starts when the one before it ends.
    Sequence,
}

/// Cues started by one GO. Members are ids, so moving a cue keeps it in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub mode: GroupMode,
    pub children: Vec<u32>,
}

impl Default for TextCue {
    fn default() -> Self {
        Self {
            text: String::new(),
            size: 8.0,
            colour: "#ffffff".into(),
            output: "main".into(),
            layer: 2,
            fade_in_ms: 0,
            fade_out_ms: 0,
        }
    }
}

impl Default for TimerCue {
    fn default() -> Self {
        Self {
            mode: TimerMode::Down,
            from_ms: 300_000,
            until: String::new(),
            at_end: TimerEnd::Hold,
            end_text: String::new(),
            text: "{t}".into(),
            size: 20.0,
            colour: "#ffffff".into(),
            output: "main".into(),
            layer: 2,
        }
    }
}

impl Default for FadeCue {
    fn default() -> Self {
        Self {
            target: String::new(),
            duration_ms: 3000,
            volume_db: Some(-60.0),
            opacity: Some(0.0),
            stop_when_done: true,
        }
    }
}

fn colour_problem(c: &str) -> Option<String> {
    let ok = c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit());
    (!ok).then(|| "couleur : #rrggbb attendu".into())
}

fn size_problem(s: f64) -> Option<String> {
    (!(1.0..=100.0).contains(&s)).then(|| "taille hors de 1 \u{e0} 100".into())
}

fn seconds(ms: i64) -> f64 {
    ms as f64 / 1000.0
}

impl TextCue {
    pub fn problem(&self) -> Option<String> {
        if self.text.trim().is_empty() {
            return Some("aucun texte".into());
        }
        if self.fade_in_ms < 0 || self.fade_out_ms < 0 {
            return Some("temps n\u{e9}gatif".into());
        }
        size_problem(self.size).or_else(|| colour_problem(&self.colour))
    }

    /// The player's cue. `hold_ms` 0 = until stopped.
    pub fn player_cue(&self, name: &str, hold_ms: i64) -> Value {
        json!({ "type": "text", "props": {
            "name": name, "text": self.text, "fontSize": self.size, "textColor": self.colour,
            "output": self.output, "layer": self.layer, "duration": seconds(hold_ms.max(0)),
            "fadeIn": seconds(self.fade_in_ms), "fadeOut": seconds(self.fade_out_ms),
        }})
    }
}

impl TimerCue {
    pub fn problem(&self) -> Option<String> {
        match self.mode {
            TimerMode::Down if self.from_ms <= 0 => return Some("dur\u{e9}e du compte \u{e0} rebours manquante".into()),
            TimerMode::Until if crate::trigger::parse_time(&self.until).is_err() => {
                return Some("heure vis\u{e9}e : HH:MM attendu".into());
            }
            _ => {}
        }
        size_problem(self.size).or_else(|| colour_problem(&self.colour))
    }

    /// Ms after which the next cue may follow: a countdown's own length.
    pub fn length_ms(&self) -> i64 {
        if self.mode == TimerMode::Down { self.from_ms.max(0) } else { 0 }
    }

    pub fn player_cue(&self, name: &str) -> Value {
        json!({ "type": "timer", "props": {
            "name": name, "text": self.text, "fontSize": self.size, "textColor": self.colour,
            "output": self.output, "layer": self.layer,
            "timerMode": match self.mode { TimerMode::Down => "down", TimerMode::Until => "until", TimerMode::Up => "up" },
            "timerFrom": seconds(self.from_ms), "timerUntil": self.until.trim(),
            "timerEnd": match self.at_end { TimerEnd::Hold => "hold", TimerEnd::Overtime => "overtime", TimerEnd::Message => "message", TimerEnd::Stop => "stop" },
            "timerEndText": self.end_text,
        }})
    }
}

impl FadeCue {
    pub fn problem(&self) -> Option<String> {
        if self.target.trim().is_empty() {
            return Some("indiquez le num\u{e9}ro de la cue cible".into());
        }
        if self.duration_ms <= 0 {
            return Some("dur\u{e9}e du fondu manquante".into());
        }
        if self.volume_db.is_none() && self.opacity.is_none() {
            return Some("rien \u{e0} fondre : ni son ni image".into());
        }
        if self.volume_db.is_some_and(|v| !(-60.0..=12.0).contains(&v)) {
            return Some("niveau hors de -60 \u{e0} 12 dB".into());
        }
        if self.opacity.is_some_and(|o| !(0.0..=1.0).contains(&o)) {
            return Some("opacit\u{e9} hors de 0 \u{e0} 1".into());
        }
        None
    }

    /// The player's fade cue over its running cue `target_id` (see `cue-link.js`).
    pub fn player_cue(&self, name: &str, target_id: i64) -> Value {
        json!({ "type": "fade", "props": {
            "name": name, "target": format!("sb-{target_id}"), "duration": seconds(self.duration_ms),
            "fadeVolume": self.volume_db.is_some(), "toVolume": self.volume_db.unwrap_or(0.0),
            "fadeOpacity": self.opacity.is_some(), "toOpacity": self.opacity.unwrap_or(1.0),
            "stopWhenDone": self.stop_when_done,
        }})
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_cue_needs_words_and_a_colour() {
        let mut t = TextCue::default();
        assert!(t.problem().is_some());
        t.text = "Welcome".into();
        assert_eq!(t.problem(), None);
        let v = t.player_cue("T", 5000);
        assert_eq!((v["type"].as_str(), v["props"]["duration"].as_f64()), (Some("text"), Some(5.0)));
        t.colour = "red".into();
        assert!(t.problem().is_some());
    }

    #[test]
    fn a_timer_cue_follows_the_players_names() {
        let mut t = TimerCue::default();
        assert_eq!((t.problem(), t.length_ms()), (None, 300_000));
        let v = t.player_cue("Pause");
        assert_eq!(v["props"]["timerMode"], "down");
        assert_eq!(v["props"]["timerFrom"], 300.0);
        t.mode = TimerMode::Until;
        assert!(t.problem().is_some());
        t.until = "20:30".into();
        assert_eq!((t.problem(), t.length_ms()), (None, 0));
    }

    #[test]
    fn a_fade_cue_targets_the_running_player_cue() {
        let mut f = FadeCue::default();
        assert!(f.problem().is_some());
        f.target = "3".into();
        assert_eq!(f.problem(), None);
        f.opacity = None;
        let v = f.player_cue("F", 7);
        assert_eq!(v["props"]["target"], "sb-7");
        assert_eq!(v["props"]["fadeOpacity"], false);
        assert_eq!(v["props"]["toVolume"], -60.0);
        f.volume_db = None;
        assert!(f.problem().is_some());
    }
}
