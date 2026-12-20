//! Measurement service: the one place lengths are parsed from text, formatted
//! for display, and scaled from drawing coordinates (spec 7A, ADR-0004).
//!
//! The canonical value is always an integer number of micrometres
//! ([`Length`]). Every metric and imperial unit used here has an exact
//! integer micrometre factor (1 in = 25 400 um), so converting between
//! systems never accumulates error: switching the display system only
//! changes the text, never the stored value.
//!
//! Parsing and formatting use exact integer/rational arithmetic (i128).
//! The only float input is drawing geometry, scaled in
//! [`DrawingScale::measure`] with one rounding step to the micrometre.

use crate::{Length, LinearUnit, MAX_EXACT_UM, UnitError};

/// Metric or imperial: the project's preferred system for display and for
/// values typed without a unit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MeasurementSystem {
    Metric,
    /// The default: TKNL operators work in feet and inches (2026-11-18).
    #[default]
    Imperial,
}

impl LinearUnit {
    /// The unit with exactly this micrometre factor, if any.
    pub fn from_um_per_unit(um: i64) -> Option<LinearUnit> {
        LinearUnit::ALL.into_iter().find(|u| u.um_per_unit() == um)
    }

    /// Every unit, metric first.
    pub const ALL: [LinearUnit; 8] = [
        LinearUnit::Millimetre,
        LinearUnit::Centimetre,
        LinearUnit::Decimetre,
        LinearUnit::Metre,
        LinearUnit::Kilometre,
        LinearUnit::Inch,
        LinearUnit::Foot,
        LinearUnit::Yard,
    ];

    pub const fn system(self) -> MeasurementSystem {
        match self {
            LinearUnit::Millimetre
            | LinearUnit::Centimetre
            | LinearUnit::Decimetre
            | LinearUnit::Metre
            | LinearUnit::Kilometre => MeasurementSystem::Metric,
            LinearUnit::Inch | LinearUnit::Foot | LinearUnit::Yard => MeasurementSystem::Imperial,
        }
    }

    /// Short symbol used in every display and export: `mm`, `ft`, ...
    pub const fn symbol(self) -> &'static str {
        match self {
            LinearUnit::Millimetre => "mm",
            LinearUnit::Centimetre => "cm",
            LinearUnit::Decimetre => "dm",
            LinearUnit::Metre => "m",
            LinearUnit::Kilometre => "km",
            LinearUnit::Inch => "in",
            LinearUnit::Foot => "ft",
            LinearUnit::Yard => "yd",
        }
    }

    /// Reads a unit word or symbol (case-insensitive, English and French
    /// spellings, plus `'` and `"`). `None` for anything else.
    pub fn from_symbol(s: &str) -> Option<LinearUnit> {
        let lower = s.trim().to_lowercase();
        Some(match lower.as_str() {
            "mm" | "millimetre" | "millimetres" | "millimeter" | "millimeters" | "millimètre"
            | "millimètres" => LinearUnit::Millimetre,
            "cm" | "centimetre" | "centimetres" | "centimeter" | "centimeters" | "centimètre"
            | "centimètres" => LinearUnit::Centimetre,
            "dm" | "decimetre" | "decimetres" | "decimeter" | "decimeters" | "décimètre"
            | "décimètres" => LinearUnit::Decimetre,
            "m" | "metre" | "metres" | "meter" | "meters" | "mètre" | "mètres" => {
                LinearUnit::Metre
            }
            "km" | "kilometre" | "kilometres" | "kilometer" | "kilometers" | "kilomètre"
            | "kilomètres" => LinearUnit::Kilometre,
            "\"" | "in" | "inch" | "inches" | "po" | "pouce" | "pouces" => LinearUnit::Inch,
            "'" | "ft" | "foot" | "feet" | "pi" | "pied" | "pieds" => LinearUnit::Foot,
            "yd" | "yard" | "yards" | "verge" | "verges" => LinearUnit::Yard,
            _ => return None,
        })
    }
}

/// An exact non-negative rational `num / den` (den > 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Ratio {
    num: i128,
    den: i128,
}

/// Divide rounding to nearest with halves up (both operands non-negative).
fn div_nearest(num: i128, den: i128) -> i128 {
    (2 * num + den) / (2 * den)
}

fn div_round(num: i128, den: i128, rounding: Rounding) -> i128 {
    match rounding {
        Rounding::Up => (num + den - 1) / den,
        Rounding::Nearest => div_nearest(num, den),
        Rounding::Down => num / den,
    }
}

// ---------------------------------------------------------------- parsing

