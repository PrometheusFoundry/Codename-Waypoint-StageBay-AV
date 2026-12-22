//! Cue list and GO engine. Deterministic: the caller passes `now_ms`; the
//! engine returns what to do (`Fired`) and never sends anything itself.

use crate::patch::UniverseSpec;

/// What happens when this cue ends or starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Continue {
    /// Wait for the next GO.
    None,
    /// Start the next cue `post_wait_ms` after this one starts.
    AutoContinue,
    /// Start the next cue when this one ends.
    AutoFollow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CueKind {
    /// A note. Instant.
    Memo,
    /// Does nothing for `duration_ms`.
    Wait,
    /// Sets lighting channels (plain numbers or fixture names) over `fade_ms`.
    /// The cue lasts for its fade.
    Light {
        spec: UniverseSpec,
        channels: String,
        fade_ms: i64,
    },
    /// An OSC message for the bridge (ADR-0009 slice 5), for example Flashback's `/cue/12/start`.
    Osc { address: String, args: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cue {
    /// Stable id, never reused.
    pub id: u32,
    pub number: String,
    pub name: String,
    pub kind: CueKind,
    /// Length of a Wait or Memo hold in ms (a Light cue lasts its fade).
    pub duration_ms: i64,
    pub pre_wait_ms: i64,
    pub post_wait_ms: i64,
    pub cont: Continue,
    pub armed: bool,
}

impl Cue {
    pub fn new(id: u32, name: &str, kind: CueKind) -> Self {
        Self {
            id,
            number: String::new(),
            name: name.into(),
            kind,
            duration_ms: 0,
            pre_wait_ms: 0,
            post_wait_ms: 0,
            cont: Continue::None,
            armed: true,
        }
    }

    /// How long the cue runs once it starts.
    pub fn run_ms(&self) -> i64 {
        match &self.kind {
            CueKind::Light { fade_ms, .. } => (*fade_ms).max(0),
            CueKind::Wait | CueKind::Memo => self.duration_ms.max(0),
            CueKind::Osc { .. } => 0,
        }
    }
}

/// A cue that started: do this now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fired {
    pub cue_id: u32,
    /// The moment it started, which may be before `now` when ticks are late.
    pub at_ms: i64,
    pub kind: CueKind,
}

/// A running cue, for display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunView {
    pub cue_id: u32,
    pub remaining_ms: i64,
}

/// The segment the show is in: the last note or wait that started, or the last
/// other cue when no note or wait is running.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Segment {
    pub cue_id: u32,
    pub start_ms: i64,
    /// Where it ends, with the minutes added or removed and the pauses.
    pub end_ms: i64,
    /// How long it runs, without the pauses.
    pub length_ms: i64,
    /// A note or a wait: it can run over its time.
    pub hold: bool,
}

/// When a cue really started and, once known, ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Played {
    pub cue_id: u32,
    pub start_ms: i64,
    pub end_ms: Option<i64>,
}

struct Run {
    idx: usize,
    end: i64,
    /// Starts the next cue at its end (cleared when GO already did).
    follow: bool,
}

struct Lead {
    idx: usize,
    start: i64,
    end: i64,
}

/// The engine keeps its own time, which stands still during a pause: `offset`
/// is how long the show has been paused in all. Every time that goes in or
/// comes out is the caller's.
#[derive(Default)]
pub struct Engine {
    cues: Vec<Cue>,
    standby: Option<usize>,
    /// (when, cue index) waiting for a pre-wait, auto-continue or auto-follow.
    scheduled: Vec<(i64, usize)>,
    running: Vec<Run>,
    played: Vec<Played>,
    lead: Option<Lead>,
    paused_at: Option<i64>,
    offset: i64,
    auto_next: bool,
}

