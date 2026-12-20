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
}