/// Why a typed length was refused. Messages are French, like the app.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LengthParseError {
    Empty,
    Negative,
    /// A number without a unit and no default unit was given.
    MissingUnit,
    UnknownUnit(String),
    Malformed(String),
    /// Readable two ways; the text says why.
    Ambiguous(&'static str),
    /// Metric and imperial in one value (`1 m 6 in`).
    MixedSystems,
    OutOfRange,
}

impl std::fmt::Display for LengthParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LengthParseError::Empty => {
                write!(
                    f,
                    "longueur vide : saisissez par exemple 24.6 m, 80' 8\" ou 25 ft"
                )
            }
            LengthParseError::Negative => write!(f, "une longueur négative est refusée"),
            LengthParseError::MissingUnit => write!(
                f,
                "unité manquante : précisez m, mm, cm, ft, in, yd (ou ' et \")"
            ),
            LengthParseError::UnknownUnit(u) => write!(f, "unité inconnue « {u} »"),
            LengthParseError::Malformed(s) => write!(
                f,
                "format non reconnu « {s} » : utilisez 24.6 m, 5000 mm, 25 ft, 80' 8 3/8\" ou 120 in"
            ),
            LengthParseError::Ambiguous(why) => write!(f, "valeur ambiguë : {why}"),
            LengthParseError::MixedSystems => {
                write!(
                    f,
                    "unités métriques et impériales mélangées dans une même valeur"
                )
            }
            LengthParseError::OutOfRange => write!(f, "longueur hors plage exacte (max. 2^53 µm)"),
        }
    }
}

impl std::error::Error for LengthParseError {}

/// A length typed by a person, kept with what they typed (source reference).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedLength {
    pub length: Length,
    /// The unit the value was entered in (the larger one for `80' 8"`).
    pub unit: LinearUnit,
    /// The text as typed, trimmed.
    pub entered: String,
    /// False when the typed value was not a whole number of micrometres
    /// (e.g. `1/32"` = 793.75 um) and was rounded to the nearest, halves up.
    pub exact: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(
        Ratio,
        bool, /* is a fraction a/b */
        bool, /* has a decimal point */
    ),
    Unit(LinearUnit),
}

fn parse_decimal(tok: &str) -> Option<Ratio> {
    let (whole, frac) = tok.split_once('.').unwrap_or((tok, ""));
    let digits = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && frac.is_empty())
        || !digits(whole)
        || !digits(frac)
        || whole.len() > 12
        || frac.len() > 9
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
    Some(Ratio {
        num: w * den + f,
        den,
    })
}

fn parse_fraction(tok: &str) -> Option<Ratio> {
    let (n, d) = tok.split_once('/')?;
    let whole = |s: &str| !s.is_empty() && s.len() <= 6 && s.chars().all(|c| c.is_ascii_digit());
    if !whole(n) || !whole(d) {
        return None;
    }
    let (num, den): (i128, i128) = (n.parse().ok()?, d.parse().ok()?);
    (den > 0).then_some(Ratio { num, den })
}

fn tokenize(s: &str) -> Result<Vec<Tok>, LengthParseError> {
    let malformed = || LengthParseError::Malformed(s.to_string());
    let mut out = Vec::new();
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '-' {
            // A hyphen between parts (`80'-8"`, `8-3/8"`) is a separator;
            // a leading minus was refused before tokenizing.
            i += 1;
        } else if c.is_ascii_digit() || c == '.' || c == '/' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_digit() || chars[i] == '.' || chars[i] == '/')
            {
                i += 1;
            }
            let t: String = chars[start..i].iter().collect();
            if t.contains('/') {
                if t.contains('.') {
                    return Err(malformed());
                }
                out.push(Tok::Num(
                    parse_fraction(&t).ok_or_else(malformed)?,
                    true,
                    false,
                ));
            } else {
                let has_point = t.contains('.');
                out.push(Tok::Num(
                    parse_decimal(&t).ok_or_else(malformed)?,
                    false,
                    has_point,
                ));
            }
        } else if c == '\'' || c == '"' {
            out.push(Tok::Unit(
                LinearUnit::from_symbol(&c.to_string()).ok_or_else(malformed)?,
            ));
            i += 1;
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            let w: String = chars[start..i].iter().collect();
            let u = LinearUnit::from_symbol(&w).ok_or(LengthParseError::UnknownUnit(w))?;
            // `ft.` / `in.` abbreviations.
            if i < chars.len()
                && chars[i] == '.'
                && !chars.get(i + 1).is_some_and(|c| c.is_ascii_digit())
            {
                i += 1;
            }
            out.push(Tok::Unit(u));
        } else {
            return Err(malformed());
        }
    }
    Ok(out)
}