impl Engine {
    pub fn new(cues: Vec<Cue>) -> Self {
        let mut e = Self {
            cues,
            ..Self::default()
        };
        e.standby = e.armed_from(0);
        e
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    /// The first armed cue at or after `i`.
    fn armed_from(&self, i: usize) -> Option<usize> {
        (i..self.cues.len()).find(|&k| self.cues[k].armed)
    }

    /// Take an edited list without stopping the show: what runs, waits or
    /// stands by is found again by cue id, and a deleted cue drops out.
    pub fn replace_cues(&mut self, cues: Vec<Cue>) {
        let at = |old: &[Cue], i: usize| cues.iter().position(|c| c.id == old[i].id);
        let standby = match self.standby {
            // The cue after a deleted one takes its place.
            Some(s) => (s..self.cues.len()).find_map(|i| at(&self.cues, i)),
            // The list was at its end: only what was added after the last cue is next.
            None => match self.cues.len() {
                0 => Some(0),
                n => at(&self.cues, n - 1).map(|i| i + 1),
            },
        };
        let old = std::mem::take(&mut self.cues);
        self.scheduled = std::mem::take(&mut self.scheduled)
            .into_iter()
            .filter_map(|(t, i)| Some((t, at(&old, i)?)))
            .collect();
        self.running = std::mem::take(&mut self.running)
            .into_iter()
            .filter_map(|r| {
                let idx = at(&old, r.idx)?;
                let cont = cues[idx].cont;
                Some(Run {
                    idx,
                    // A changed setting counts for the cue that is running.
                    follow: if cont == old[r.idx].cont {
                        r.follow
                    } else {
                        cont == Continue::AutoFollow
                    },
                    ..r
                })
            })
            .collect();
        self.lead = self.lead.take().and_then(|l| {
            Some(Lead {
                idx: at(&old, l.idx)?,
                ..l
            })
        });
        self.played
            .retain(|p| cues.iter().any(|c| c.id == p.cue_id));
        self.cues = cues;
        self.standby = standby.and_then(|i| self.armed_from(i));
    }

    pub fn standby_id(&self) -> Option<u32> {
        self.standby.map(|i| self.cues[i].id)
    }

    /// Choose the cue the next GO starts. A disarmed cue is refused.
    pub fn set_standby(&mut self, cue_id: u32) -> bool {
        match self.cues.iter().position(|c| c.id == cue_id && c.armed) {
            Some(i) => {
                self.standby = Some(i);
                true
            }
            None => false,
        }
    }

    pub fn has_played(&self, cue_id: u32) -> bool {
        self.played.iter().any(|p| p.cue_id == cue_id)
    }

    /// The cues that started, oldest first.
    pub fn played(&self) -> &[Played] {
        &self.played
    }

    /// Start the standby cue by itself when a note or a wait reaches its end.
    /// Lights and messages never chain this way: they have their own setting.
    pub fn set_auto_next(&mut self, on: bool) {
        self.auto_next = on;
    }

    pub fn auto_next(&self) -> bool {
        self.auto_next
    }

    fn inner(&self, now_ms: i64) -> i64 {
        self.paused_at.unwrap_or(now_ms - self.offset)
    }

    pub fn is_paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// Hold the countdown and everything that would start by itself. Returns
    /// whether there was something to hold.
    pub fn pause(&mut self, now_ms: i64) -> bool {
        if self.paused_at.is_some() || (self.is_idle() && self.lead.is_none()) {
            return false;
        }
        self.paused_at = Some(now_ms - self.offset);
        true
    }

    pub fn resume(&mut self, now_ms: i64) {
        if let Some(p) = self.paused_at.take() {
            self.offset = now_ms - p;
        }
    }

    /// GO: fire the standby cue (after its pre-wait) and move standby on.
    /// Disarmed cues are skipped. A note or a wait takes over from the one that
    /// was running; other cues leave it running. A pause ends. Returns what
    /// starts right now.
    pub fn go(&mut self, now_ms: i64) -> Vec<Fired> {
        let Some(i) = self.standby else {
            return Vec::new();
        };
        // What was due before this GO starts first.
        let mut out = self.tick(now_ms);
        // That may have taken the standby cue itself: do not start two.
        if self.standby != Some(i) {
            return out;
        }
        self.resume(now_ms);
        let now = self.inner(now_ms);
        // A cue that would have started this one at its end no longer does.
        for k in 0..self.running.len() {
            if self.armed_from(self.running[k].idx + 1) == Some(i) {
                self.running[k].follow = false;
            }
        }
        if self.is_hold(i) {
            let (over, keep): (Vec<Run>, Vec<Run>) = std::mem::take(&mut self.running)
                .into_iter()
                .partition(|r| matches!(self.cues[r.idx].kind, CueKind::Memo | CueKind::Wait));
            self.running = keep;
            for r in over {
                self.ended(r.idx, now);
            }
        }
        self.schedule(i, now);
        out.extend(self.tick(now_ms));
        out
    }

    fn is_hold(&self, i: usize) -> bool {
        matches!(self.cues[i].kind, CueKind::Memo | CueKind::Wait) && self.cues[i].run_ms() > 0
    }

    /// Stop everything that runs or waits. Lighting levels stay (like a desk);
    /// the caller decides about fades in progress. The next GO goes on from
    /// the standby cue.
    pub fn panic(&mut self) {
        self.scheduled.clear();
        self.running.clear();
        self.lead = None;
        self.paused_at = None;
        self.offset = 0;
    }

    /// Clear the played marks.
    pub fn reset(&mut self) {
        self.played.clear();
    }

    /// Stop, forget what was played and stand by on the first cue.
    pub fn rewind(&mut self) {
        self.panic();
        self.reset();
        self.standby = self.armed_from(0);
    }

    /// Give the current segment more or less time. It never ends before now;
    /// a segment that ran over gets the extra time from now on.
    pub fn adjust(&mut self, delta_ms: i64, now_ms: i64) {
        let now = self.inner(now_ms);
        let Some(l) = &mut self.lead else { return };
        let idx = l.idx;
        if !matches!(self.cues[idx].kind, CueKind::Memo | CueKind::Wait) {
            return;
        }
        l.end = (l.end.max(now) + delta_ms).max(now);
        let end = l.end;
        match self.running.iter_mut().find(|r| r.idx == idx) {
            Some(r) => r.end = end,
            None if end > now => {
                self.running.push(Run {
                    idx,
                    end,
                    follow: false,
                });
                if let Some(p) = self
                    .played
                    .iter_mut()
                    .find(|p| p.cue_id == self.cues[idx].id)
                {
                    p.end_ms = None;
                }
            }
            None => {}
        }
    }

    fn schedule(&mut self, idx: usize, at: i64) {
        self.scheduled
            .push((at + self.cues[idx].pre_wait_ms.max(0), idx));
        // Standby moves past the cue that was just fired.
        if self.standby.is_none_or(|s| s <= idx) {
            self.standby = self.armed_from(idx + 1);
        }
    }

    fn ended(&mut self, idx: usize, at: i64) {
        let (id, offset) = (self.cues[idx].id, self.offset);
        if let Some(p) = self.played.iter_mut().find(|p| p.cue_id == id) {
            p.end_ms = Some(at + offset);
        }
    }

    /// Start whatever is due at `now_ms`, in time order, including cascades.
    /// Nothing starts during a pause.
    pub fn tick(&mut self, now_ms: i64) -> Vec<Fired> {
        let mut out = Vec::new();
        if self.paused_at.is_some() {
            return out;
        }
        let now = self.inner(now_ms);
        for _ in 0..(self.cues.len() * 4 + 16) {
            let sched = self
                .scheduled
                .iter()
                .enumerate()
                .filter(|(_, s)| s.0 <= now)
                .min_by_key(|(_, s)| s.0)
                .map(|(k, s)| (k, s.0));
            let end = self
                .running
                .iter()
                .enumerate()
                .filter(|(_, r)| r.end <= now)
                .min_by_key(|(_, r)| r.end)
                .map(|(k, r)| (k, r.end));
            let sched_first = match (sched, end) {
                (None, None) => break,
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (Some((_, at)), Some((_, t))) => at <= t,
            };
            if sched_first {
                let (k, at) = sched.unwrap_or_default();
                let (_, idx) = self.scheduled.remove(k);
                self.start(idx, at, &mut out);
            } else {
                let (k, t) = end.unwrap_or_default();
                let r = self.running.remove(k);
                self.ended(r.idx, t);
                self.after(r.idx, r.follow, t);
            }
        }
        out
    }

    /// What starts because cue `idx` reached its end at `t`.
    fn after(&mut self, idx: usize, follow: bool, t: i64) {
        let next = if follow {
            self.armed_from(idx + 1)
        } else if self.auto_next
            && self.is_hold(idx)
            && self.cues[idx].cont == Continue::None
            && self.lead.as_ref().is_some_and(|l| l.idx == idx)
        {
            self.standby
        } else {
            None
        };
        if let Some(n) = next {
            self.schedule(n, t);
        }
    }

    fn start(&mut self, idx: usize, at: i64, out: &mut Vec<Fired>) {
        let c = self.cues[idx].clone();
        let run = c.run_ms();
        self.played.retain(|p| p.cue_id != c.id);
        self.played.push(Played {
            cue_id: c.id,
            start_ms: at + self.offset,
            end_ms: (run == 0).then_some(at + self.offset),
        });
        // A light or a message in the middle of a note does not take its place.
        let held = self
            .lead
            .as_ref()
            .is_some_and(|l| self.is_hold(l.idx) && self.running.iter().any(|r| r.idx == l.idx));
        if self.is_hold(idx) || !held {
            // A segment that ran over really ends when the next one starts.
            if let Some(l) = self.lead.take().filter(|l| l.idx != idx) {
                self.ended(l.idx, at);
            }
            self.lead = Some(Lead {
                idx,
                start: at,
                end: at + run,
            });
        }
        out.push(Fired {
            cue_id: c.id,
            at_ms: at + self.offset,
            kind: c.kind.clone(),
        });
        let follow = c.cont == Continue::AutoFollow;
        if run > 0 {
            self.running.push(Run {
                idx,
                end: at + run,
                follow,
            });
        } else if follow {
            self.after(idx, true, at);
        }
        if c.cont == Continue::AutoContinue
            && let Some(n) = self.armed_from(idx + 1)
        {
            self.schedule(
                n,
                at + c.post_wait_ms.max(0) - self.cues[n].pre_wait_ms.max(0),
            );
        }
    }

    /// Cues running now with the time left, in list order.
    pub fn running(&self, now_ms: i64) -> Vec<RunView> {
        let now = self.inner(now_ms);
        let mut v: Vec<_> = self
            .running
            .iter()
            .map(|r| {
                (
                    r.idx,
                    RunView {
                        cue_id: self.cues[r.idx].id,
                        remaining_ms: (r.end - now).max(0),
                    },
                )
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
    }

    /// The segment the show is in. During a pause its end moves with the clock.
    pub fn segment(&self, now_ms: i64) -> Option<Segment> {
        let shift = now_ms - self.inner(now_ms);
        self.lead.as_ref().map(|l| Segment {
            cue_id: self.cues[l.idx].id,
            start_ms: self
                .played
                .iter()
                .find(|p| p.cue_id == self.cues[l.idx].id)
                .map_or(l.start + shift, |p| p.start_ms),
            end_ms: l.end + shift,
            length_ms: l.end - l.start,
            hold: self.is_hold(l.idx),
        })
    }

    pub fn is_idle(&self) -> bool {
        self.scheduled.is_empty() && self.running.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch::Protocol;

    fn memo(id: u32) -> Cue {
        Cue::new(id, &format!("m{id}"), CueKind::Memo)
    }
    fn wait(id: u32, ms: i64) -> Cue {
        let mut c = Cue::new(id, &format!("w{id}"), CueKind::Wait);
        c.duration_ms = ms;
        c
    }
    fn light(id: u32, fade_ms: i64) -> Cue {
        Cue::new(
            id,
            &format!("l{id}"),
            CueKind::Light {
                spec: UniverseSpec {
                    protocol: Protocol::Sacn,
                    universe: 1,
                    host: String::new(),
                },
                channels: "1=full".into(),
                fade_ms,
            },
        )
    }
    fn ids(f: &[Fired]) -> Vec<u32> {
        f.iter().map(|x| x.cue_id).collect()
    }

    #[test]
    fn go_fires_standby_and_advances() {
        let mut e = Engine::new(vec![memo(1), memo(2), memo(3)]);
        assert_eq!(e.standby_id(), Some(1));
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert_eq!(e.standby_id(), Some(2));
        e.go(10);
        assert_eq!(e.go(20).len(), 1);
        assert_eq!(e.standby_id(), None);
        assert!(e.go(30).is_empty(), "nothing after the last cue");
        assert!(e.has_played(3));
    }

    #[test]
    fn pre_wait_delays_the_start() {
        let mut c = memo(1);
        c.pre_wait_ms = 500;
        let mut e = Engine::new(vec![c]);
        assert!(e.go(1000).is_empty());
        assert!(e.tick(1499).is_empty());
        let f = e.tick(1500);
        assert_eq!((ids(&f), f[0].at_ms), (vec![1], 1500));
    }

    #[test]
    fn auto_continue_starts_next_after_post_wait() {
        let mut a = wait(1, 10_000);
        a.cont = Continue::AutoContinue;
        a.post_wait_ms = 2000;
        let mut e = Engine::new(vec![a, memo(2)]);
        assert_eq!(ids(&e.go(0)), vec![1]);
        assert!(e.tick(1999).is_empty());
        assert_eq!(ids(&e.tick(2000)), vec![2]);
        assert_eq!(e.running(2000).len(), 1, "cue 1 still runs");
    }

    #[test]
    fn auto_follow_starts_next_when_this_ends() {
        let mut a = wait(1, 3000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        assert!(e.tick(2999).is_empty());
        assert_eq!(e.running(2000)[0].remaining_ms, 1000);
        // A late tick still reports the true start time.
        let f = e.tick(3500);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 3000));
    }

    #[test]
    fn cascade_through_instant_cues_in_one_go() {
        let mut a = memo(1);
        a.cont = Continue::AutoFollow;
        let mut b = memo(2);
        b.cont = Continue::AutoContinue;
        let mut e = Engine::new(vec![a, b, memo(3), memo(4)]);
        assert_eq!(ids(&e.go(0)), vec![1, 2, 3]);
        assert_eq!(e.standby_id(), Some(4), "standby moves past the cascade");
    }

    #[test]
    fn disarmed_cues_are_skipped() {
        let mut b = memo(2);
        b.armed = false;
        let mut e = Engine::new(vec![memo(1), b, memo(3)]);
        e.go(0);
        assert_eq!(ids(&e.go(1)), vec![3]);
    }

    #[test]
    fn light_cue_lasts_its_fade_and_carries_its_data() {
        let spec = UniverseSpec {
            protocol: Protocol::Sacn,
            universe: 1,
            host: String::new(),
        };
        let l = Cue::new(
            1,
            "wash",
            CueKind::Light {
                spec,
                channels: "1=full".into(),
                fade_ms: 2000,
            },
        );
        let mut e = Engine::new(vec![l]);
        let f = e.go(100);
        assert!(matches!(f[0].kind, CueKind::Light { fade_ms: 2000, .. }));
        assert_eq!(e.running(1100)[0].remaining_ms, 1000);
        e.tick(2100);
        assert!(e.is_idle());
    }

    #[test]
    fn panic_stops_waiting_and_running() {
        let mut a = wait(1, 5000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, memo(2)]);
        e.go(0);
        e.panic();
        assert!(e.tick(6000).is_empty());
        assert!(e.is_idle());
    }

    #[test]
    fn set_standby_and_reset() {
        let mut e = Engine::new(vec![memo(1), memo(2)]);
        assert!(e.set_standby(2));
        assert!(!e.set_standby(99));
        e.go(0);
        assert!(e.has_played(2));
        e.reset();
        assert!(!e.has_played(2));
    }

    #[test]
    fn go_ends_the_running_note_and_its_follow_does_not_fire_twice() {
        let mut a = wait(1, 10_000);
        a.cont = Continue::AutoFollow;
        let mut e = Engine::new(vec![a, wait(2, 5000), memo(3)]);
        e.go(0);
        assert_eq!(ids(&e.go(4000)), vec![2]);
        assert_eq!(e.running(4000).len(), 1, "cue 1 is over");
        assert_eq!(e.played()[0].end_ms, Some(4000));
        assert!(e.tick(10_000).is_empty(), "cue 2 is not started again");
        assert_eq!(e.standby_id(), Some(3));
    }

    #[test]
    fn a_light_leaves_the_note_running_as_the_segment() {
        let mut l = light(2, 1000);
        l.cont = Continue::None;
        let mut e = Engine::new(vec![wait(1, 60_000), l, wait(3, 1000)]);
        e.go(0);
        e.go(5000);
        let s = e.segment(5000).unwrap();
        assert_eq!((s.cue_id, s.end_ms, s.hold), (1, 60_000, true));
        assert_eq!(e.running(5500).len(), 2);
    }

    #[test]
    fn auto_next_chains_notes_but_never_lights() {
        let mut e = Engine::new(vec![wait(1, 1000), light(2, 500), wait(3, 1000)]);
        e.set_auto_next(true);
        e.go(0);
        let f = e.tick(1200);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 1000), "at the true end");
        assert!(e.tick(9000).is_empty(), "a light waits for GO");
        e.go(10_000);
        assert!(e.tick(20_000).is_empty(), "nothing after the last cue");
    }

