//! Universe state, fades and the frames to send. Time comes in as `now_ms`.

use crate::Levels;
use crate::patch::UniverseSpec;

const SLOTS: usize = 512;

/// One DMX frame to send: trailing zeros trimmed (at least 2 slots).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub spec: UniverseSpec,
    pub data: Vec<u8>,
}

struct Uni {
    spec: UniverseSpec,
    data: [i64; SLOTS], // level * 1000, so fades stay in whole numbers
    last_sent: Option<i64>,
    dirty: bool,
}

struct Fade {
    uni: usize,
    from: [i64; SLOTS],
    to: [i64; SLOTS],
    t0: i64,
    ms: i64,
}

#[derive(Default)]
pub struct Lights {
    unis: Vec<Uni>,
    fades: Vec<Fade>,
}

fn trimmed(data: &[i64; SLOTS]) -> Vec<u8> {
    let lv = |v: i64| ((v + 500) / 1000).clamp(0, 255) as u8;
    let mut n = SLOTS;
    while n > 1 && lv(data[n - 1]) == 0 {
        n -= 1;
    }
    data[..n.max(2)].iter().map(|&v| lv(v)).collect()
}

impl Lights {
    pub fn new() -> Self {
        Self::default()
    }

    fn index(&mut self, spec: &UniverseSpec) -> usize {
        if let Some(i) = self.unis.iter().position(|u| &u.spec == spec) {
            return i;
        }
        self.unis.push(Uni {
            spec: spec.clone(),
            data: [0; SLOTS],
            last_sent: None,
            dirty: true,
        });
        self.unis.len() - 1
    }

    /// Set channels over `fade_ms` (0 = at once). `blackout` also sets every
    /// other channel on that universe to 0. A new cue on a universe takes over
    /// from the levels it holds now. Levels stay after the cue ends, like a desk.
    pub fn apply(
        &mut self,
        spec: &UniverseSpec,
        set: &Levels,
        fade_ms: i64,
        now_ms: i64,
        blackout: bool,
    ) {
        let i = self.index(spec);
        let mut to = if blackout {
            [0; SLOTS]
        } else {
            self.unis[i].data
        };
        for (&c, &v) in set {
            if (1..=SLOTS as u16).contains(&c) {
                to[usize::from(c) - 1] = i64::from(v) * 1000;
            }
        }
        self.fades.retain(|f| f.uni != i);
        if fade_ms <= 0 {
            self.unis[i].data = to;
            self.unis[i].dirty = true;
        } else {
            self.fades.push(Fade {
                uni: i,
                from: self.unis[i].data,
                to,
                t0: now_ms,
                ms: fade_ms,
            });
        }
    }

    /// Frames to send now: universes that changed (every tick while fading),
    /// plus a keepalive for each universe once a second.
    pub fn tick(&mut self, now_ms: i64) -> Vec<Frame> {
        for f in &self.fades {
            let el = (now_ms - f.t0).clamp(0, f.ms);
            let u = &mut self.unis[f.uni];
            for k in 0..SLOTS {
                u.data[k] = f.from[k] + (f.to[k] - f.from[k]) * el / f.ms;
            }
            u.dirty = true;
        }
        self.fades.retain(|f| now_ms - f.t0 < f.ms);
        let mut out = Vec::new();
        for u in &mut self.unis {
            if !u.dirty && u.last_sent.is_some_and(|t| now_ms - t < 1000) {
                continue;
            }
            out.push(Frame {
                spec: u.spec.clone(),
                data: trimmed(&u.data),
            });
            u.last_sent = Some(now_ms);
            u.dirty = false;
        }
        out
    }

    /// What each universe holds now, for the dashboard (sorted, trailing zeros trimmed).
    pub fn snapshot(&self) -> Vec<(UniverseSpec, Vec<u8>, bool)> {
        let mut v: Vec<_> = self
            .unis
            .iter()
            .map(|u| {
                (
                    u.spec.clone(),
                    trimmed(&u.data),
                    self.fades.iter().any(|f| self.unis[f.uni].spec == u.spec),
                )
            })
            .collect();
        v.sort_by(|a, b| a.0.cmp(&b.0));
        v
    }

    pub fn fading(&self) -> bool {
        !self.fades.is_empty()
    }

    pub fn clear(&mut self) {
        self.unis.clear();
        self.fades.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patch::Protocol;

    fn spec(u: u16) -> UniverseSpec {
        UniverseSpec {
            protocol: Protocol::Sacn,
            universe: u,
            host: String::new(),
        }
    }
    fn lv(pairs: &[(u16, u8)]) -> Levels {
        pairs.iter().copied().collect()
    }

    #[test]
    fn instant_set_sends_once_then_keepalive() {
        let mut l = Lights::new();
        l.apply(&spec(1), &lv(&[(1, 255), (3, 10)]), 0, 0, false);
        let f = l.tick(0);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].data, vec![255, 0, 10]);
        assert!(l.tick(500).is_empty());
        assert_eq!(l.tick(1000).len(), 1, "keepalive after one second");
    }

    #[test]
    fn fade_is_linear_and_ends_exactly() {
        let mut l = Lights::new();
        l.apply(&spec(1), &lv(&[(1, 200)]), 0, 0, false);
        l.tick(0);
        l.apply(&spec(1), &lv(&[(1, 0)]), 1000, 0, false);
        assert_eq!(l.tick(250)[0].data[0], 150);
        assert_eq!(l.tick(500)[0].data[0], 100);
        assert!(l.fading());
        assert_eq!(l.tick(1000)[0].data[0], 0);
        assert!(!l.fading());
        assert_eq!(l.tick(1100).len(), 0);
    }

    #[test]
    fn new_cue_takes_over_from_current_levels() {
        let mut l = Lights::new();
        l.apply(&spec(1), &lv(&[(1, 100)]), 1000, 0, false);
        l.tick(500); // 50
        l.apply(&spec(1), &lv(&[(1, 250)]), 1000, 500, false);
        assert_eq!(l.tick(1000)[0].data[0], 150); // halfway from 50 to 250
    }

    #[test]
    fn blackout_clears_other_channels() {
        let mut l = Lights::new();
        l.apply(&spec(1), &lv(&[(1, 255), (2, 255)]), 0, 0, false);
        l.apply(&spec(1), &lv(&[(2, 50)]), 0, 1, true);
        assert_eq!(l.tick(1)[0].data, vec![0, 50]);
    }

    #[test]
    fn snapshot_is_sorted_and_flags_fades() {
        let mut l = Lights::new();
        l.apply(&spec(2), &lv(&[(1, 5)]), 0, 0, false);
        l.apply(&spec(1), &lv(&[(1, 5)]), 1000, 0, false);
        let s = l.snapshot();
        assert_eq!(s[0].0.universe, 1);
        assert!(s[0].2 && !s[1].2);
    }
}