/// One `quantity unit?` group: a number, or a whole number and a proper
/// fraction (`8 3/8`).
struct Group {
    value: Ratio,
    decimal: bool,
    unit: Option<LinearUnit>,
}

/// Parses a length typed in any supported unit into exact micrometres.
///
/// Accepts metric (`24.6 m`, `24,6 m`, `5000mm`, `2.5 cm`, `0.3 km`),
/// imperial (`25 ft`, `25'`, `120 in`, `120"`, `3 yd`, `80.71 ft`,
/// `80' 8"`, `80 ft 8 in`, `80' 8 3/8"`, `80'-8 3/8"`, `8-3/8 in`, `3/4"`),
/// and a bare number when `default_unit` is given (the project's input
/// unit). A comma is a decimal point. Refuses, rather than guesses: no unit
/// and no default, a negative value, metric mixed with imperial, decimal
/// feet followed by inches, 12 inches or more beside feet, a bare number
/// after feet (`80' 8`), unknown words.
pub fn parse_length(
    input: &str,
    default_unit: Option<LinearUnit>,
) -> Result<ParsedLength, LengthParseError> {
    let entered = input.trim().to_string();
    let s = entered
        .replace(['\u{2019}', '\u{2032}'], "'")
        .replace(['\u{201c}', '\u{201d}', '\u{2033}'], "\"")
        .replace("''", "\"");
    if s.contains(',') && s.contains('.') {
        return Err(LengthParseError::Ambiguous(
            "virgule et point dans la même valeur : utilisez l'un ou l'autre comme décimale",
        ));
    }
    let s = s.replace(',', ".");
    let s = s.trim();
    if s.is_empty() {
        return Err(LengthParseError::Empty);
    }
    if s.starts_with('-') || s.starts_with('\u{2212}') {
        return Err(LengthParseError::Negative);
    }
    let toks = tokenize(s)?;
    let malformed = || LengthParseError::Malformed(entered.clone());

    // Group the tokens: number [fraction] [unit].
    let mut groups: Vec<Group> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let (value, decimal) = match (&toks[i], toks.get(i + 1)) {
            (Tok::Num(w, false, false), Some(Tok::Num(f, true, _))) => {
                if f.num >= f.den {
                    return Err(malformed());
                }
                i += 2;
                (
                    Ratio {
                        num: w.num * f.den + f.num,
                        den: f.den,
                    },
                    false,
                )
            }
            (Tok::Num(v, _, point), _) => {
                i += 1;
                (*v, *point)
            }
            (Tok::Unit(_), _) => return Err(malformed()),
        };
        let unit = match toks.get(i) {
            Some(Tok::Unit(u)) => {
                i += 1;
                Some(*u)
            }
            _ => None,
        };
        groups.push(Group {
            value,
            decimal,
            unit,
        });
    }

    let total = match groups.as_slice() {
        [] => return Err(malformed()),
        [g] => {
            let unit = g
                .unit
                .or(default_unit)
                .ok_or(LengthParseError::MissingUnit)?;
            (g.value, unit)
        }
        [a, b] => {
            let (ua, ub) = match (a.unit, b.unit) {
                (Some(ua), Some(ub)) => (ua, ub),
                (Some(LinearUnit::Foot), None) => {
                    return Err(LengthParseError::Ambiguous(
                        "nombre sans unité après les pieds : écrivez 80' 8\" ou 80 ft 8 in",
                    ));
                }
                _ => return Err(malformed()),
            };
            if ua.system() != ub.system() {
                return Err(LengthParseError::MixedSystems);
            }
            if (ua, ub) != (LinearUnit::Foot, LinearUnit::Inch) {
                return Err(LengthParseError::Ambiguous(
                    "seule la forme pieds + pouces est acceptée en deux parties",
                ));
            }
            if a.decimal || a.value.den != 1 {
                return Err(LengthParseError::Ambiguous(
                    "pieds décimaux avec des pouces : écrivez 3' 6\" ou 3.5'",
                ));
            }
            if b.value.num >= 12 * b.value.den {
                return Err(LengthParseError::Ambiguous(
                    "12 pouces ou plus avec des pieds : écrivez par exemple 4' 2\"",
                ));
            }
            // feet*12 + inches, in inches.
            (
                Ratio {
                    num: a.value.num * 12 * b.value.den + b.value.num,
                    den: b.value.den,
                },
                LinearUnit::Inch,
            )
        }
        _ => return Err(malformed()),
    };
    let (value, unit) = total;
    let unit_shown = groups[0].unit.or(default_unit).unwrap_or(unit);
    let num = value.num * i128::from(unit.um_per_unit());
    let um = div_nearest(num, value.den);
    if um > i128::from(MAX_EXACT_UM) {
        return Err(LengthParseError::OutOfRange);
    }
    Ok(ParsedLength {
        length: Length::from_um(um as i64),
        unit: unit_shown,
        entered,
        exact: num % value.den == 0,
    })
}

