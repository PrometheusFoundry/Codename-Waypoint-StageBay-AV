//! Display-only formatting. Never used for arithmetic.

/// Integer micrometres to metres, exact and never rounded.
///
/// Integer arithmetic only (no floats). A value that is a whole millimetre
/// shows `"N.NNN m"`; any other value shows all six decimals, e.g.
/// 25_000_400 um -> `"25.000400 m"`, so a displayed length is never quietly
/// shortened or lengthened.
pub fn format_metres(um: i64) -> String {
    let abs = um.unsigned_abs();
    let (m, frac) = (abs / 1_000_000, abs % 1_000_000);
    let sign = if um < 0 { "-" } else { "" };
    if frac % 1_000 == 0 {
        format!("{sign}{m}.{:03} m", frac / 1_000)
    } else {
        format!("{sign}{m}.{frac:06} m")
    }
}

/// Integer micrometres with thin-space digit groups: `25 900 000 µm`.
/// Exact; display only.
pub fn format_um(um: i64) -> String {
    let digits = um.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(c);
    }
    let sign = if um < 0 { "-" } else { "" };
    format!("{sign}{out} \u{b5}m")
}

/// How lengths are shown. Display only: every mode shows the same exact
/// integer, nothing is recalculated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnitMode {
    #[default]
    Metres,
    Micrometres,
    Both,
}

impl UnitMode {
    pub fn label(self) -> &'static str {
        match self {
            UnitMode::Metres => "m",
            UnitMode::Micrometres => "\u{b5}m",
            UnitMode::Both => "m + \u{b5}m",
        }
    }
}

/// A length in the chosen unit mode.
pub fn format_length(um: i64, mode: UnitMode) -> String {
    match mode {
        UnitMode::Metres => format_metres(um),
        UnitMode::Micrometres => format_um(um),
        UnitMode::Both => format!("{} ({})", format_metres(um), format_um(um)),
    }
}

/// Human label for a routing-rule kind (never the Rust `Debug` name), in the
/// Command Center's French terms.
pub fn rule_kind_label(kind: cablepath_app_dto::RuleKindDto) -> &'static str {
    use cablepath_app_dto::RuleKindDto::*;
    match kind {
        VerticalTransition => "\u{c9}l\u{e9}vation Z",
        Slack => "Mou de tirage",
        ServiceLoop => "Boucle de service",
        Allowance => "Tol\u{e9}rance",
    }
}

/// The last component of a project path, for the title bar (the full path
/// stays in the tooltip and the project toolbar). Accepts `/` and `\\`.
pub fn project_folder_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|s| !s.is_empty())
        .unwrap_or(path)
}
