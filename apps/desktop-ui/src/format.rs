//! Display-only formatting. Never used for arithmetic.

use crate::i18n::tr;
use cablepath_app_dto::units::measure::{
    self, LengthFormat, LengthStyle, MeasurementSettings, MeasurementSystem,
};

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

/// Which systems a length is shown in. Display only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UnitView {
    /// The project's metric format.
    Metres,
    /// Exact integer micrometres (audit view).
    Micrometres,
    /// The project's metric format, exact micrometres in brackets.
    Both,
    /// The project's imperial format (default: ft-in to 1/16 in, rounded up).
    /// The operators work in imperial (decision 2026-11-18).
    #[default]
    FeetInches,
    /// The project's imperial format first, its metric format in brackets.
    FeetInchesAndMetres,
}

/// How lengths are shown: a view (which systems) plus the project's
/// measurement settings (style, precision, rounding per system, spec 7A).
/// Display only: every mode shows the same exact integer through the one
/// measurement service, nothing is recalculated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UnitMode {
    pub view: UnitView,
    pub settings: MeasurementSettings,
}

#[allow(non_upper_case_globals)]
impl UnitMode {
    // The views with the default settings, for callers and tests that do
    // not depend on a project (imperial ft-in 1/16 up, metres to the mm up).
    pub const Metres: UnitMode = UnitMode::of(UnitView::Metres);
    pub const Micrometres: UnitMode = UnitMode::of(UnitView::Micrometres);
    pub const Both: UnitMode = UnitMode::of(UnitView::Both);
    pub const FeetInches: UnitMode = UnitMode::of(UnitView::FeetInches);
    pub const FeetInchesAndMetres: UnitMode = UnitMode::of(UnitView::FeetInchesAndMetres);

    /// The views in menu order: imperial first.
    pub const VIEWS: [UnitView; 5] = [
        UnitView::FeetInches,
        UnitView::FeetInchesAndMetres,
        UnitView::Metres,
        UnitView::Micrometres,
        UnitView::Both,
    ];

    /// A view with the default (imperial) project settings.
    pub const fn of(view: UnitView) -> UnitMode {
        UnitMode {
            view,
            settings: MeasurementSettings::IMPERIAL,
        }
    }

    /// The same view with the project's settings.
    pub fn with_settings(self, settings: MeasurementSettings) -> UnitMode {
        UnitMode { settings, ..self }
    }

    /// Another view, keeping the project's settings.
    pub fn with_view(self, view: UnitView) -> UnitMode {
        UnitMode { view, ..self }
    }

    /// The view that matches a project's primary system.
    pub fn primary(settings: MeasurementSettings) -> UnitMode {
        let view = match settings.system {
            MeasurementSystem::Metric => UnitView::Metres,
            MeasurementSystem::Imperial => UnitView::FeetInches,
        };
        UnitMode { view, settings }
    }

    /// True for the views whose main value is imperial.
    pub fn is_imperial(self) -> bool {
        matches!(
            self.view,
            UnitView::FeetInches | UnitView::FeetInchesAndMetres
        )
    }

    /// Short unit label of the view, from the project's styles.
    pub fn label(self) -> String {
        let metric = match self.settings.metric.style {
            LengthStyle::Millimetres => "mm",
            LengthStyle::Centimetres => "cm",
            LengthStyle::Kilometres => "km",
            _ => "m",
        };
        let imperial = match self.settings.imperial.style {
            LengthStyle::DecimalFeet => "ft",
            LengthStyle::DecimalInches | LengthStyle::FractionalInches => "in",
            LengthStyle::Yards => "yd",
            _ => "ft-in",
        };
        match self.view {
            UnitView::Metres => metric.to_string(),
            UnitView::Micrometres => "\u{b5}m".to_string(),
            UnitView::Both => format!("{metric} + \u{b5}m"),
            UnitView::FeetInches => imperial.to_string(),
            UnitView::FeetInchesAndMetres => format!("{imperial} + {metric}"),
        }
    }

    /// One-unit form for narrow cells (stock, margin): the same system as
    /// the main value, so a row never mixes metric and imperial.
    pub fn compact(self) -> UnitMode {
        let view = match self.view {
            UnitView::Metres | UnitView::Both => UnitView::Metres,
            UnitView::Micrometres => UnitView::Micrometres,
            UnitView::FeetInches | UnitView::FeetInchesAndMetres => UnitView::FeetInches,
        };
        self.with_view(view)
    }
}

/// Shown after a value rounded up by its format (never shorter than exact).
pub const ROUNDED_UP: &str = "\u{2191}";

