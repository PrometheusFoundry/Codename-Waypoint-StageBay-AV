//! Triggers of a cue: what starts it without the operator pressing GO.
//! Pure data and time arithmetic. The desktop shell reads the clock and the
//! keyboard and asks the engine to start the cue.
//!
//! A hotkey is kept as the keyboard registry's own canonical text (`F5`,
//! `Ctrl+Shift+T`); the shell parses it, so this crate does not know keys.
//! MIDI and timecode triggers are not built yet and are not accepted.

use serde::{Deserialize, Serialize};

const DAY_MS: i64 = 86_400_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Trigger {
    /// A key chord on the keyboard, in the registry's canonical text.
    Hotkey { key: String },
    /// The computer's clock shows this time of day (ms since midnight).
    Clock { at_ms: i64 },
}

/// Read the saved list. An empty text is no trigger; a text that cannot be
/// read is refused, never guessed.
pub fn parse_list(text: &str) -> Result<Vec<Trigger>, String> {
    if text.trim().is_empty() {
        return Ok(Vec::new());
    }
    let list: Vec<Trigger> =
        serde_json::from_str(text).map_err(|e| format!("d\u{e9}clencheurs illisibles : {e}"))?;
    for t in &list {
        if let Trigger::Clock { at_ms } = t
            && !(0..DAY_MS).contains(at_ms)
        {
            return Err("heure de d\u{e9}clencheur hors d\u{2019}une journ\u{e9}e".into());
        }
    }
    Ok(list)
}

/// The text to save: empty for no trigger.
pub fn to_text(list: &[Trigger]) -> String {
    if list.is_empty() {
        String::new()
    } else {
        serde_json::to_string(list).unwrap_or_default()
    }
}

/// `HH:MM` or `HH:MM:SS` as ms since midnight.
pub fn parse_time(text: &str) -> Result<i64, String> {
    let bad = || "heure attendue : HH:MM ou HH:MM:SS".to_string();
    let parts: Vec<&str> = text.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) {
        return Err(bad());
    }
    let n = |s: &str| s.parse::<i64>().ok().filter(|v| *v >= 0).ok_or_else(bad);
    let (h, m) = (n(parts[0])?, n(parts[1])?);
    let s = parts.get(2).map_or(Ok(0), |s| n(s))?;
    if h > 23 || m > 59 || s > 59 {
        return Err(bad());
    }
    Ok(((h * 60 + m) * 60 + s) * 1000)
}

/// `HH:MM:SS` for a time of day.
pub fn time_text(ms: i64) -> String {
    let s = ms.rem_euclid(DAY_MS) / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s % 3600 / 60, s % 60)
}

/// Whether the clock passed `at_ms` between two readings (`prev` exclusive,
/// `now` inclusive), across midnight too. The same moment never fires twice.
pub fn clock_due(prev: i64, now: i64, at_ms: i64) -> bool {
    if prev == now {
        false
    } else if prev < now {
        prev < at_ms && at_ms <= now
    } else if prev - now > DAY_MS / 2 {
        // Midnight went by: the clock reads small again.
        at_ms > prev || at_ms <= now
    } else {
        // The clock was set back: nothing fires twice.
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_round_trips_and_an_empty_text_is_no_trigger() {
        assert_eq!(parse_list("").unwrap(), vec![]);
        let l = vec![
            Trigger::Hotkey { key: "F5".into() },
            Trigger::Clock { at_ms: 73_800_000 },
        ];
        assert_eq!(parse_list(&to_text(&l)).unwrap(), l);
        assert_eq!(to_text(&[]), "");
        assert!(parse_list("{").is_err());
        assert!(parse_list(r#"[{"kind":"midi","note":60}]"#).is_err());
        assert!(parse_list(r#"[{"kind":"clock","at_ms":86400000}]"#).is_err());
    }

    #[test]
    fn times_are_read_and_shown_as_a_time_of_day() {
        assert_eq!(parse_time("20:30"), Ok(73_800_000));
        assert_eq!(parse_time(" 07:05:09 "), Ok(25_509_000));
        assert!(parse_time("24:00").is_err());
        assert!(parse_time("12:60").is_err());
        assert!(parse_time("12").is_err());
        assert!(parse_time("a:b").is_err());
        assert_eq!(time_text(73_800_000), "20:30:00");
    }

    #[test]
    fn a_clock_trigger_fires_once_when_the_clock_passes_it() {
        let at = 73_800_000;
        assert!(!clock_due(at - 200, at - 100, at));
        assert!(clock_due(at - 100, at, at));
        assert!(!clock_due(at, at + 100, at));
        assert!(!clock_due(at, at, at));
        // Midnight: 23:59:59.9 to 00:00:00.1 passes 00:00:00.
        let (a, b) = (DAY_MS - 100, 100);
        assert!(clock_due(a, b, 0));
        assert!(!clock_due(a, b, 73_800_000));
    }
}
