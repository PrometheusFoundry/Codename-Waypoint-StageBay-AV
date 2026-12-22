//! X32 fader law: a 0.0 to 1.0 float on the wire, piecewise linear in dB.

/// Level (0.0 to 1.0) to dB. `None` below the bottom stop (-inf).
pub fn level_to_db(f: f32) -> Option<f32> {
    let f = f.clamp(0.0, 1.0);
    if f <= 0.0 {
        return None;
    }
    Some(if f >= 0.5 {
        f * 40.0 - 30.0
    } else if f >= 0.25 {
        f * 80.0 - 50.0
    } else if f >= 0.0625 {
        f * 160.0 - 70.0
    } else {
        f * 480.0 - 90.0
    })
}

/// dB to level; anything at or below -90 dB is 0.0, above +10 dB is 1.0.
pub fn db_to_level(db: f32) -> f32 {
    if !db.is_finite() || db <= -90.0 {
        0.0
    } else if db >= 10.0 {
        1.0
    } else if db < -60.0 {
        (db + 90.0) / 480.0
    } else if db < -30.0 {
        (db + 70.0) / 160.0
    } else if db < -10.0 {
        (db + 50.0) / 80.0
    } else {
        (db + 30.0) / 40.0
    }
}

/// Display text such as "-6.0 dB", "+10.0 dB" or "-inf".
pub fn label(f: f32) -> String {
    match level_to_db(f) {
        None => "-inf".into(),
        Some(d) => format!("{d:+.1} dB").replace("+0.0", "0.0"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unity_is_three_quarters() {
        assert_eq!(level_to_db(0.75), Some(0.0));
        assert!((db_to_level(0.0) - 0.75).abs() < 1e-6);
    }

    #[test]
    fn ends_and_breakpoints() {
        assert_eq!(level_to_db(0.0), None);
        assert_eq!(level_to_db(1.0), Some(10.0));
        assert_eq!(level_to_db(0.5), Some(-10.0));
        assert_eq!(level_to_db(0.25), Some(-30.0));
        assert_eq!(level_to_db(0.0625), Some(-60.0));
        assert_eq!(db_to_level(-100.0), 0.0);
        assert_eq!(db_to_level(20.0), 1.0);
    }

    #[test]
    fn round_trips_every_segment() {
        for db in [
            -80.0, -60.0, -45.0, -30.0, -20.0, -10.0, -3.0, 0.0, 6.0, 10.0,
        ] {
            let back = level_to_db(db_to_level(db)).unwrap();
            assert!((back - db).abs() < 1e-3, "{db} -> {back}");
        }
    }

    #[test]
    fn labels() {
        assert_eq!(label(0.0), "-inf");
        assert_eq!(label(0.75), "0.0 dB");
        assert_eq!(label(1.0), "+10.0 dB");
    }
}
