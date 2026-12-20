//! Run of show: cues in order, each with an estimated length. From a start
//! time the schedule gives every cue's start and end, and how long is left in
//! the cue that is running now. All times are whole milliseconds; nothing
//! reads a clock (the caller passes `now`), so results are deterministic.
//!
//! Idea of a countdown per cue from StreamingTimerSync (MIT); no code copied.

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    pub name: String,
    /// Estimated length in ms. A cue of 0 ms is a marker.
    pub duration_ms: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    pub name: String,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Start and end of every cue, back to back from `start_ms`.
pub fn schedule(start_ms: i64, cues: &[Cue]) -> Vec<Slot> {
    let mut t = start_ms;
    cues.iter()
        .map(|c| {
            let slot = Slot {
                name: c.name.clone(),
                start_ms: t,
                end_ms: t + c.duration_ms.max(0),
            };
            t = slot.end_ms;
            slot
        })
        .collect()
}

/// The running cue at `now_ms` and the ms left in it. `None` before the first
/// cue starts or after the last one ends. A zero-length marker never runs.
pub fn running(slots: &[Slot], now_ms: i64) -> Option<(&Slot, i64)> {
    slots
        .iter()
        .find(|s| s.start_ms <= now_ms && now_ms < s.end_ms)
        .map(|s| (s, s.end_ms - now_ms))
}

/// Cue name without case, punctuation or repeated spaces (accents are kept), so
/// "9AM // Message Start" and "9am - message  start" compare equal.
pub fn normalize_name(s: &str) -> String {
    let mut out = String::new();
    for w in s
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
    {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(&w.to_lowercase());
    }
    out
}

/// Time of day "H:MM", "HH:MM" or "HH:MM:SS" to ms since midnight.
pub fn parse_time_of_day(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.trim().split(':').collect();
    let n = |x: &str| -> Option<i64> {
        (!x.is_empty() && x.len() <= 2 && x.bytes().all(|b| b.is_ascii_digit()))
            .then(|| x.parse().ok())?
    };
    let (h, m, sec) = match p.as_slice() {
        [h, m] => (n(h)?, n(m)?, 0),
        [h, m, s] => (n(h)?, n(m)?, n(s)?),
        _ => return None,
    };
    (h < 24 && m < 60 && sec < 60).then_some(((h * 60 + m) * 60 + sec) * 1000)
}

/// Length typed as plain minutes ("30"), "MM:SS" or "H:MM:SS" to ms.
/// Zero is allowed (a marker).
pub fn parse_duration(s: &str) -> Option<i64> {
    let p: Vec<&str> = s.trim().split(':').collect();
    let n = |x: &str| -> Option<i64> {
        (!x.is_empty() && x.len() <= 6 && x.bytes().all(|b| b.is_ascii_digit()))
            .then(|| x.parse().ok())?
    };
    let secs = match p.as_slice() {
        [m] => n(m)? * 60,
        [m, s] if n(s)? < 60 => n(m)? * 60 + n(s)?,
        [h, m, s] if n(m)? < 60 && n(s)? < 60 => (n(h)? * 60 + n(m)?) * 60 + n(s)?,
        _ => return None,
    };
    Some(secs * 1000)
}

/// "HH:MM:SS" of a time of day in ms (wraps past midnight in both
/// directions: -1 s is 23:59:59). For a length use
/// [`format_length`].
pub fn format_hms(ms: i64) -> String {
    let s = ms.div_euclid(1000);
    format!(
        "{:02}:{:02}:{:02}",
        s.div_euclid(3600).rem_euclid(24),
        s.div_euclid(60).rem_euclid(60),
        s.rem_euclid(60)
    )
}

/// "M:SS" (or "H:MM:SS" from one hour) of a length in ms, no day wrap.
pub fn format_length(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue(n: &str, d: i64) -> Cue {
        Cue {
            name: n.into(),
            duration_ms: d,
        }
    }

    #[test]
    fn schedule_runs_cues_back_to_back_and_finds_the_running_one() {
        let slots = schedule(1_000, &[cue("A", 2_000), cue("marker", 0), cue("B", 3_000)]);
        assert_eq!((slots[0].start_ms, slots[0].end_ms), (1_000, 3_000));
        assert_eq!((slots[2].start_ms, slots[2].end_ms), (3_000, 6_000));
        assert_eq!(running(&slots, 999), None, "before the first cue");
        assert_eq!(
            running(&slots, 1_000).map(|(s, l)| (s.name.as_str(), l)),
            Some(("A", 2_000))
        );
        assert_eq!(
            running(&slots, 2_999).map(|(s, l)| (s.name.as_str(), l)),
            Some(("A", 1))
        );
        assert_eq!(
            running(&slots, 3_000).map(|(s, l)| (s.name.as_str(), l)),
            Some(("B", 3_000)),
            "marker never runs"
        );
        assert_eq!(running(&slots, 6_000), None, "after the last cue");
    }

    #[test]
    fn a_negative_length_counts_as_zero() {
        let slots = schedule(0, &[cue("A", -5), cue("B", 10)]);
        assert_eq!((slots[0].end_ms, slots[1].start_ms), (0, 0));
    }

    #[test]
    fn names_compare_without_case_or_punctuation() {
        assert_eq!(
            normalize_name("9AM // Message Start"),
            normalize_name("9am - message  start")
        );
        assert_ne!(
            normalize_name("Message Start"),
            normalize_name("Message End")
        );
        assert_eq!(normalize_name(" -- "), "");
    }

    #[test]
    fn clock_text_parses_and_formats() {
        assert_eq!(parse_time_of_day("9:30"), Some(34_200_000));
        assert_eq!(parse_time_of_day("09:30:15"), Some(34_215_000));
        for bad in [
            "", "24:00", "9:60", "9", "9:3a", "1:2:3:4", "-1:00", "123:00",
        ] {
            assert_eq!(parse_time_of_day(bad), None, "{bad}");
        }
        assert_eq!(parse_duration("30"), Some(1_800_000));
        assert_eq!(parse_duration("12:30"), Some(750_000));
        assert_eq!(parse_duration("1:02:03"), Some(3_723_000));
        assert_eq!(parse_duration("0"), Some(0));
        for bad in ["", "1:75", "a", "1:2:3:4", "-5", "1:61:00"] {
            assert_eq!(parse_duration(bad), None, "{bad}");
        }
        assert_eq!(format_hms(34_215_000), "09:30:15");
        assert_eq!(
            format_hms(86_400_000 + 1_000),
            "00:00:01",
            "wraps past midnight"
        );
        assert_eq!(format_length(750_000), "12:30");
        assert_eq!(format_length(3_723_000), "1:02:03");
    }
}
