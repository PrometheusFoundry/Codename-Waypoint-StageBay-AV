//! Curves of the Audio page as SVG path text: EQ response, compressor and gate
//! transfer. Pure and native-testable; the screen only places the strings in an
//! `<svg>` whose `viewBox` is `0 0 W H` with `preserveAspectRatio="none"`.

use cablepath_audio::{Dyn, Gate, Proc};

/// EQ graph limits: 20 Hz to 20 kHz, plus and minus this many dB.
pub const EQ_RANGE_DB: f32 = 18.0;
/// Level axis of the transfer curves (dB in, dB out).
pub const XFER_LO: f32 = -80.0;
pub const XFER_HI: f32 = 0.0;

/// Horizontal position 0..=1 of a frequency on the log axis.
pub fn hz_to_x(hz: f32) -> f32 {
    ((hz.max(20.0) / 20.0).ln() / 1000f32.ln()).clamp(0.0, 1.0)
}

/// Frequency at a horizontal position 0..=1.
pub fn x_to_hz(x: f32) -> f32 {
    20.0 * 1000f32.powf(x.clamp(0.0, 1.0))
}

/// Vertical position 0..=1 (0 top) of an EQ gain.
pub fn db_to_y(db: f32) -> f32 {
    (0.5 - db / (2.0 * EQ_RANGE_DB)).clamp(0.0, 1.0)
}

/// EQ gain at a vertical position 0..=1 (0 top).
pub fn y_to_db(y: f32) -> f32 {
    ((0.5 - y.clamp(0.0, 1.0)) * 2.0 * EQ_RANGE_DB).clamp(-EQ_RANGE_DB, EQ_RANGE_DB)
}

fn path(points: impl Iterator<Item = (f32, f32)>) -> String {
    let mut s = String::new();
    for (i, (x, y)) in points.enumerate() {
        s.push(if i == 0 { 'M' } else { 'L' });
        s.push_str(&format!("{x:.1} {y:.1}"));
        s.push(' ');
    }
    s.trim_end().to_string()
}

/// The EQ response of a strip (low cut and bands) in a `w` by `h` box.
pub fn eq_path(p: &Proc, w: f32, h: f32) -> String {
    const N: usize = 96;
    path(p.eq_curve(N).into_iter().map(|(hz, db)| {
        (
            hz_to_x(hz) * w,
            db_to_y(db.clamp(-EQ_RANGE_DB, EQ_RANGE_DB)) * h,
        )
    }))
}

fn level_to_x(db: f32) -> f32 {
    ((db - XFER_LO) / (XFER_HI - XFER_LO)).clamp(0.0, 1.0)
}

/// A transfer curve (input dB to output dB), bottom left to top right.
fn xfer_path(f: impl Fn(f32) -> f32, w: f32, h: f32) -> String {
    const N: usize = 48;
    path((0..N).map(|i| {
        let x = XFER_LO + (XFER_HI - XFER_LO) * i as f32 / (N - 1) as f32;
        (level_to_x(x) * w, (1.0 - level_to_x(f(x))) * h)
    }))
}

pub fn dyn_path(d: &Dyn, w: f32, h: f32) -> String {
    xfer_path(|x| d.transfer(x), w, h)
}

pub fn gate_path(g: &Gate, w: f32, h: f32) -> String {
    xfer_path(|x| g.transfer(x), w, h)
}

/// A threshold on the transfer graph: horizontal position of `thr` in a `w` wide box.
pub fn thr_x(thr_db: f32, w: f32) -> f32 {
    level_to_x(thr_db) * w
}

/// Inverse of [`thr_x`], for dragging the threshold.
pub fn x_to_thr(x: f32, lo: f32, hi: f32) -> f32 {
    (XFER_LO + x.clamp(0.0, 1.0) * (XFER_HI - XFER_LO)).clamp(lo, hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_round_trip() {
        for hz in [20.0, 100.0, 1000.0, 20000.0] {
            assert!((x_to_hz(hz_to_x(hz)) - hz).abs() / hz < 1e-3);
        }
        assert!((hz_to_x(1000.0) - 0.5663).abs() < 1e-3);
        for db in [-18.0, -6.0, 0.0, 12.0, 18.0] {
            assert!((y_to_db(db_to_y(db)) - db).abs() < 1e-4);
        }
        assert_eq!(db_to_y(0.0), 0.5);
        assert_eq!(db_to_y(99.0), 0.0);
    }

    #[test]
    fn a_flat_eq_is_a_straight_line_in_the_middle() {
        let d = eq_path(&Proc::default(), 100.0, 40.0);
        assert!(d.starts_with("M0.0 20.0 L"));
        assert_eq!(d.matches('L').count(), 95);
        assert!(d.split(' ').all(|t| !t.contains("NaN")));
    }

    #[test]
    fn a_boost_moves_the_line_up() {
        let mut p = Proc::default();
        p.put("eq_on", 1.0);
        p.put("eq.3.g", 12.0);
        p.put("eq.3.f", 2500.0);
        let top = eq_path(&p, 100.0, 40.0)
            .split(' ')
            .filter_map(|t| t.trim_start_matches(['M', 'L']).parse::<f32>().ok())
            .skip(1)
            .step_by(2)
            .fold(f32::MAX, f32::min);
        assert!(top < 20.0 - 5.0, "{top}");
    }

    #[test]
    fn transfer_curves_end_where_the_law_says() {
        let d = Dyn {
            on: true,
            thr_db: -20.0,
            ratio: 4.0,
        };
        let p = dyn_path(&d, 80.0, 80.0);
        // In 0 dB comes out at -15 dB: 81 percent of the way up, so y = 15.
        assert!(p.ends_with("80.0 15.0"), "{p}");
        let off = dyn_path(&Dyn { on: false, ..d }, 80.0, 80.0);
        assert!(off.ends_with("80.0 0.0") && off.starts_with("M0.0 80.0"));
        let g = gate_path(
            &Gate {
                on: true,
                thr_db: -40.0,
            },
            80.0,
            80.0,
        );
        assert!(g.starts_with("M0.0 80.0"));
    }

    #[test]
    fn threshold_axis_is_clamped_to_the_parameter() {
        assert_eq!(thr_x(-40.0, 100.0), 50.0);
        assert_eq!(x_to_thr(0.0, -60.0, 0.0), -60.0);
        assert_eq!(x_to_thr(1.0, -60.0, 0.0), 0.0);
    }
}
