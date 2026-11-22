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

/// "1 raccord" / "2 raccords" for a count of joints (a count, not a length).
pub fn joint_label(joints: usize) -> String {
    if joints == 1 {
        "1 raccord".to_string()
    } else {
        format!("{joints} raccords")
    }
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
    cablepath_app_dto::units::is_whole_sixteenth(um)
}

/// Single implementation lives in `cablepath_app_dto::units` (shared with the exports).
pub use cablepath_app_dto::units::format_feet_inches;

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

/// Micrometres in one foot (exact: 12 x 25 400).
pub const UM_PER_FOOT: i128 = 304_800;
/// Micrometres in one inch (exact).
pub const UM_PER_INCH: i128 = 25_400;

/// A non-negative decimal or fraction as an exact ratio `(numerator, denominator)`.
type Ratio = (i128, i128);

/// `12`, `3.5`, `0.25` (a comma is read as the decimal point upstream).
fn parse_decimal(tok: &str) -> Option<Ratio> {
    let (whole, frac) = tok.split_once('.').unwrap_or((tok, ""));
    let digits_only = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && frac.is_empty())
        || !digits_only(whole)
        || !digits_only(frac)
        || whole.len() > 9
        || frac.len() > 6
    {
        return None;
    }
    let den = 10_i128.pow(frac.len() as u32);
    let w: i128 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let f: i128 = if frac.is_empty() {
        0
    } else {
        frac.parse().ok()?
    };
    Some((w * den + f, den))
}

/// `1/16` (whole numbers on both sides, denominator above zero).
fn parse_fraction(tok: &str) -> Option<Ratio> {
    let (n, d) = tok.split_once('/')?;
    let whole = |s: &str| !s.is_empty() && s.len() <= 6 && s.chars().all(|c| c.is_ascii_digit());
    if !whole(n) || !whole(d) {
        return None;
    }
    let (n, d): (i128, i128) = (n.parse().ok()?, d.parse().ok()?);
    (d > 0).then_some((n, d))
}

/// Inches: `6`, `6.5`, `1/2` or `6 1/2` (whole number and proper fraction).
fn parse_inches(body: &str) -> Option<Ratio> {
    let toks: Vec<&str> = body.split_whitespace().collect();
    match toks.as_slice() {
        [one] if one.contains('/') => parse_fraction(one),
        [one] => parse_decimal(one),
        [whole, frac] => {
            let w = parse_decimal(whole).filter(|(_, d)| *d == 1)?;
            let (n, d) = parse_fraction(frac).filter(|(n, d)| n < d)?;
            Some((w.0 * d + n, d))
        }
        _ => None,
    }
}