// ------------------------------------------------------------- formatting

/// How a display value is rounded to the chosen precision. Display only:
/// the stored length is never rounded.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Rounding {
    /// Away from zero: a printed length is never shorter than the exact
    /// value (the project default, decision 2026-11-18).
    #[default]
    Up,
    /// To the nearest step, halves away from zero.
    Nearest,
    /// Toward zero.
    Down,
}

/// The display styles of spec 7A §8.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LengthStyle {
    Millimetres,
    Centimetres,
    Metres,
    Kilometres,
    DecimalInches,
    DecimalFeet,
    Yards,
    /// `80' 8.5"` / `80 ft 8.5 in`
    FeetDecimalInches,
    /// `80' 8 1/2"` / `80 ft 8 1/2 in`
    FeetFractionalInches,
    /// `968 1/2"` / `968 1/2 in`
    FractionalInches,
}

impl LengthStyle {
    pub const ALL: [LengthStyle; 10] = [
        LengthStyle::FeetFractionalInches,
        LengthStyle::FeetDecimalInches,
        LengthStyle::DecimalFeet,
        LengthStyle::DecimalInches,
        LengthStyle::FractionalInches,
        LengthStyle::Yards,
        LengthStyle::Metres,
        LengthStyle::Millimetres,
        LengthStyle::Centimetres,
        LengthStyle::Kilometres,
    ];

    pub const fn system(self) -> MeasurementSystem {
        match self {
            LengthStyle::Millimetres
            | LengthStyle::Centimetres
            | LengthStyle::Metres
            | LengthStyle::Kilometres => MeasurementSystem::Metric,
            _ => MeasurementSystem::Imperial,
        }
    }
}

/// Feet and inches written with `'` `"` or with `ft` `in`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImperialNotation {
    /// `80' 8 1/2"` (the app's existing look).
    #[default]
    Primes,
    /// `80 ft 8 1/2 in` (spreadsheet friendly).
    Words,
}

/// A display format: style, precision and rounding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct LengthFormat {
    pub style: LengthStyle,
    /// Decimal places for decimal styles, 0 to 6.
    pub decimals: u8,
    /// Smallest inch fraction for fractional styles: 2, 4, 8, 16, 32 or 64.
    pub fraction_den: u16,
    pub rounding: Rounding,
    pub notation: ImperialNotation,
}

impl LengthFormat {
    /// Feet-inches to 1/16 in, rounded up (the project default).
    pub const FEET_INCHES_16: LengthFormat = LengthFormat {
        style: LengthStyle::FeetFractionalInches,
        decimals: 2,
        fraction_den: 16,
        rounding: Rounding::Up,
        notation: ImperialNotation::Primes,
    };

    /// Metres to the millimetre, rounded up.
    pub const METRES_MM: LengthFormat = LengthFormat {
        style: LengthStyle::Metres,
        decimals: 3,
        fraction_den: 16,
        rounding: Rounding::Up,
        notation: ImperialNotation::Primes,
    };

    pub const fn with_style(self, style: LengthStyle) -> Self {
        LengthFormat { style, ..self }
    }

    pub const fn with_decimals(self, decimals: u8) -> Self {
        LengthFormat { decimals, ..self }
    }

    pub const fn with_fraction(self, fraction_den: u16) -> Self {
        LengthFormat {
            fraction_den,
            ..self
        }
    }

    pub const fn with_rounding(self, rounding: Rounding) -> Self {
        LengthFormat { rounding, ..self }
    }

    pub const fn with_notation(self, notation: ImperialNotation) -> Self {
        LengthFormat { notation, ..self }
    }
}

/// A formatted length and whether the text is exactly the stored value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedLength {
    pub text: String,
    /// True when no rounding happened.
    pub exact: bool,
    pub rounding: Rounding,
}