/// A length in the chosen unit mode, through the measurement service. A
/// value that is not exact in its format carries the rounding marker
/// (\u{2191} up, \u{2248} nearest, \u{2193} down), so it never reads as exact.
pub fn format_length(um: i64, mode: UnitMode) -> String {
    let fmt = |f: &LengthFormat| measure::format_length(um, f).marked();
    let (metric, imperial) = (&mode.settings.metric, &mode.settings.imperial);
    match mode.view {
        UnitView::Metres => fmt(metric),
        UnitView::Micrometres => format_um(um),
        UnitView::Both => format!("{} ({})", fmt(metric), format_um(um)),
        UnitView::FeetInches => fmt(imperial),
        UnitView::FeetInchesAndMetres => format!("{} ({})", fmt(imperial), fmt(metric)),
    }
}

/// "1 raccord" / "2 raccords" for a count of joints (a count, not a length).
pub fn joint_label(joints: usize) -> String {
    if joints == 1 {
        tr("1 raccord").to_string()
    } else {
        format!("{joints} {}", tr("raccords"))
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
        VerticalTransition => tr("\u{c9}l\u{e9}vation Z"),
        Slack => tr("Mou de tirage"),
        ServiceLoop => tr("Boucle de service"),
        Allowance => tr("Tol\u{e9}rance"),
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

/// Parses an operator-typed length in **any** supported unit into exact
/// micrometres, through the shared measurement service
/// (`cablepath_domain::measure::parse_length`, spec 7A section 7): `3'`,
/// `3' 6"`, `3.5'`, `3,5'`, `42"`, `3' 6 1/2"`, `25 ft`, `1.5 m`,
/// `5000 mm`, and a bare `0`. A number without a unit is refused (no
/// silent default here). Refuses, with a French message, anything
/// ambiguous: negative, metric mixed with imperial, decimal feet with
/// inches, 12 inches or more beside feet, stray text. A fraction such as
/// `1/16"` is 1 587,5 \u{b5}m: the half micrometre is rounded up (the form
/// shows the \u{b5}m result), so no value is ever silently shortened.
pub fn parse_length_text(input: &str) -> Result<i64, String> {
    use cablepath_app_dto::units::measure::{LengthParseError, parse_length};
    if input.trim() == "0" {
        return Ok(0);
    }
    parse_length(input, None)
        .map(|p| p.length.um())
        .map_err(|e| match e {
            LengthParseError::OutOfRange => {
                tr("Longueur trop grande (max. 2^53 \u{b5}m).").to_string()
            }
            e => {
                let msg = e.to_string();
                let mut c = msg.chars();
                match c.next() {
                    Some(f) => format!("{}{}.", f.to_uppercase(), c.as_str()),
                    None => msg,
                }
            }
        })
}

/// The earlier name, kept for existing callers: it now accepts metric too.
pub use parse_length_text as parse_feet_inches;

/// Parses a percentage into basis points (1 000 = 10 %): `10`, `10,5`, `10.5 %`.
/// At most two decimals (one basis point), 0 to 100 %; anything else is refused.
pub fn parse_percent_bp(input: &str) -> Result<u32, String> {
    let s = input.trim().trim_end_matches('%').trim().replace(',', ".");
    if s.is_empty() {
        return Err(tr("Pourcentage vide : saisissez par exemple 10 ou 10,5.").to_string());
    }
    if s.starts_with('-') {
        return Err(tr("Un pourcentage n\u{e9}gatif est refus\u{e9}.").to_string());
    }
    let (whole, frac) = s.split_once('.').unwrap_or((s.as_str(), ""));
    let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
    if (whole.is_empty() && frac.is_empty()) || !digits(whole) || !digits(frac) || whole.len() > 4 {
        return Err(format!(
            "{} \u{ab} {} \u{bb} : {}",
            tr("Pourcentage non reconnu"),
            input.trim(),
            tr("utilisez 10 ou 10,5.")
        ));
    }
    if frac.len() > 2 {
        return Err(tr("Au plus deux d\u{e9}cimales (0,01 %).").to_string());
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
        return Err(tr("Le pourcentage ne peut pas d\u{e9}passer 100 %.").to_string());
    }
    Ok(bp)
}

/// Basis points as a French percentage: `1050` -> `10,5 %`, `1000` -> `10 %`.
pub fn format_percent_bp(bp: u32) -> String {
    let (w, f) = (bp / 100, bp % 100);
    match f {
        0 => format!("{w} %"),
        f if f % 10 == 0 => crate::i18n::decimal(format!("{w},{} %", f / 10)),
        f => crate::i18n::decimal(format!("{w},{f:02} %")),
    }
}
