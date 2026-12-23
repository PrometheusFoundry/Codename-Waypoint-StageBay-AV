//! Processing of one strip: preamp, low cut, four-band EQ, gate, compressor,
//! sends and colour, plus the pure curves a screen draws from them.
//!
//! Every value is held in natural units (Hz, dB, Q, ratio). The console's own
//! 0..1 floats exist only at the OSC edge (`to_wire`, `from_wire`), so the
//! screen never does that arithmetic. Wire laws follow the community X32/M32
//! protocol notes and are UNVERIFIED against a real console.

use crate::osc::Arg;
use std::f32::consts::PI;

/// Sends to buses a channel or aux input has (X32: 16 buses).
pub const SENDS: usize = 16;
/// EQ bands per strip.
pub const BANDS: usize = 4;
/// Console colours (0 off, 1 red, 2 green, 3 yellow, 4 blue, 5 magenta, 6 cyan, 7 white,
/// 8..15 the same in inverted style).
pub const COLORS: u8 = 16;

/// Ratios the console offers, by their index on the wire.
pub const RATIOS: [f32; 12] = [
    1.1, 1.3, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 7.0, 10.0, 20.0, 100.0,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BandKind {
    LowCut,
    LowShelf,
    Peq,
    Veq,
    HighShelf,
    HighCut,
}

impl BandKind {
    pub fn index(self) -> u8 {
        match self {
            Self::LowCut => 0,
            Self::LowShelf => 1,
            Self::Peq => 2,
            Self::Veq => 3,
            Self::HighShelf => 4,
            Self::HighCut => 5,
        }
    }
    pub fn from_index(i: u8) -> Self {
        match i {
            0 => Self::LowCut,
            1 => Self::LowShelf,
            3 => Self::Veq,
            4 => Self::HighShelf,
            5 => Self::HighCut,
            _ => Self::Peq,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Band {
    pub kind: BandKind,
    pub hz: f32,
    pub gain_db: f32,
    pub q: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gate {
    pub on: bool,
    pub thr_db: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dyn {
    pub on: bool,
    pub thr_db: f32,
    pub ratio: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Proc {
    pub gain_db: f32,
    pub phantom: bool,
    pub phase: bool,
    pub hpf_on: bool,
    pub hpf_hz: f32,
    pub solo: bool,
    pub color: u8,
    pub eq_on: bool,
    pub eq: [Band; BANDS],
    pub gate: Gate,
    pub dynamics: Dyn,
    /// Send level to bus 1..16, on the fader law (0.0 to 1.0).
    pub sends: [f32; SENDS],
}

impl Default for Proc {
    fn default() -> Self {
        let b = |kind, hz| Band {
            kind,
            hz,
            gain_db: 0.0,
            q: 2.0,
        };
        Self {
            gain_db: 0.0,
            phantom: false,
            phase: false,
            hpf_on: false,
            hpf_hz: 80.0,
            solo: false,
            color: 7,
            eq_on: false,
            eq: [
                b(BandKind::LowShelf, 100.0),
                b(BandKind::Peq, 400.0),
                b(BandKind::Peq, 2500.0),
                b(BandKind::HighShelf, 8000.0),
            ],
            gate: Gate {
                on: false,
                thr_db: -50.0,
            },
            dynamics: Dyn {
                on: false,
                thr_db: -20.0,
                ratio: 3.0,
            },
            sends: [0.0; SENDS],
        }
    }
}

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v.is_finite() { v.clamp(lo, hi) } else { lo }
}

fn nearest_ratio(r: f32) -> usize {
    (0..RATIOS.len())
        .min_by(|&a, &b| {
            (RATIOS[a] - r)
                .abs()
                .partial_cmp(&(RATIOS[b] - r).abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
        .unwrap_or(0)
}

/// `eq.2.f` -> (band index 0-based, field).
fn band_key(what: &str) -> Option<(usize, &str)> {
    let rest = what.strip_prefix("eq.")?;
    let (n, field) = rest.split_once('.')?;
    let n: usize = n.parse().ok()?;
    (1..=BANDS).contains(&n).then(|| (n - 1, field))
}

fn send_key(what: &str) -> Option<usize> {
    let n: usize = what.strip_prefix("send.")?.parse().ok()?;
    (1..=SENDS).contains(&n).then(|| n - 1)
}

impl Proc {
    /// Read one value by its key (the same keys `put` takes and `params` lists).
    pub fn get(&self, what: &str) -> Option<f32> {
        let b = |x: bool| if x { 1.0 } else { 0.0 };
        if let Some((i, f)) = band_key(what) {
            let e = self.eq[i];
            return match f {
                "type" => Some(f32::from(e.kind.index())),
                "f" => Some(e.hz),
                "g" => Some(e.gain_db),
                "q" => Some(e.q),
                _ => None,
            };
        }
        if let Some(i) = send_key(what) {
            return Some(self.sends[i]);
        }
        Some(match what {
            "gain" => self.gain_db,
            "phantom" => b(self.phantom),
            "phase" => b(self.phase),
            "hpf_on" => b(self.hpf_on),
            "hpf" => self.hpf_hz,
            "solo" => b(self.solo),
            "color" => f32::from(self.color),
            "eq_on" => b(self.eq_on),
            "gate_on" => b(self.gate.on),
            "gate_thr" => self.gate.thr_db,
            "dyn_on" => b(self.dynamics.on),
            "dyn_thr" => self.dynamics.thr_db,
            "dyn_ratio" => self.dynamics.ratio,
            _ => return None,
        })
    }

    /// Set one value, clamped to what the console accepts. Returns false for
    /// an unknown key. Non-finite numbers leave the value at its lowest legal one.
    pub fn put(&mut self, what: &str, v: f32) -> bool {
        let on = v >= 0.5;
        if let Some((i, f)) = band_key(what) {
            let e = &mut self.eq[i];
            match f {
                "type" => e.kind = BandKind::from_index(clamp(v, 0.0, 5.0).round() as u8),
                "f" => e.hz = clamp(v, 20.0, 20000.0),
                "g" => e.gain_db = clamp(v, -15.0, 15.0),
                "q" => e.q = clamp(v, 0.3, 10.0),
                _ => return false,
            }
            return true;
        }
        if let Some(i) = send_key(what) {
            self.sends[i] = clamp(v, 0.0, 1.0);
            return true;
        }
        match what {
            "gain" => self.gain_db = clamp(v, -18.0, 18.0),
            "phantom" => self.phantom = on,
            "phase" => self.phase = on,
            "hpf_on" => self.hpf_on = on,
            "hpf" => self.hpf_hz = clamp(v, 20.0, 400.0),
            "solo" => self.solo = on,
            "color" => self.color = clamp(v, 0.0, f32::from(COLORS - 1)).round() as u8,
            "eq_on" => self.eq_on = on,
            "gate_on" => self.gate.on = on,
            "gate_thr" => self.gate.thr_db = clamp(v, -80.0, 0.0),
            "dyn_on" => self.dynamics.on = on,
            "dyn_thr" => self.dynamics.thr_db = clamp(v, -60.0, 0.0),
            "dyn_ratio" => self.dynamics.ratio = RATIOS[nearest_ratio(v)],
            _ => return false,
        }
        true
    }

    /// Every key with its value, in a stable order (a snapshot of the strip).
    pub fn params(&self) -> Vec<(String, f32)> {
        let mut keys: Vec<String> = [
            "gain",
            "phantom",
            "phase",
            "hpf_on",
            "hpf",
            "solo",
            "color",
            "eq_on",
            "gate_on",
            "gate_thr",
            "dyn_on",
            "dyn_thr",
            "dyn_ratio",
        ]
        .map(String::from)
        .into();
        for n in 1..=BANDS {
            for f in ["type", "f", "g", "q"] {
                keys.push(format!("eq.{n}.{f}"));
            }
        }
        for n in 1..=SENDS {
            keys.push(format!("send.{n}"));
        }
        keys.into_iter()
            .filter_map(|k| self.get(&k).map(|v| (k, v)))
            .collect()
    }

    /// EQ response in dB at `hz`, low cut and bands together (0 dB when the EQ is off
    /// and the low cut is off).
    pub fn eq_db(&self, hz: f32) -> f32 {
        let mut db = 0.0;
        if self.hpf_on {
            db += biquad_db(Shape::HighPass, self.hpf_hz, 0.0, 0.707, hz);
        }
        if self.eq_on {
            for b in &self.eq {
                let shape = match b.kind {
                    BandKind::LowCut => Shape::HighPass,
                    BandKind::HighCut => Shape::LowPass,
                    BandKind::LowShelf => Shape::LowShelf,
                    BandKind::HighShelf => Shape::HighShelf,
                    BandKind::Peq | BandKind::Veq => Shape::Peak,
                };
                db += biquad_db(shape, b.hz, b.gain_db, b.q, hz);
            }
        }
        db
    }

    /// `points` samples of the EQ response, log-spaced from 20 Hz to 20 kHz.
    pub fn eq_curve(&self, points: usize) -> Vec<(f32, f32)> {
        let n = points.max(2);
        (0..n)
            .map(|i| {
                let hz = 20.0 * 1000f32.powf(i as f32 / (n - 1) as f32);
                (hz, self.eq_db(hz))
            })
            .collect()
    }
}

#[derive(Clone, Copy)]
enum Shape {
    Peak,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
}

/// Magnitude in dB of an RBJ biquad at `hz` (sample rate 48 kHz).
fn biquad_db(shape: Shape, f0: f32, gain_db: f32, q: f32, hz: f32) -> f32 {
    const FS: f32 = 48_000.0;
    let f0 = f0.clamp(1.0, FS * 0.49);
    let a = 10f32.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * f0 / FS;
    let (sin, cos) = w0.sin_cos();
    let alpha = sin / (2.0 * q.max(0.05));
    let (b0, b1, b2, a0, a1, a2) = match shape {
        Shape::Peak => (
            1.0 + alpha * a,
            -2.0 * cos,
            1.0 - alpha * a,
            1.0 + alpha / a,
            -2.0 * cos,
            1.0 - alpha / a,
        ),
        Shape::LowShelf => {
            let s = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) - (a - 1.0) * cos + s),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cos),
                a * ((a + 1.0) - (a - 1.0) * cos - s),
                (a + 1.0) + (a - 1.0) * cos + s,
                -2.0 * ((a - 1.0) + (a + 1.0) * cos),
                (a + 1.0) + (a - 1.0) * cos - s,
            )
        }
        Shape::HighShelf => {
            let s = 2.0 * a.sqrt() * alpha;
            (
                a * ((a + 1.0) + (a - 1.0) * cos + s),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cos),
                a * ((a + 1.0) + (a - 1.0) * cos - s),
                (a + 1.0) - (a - 1.0) * cos + s,
                2.0 * ((a - 1.0) - (a + 1.0) * cos),
                (a + 1.0) - (a - 1.0) * cos - s,
            )
        }
        Shape::HighPass => (
            (1.0 + cos) / 2.0,
            -(1.0 + cos),
            (1.0 + cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
        Shape::LowPass => (
            (1.0 - cos) / 2.0,
            1.0 - cos,
            (1.0 - cos) / 2.0,
            1.0 + alpha,
            -2.0 * cos,
            1.0 - alpha,
        ),
    };
    let w = 2.0 * PI * hz.clamp(1.0, FS * 0.499) / FS;
    let (c1, s1) = (w.cos(), w.sin());
    let (c2, s2) = ((2.0 * w).cos(), (2.0 * w).sin());
    let num = ((b0 + b1 * c1 + b2 * c2).powi(2) + (b1 * s1 + b2 * s2).powi(2)).sqrt();
    let den = ((a0 + a1 * c1 + a2 * c2).powi(2) + (a1 * s1 + a2 * s2).powi(2)).sqrt();
    20.0 * (num / den.max(1e-9)).max(1e-9).log10()
}

impl Dyn {
    /// Output level for an input level, both in dB (hard knee, downward compression).
    pub fn transfer(&self, in_db: f32) -> f32 {
        if !self.on || in_db <= self.thr_db {
            return in_db;
        }
        self.thr_db + (in_db - self.thr_db) / self.ratio.max(1.0)
    }
}

impl Gate {
    /// Range the gate closes by, and its expander slope below the threshold.
    pub const RANGE_DB: f32 = 60.0;
    pub const SLOPE: f32 = 3.0;

    pub fn transfer(&self, in_db: f32) -> f32 {
        if !self.on || in_db >= self.thr_db {
            return in_db;
        }
        (self.thr_db + (in_db - self.thr_db) * Self::SLOPE).max(in_db - Self::RANGE_DB)
    }
}

// ---- the console's own numbers --------------------------------------------

fn lin(v: f32, lo: f32, hi: f32) -> f32 {
    ((v - lo) / (hi - lo)).clamp(0.0, 1.0)
}
fn unlin(f: f32, lo: f32, hi: f32) -> f32 {
    lo + f.clamp(0.0, 1.0) * (hi - lo)
}
fn log_to_f(v: f32, lo: f32, hi: f32) -> f32 {
    ((v / lo).ln() / (hi / lo).ln()).clamp(0.0, 1.0)
}
fn f_to_log(f: f32, lo: f32, hi: f32) -> f32 {
    lo * (hi / lo).powf(f.clamp(0.0, 1.0))
}
/// Q runs from 10 (0.0) down to 0.3 (1.0) on the console.
fn q_to_f(q: f32) -> f32 {
    (1.0 - ((q / 0.3).ln() / (10.0f32 / 0.3).ln())).clamp(0.0, 1.0)
}
fn f_to_q(f: f32) -> f32 {
    0.3 * (10.0f32 / 0.3).powf(1.0 - f.clamp(0.0, 1.0))
}

/// The console message tail and argument for one natural-unit value, or `None`
/// for a value the console has no OSC address for (phantom power sits on the
/// head amp, solo on a separate bus).
pub fn to_wire(what: &str, v: f32) -> Option<(String, Arg)> {
    let flag = |s: &str| Some((s.to_string(), Arg::Int(i32::from(v >= 0.5))));
    let float = |s: &str, f: f32| Some((s.to_string(), Arg::Float(f)));
    if let Some((i, f)) = band_key(what) {
        let n = i + 1;
        return match f {
            "type" => Some((
                format!("eq/{n}/type"),
                Arg::Int(i32::from(
                    BandKind::from_index(v.round().clamp(0.0, 5.0) as u8).index(),
                )),
            )),
            "f" => float(&format!("eq/{n}/f"), log_to_f(v, 20.0, 20000.0)),
            "g" => float(&format!("eq/{n}/g"), lin(v, -15.0, 15.0)),
            "q" => float(&format!("eq/{n}/q"), q_to_f(v)),
            _ => None,
        };
    }
    if let Some(i) = send_key(what) {
        return float(&format!("mix/{:02}/level", i + 1), v.clamp(0.0, 1.0));
    }
    match what {
        "gain" => float("preamp/trim", lin(v, -18.0, 18.0)),
        "phase" => flag("preamp/invert"),
        "hpf_on" => flag("preamp/hpon"),
        "hpf" => float("preamp/hpf", log_to_f(v, 20.0, 400.0)),
        "color" => Some((
            "config/color".into(),
            Arg::Int(v.round().clamp(0.0, 15.0) as i32),
        )),
        "eq_on" => flag("eq/on"),
        "gate_on" => flag("gate/on"),
        "gate_thr" => float("gate/thr", lin(v, -80.0, 0.0)),
        "dyn_on" => flag("dyn/on"),
        "dyn_thr" => float("dyn/thr", lin(v, -60.0, 0.0)),
        "dyn_ratio" => Some(("dyn/ratio".into(), Arg::Int(nearest_ratio(v) as i32))),
        _ => None,
    }
}

/// A console reply tail (`["eq","2","f"]`) and argument as a key and a natural-unit value.
pub fn from_wire(tail: &[&str], arg: &Arg) -> Option<(String, f32)> {
    let float = |a: &Arg| match a {
        Arg::Float(f) if f.is_finite() => Some(f.clamp(0.0, 1.0)),
        _ => None,
    };
    let int = |a: &Arg| match a {
        Arg::Int(i) => Some(*i),
        _ => None,
    };
    let flag = |k: &str| int(arg).map(|i| (k.to_string(), f32::from(i != 0)));
    match tail {
        ["preamp", "trim"] => float(arg).map(|f| ("gain".into(), unlin(f, -18.0, 18.0))),
        ["preamp", "invert"] => flag("phase"),
        ["preamp", "hpon"] => flag("hpf_on"),
        ["preamp", "hpf"] => float(arg).map(|f| ("hpf".into(), f_to_log(f, 20.0, 400.0))),
        ["config", "color"] => int(arg).map(|i| ("color".into(), i.clamp(0, 15) as f32)),
        ["eq", "on"] => flag("eq_on"),
        ["eq", n @ ("1" | "2" | "3" | "4"), field] => match *field {
            "type" => int(arg).map(|i| (format!("eq.{n}.type"), i.clamp(0, 5) as f32)),
            "f" => float(arg).map(|f| (format!("eq.{n}.f"), f_to_log(f, 20.0, 20000.0))),
            "g" => float(arg).map(|f| (format!("eq.{n}.g"), unlin(f, -15.0, 15.0))),
            "q" => float(arg).map(|f| (format!("eq.{n}.q"), f_to_q(f))),
            _ => None,
        },
        ["gate", "on"] => flag("gate_on"),
        ["gate", "thr"] => float(arg).map(|f| ("gate_thr".into(), unlin(f, -80.0, 0.0))),
        ["dyn", "on"] => flag("dyn_on"),
        ["dyn", "thr"] => float(arg).map(|f| ("dyn_thr".into(), unlin(f, -60.0, 0.0))),
        ["dyn", "ratio"] => {
            int(arg).map(|i| ("dyn_ratio".into(), RATIOS[(i.clamp(0, 11)) as usize]))
        }
        ["mix", n, "level"] => {
            let n: usize = n.parse().ok().filter(|n| (1..=SENDS).contains(n))?;
            float(arg).map(|f| (format!("send.{n}"), f))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_flat_eq_is_flat_and_a_boost_peaks_at_its_centre() {
        let mut p = Proc::default();
        assert!(p.eq_curve(64).iter().all(|(_, db)| db.abs() < 1e-3));
        p.put("eq_on", 1.0);
        p.put("eq.2.g", 9.0);
        p.put("eq.2.f", 1000.0);
        p.put("eq.2.q", 4.0);
        let at = |hz| p.eq_db(hz);
        assert!((at(1000.0) - 9.0).abs() < 0.2, "{}", at(1000.0));
        assert!(at(100.0).abs() < 1.0 && at(10_000.0).abs() < 1.0);
        // Off means flat again, whatever the bands hold.
        p.put("eq_on", 0.0);
        assert!(p.eq_db(1000.0).abs() < 1e-3);
    }

    #[test]
    fn shelves_and_the_low_cut_shape_the_ends() {
        let mut p = Proc::default();
        p.put("eq_on", 1.0);
        p.put("eq.4.g", 6.0);
        p.put("eq.1.g", -6.0);
        assert!((p.eq_db(20_000.0) - 6.0).abs() < 1.0);
        assert!((p.eq_db(20.0) + 6.0).abs() < 1.0);
        let mut q = Proc::default();
        q.put("hpf_on", 1.0);
        q.put("hpf", 100.0);
        assert!(q.eq_db(25.0) < -20.0);
        assert!(q.eq_db(5000.0).abs() < 0.1);
        assert!((q.eq_db(100.0) + 3.0).abs() < 0.5);
    }

    #[test]
    fn eq_curve_is_log_spaced_over_the_audio_band() {
        let c = Proc::default().eq_curve(100);
        assert_eq!(c.len(), 100);
        assert!((c[0].0 - 20.0).abs() < 1e-3);
        assert!((c[99].0 - 20000.0).abs() < 1.0);
        assert!(c.windows(2).all(|w| w[1].0 > w[0].0));
    }

    #[test]
    fn compressor_and_gate_curves() {
        let d = Dyn {
            on: true,
            thr_db: -20.0,
            ratio: 4.0,
        };
        assert_eq!(d.transfer(-30.0), -30.0);
        assert_eq!(d.transfer(0.0), -15.0);
        assert_eq!(Dyn { on: false, ..d }.transfer(0.0), 0.0);
        let g = Gate {
            on: true,
            thr_db: -40.0,
        };
        assert_eq!(g.transfer(-30.0), -30.0);
        assert_eq!(g.transfer(-45.0), -55.0);
        assert_eq!(g.transfer(-80.0), -140.0f32.max(-80.0 - Gate::RANGE_DB));
    }

    #[test]
    fn put_clamps_and_refuses_unknown_keys() {
        let mut p = Proc::default();
        assert!(p.put("gain", 99.0));
        assert_eq!(p.gain_db, 18.0);
        assert!(p.put("gain", f32::NAN));
        assert_eq!(p.gain_db, -18.0);
        assert!(p.put("eq.3.f", 1.0));
        assert_eq!(p.eq[2].hz, 20.0);
        assert!(p.put("dyn_ratio", 3.2));
        assert_eq!(p.dynamics.ratio, 3.0);
        assert!(p.put("send.16", 2.0));
        assert_eq!(p.sends[15], 1.0);
        for bad in ["nope", "eq.5.f", "eq.1.x", "send.17", "send.0", "eq."] {
            assert!(!p.put(bad, 1.0), "{bad}");
            assert!(p.get(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn params_list_every_key_and_read_back() {
        let mut p = Proc::default();
        p.put("eq.2.g", 3.5);
        let all = p.params();
        assert_eq!(all.len(), 13 + 16 + 16);
        let mut q = Proc::default();
        for (k, v) in &all {
            assert!(q.put(k, *v), "{k}");
        }
        assert_eq!(p, q);
    }

    #[test]
    fn wire_values_round_trip_through_the_console_law() {
        let cases = [
            ("gain", 6.0),
            ("hpf", 120.0),
            ("eq.1.f", 250.0),
            ("eq.2.g", -4.5),
            ("eq.3.q", 1.0),
            ("gate_thr", -35.0),
            ("dyn_thr", -18.0),
            ("send.3", 0.5),
        ];
        for (k, v) in cases {
            let (tail, arg) = to_wire(k, v).unwrap();
            let parts: Vec<&str> = tail.split('/').collect();
            let (k2, v2) = from_wire(&parts, &arg).unwrap();
            assert_eq!(k2, k);
            assert!((v2 - v).abs() / v.abs().max(1.0) < 1e-3, "{k}: {v} -> {v2}");
        }
        let (t, a) = to_wire("dyn_ratio", 4.0).unwrap();
        assert_eq!((t.as_str(), a), ("dyn/ratio", Arg::Int(6)));
        let (t, a) = to_wire("phase", 1.0).unwrap();
        assert_eq!((t.as_str(), a), ("preamp/invert", Arg::Int(1)));
        // No OSC address: stays on this machine.
        assert!(to_wire("phantom", 1.0).is_none() && to_wire("solo", 1.0).is_none());
    }

    #[test]
    fn hostile_replies_are_ignored() {
        assert!(from_wire(&["eq", "9", "f"], &Arg::Float(0.5)).is_none());
        assert!(from_wire(&["preamp", "trim"], &Arg::Float(f32::NAN)).is_none());
        assert!(from_wire(&["preamp", "trim"], &Arg::Int(3)).is_none());
        assert!(from_wire(&["mix", "99", "level"], &Arg::Float(0.5)).is_none());
        assert!(from_wire(&["dyn", "ratio"], &Arg::Int(-5)).is_some_and(|(_, v)| v == 1.1));
        assert!(from_wire(&["whatever"], &Arg::Int(1)).is_none());
    }
}