impl FormattedLength {
    /// A marker for a rounded value: `↑` up, `≈` nearest, `↓` down; empty
    /// when exact. Lets a reader tell a rounded figure from an exact one.
    pub fn marker(&self) -> &'static str {
        match (self.exact, self.rounding) {
            (true, _) => "",
            (false, Rounding::Up) => "\u{2191}",
            (false, Rounding::Nearest) => "\u{2248}",
            (false, Rounding::Down) => "\u{2193}",
        }
    }

    /// Text followed by the rounding marker.
    pub fn marked(&self) -> String {
        format!("{}{}", self.text, self.marker())
    }
}

const UM_PER_INCH: i128 = 25_400;

fn decimal_text(q: i128, decimals: u32) -> String {
    let scale = 10_i128.pow(decimals);
    if decimals == 0 {
        format!("{}", q / scale)
    } else {
        format!(
            "{}.{:0width$}",
            q / scale,
            q % scale,
            width = decimals as usize
        )
    }
}

fn reduce(mut num: i128, mut den: i128) -> (i128, i128) {
    while num != 0 && num % 2 == 0 && den % 2 == 0 {
        num /= 2;
        den /= 2;
    }
    (num, den)
}

/// Formats signed micrometres (margins can be negative) in `fmt`. Integer
/// arithmetic only; rounding applies to the magnitude (`Up` = away from
/// zero), so the same exact value always gives the same text.
pub fn format_length(um: i64, fmt: &LengthFormat) -> FormattedLength {
    let abs = i128::from(um.unsigned_abs());
    let sign = if um < 0 { "-" } else { "" };
    let decimals = u32::from(fmt.decimals.min(6));
    let fden = match fmt.fraction_den {
        2 | 4 | 8 | 16 | 32 | 64 => i128::from(fmt.fraction_den),
        _ => 16,
    };
    let words = fmt.notation == ImperialNotation::Words;
    let (ft, inch) = if words { (" ft", " in") } else { ("'", "\"") };

    let decimal = |per_unit: i128, symbol: &str| {
        let scale = 10_i128.pow(decimals);
        let num = abs * scale;
        let q = div_round(num, per_unit, fmt.rounding);
        (
            format!("{sign}{} {symbol}", decimal_text(q, decimals)),
            num % per_unit == 0,
        )
    };
    let (text, exact) = match fmt.style {
        LengthStyle::Millimetres => decimal(1_000, "mm"),
        LengthStyle::Centimetres => decimal(10_000, "cm"),
        LengthStyle::Metres => decimal(1_000_000, "m"),
        LengthStyle::Kilometres => decimal(1_000_000_000, "km"),
        LengthStyle::Yards => decimal(914_400, "yd"),
        LengthStyle::DecimalFeet => {
            let (t, e) = decimal(304_800, "ft");
            (if words { t } else { t.replace(" ft", "'") }, e)
        }
        LengthStyle::DecimalInches => {
            let (t, e) = decimal(UM_PER_INCH, "in");
            (if words { t } else { t.replace(" in", "\"") }, e)
        }
        LengthStyle::FeetDecimalInches => {
            let scale = 10_i128.pow(decimals);
            let num = abs * scale;
            let q = div_round(num, UM_PER_INCH, fmt.rounding);
            let per_foot = 12 * scale;
            let (feet, rem) = (q / per_foot, q % per_foot);
            (
                format!("{sign}{feet}{ft} {}{inch}", decimal_text(rem, decimals)),
                num % UM_PER_INCH == 0,
            )
        }
        LengthStyle::FeetFractionalInches | LengthStyle::FractionalInches => {
            let num = abs * fden;
            let q = div_round(num, UM_PER_INCH, fmt.rounding);
            let exact = num % UM_PER_INCH == 0;
            let (feet, rem) = if fmt.style == LengthStyle::FeetFractionalInches {
                (Some(q / (12 * fden)), q % (12 * fden))
            } else {
                (None, q)
            };
            let (inches, frac) = (rem / fden, rem % fden);
            let inches_text = if frac == 0 {
                format!("{inches}")
            } else {
                let (n, d) = reduce(frac, fden);
                if inches == 0 && feet.is_none() {
                    format!("{n}/{d}")
                } else {
                    format!("{inches} {n}/{d}")
                }
            };
            let text = match feet {
                Some(f) => format!("{sign}{f}{ft} {inches_text}{inch}"),
                None => format!("{sign}{inches_text}{inch}"),
            };
            (text, exact)
        }
    };
    FormattedLength {
        text,
        exact,
        rounding: fmt.rounding,
    }
}

// --------------------------------------------------------------- settings

