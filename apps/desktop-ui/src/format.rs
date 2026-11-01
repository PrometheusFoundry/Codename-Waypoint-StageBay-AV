//! Display-only formatting. Never used for arithmetic.

/// Integer micrometres to `"N.NNN m"`.
///
/// Integer arithmetic only (no floats). Rounds half away from zero to the
/// millimetre, the same convention as the core's unit conversion, so a
/// displayed length is never quietly shortened (999_999 um -> "1.000 m").
/// A negative value that rounds to zero shows no sign.
pub fn format_metres(um: i64) -> String {
    let abs = um.unsigned_abs();
    let mm_total = abs / 1_000 + u64::from(abs % 1_000 >= 500);
    let (m, mm) = (mm_total / 1_000, mm_total % 1_000);
    let sign = if um < 0 && mm_total > 0 { "-" } else { "" };
    format!("{sign}{m}.{mm:03} m")
}

/// Human label for a routing-rule kind (never the Rust `Debug` name).
pub fn rule_kind_label(kind: cablepath_app_dto::RuleKindDto) -> &'static str {
    use cablepath_app_dto::RuleKindDto::*;
    match kind {
        VerticalTransition => "Vertical transition",
        Slack => "Slack",
        ServiceLoop => "Service loop",
        Allowance => "Allowance",
    }
}
