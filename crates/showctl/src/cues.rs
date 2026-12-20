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

struct Run {
    idx: usize,
    end: i64,
}

#[derive(Default)]
pub struct Engine {
    cues: Vec<Cue>,
    standby: Option<usize>,
    /// (when, cue index) waiting for a pre-wait, auto-continue or auto-follow.
    scheduled: Vec<(i64, usize)>,
    running: Vec<Run>,
    played: Vec<u32>,
}

impl Engine {
    pub fn new(cues: Vec<Cue>) -> Self {
        let standby = if cues.is_empty() { None } else { Some(0) };
        Self {
            cues,
            standby,
            ..Self::default()
        }
    }

    pub fn cues(&self) -> &[Cue] {
        &self.cues
    }

    pub fn standby_id(&self) -> Option<u32> {
        self.standby.map(|i| self.cues[i].id)
    }

    pub fn set_standby(&mut self, cue_id: u32) -> bool {
        match self.cues.iter().position(|c| c.id == cue_id) {
            Some(i) => {
                self.standby = Some(i);
                true
            }
            None => false,
        }
    }

    pub fn has_played(&self, cue_id: u32) -> bool {
        self.played.contains(&cue_id)
    }

    /// GO: fire the standby cue (after its pre-wait) and move standby on.
    /// Disarmed cues are skipped. Returns what starts right now.
    pub fn go(&mut self, now_ms: i64) -> Vec<Fired> {
        let Some(mut i) = self.standby else {
            return Vec::new();
        };
        while i < self.cues.len() && !self.cues[i].armed {
            i += 1;
        }
        if i >= self.cues.len() {
            self.standby = None;
            return Vec::new();
        }
        self.schedule(i, now_ms);
        self.tick(now_ms)
    }

    /// Stop everything that runs or waits. Lighting levels stay (like a desk);
    /// the caller decides about fades in progress.
    pub fn panic(&mut self) {
        self.scheduled.clear();
        self.running.clear();
    }

    /// Clear the played marks.
    pub fn reset(&mut self) {
        self.played.clear();
    }

    fn schedule(&mut self, idx: usize, now_ms: i64) {
        let at = now_ms + self.cues[idx].pre_wait_ms.max(0);
        self.scheduled.push((at, idx));
        // Standby moves past the cue that was just fired.
        if self.standby.is_none_or(|s| s <= idx) {
            self.standby = (idx + 1 < self.cues.len()).then_some(idx + 1);
        }
    }

    /// Start whatever is due at `now_ms`, in time order, including cascades.
    pub fn tick(&mut self, now_ms: i64) -> Vec<Fired> {
        let mut out = Vec::new();
        for _ in 0..(self.cues.len() * 4 + 16) {
            let sched = self
                .scheduled
                .iter()
                .enumerate()
                .filter(|(_, s)| s.0 <= now_ms)
                .min_by_key(|(_, s)| s.0)
                .map(|(k, s)| (k, s.0));
            let end = self
                .running
                .iter()
                .enumerate()
                .filter(|(_, r)| r.end <= now_ms)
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
                if self.cues[r.idx].cont == Continue::AutoFollow && r.idx + 1 < self.cues.len() {
                    self.schedule(r.idx + 1, t);
                }
            }
        }
        out
    }

    fn start(&mut self, idx: usize, at: i64, out: &mut Vec<Fired>) {
        let c = self.cues[idx].clone();
        self.played.retain(|&p| p != c.id);
        self.played.push(c.id);
        out.push(Fired {
            cue_id: c.id,
            at_ms: at,
            kind: c.kind.clone(),
        });
        if c.run_ms() > 0 {
            self.running.push(Run {
                idx,
                end: at + c.run_ms(),
            });
        } else if c.cont == Continue::AutoFollow && idx + 1 < self.cues.len() {
            self.schedule(idx + 1, at);
        }
        if c.cont == Continue::AutoContinue && idx + 1 < self.cues.len() {
            self.schedule(
                idx + 1,
                at + c.post_wait_ms.max(0) - self.cues[idx + 1].pre_wait_ms.max(0),
            );
        }
    }

    /// Cues running now with the time left, in list order.
    pub fn running(&self, now_ms: i64) -> Vec<RunView> {
        let mut v: Vec<_> = self
            .running
            .iter()
            .map(|r| {
                (
                    r.idx,
                    RunView {
                        cue_id: self.cues[r.idx].id,
                        remaining_ms: (r.end - now_ms).max(0),
                    },
                )
            })
            .collect();
        v.sort_by_key(|x| x.0);
        v.into_iter().map(|x| x.1).collect()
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
}