/// A project's measurement preferences (spec 7A §2). Display and entry
/// only: changing them never changes a stored length. Each system keeps its
/// own display format, so switching back and forth restores the user's
/// choices exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MeasurementSettings {
    pub system: MeasurementSystem,
    /// Display format used while the project is metric.
    pub metric: LengthFormat,
    /// Display format used while the project is imperial.
    pub imperial: LengthFormat,
    /// Unit for a number typed without one.
    pub input_unit: LinearUnit,
    /// Unit in which stock cable lengths are shown and entered.
    pub cable_length_unit: LinearUnit,
    /// Unit pre-selected when confirming a drawing's units. A suggestion
    /// only: a drawing's scale is never assumed (see [`DrawingScale`]).
    pub drawing_unit_hint: LinearUnit,
}

impl MeasurementSettings {
    /// Feet-inches to 1/16 in rounded up; bare numbers are feet.
    pub const IMPERIAL: MeasurementSettings = MeasurementSettings {
        system: MeasurementSystem::Imperial,
        metric: LengthFormat::METRES_MM,
        imperial: LengthFormat::FEET_INCHES_16,
        input_unit: LinearUnit::Foot,
        cable_length_unit: LinearUnit::Foot,
        drawing_unit_hint: LinearUnit::Inch,
    };

    /// Metres to the millimetre rounded up; bare numbers are metres.
    pub const METRIC: MeasurementSettings = MeasurementSettings {
        system: MeasurementSystem::Metric,
        metric: LengthFormat::METRES_MM,
        imperial: LengthFormat::FEET_INCHES_16,
        input_unit: LinearUnit::Metre,
        cable_length_unit: LinearUnit::Metre,
        drawing_unit_hint: LinearUnit::Millimetre,
    };

    pub const fn defaults_for(system: MeasurementSystem) -> MeasurementSettings {
        match system {
            MeasurementSystem::Metric => MeasurementSettings::METRIC,
            MeasurementSystem::Imperial => MeasurementSettings::IMPERIAL,
        }
    }

    /// The active display format.
    pub const fn display(&self) -> &LengthFormat {
        match self.system {
            MeasurementSystem::Metric => &self.metric,
            MeasurementSystem::Imperial => &self.imperial,
        }
    }

    /// Switches the preferred system and its default entry units. Both
    /// display formats are kept. Lengths are untouched (not stored here).
    pub fn switch_system(&mut self, system: MeasurementSystem) {
        if self.system == system {
            return;
        }
        let d = MeasurementSettings::defaults_for(system);
        self.system = system;
        self.input_unit = d.input_unit;
        self.cable_length_unit = d.cable_length_unit;
    }

    pub fn format(&self, um: i64) -> FormattedLength {
        format_length(um, self.display())
    }

    /// Parses typed text; a bare number uses [`Self::input_unit`].
    pub fn parse(&self, input: &str) -> Result<ParsedLength, LengthParseError> {
        parse_length(input, Some(self.input_unit))
    }
}

impl Default for MeasurementSettings {
    fn default() -> Self {
        MeasurementSettings::IMPERIAL
    }
}

// ----------------------------------------------- drawing scale/calibration

/// Where a drawing's unit came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScaleOrigin {
    /// The file declares it (DXF `$INSUNITS`).
    FileHeader,
    /// A person confirmed or chose it on import.
    UserConfirmed,
}

/// A two-point calibration: `drawing_distance` drawing units between the
/// picked points are `known` in the real world.
#[derive(Clone, Debug, PartialEq)]
pub struct Calibration {
    pub drawing_distance: f64,
    pub known: Length,
    /// The distance as typed (e.g. `20 ft`), kept as the source reference.
    pub entered: String,
    pub points: [(f64, f64); 2],
}

/// Why a calibration was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalibrationError {
    /// The two points are the same or not finite.
    DegeneratePoints,
    /// The known distance is zero.
    ZeroDistance,
}

impl std::fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CalibrationError::DegeneratePoints => {
                write!(f, "choisissez deux points distincts sur le dessin")
            }
            CalibrationError::ZeroDistance => {
                write!(f, "la distance connue doit être supérieure à zéro")
            }
        }
    }
}

impl std::error::Error for CalibrationError {}

impl Calibration {
    /// Calibrates from two picked drawing points and a typed real distance.
    pub fn from_points(
        a: (f64, f64),
        b: (f64, f64),
        known: &ParsedLength,
    ) -> Result<Calibration, CalibrationError> {
        let d = (b.0 - a.0).hypot(b.1 - a.1);
        if !d.is_finite() || d <= 0.0 {
            return Err(CalibrationError::DegeneratePoints);
        }
        if known.length.um() <= 0 {
            return Err(CalibrationError::ZeroDistance);
        }
        Ok(Calibration {
            drawing_distance: d,
            known: known.length,
            entered: known.entered.clone(),
            points: [a, b],
        })
    }

