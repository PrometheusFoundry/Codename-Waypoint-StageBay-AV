//! Display-only unit formatting shared by the desktop UI and the exports.
//! Never used for arithmetic.

/// The shared measurement service (parser, formatter, settings, drawing
/// scale). Re-exported so the UI reaches it without its own formulas.
pub use cablepath_domain::measure;
use cablepath_domain::measure::{LengthFormat, format_length};

/// Integer micrometres as feet-inches to 1/16 in, e.g. `131' 2 13/16"`.
///
/// Display only. The value is rounded **up** (away from zero) to the next
/// 1/16 in, so a printed length is never shorter than the engine's exact
/// value (decision 2026-11-18). Delegates to the measurement service
/// ([`LengthFormat::FEET_INCHES_16`]); the exact value stays available in
/// the metric and micrometre modes.
pub fn format_feet_inches(um: i64) -> String {
    format_length(um, &LengthFormat::FEET_INCHES_16).text
}

/// True when `um` is a whole number of sixteenths of an inch.
pub fn is_whole_sixteenth(um: i64) -> bool {
    format_length(um, &LengthFormat::FEET_INCHES_16).exact
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feet_inches_golden_values_round_up() {
        assert_eq!(format_feet_inches(0), "0' 0\"");
        // 12 in = 304 800 um exactly.
        assert_eq!(format_feet_inches(304_800), "1' 0\"");
        // 25.9 m = 1019.685 in -> 16315/16 in = 84' 11 11/16".
        assert_eq!(format_feet_inches(25_900_000), "84' 11 11/16\"");
        // 1 588 um is just over one 1/16 in (1 587.5 um): rounds up to 2/16.
        assert_eq!(format_feet_inches(1_588), "0' 0 1/8\"");
        assert!(is_whole_sixteenth(3_175));
        assert!(!is_whole_sixteenth(1_588));
    }

    /// The pre-2026-11-22 implementation, kept here as the reference: the
    /// shared formatter must print exactly what it printed.
    fn legacy_feet_inches(um: i64) -> String {
        const HALF_UM_PER_SIXTEENTH: i128 = 3_175;
        let half = 2 * i128::from(um.unsigned_abs());
        let sixteenths = (half + HALF_UM_PER_SIXTEENTH - 1) / HALF_UM_PER_SIXTEENTH;
        let (feet, rem) = (sixteenths / 192, sixteenths % 192);
        let (inches, mut num) = (rem / 16, rem % 16);
        let mut den = 16;
        while num != 0 && num % 2 == 0 {
            num /= 2;
            den /= 2;
        }
        let sign = if um < 0 { "-" } else { "" };
        if num == 0 {
            format!("{sign}{feet}' {inches}\"")
        } else {
            format!("{sign}{feet}' {inches} {num}/{den}\"")
        }
    }

    #[test]
    fn shared_formatter_matches_the_legacy_output() {
        let mut seed: u64 = 42;
        let mut values = vec![
            0,
            1,
            -1,
            1_587,
            1_588,
            3_175,
            304_799,
            304_800,
            1 << 53,
            -(1 << 53),
        ];
        for _ in 0..20_000 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            values.push((seed >> 11) as i64 % (1 << 53) - (1 << 52));
        }
        for um in values {
            assert_eq!(format_feet_inches(um), legacy_feet_inches(um), "{um}");
            assert_eq!(
                is_whole_sixteenth(um),
                (2 * i128::from(um.unsigned_abs())) % 3_175 == 0,
                "{um}"
            );
        }
    }
}