/// Parses an operator-typed feet-inches length into exact micrometres
/// (1 ft = 304 800 \u{b5}m, 1 in = 25 400 \u{b5}m). Accepts `3'`, `3' 6"`,
/// `3'6"`, `3.5'`, `3,5'`, `42"`, `42.5"`, `1/2"`, `3' 6 1/2"` and a bare `0`.
/// Refuses, with a French message, anything ambiguous: no unit, negative,
/// decimal feet together with inches, inches of 12 or more beside feet,
/// stray text. A fraction such as `1/16"` is 1 587,5 \u{b5}m: the half
/// micrometre is rounded up (the form shows the \u{b5}m result), so no value
/// is ever silently shortened.
pub fn parse_feet_inches(input: &str) -> Result<i64, String> {
    let s = input
        .replace(['\u{2019}', '\u{2032}'], "'")
        .replace(['\u{201d}', '\u{2033}'], "\"")
        .replace("''", "\"")
        .replace(',', ".");
    let s = s.trim();
    if s.is_empty() {
        return Err("Longueur vide : saisissez par exemple 3' 6\" ou 42\".".to_string());
    }
    if s.starts_with('-') {
        return Err("Une longueur n\u{e9}gative est refus\u{e9}e.".to_string());
    }
    if s == "0" {
        return Ok(0);
    }
    let bad = || {
        format!(
            "Format non reconnu \u{ab} {} \u{bb} : utilisez 3', 3' 6\", 3.5' ou 42\" (pieds ' et pouces \").",
            input.trim()
        )
    };
    if s.matches('\'').count() > 1 || s.matches('"').count() > 1 {
        return Err(bad());
    }
    let (feet, rest) = match s.split_once('\'') {
        Some((f, r)) => (Some(f.trim()), r.trim()),
        None => (None, s),
    };
    let feet = match feet {
        Some(f) => Some(parse_decimal(f).ok_or_else(bad)?),
        None => None,
    };
    let inches = if rest.is_empty() {
        None
    } else {
        let body = rest.strip_suffix('"').ok_or_else(|| {
            if feet.is_none() && !rest.contains('"') {
                "Unit\u{e9} manquante : ajoutez ' pour des pieds ou \" pour des pouces (ex. 3' ou 42\").".to_string()
            } else {
                bad()
            }
        })?;
        Some(parse_inches(body.trim()).ok_or_else(bad)?)
    };
    if let (Some((_, fd)), Some(_)) = (feet, inches)
        && fd != 1
    {
        return Err("Valeur ambigu\u{eb} : des pieds d\u{e9}cimaux avec des pouces. \u{c9}crivez 3' 6\" ou 3.5'.".to_string());
    }
    if let (Some(_), Some((n, d))) = (feet, inches)
        && n >= 12 * d
    {
        return Err("Valeur ambigu\u{eb} : 12 pouces ou plus avec des pieds. \u{c9}crivez par exemple 4' 2\".".to_string());
    }
    let (feet_n, feet_d) = feet.unwrap_or((0, 1));
    let (in_n, in_d) = inches.unwrap_or((0, 1));
    let num = feet_n * UM_PER_FOOT * in_d + in_n * UM_PER_INCH * feet_d;
    let den = feet_d * in_d;
    // Round half up: only a half micrometre (odd 1/16 in) is ever added.
    let um = (2 * num + den) / (2 * den);
    i64::try_from(um).map_err(|_| "Longueur trop grande.".to_string())
}

/// Parses a percentage into basis points (1 000 = 10 %): `10`, `10,5`, `10.5 %`.
/// At most two decimals (one basis point), 0 to 100 %; anything else is refused.
pub fn parse_percent_bp(input: &str) -> Result<u32, String> {
    let s = input.trim().trim_end_matches('%').trim().replace(',', ".");
    if s.is_empty() {
        return Err("Pourcentage vide : saisissez par exemple 10 ou 10,5.".to_string());
    }
    if s.starts_with('-') {
        return Err("Un pourcentage n\u{e9}gatif est refus\u{e9}.".to_string());
    }
    let (whole, frac) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && frac.is_empty()) || !digits(whole) || !digits(frac) || whole.len() > 4 {
        return Err(format!(
            "Pourcentage non reconnu \u{ab} {} \u{bb} : utilisez 10 ou 10,5.",
            input.trim()
        ));
    }
    if frac.len() > 2 {
        return Err("Au plus deux d\u{e9}cimales (0,01 %).".to_string());
    }
    let w: u32 = if whole.is_empty() {
        0
    } else {
        whole.parse().unwrap_or(u32::MAX)
    };
    let f: u32 = if frac.is_empty() {
        0
    } else {
        frac.parse().unwrap_or(0)
    };
    let scale = if frac.len() == 1 { 10 } else { 1 };
    let bp = w.saturating_mul(100).saturating_add(f * scale);
    if bp > 10_000 {
        return Err("Le pourcentage ne peut pas d\u{e9}passer 100 %.".to_string());
    }
    Ok(bp)
}

/// Basis points as a French percentage: `1050` -> `10,5 %`, `1000` -> `10 %`.
pub fn format_percent_bp(bp: u32) -> String {
    let (w, f) = (bp / 100, bp % 100);
    match f {
        0 => format!("{w} %"),
        f if f % 10 == 0 => format!("{w},{} %", f / 10),
        f => format!("{w},{f:02} %"),
    }
}