    /// Micrometres per drawing unit (display and comparison only).
    pub fn um_per_drawing_unit(&self) -> f64 {
        self.known.um() as f64 / self.drawing_distance
    }
}

/// How drawing coordinates become real lengths. Each drawing (and PDF page)
/// has its own; it is never assumed. `Unknown` leaves every measurement
/// unresolved until a person confirms a unit or calibrates.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum DrawingScale {
    #[default]
    Unknown,
    /// One drawing unit is one `unit` (1:1 model space, the AutoCAD norm).
    Units {
        unit: LinearUnit,
        origin: ScaleOrigin,
    },
    Calibrated(Calibration),
}

impl DrawingScale {
    pub fn is_known(&self) -> bool {
        !matches!(self, DrawingScale::Unknown)
    }

    /// Converts a drawing-unit distance to a length: one rounding step, to
    /// the nearest micrometre (halves away from zero). Refuses negative,
    /// non-finite or out-of-range values and an unknown scale.
    pub fn measure(&self, drawing_units: f64) -> Result<Length, ScaleError> {
        match self {
            DrawingScale::Unknown => Err(ScaleError::Uncalibrated),
            DrawingScale::Units { unit, .. } => {
                crate::length_from_units(drawing_units, *unit).map_err(ScaleError::Unit)
            }
            DrawingScale::Calibrated(c) => {
                if !drawing_units.is_finite() {
                    return Err(ScaleError::Unit(UnitError::NotFinite));
                }
                if drawing_units < 0.0 {
                    return Err(ScaleError::Unit(UnitError::Negative));
                }
                let um = (drawing_units * c.known.um() as f64 / c.drawing_distance).round();
                if !um.is_finite() || um > MAX_EXACT_UM as f64 {
                    return Err(ScaleError::Unit(UnitError::OutOfRange));
                }
                Ok(Length::from_um(um as i64))
            }
        }
    }

    /// Human description for the status bar and the source references,
    /// e.g. `1 unité = 1 in (en-tête du fichier)` or
    /// `étalonné : 240.000 unités = 20 ft`.
    pub fn describe(&self) -> String {
        match self {
            DrawingScale::Unknown => "non étalonné : unités du dessin à confirmer".into(),
            DrawingScale::Units { unit, origin } => {
                let o = match origin {
                    ScaleOrigin::FileHeader => "en-tête du fichier",
                    ScaleOrigin::UserConfirmed => "confirmé par l'utilisateur",
                };
                format!("1 unité = 1 {} ({o})", unit.symbol())
            }
            DrawingScale::Calibrated(c) => format!(
                "étalonné : {:.3} unités = {}",
                c.drawing_distance, c.entered
            ),
        }
    }
}

/// Why a drawing distance could not become a length.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScaleError {
    Uncalibrated,
    Unit(UnitError),
}

impl std::fmt::Display for ScaleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScaleError::Uncalibrated => {
                write!(
                    f,
                    "dessin non étalonné : confirmez ses unités ou étalonnez-le"
                )
            }
            ScaleError::Unit(e) => write!(f, "mesure invalide ({e:?})"),
        }
    }
}

impl std::error::Error for ScaleError {}

// ------------------------------------------------------ persistence codes

/// Stable text codes for saving settings and scales (project files and
/// DTOs). Never shown to users; never change an existing code.
pub trait Code: Sized + Copy + 'static {
    const CODES: &'static [(Self, &'static str)];

    fn code(self) -> &'static str
    where
        Self: PartialEq,
    {
        Self::CODES
            .iter()
            .find(|(v, _)| *v == self)
            .map(|(_, c)| *c)
            .expect("every variant has a code")
    }

    fn from_code(code: &str) -> Option<Self> {
        Self::CODES
            .iter()
            .find(|(_, c)| *c == code)
            .map(|(v, _)| *v)
    }
}

impl Code for LinearUnit {
    const CODES: &'static [(Self, &'static str)] = &[
        (LinearUnit::Millimetre, "mm"),
        (LinearUnit::Centimetre, "cm"),
        (LinearUnit::Decimetre, "dm"),
        (LinearUnit::Metre, "m"),
        (LinearUnit::Kilometre, "km"),
        (LinearUnit::Inch, "in"),
        (LinearUnit::Foot, "ft"),
        (LinearUnit::Yard, "yd"),
    ];
}

