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
    Metres,
    Micrometres,
    Both,
    /// Imperial feet-inches to 1/16 in (rounded up, see [`format_feet_inches`]).
    /// The default: the operators work in imperial (decision 2026-11-18).
    #[default]
    FeetInches,
    /// Feet-inches first, metres in brackets.
    FeetInchesAndMetres,
}

impl UnitMode {
    /// The modes in menu order: imperial first.
    pub const ALL: [UnitMode; 5] = [
        UnitMode::FeetInches,
        UnitMode::FeetInchesAndMetres,
        UnitMode::Metres,
        UnitMode::Micrometres,
        UnitMode::Both,
    ];

    /// True for the modes whose main value is imperial.
    pub fn is_imperial(self) -> bool {
        matches!(self, UnitMode::FeetInches | UnitMode::FeetInchesAndMetres)
    }

    pub fn label(self) -> &'static str {
        match self {
            UnitMode::Metres => "m",
            UnitMode::Micrometres => "\u{b5}m",
            UnitMode::Both => "m + \u{b5}m",
            UnitMode::FeetInches => "ft-in",
            UnitMode::FeetInchesAndMetres => "ft-in + m",
        }
    }

    /// One-unit form for narrow cells (stock, margin): the same system as
    /// the main value, so a row never mixes metric and imperial.
    pub fn compact(self) -> UnitMode {
        match self {
            UnitMode::Metres | UnitMode::Both => UnitMode::Metres,
            UnitMode::Micrometres => UnitMode::Micrometres,
            UnitMode::FeetInches | UnitMode::FeetInchesAndMetres => UnitMode::FeetInches,
        }
    }
}

/// Shown after a feet-inches value that was rounded up to the next 1/16 in.
pub const ROUNDED_UP: &str = "\u{2191}";

/// A length in the chosen unit mode.
pub fn format_length(um: i64, mode: UnitMode) -> String {
    match mode {
        UnitMode::Metres => format_metres(um),
        UnitMode::Micrometres => format_um(um),
        UnitMode::Both => format!("{} ({})", format_metres(um), format_um(um)),
        UnitMode::FeetInches => feet_inches_marked(um),
        UnitMode::FeetInchesAndMetres => {
            format!("{} ({})", feet_inches_marked(um), format_metres(um))
        }
    }
}

/// "1 jonction" / "2 jonctions" for a count of joints (a count, not a length).
pub fn joint_label(joints: usize) -> String {
    if joints == 1 {
        "1 jonction".to_string()
    } else {
        format!("{joints} jonctions")
    }
}

/// Joined stock pieces as the core gave them, longest first:
/// `100' 0" + 50' 0" (1 jonction)`. Display only; the joint count is the
/// number of pieces minus one.
pub fn format_joined(pieces_um: &[i64], mode: UnitMode) -> String {
    let list: Vec<String> = pieces_um.iter().map(|p| format_length(*p, mode)).collect();
    format!(
        "{} ({})",
        list.join(" + "),
        joint_label(pieces_um.len().saturating_sub(1))
    )
}

/// Feet-inches with the [`ROUNDED_UP`] marker when the value is not an exact
/// multiple of 1/16 in, so a rounded figure never reads as exact.
fn feet_inches_marked(um: i64) -> String {
    if feet_inches_exact(um) {
        format_feet_inches(um)
    } else {
        format!("{}{ROUNDED_UP}", format_feet_inches(um))
    }
}

/// True when `um` is a whole number of sixteenths of an inch.
pub fn feet_inches_exact(um: i64) -> bool {
    (2 * i128::from(um.unsigned_abs())) % HALF_UM_PER_SIXTEENTH == 0
}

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
