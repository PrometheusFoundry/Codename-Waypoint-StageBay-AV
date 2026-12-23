//! What the live view shows: planned and expected times of every cue, the
//! countdown and how late the show is. Pure: the caller passes the clock and
//! the planned start. A time that cannot be known stays `None`.

use crate::{Cue, CueKind, Engine};

/// A disarmed note without a length: the title of the cues under it. The
/// engine never starts it.
pub fn is_section(c: &Cue) -> bool {
    !c.armed && matches!(c.kind, CueKind::Memo) && c.run_ms() == 0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RowState {
    #[default]
    Todo,
    /// The next GO starts it.
    Next,
    Running,
    /// The current note is past its end and nothing followed.
    Over,
    Done,
    /// Disarmed, or left behind without being started.
    Skipped,
    Section,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Row {
    pub state: RowState,
    /// Real start and end for what ran, expected ones for what is to come.
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    /// Length: a section adds up the armed cues under it.
    pub length_ms: i64,
    /// How far a running cue is, 0 to 1000.
    pub permille: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Current {
    pub cue_id: u32,
    pub start_ms: i64,
    pub end_ms: i64,
    /// Time left; negative once a note is past its end.
    pub remaining_ms: i64,
    pub permille: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct LiveView {
    pub rows: Vec<Row>,
    pub current: Option<Current>,
    pub next_id: Option<u32>,
    /// When the next cue is expected.
    pub next_ms: Option<i64>,
    /// Expected end of the last cue.
    pub end_ms: Option<i64>,
    /// Late (positive) or early (negative) against the plan.
    pub drift_ms: Option<i64>,
    pub paused: bool,
}

/// The occurrence of a time of day that is closest to `now_ms`, given the
/// local time of day at `now_ms`. A show planned at 23:30 and opened at 00:10
/// started 40 minutes ago, it is not 23 hours away.
pub fn nearest(now_ms: i64, day_ms: i64, time_of_day_ms: i64) -> i64 {
    const DAY: i64 = 86_400_000;
    let d = (time_of_day_ms - day_ms + DAY / 2).rem_euclid(DAY) - DAY / 2;
    now_ms + d
}

fn permille(done: i64, all: i64) -> u16 {
    if all <= 0 {
        return 1000;
    }
    u16::try_from((done.clamp(0, all) as i128 * 1000 / all as i128) as i64).unwrap_or(1000)
}

/// `planned_ms` is when the first cue should start, if the plan says so.
pub fn view(e: &Engine, planned_ms: Option<i64>, now_ms: i64) -> LiveView {
    let cues = e.cues();
    let running = e.running(now_ms);
    let seg = e.segment(now_ms);
    let standby = e.standby_id();
    let next_at = cues.iter().position(|c| Some(c.id) == standby);
    let started = !e.played().is_empty();

    // The plan: armed cues back to back from the planned start.
    let mut t = planned_ms;
    let plan: Vec<Option<(i64, i64)>> = cues
        .iter()
        .map(|c| {
            let s = t?;
            let end = s + if c.armed { c.run_ms() } else { 0 };
            t = Some(end);
            Some((s, end))
        })
        .collect();

    let current = seg.as_ref().map(|s| {
        let left = s.end_ms - now_ms;
        Current {
            cue_id: s.cue_id,
            start_ms: s.start_ms,
            end_ms: s.end_ms,
            remaining_ms: if s.hold { left } else { left.max(0) },
            permille: permille(s.length_ms - left, s.length_ms),
        }
    });

    // What is to come follows the current cue, or now when that is past.
    let mut from = match (&seg, started) {
        (Some(s), _) => Some(s.end_ms.max(now_ms)),
        (None, true) => Some(now_ms),
        (None, false) => planned_ms.map(|p| p.max(now_ms)),
    };
    let next_ms = next_at.and(from);
    let mut rows: Vec<Row> = cues
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let length_ms = c.run_ms();
            let run = running.iter().find(|r| r.cue_id == c.id);
            let played = e.played().iter().find(|p| p.cue_id == c.id);
            let is_seg = seg.as_ref().filter(|s| s.cue_id == c.id);
            let ahead = next_at.is_some_and(|n| i >= n);
            if is_section(c) {
                return Row {
                    state: RowState::Section,
                    ..Row::default()
                };
            }
            if let Some(s) = is_seg.filter(|s| s.hold && run.is_none()) {
                return Row {
                    state: RowState::Over,
                    start_ms: Some(s.start_ms),
                    end_ms: Some(s.end_ms),
                    length_ms,
                    permille: 1000,
                };
            }
            if let Some(r) = run {
                let end = now_ms + r.remaining_ms;
                let start = is_seg
                    .map(|s| s.start_ms)
                    .or(played.map(|p| p.start_ms))
                    .unwrap_or(now_ms);
                return Row {
                    state: RowState::Running,
                    start_ms: Some(start),
                    // A clip of unknown length ends when its server says so.
                    end_ms: (!r.open).then_some(end),
                    length_ms,
                    permille: {
                        let all = is_seg.map_or(length_ms, |s| s.length_ms);
                        if r.open {
                            0
                        } else {
                            permille(all - r.remaining_ms, all)
                        }
                    },
                };
            }
            if ahead && c.armed {
                let start = from;
                from = from.map(|f| f + length_ms);
                return Row {
                    state: if next_at == Some(i) {
                        RowState::Next
                    } else {
                        RowState::Todo
                    },
                    start_ms: start,
                    end_ms: from,
                    length_ms,
                    permille: 0,
                };
            }
            if let Some(p) = played {
                return Row {
                    state: RowState::Done,
                    start_ms: Some(p.start_ms),
                    end_ms: p.end_ms,
                    length_ms,
                    permille: 0,
                };
            }
            Row {
                state: RowState::Skipped,
                length_ms,
                ..Row::default()
            }
        })
        .collect();

    // A section spans the cues under it, up to the next section.
    let mut i = 0;
    while i < rows.len() {
        let mut j = i + 1;
        if rows[i].state == RowState::Section {
            while j < rows.len() && rows[j].state != RowState::Section {
                j += 1;
            }
            let under = &rows[i + 1..j];
            let sum = under
                .iter()
                .zip(&cues[i + 1..j])
                .filter(|(_, c)| c.armed)
                .map(|(r, _)| r.length_ms)
                .sum();
            let start = under.iter().filter_map(|r| r.start_ms).min();
            let end = under.iter().filter_map(|r| r.end_ms).max();
            rows[i].length_ms = sum;
            rows[i].start_ms = start;
            rows[i].end_ms = end;
        }
        i = j;
    }

    // Late or early: when the current cue should end against when it will.
    let drift_ms = seg.as_ref().and_then(|s| {
        let i = cues.iter().position(|c| c.id == s.cue_id)?;
        let end = if s.hold {
            s.end_ms.max(now_ms)
        } else {
            s.end_ms
        };
        plan[i].map(|(_, planned_end)| end - planned_end)
    });
    LiveView {
        rows,
        current,
        next_id: standby,
        next_ms,
        end_ms: next_at.and(from).or(seg.map(|s| s.end_ms.max(now_ms))),
        drift_ms,
        paused: e.is_paused(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    fn wait(id: u32, ms: i64) -> Cue {
        let mut c = Cue::new(id, "w", CueKind::Wait);
        c.duration_ms = ms;
        c
    }
    fn section(id: u32) -> Cue {
        let mut c = Cue::new(id, "s", CueKind::Memo);
        c.armed = false;
        c
    }
    fn show() -> Engine {
        Engine::new(vec![
            section(10),
            wait(1, 10 * MIN),
            wait(2, 5 * MIN),
            section(20),
            wait(3, MIN),
        ])
    }
    fn states(v: &LiveView) -> Vec<RowState> {
        v.rows.iter().map(|r| r.state).collect()
    }

    #[test]
    fn before_the_start_every_time_comes_from_the_plan() {
        use RowState::*;
        let v = view(&show(), Some(1000 * MIN), 990 * MIN);
        assert_eq!(states(&v), vec![Section, Next, Todo, Section, Todo]);
        assert_eq!((v.current, v.drift_ms), (None, None));
        assert_eq!((v.next_id, v.next_ms), (Some(1), Some(1000 * MIN)));
        assert_eq!(v.rows[2].start_ms, Some(1010 * MIN));
        assert_eq!(v.rows[0].length_ms, 15 * MIN);
        assert_eq!(v.rows[0].end_ms, Some(1015 * MIN));
        assert_eq!(v.end_ms, Some(1016 * MIN));
    }

    #[test]
    fn without_a_planned_start_no_time_is_made_up() {
        let mut e = show();
        let v = view(&e, None, 0);
        assert!(v.rows.iter().all(|r| r.start_ms.is_none()));
        assert_eq!((v.next_ms, v.end_ms), (None, None));
        // Once the show runs, the times follow the real start.
        e.go(MIN);
        let v = view(&e, None, 2 * MIN);
        assert_eq!(v.next_ms, Some(11 * MIN));
        assert_eq!(v.drift_ms, None);
    }

    #[test]
    fn a_late_start_moves_what_follows_and_shows_the_drift() {
        let mut e = show();
        e.go(1003 * MIN);
        let v = view(&e, Some(1000 * MIN), 1008 * MIN);
        let c = v.current.unwrap();
        assert_eq!((c.remaining_ms, c.permille), (5 * MIN, 500));
        assert_eq!(v.drift_ms, Some(3 * MIN));
        assert_eq!(v.rows[1].permille, 500);
        assert_eq!(v.rows[2].start_ms, Some(1013 * MIN));
        assert_eq!(v.end_ms, Some(1019 * MIN));
    }

    #[test]
    fn past_its_end_the_note_counts_over_and_pushes_the_rest() {
        let mut e = show();
        e.go(0);
        e.tick(12 * MIN);
        let v = view(&e, Some(0), 12 * MIN);
        assert_eq!(v.rows[1].state, RowState::Over);
        assert_eq!(v.current.unwrap().remaining_ms, -2 * MIN);
        assert_eq!(v.drift_ms, Some(2 * MIN));
        assert_eq!(v.next_ms, Some(12 * MIN));
    }

    #[test]
    fn a_jump_marks_what_was_left_behind() {
        let mut e = show();
        e.go(0);
        e.set_standby(3);
        e.go(MIN);
        let v = view(&e, Some(0), MIN);
        assert_eq!(v.rows[1].state, RowState::Done);
        assert_eq!(v.rows[1].end_ms, Some(MIN));
        assert_eq!(v.rows[2].state, RowState::Skipped);
        assert_eq!(v.drift_ms, Some(-14 * MIN), "14 minutes early");
        assert_eq!((v.next_id, v.next_ms), (None, None));
        assert_eq!(v.end_ms, Some(2 * MIN));
    }

    #[test]
    fn a_pause_pushes_the_end_with_the_clock() {
        let mut e = show();
        e.go(0);
        e.pause(MIN);
        let v = view(&e, Some(0), 4 * MIN);
        assert!(v.paused);
        let c = v.current.unwrap();
        assert_eq!((c.start_ms, c.remaining_ms, c.permille), (0, 9 * MIN, 100));
        assert_eq!(v.rows[1].end_ms, Some(13 * MIN));
        assert_eq!(v.rows[1].permille, 100);
        assert_eq!(v.drift_ms, Some(3 * MIN));
    }

    #[test]
    fn the_nearest_start_crosses_midnight() {
        const H: i64 = 60 * MIN;
        let now = 1_000 * H;
        assert_eq!(nearest(now, 8 * H, 9 * H), now + H);
        assert_eq!(nearest(now, 0, 23 * H), now - H);
        assert_eq!(nearest(now, 22 * H, 9 * H), now + 11 * H);
    }
}