impl Code for MeasurementSystem {
    const CODES: &'static [(Self, &'static str)] = &[
        (MeasurementSystem::Metric, "metric"),
        (MeasurementSystem::Imperial, "imperial"),
    ];
}

impl Code for LengthStyle {
    const CODES: &'static [(Self, &'static str)] = &[
        (LengthStyle::Millimetres, "mm"),
        (LengthStyle::Centimetres, "cm"),
        (LengthStyle::Metres, "m"),
        (LengthStyle::Kilometres, "km"),
        (LengthStyle::DecimalInches, "in_decimal"),
        (LengthStyle::DecimalFeet, "ft_decimal"),
        (LengthStyle::Yards, "yd"),
        (LengthStyle::FeetDecimalInches, "ft_in_decimal"),
        (LengthStyle::FeetFractionalInches, "ft_in_fraction"),
        (LengthStyle::FractionalInches, "in_fraction"),
    ];
}

impl Code for Rounding {
    const CODES: &'static [(Self, &'static str)] = &[
        (Rounding::Up, "up"),
        (Rounding::Nearest, "nearest"),
        (Rounding::Down, "down"),
    ];
}

impl Code for ImperialNotation {
    const CODES: &'static [(Self, &'static str)] = &[
        (ImperialNotation::Primes, "primes"),
        (ImperialNotation::Words, "words"),
    ];
}

impl LengthFormat {
    /// Short unit label for column headers: `ft-in`, `ft`, `in`, `yd`, `mm`,
    /// `cm`, `m` or `km`.
    pub fn unit_label(&self) -> &'static str {
        match self.style {
            LengthStyle::Millimetres => "mm",
            LengthStyle::Centimetres => "cm",
            LengthStyle::Metres => "m",
            LengthStyle::Kilometres => "km",
            LengthStyle::DecimalInches | LengthStyle::FractionalInches => "in",
            LengthStyle::DecimalFeet => "ft",
            LengthStyle::Yards => "yd",
            LengthStyle::FeetDecimalInches | LengthStyle::FeetFractionalInches => "ft-in",
        }
    }

    /// French one-line description of the precision and rounding, for export
    /// headers: `ft-in au 1/16 po, arrondi supérieur`.
    pub fn summary_fr(&self) -> String {
        let precision = match self.style {
            LengthStyle::FeetFractionalInches | LengthStyle::FractionalInches => {
                format!("au 1/{} po", self.fraction_den)
            }
            _ if self.decimals == 0 => "à l'unité".to_string(),
            _ => format!("à {} décimale(s)", self.decimals),
        };
        let rounding = match self.rounding {
            Rounding::Up => "arrondi supérieur (jamais plus court)",
            Rounding::Nearest => "arrondi au plus proche",
            Rounding::Down => "arrondi inférieur",
        };
        format!("{} {precision}, {rounding}", self.unit_label())
    }

    /// English version of [`Self::summary_fr`].
    pub fn summary_en(&self) -> String {
        let precision = match self.style {
            LengthStyle::FeetFractionalInches | LengthStyle::FractionalInches => {
                format!("to 1/{} in", self.fraction_den)
            }
            _ if self.decimals == 0 => "to the unit".to_string(),
            _ => format!("to {} decimal(s)", self.decimals),
        };
        let rounding = match self.rounding {
            Rounding::Up => "rounded up (never shorter)",
            Rounding::Nearest => "rounded to nearest",
            Rounding::Down => "rounded down",
        };
        format!("{} {precision}, {rounding}", self.unit_label())
    }

    /// Checks a format read from a file or a form: decimals 0 to 6 and a
    /// fraction denominator of 2, 4, 8, 16, 32 or 64.
    pub fn validate(&self) -> Result<(), String> {
        if self.decimals > 6 {
            return Err(format!(
                "précision décimale {} hors plage (0 à 6)",
                self.decimals
            ));
        }
        if !matches!(self.fraction_den, 2 | 4 | 8 | 16 | 32 | 64) {
            return Err(format!(
                "fraction 1/{} non prise en charge (1/2 à 1/64)",
                self.fraction_den
            ));
        }
        Ok(())
    }
}

impl MeasurementSettings {
    /// Checks both formats and that each belongs to its system.
    pub fn validate(&self) -> Result<(), String> {
        self.metric.validate()?;
        self.imperial.validate()?;
        if self.metric.style.system() != MeasurementSystem::Metric {
            return Err("le format métrique doit être une unité métrique".into());
        }
        if self.imperial.style.system() != MeasurementSystem::Imperial {
            return Err("le format impérial doit être une unité impériale".into());
        }
        Ok(())
    }
}
