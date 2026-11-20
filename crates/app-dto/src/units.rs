//! Display-only unit formatting shared by the desktop UI and the exports.
//! Never used for arithmetic.

/// Micrometres in one sixteenth of an inch, doubled to stay an integer:
/// 1/16 in = 1 587.5 um, so 2 x 1/16 in = 3 175 half-micrometres.
const HALF_UM_PER_SIXTEENTH: i128 = 3_175;

/// Integer micrometres as feet-inches to 1/16 in, e.g. `131' 2 13/16"`.
///
/// Display only, integer arithmetic. The value is rounded **up** (away from
/// zero) to the next 1/16 in, so a printed length is never shorter than the
/// engine's exact value (decision 2026-11-18). The exact value stays
/// available in the metric and micrometre modes.
pub fn format_feet_inches(um: i64) -> String {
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

/// True when `um` is a whole number of sixteenths of an inch.
pub fn is_whole_sixteenth(um: i64) -> bool {
    (2 * i128::from(um.unsigned_abs())) % HALF_UM_PER_SIXTEENTH == 0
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
}