    #[test]
    fn without_auto_next_the_segment_runs_over() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        e.go(0);
        e.tick(1500);
        assert_eq!(e.segment(1500).unwrap().end_ms, 1000);
        assert_eq!(e.standby_id(), Some(2));
        e.go(1700);
        assert_eq!(e.played()[0].end_ms, Some(1700), "it ended at the GO");
    }

    #[test]
    fn a_pause_holds_the_countdown_and_the_chain() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        assert!(!e.pause(0), "nothing to hold before the first GO");
        e.set_auto_next(true);
        e.go(0);
        assert!(e.pause(400));
        assert!(e.tick(5000).is_empty());
        assert_eq!(e.running(5000)[0].remaining_ms, 600);
        assert_eq!(e.segment(5000).unwrap().end_ms, 5600);
        e.resume(5000);
        assert!(e.tick(5599).is_empty());
        let f = e.tick(5600);
        assert_eq!((ids(&f), f[0].at_ms), (vec![2], 5600));
        // GO during a pause starts the next cue and ends the pause.
        e.pause(5700);
        e.rewind();
        e.go(6000);
        e.pause(6100);
        assert_eq!(ids(&e.go(7000)), vec![2]);
        assert!(!e.is_paused());
        assert_eq!(e.running(7000)[0].remaining_ms, 1000);
    }

    #[test]
    fn minutes_are_added_and_removed_but_never_before_now() {
        let mut e = Engine::new(vec![wait(1, 60_000), wait(2, 1000)]);
        e.adjust(60_000, 0);
        e.go(0);
        e.adjust(60_000, 1000);
        assert_eq!(e.segment(1000).unwrap().end_ms, 120_000);
        e.adjust(-60_000, 90_000);
        assert_eq!(e.segment(90_000).unwrap().end_ms, 90_000);
        e.tick(100_000);
        // Over its time: the extra minute counts from now.
        e.adjust(60_000, 100_000);
        assert_eq!(e.running(100_000)[0].remaining_ms, 60_000);
        assert_eq!(e.played()[0].end_ms, None);
    }

    #[test]
    fn an_edited_list_does_not_stop_the_show() {
        let mut e = Engine::new(vec![wait(1, 60_000), wait(2, 1000), wait(3, 1000)]);
        e.go(0);
        e.replace_cues(vec![
            wait(9, 5),
            wait(1, 60_000),
            wait(3, 1000),
            wait(4, 10),
        ]);
        assert_eq!(e.running(1000)[0].cue_id, 1);
        assert_eq!(e.standby_id(), Some(3), "2 was next and is gone");
        e.go(2000);
        e.go(3000);
        assert_eq!(e.standby_id(), None);
        e.replace_cues(vec![wait(9, 5), wait(1, 60_000), wait(4, 10), wait(5, 10)]);
        assert_eq!(e.standby_id(), Some(5), "added after the last cue");
        e.replace_cues(vec![]);
        assert_eq!((e.standby_id(), e.is_idle()), (None, true));
        e.replace_cues(vec![wait(6, 10)]);
        assert_eq!(e.standby_id(), Some(6));
    }

    #[test]
    fn a_running_cue_takes_the_follow_that_is_set_meanwhile() {
        let mut e = Engine::new(vec![wait(1, 1000), wait(2, 1000)]);
        e.go(0);
        let mut a = wait(1, 1000);
        a.cont = Continue::AutoFollow;
        e.replace_cues(vec![a, wait(2, 1000)]);
        assert_eq!(ids(&e.tick(1000)), vec![2]);
    }

    #[test]
    fn chains_step_over_a_disarmed_cue_and_standby_never_rests_on_one() {
        let mut off = memo(1);
        off.armed = false;
        let mut a = memo(2);
        a.cont = Continue::AutoFollow;
        let mut off2 = memo(3);
        off2.armed = false;
        let mut e = Engine::new(vec![off, a, off2.clone(), memo(4)]);
        assert_eq!(e.standby_id(), Some(2));
        assert!(!e.set_standby(3));
        assert_eq!(ids(&e.go(0)), vec![2, 4]);
    }
}
