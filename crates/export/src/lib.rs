//! Pure, offline, deterministic export of a project snapshot to CSV, XLSX and
//! PDF.
//!
//! No file I/O, no clock, no network and no randomness: every function maps
//! `(&ProjectSnapshotDto, &ExportMeta)` to bytes, and the same input always
//! gives the same bytes. The caller supplies `generated_at`.
//!
//! Rules shared by the three formats:
//! - Lengths are written in the project's display format
//!   ([`ExportMeta::length_format`], default feet-inches to 1/16 in, rounded
//!   **up**), through the one measurement service; the headers name the
//!   unit and the format line states precision and rounding. Exact integer
//!   micrometres are always alongside (CSV, XLSX). Display only.
//! - A length the engine did not resolve is an EMPTY cell. It is never 0 and
//!   never estimated.
//! - The cable column holds the stable `route_id`.
//! - Stock lengths are read through [`stock_lengths`] / [`stock_revision`]
//!   only, so a route served by several joined cables is a one-place change.

mod csv;
mod json;
pub mod texts;
use texts::t;
pub mod cue_sheet;
pub mod diagram_pdf;
pub mod docs_pdf;
mod labels;
pub mod led_labels_pdf;
pub mod led_pdf;
mod needs_csv;
mod plan_svg;
mod pdf;
mod report;
mod xlsx;

pub use csv::{pull_list_to_csv, to_csv};
pub use json::{JSON_SCHEMA_VERSION, to_json};
pub use labels::{LABEL_FIELDS, label_records, unknown_fields};
pub use needs_csv::{cable_needs_cables_csv, cable_needs_csv};
pub use pdf::{label_sheet_pdf, label_sheet_pdf_with, to_pdf};
pub use plan_svg::{plan_png, plan_svg};
pub use report::{report_pdf, report_xlsx};
pub use xlsx::to_xlsx;

use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::units::measure::{self, LengthFormat};
use cablepath_app_dto::{
    CalculationResultDto, ContributionSourceDto, ProjectSnapshotDto, RouteSummary, SeverityDto,
    StockSelectionDto, ValidationIssueDto,
};

/// Caller-supplied context. The crate never reads the clock.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportMeta {
    pub project_name: String,
    /// ISO date-time, e.g. `2026-11-20T09:30:00Z`. Used verbatim in the
    /// exports and (to the second) as the XLSX creation time.
    pub generated_at: String,
    /// True for built-in sample data: exports carry a SYNTHÉTIQUE label.
    pub synthetic: bool,
    /// True once the takeoff revision is approved; otherwise BROUILLON.
    pub approved: bool,
    /// The project's display format for lengths (spec 7A). The exact
    /// micrometres are exported beside it regardless.
    pub length_format: LengthFormat,
    /// The project's validation when exporting (spec §12, §14), with the
    /// reviewer acceptances. Gives each cable its validation status and the
    /// validation report (XLSX sheet, PDF section). Empty: every cable "OK".
    pub validation: Vec<ValidationIssueDto>,
    /// Language of the column headers, labels and sentences. English is the
    /// default; the operator can pick French for exports.
    pub lang: ExportLang,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExportError {
    /// Routes and results do not line up (count or route id at a position).
    SnapshotMismatch(String),
    /// `generated_at` does not start with `YYYY-MM-DDThh:mm:ss`.
    InvalidGeneratedAt(String),
    /// The XLSX writer refused the workbook.
    Xlsx(String),
    /// The SVG could not be drawn to a picture.
    Render(String),
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExportError::SnapshotMismatch(m) => write!(f, "instantané incohérent: {m}"),
            ExportError::InvalidGeneratedAt(v) => {
                write!(f, "date de génération invalide (AAAA-MM-JJThh:mm:ss): {v}")
            }
            ExportError::Xlsx(m) => write!(f, "écriture XLSX impossible: {m}"),
            ExportError::Render(m) => write!(f, "dessin impossible: {m}"),
        }
    }
}

impl std::error::Error for ExportError {}

/// Column headers of the cable list, in order (CSV and XLSX sheet 1), in the
/// export language. The display-length columns name the project's unit, e.g.
/// `(ft-in)`.
pub(crate) fn headers(
    fmt: &LengthFormat,
    l: ExportLang,
    drawings: bool,
    departments: bool,
) -> Vec<String> {
    let u = fmt.unit_label();
    let mut h: Vec<String> = vec![
        t(l, "Câble").into(),
        t(l, "De").into(),
        t(l, "À").into(),
        t(l, "Type de câble").into(),
        t(l, "Connecteur").into(),
        format!("{} ({u})", t(l, "Parcours mesuré")),
        format!("{} ({u})", t(l, "Longueur requise")),
        format!("{} ({u})", t(l, "Stock choisi")),
        t(l, "Parcours mesuré (µm)").into(),
        t(l, "Longueur requise (µm)").into(),
        t(l, "Stock choisi (µm)").into(),
        t(l, "Révision catalogue").into(),
        t(l, "Statut").into(),
        t(l, "Segments non mesurés").into(),
        t(l, "Constats").into(),
        t(l, "Moteur").into(),
        t(l, "Notes").into(),
        t(l, "Longueur feuille (preuve seulement)").into(),
        t(l, "Validation").into(),
        t(l, "Problèmes de validation").into(),
    ];
    if drawings {
        h.push(t(l, "Plan").into());
    }
    if departments {
        h.push(t(l, "Département").into());
    }
    h
}

/// True when any cable has a department: the cable list then ends with a
/// `Département` column (ADR-0012), after `Plan` when that is there too.
/// The department's name is written by the caller (project language).
pub(crate) fn names_departments(rows: &[CableRow]) -> bool {
    rows.iter().any(|r| !r.department.is_empty())
}

/// True when the cables come from a project with several drawings: the cable
/// list then ends with a `Plan` column (ADR-0011).
pub(crate) fn names_drawings(rows: &[CableRow]) -> bool {
    rows.iter().any(|r| !r.drawing.is_empty())
}

/// A cable's validation status: the worst severity among its open issues
/// (`Erreur`, `Avertissement`, `Info`), `Accepté` when its only warnings
/// were accepted, `OK` when it has none.
pub(crate) fn validation_status(
    issues: &[ValidationIssueDto],
    cable: &str,
    l: ExportLang,
) -> &'static str {
    let mine: Vec<&ValidationIssueDto> = issues.iter().filter(|i| i.concerns(cable)).collect();
    let open = mine.iter().filter(|i| !i.accepted());
    match open.map(|i| i.severity).min_by_key(|s| severity_rank(*s)) {
        Some(s) => severity_text(s, l),
        None if mine.is_empty() => "OK",
        None => t(l, "Accepté"),
    }
}

/// `CODE: message` per issue of the cable (an acceptance after it), joined
/// with ` | `.
pub(crate) fn validation_issues_text(
    issues: &[ValidationIssueDto],
    cable: &str,
    l: ExportLang,
) -> String {
    issues
        .iter()
        .filter(|i| i.concerns(cable))
        .map(|i| match &i.disposition {
            Some(d) => format!(
                "{}: {} [{} {} : {}]",
                i.code,
                l.msg(&i.message),
                t(l, "accepté par"),
                d.reviewer,
                d.reason
            ),
            None => format!("{}: {}", i.code, l.msg(&i.message)),
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

/// `1 erreur(s) · 3 avertissement(s) dont 1 accepté(s) · 2 info(s)`.
pub(crate) fn validation_summary(issues: &[ValidationIssueDto], l: ExportLang) -> String {
    let n = |s: SeverityDto| issues.iter().filter(|i| i.severity == s).count();
    let accepted = issues.iter().filter(|i| i.accepted()).count();
    let w = match accepted {
        0 => format!("{} {}", n(SeverityDto::Warning), t(l, "avertissement(s)")),
        a => format!(
            "{} {} {a} {}",
            n(SeverityDto::Warning),
            t(l, "avertissement(s) dont"),
            t(l, "accepté(s)")
        ),
    };
    format!(
        "{} {} · {w} · {} {}",
        n(SeverityDto::Error),
        t(l, "erreur(s)"),
        n(SeverityDto::Info),
        t(l, "info(s)")
    )
}

/// What the reviewer did with an issue: an error is to correct, an open
/// warning is open, an accepted one names who, when and why.
pub(crate) fn disposition_text(i: &ValidationIssueDto, l: ExportLang) -> String {
    match (&i.disposition, i.severity) {
        (Some(d), _) => format!(
            "{} {} {} {} : {}",
            t(l, "Accepté par"),
            d.reviewer,
            t(l, "le"),
            d.accepted_at,
            d.reason
        ),
        (None, SeverityDto::Error) => t(l, "À corriger").into(),
        (None, SeverityDto::Warning) => t(l, "Ouvert").into(),
        (None, SeverityDto::Info) => String::new(),
    }
}

/// The object an issue is about, e.g. `Câble C-001`.
pub(crate) fn object_text(i: &ValidationIssueDto, l: ExportLang) -> String {
    let kind = match i.object_kind.as_str() {
        "drawing" => t(l, "Plan"),
        "route" => t(l, "Câble"),
        "sheet_line" => t(l, "Ligne de feuille"),
        "rule" => t(l, "Règle"),
        _ => t(l, "Projet"),
    };
    match &i.object_id {
        Some(id) => format!("{kind} {id}"),
        None => kind.to_string(),
    }
}

fn severity_rank(s: SeverityDto) -> u8 {
    match s {
        SeverityDto::Error => 0,
        SeverityDto::Warning => 1,
        SeverityDto::Info => 2,
    }
}

/// `Longueurs : ft-in au 1/16 po, arrondi supérieur (jamais plus court) ; µm exacts`.
pub(crate) fn format_line(fmt: &LengthFormat, l: ExportLang) -> String {
    match l {
        ExportLang::Fr => format!("{} ; valeurs exactes en µm", fmt.summary_fr()),
        ExportLang::En => format!("{}; exact values in µm", fmt.summary_en()),
    }
}

/// A length in the project's format (display text, no marker: the format
/// line states the rounding).
pub(crate) fn len_text(um: i64, fmt: &LengthFormat) -> String {
    measure::format_length(um, fmt).text
}

/// The single place that reads stock lengths from a result: none, one, or
/// several joined cables (ADR-0003), longest first.
pub(crate) fn stock_lengths(stock: &StockSelectionDto) -> Vec<i64> {
    stock.pieces_um()
}

/// Catalog revision the stock was chosen from, if any.
pub(crate) fn stock_revision(stock: &StockSelectionDto) -> Option<&str> {
    stock.catalog_revision()
}

/// Sum of the stock lengths; `None` when there are none (or on overflow).
pub(crate) fn stock_total_um(stock: &StockSelectionDto) -> Option<i64> {
    let lengths = stock_lengths(stock);
    if lengths.is_empty() {
        return None;
    }
    lengths.iter().try_fold(0i64, |a, l| a.checked_add(*l))
}

/// The five lengths of one cable, read from its calculation result only
/// (nothing is calculated or filled here). Every value is exact micrometres;
/// `None` when the cable is unresolved or the value does not exist (no
/// stock chosen). `measured + allowance + slack = required` for a resolved
/// cable.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FiveLengths {
    pub measured_um: Option<i64>,
    /// Approved rules other than slack (vertical transition, service loop, allowance).
    pub allowance_um: Option<i64>,
    /// Approved slack rules.
    pub slack_um: Option<i64>,
    /// Final required length.
    pub required_um: Option<i64>,
    /// Sum of the chosen standard stock lengths.
    pub stock_um: Option<i64>,
}

pub fn five_lengths(r: &CalculationResultDto) -> FiveLengths {
    use cablepath_app_dto::RuleKindDto;
    if !r.resolved {
        return FiveLengths::default();
    }
    let sum = |slack: bool| {
        r.contributions
            .iter()
            .filter_map(|c| match &c.source {
                ContributionSourceDto::Rule { kind, .. } if (*kind == RuleKindDto::Slack) == slack => {
                    Some(c.length_um)
                }
                _ => None,
            })
            .try_fold(0i64, |a, l| a.checked_add(l))
    };
    FiveLengths {
        measured_um: r.measured_path_um,
        allowance_um: sum(false),
        slack_um: sum(true),
        required_um: r.required_length_um,
        stock_um: stock_total_um(&r.stock),
    }
}

/// Each stock length in the project's format, joined as `100' 0" + 50' 0"`.
pub(crate) fn stock_text(stock: &StockSelectionDto, fmt: &LengthFormat) -> String {
    stock_lengths(stock)
        .iter()
        .map(|l| len_text(*l, fmt))
        .collect::<Vec<_>>()
        .join(" + ")
}

/// A length in the project's format, or empty for an unresolved (`None`) one.
pub(crate) fn len_opt(um: Option<i64>, fmt: &LengthFormat) -> String {
    um.map(|v| len_text(v, fmt)).unwrap_or_default()
}

pub(crate) fn status_text(resolved: bool, l: ExportLang) -> &'static str {
    if resolved {
        t(l, "RÉSOLU")
    } else {
        t(l, "NON RÉSOLU")
    }
}

pub(crate) fn severity_text(s: SeverityDto, l: ExportLang) -> &'static str {
    match s {
        SeverityDto::Info => t(l, "Info"),
        SeverityDto::Warning => t(l, "Avertissement"),
        SeverityDto::Error => t(l, "Erreur"),
    }
}

/// `CODE: message` per finding, joined with ` | `.
pub(crate) fn findings_text(r: &CalculationResultDto) -> String {
    r.findings
        .iter()
        .map(|f| format!("{}: {}", f.code, f.message))
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Ids of the unmeasured segments, joined with ` | `.
pub(crate) fn unmeasured_text(r: &CalculationResultDto) -> String {
    r.unresolved_segments
        .iter()
        .map(|u| u.segment_id.as_str())
        .collect::<Vec<_>>()
        .join(" | ")
}

/// Draft / approved label.
pub(crate) fn approval_label(meta: &ExportMeta) -> &'static str {
    if meta.approved {
        t(meta.lang, "APPROUVÉ")
    } else {
        t(meta.lang, "BROUILLON")
    }
}

/// Label carried by exports of built-in sample data.
pub(crate) fn synthetic_label(l: ExportLang) -> &'static str {
    t(l, "SYNTHÉTIQUE")
}

/// One cable-list row, already as display text plus exact integers.
pub(crate) struct CableRow {
    pub cable: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub connector: String,
    pub measured_um: Option<i64>,
    pub required_um: Option<i64>,
    pub stock_um: Option<i64>,
    pub measured_txt: String,
    pub required_txt: String,
    pub stock_txt: String,
    pub revision: String,
    pub resolved: bool,
    pub unmeasured: String,
    pub findings: String,
    pub engine: String,
    pub notes: String,
    pub sheet_length: String,
    pub validation: &'static str,
    pub validation_issues: String,
    /// File name of its drawing; empty in a project with one drawing.
    pub drawing: String,
    /// Name of its cable path department; empty when unassigned.
    pub department: String,
    /// Resolved / unresolved label in the export language.
    pub status: &'static str,
}

fn cable_row(
    route: &RouteSummary,
    r: &CalculationResultDto,
    fmt: &LengthFormat,
    issues: &[ValidationIssueDto],
    l: ExportLang,
) -> CableRow {
    CableRow {
        cable: route.route_id.clone(),
        from: route.from.clone().unwrap_or_default(),
        to: route.to.clone().unwrap_or_default(),
        cable_type: route.cable_type.clone().unwrap_or_default(),
        connector: route.connector.clone().unwrap_or_default(),
        measured_um: r.measured_path_um,
        required_um: r.required_length_um,
        stock_um: stock_total_um(&r.stock),
        measured_txt: len_opt(r.measured_path_um, fmt),
        required_txt: len_opt(r.required_length_um, fmt),
        stock_txt: stock_text(&r.stock, fmt),
        revision: stock_revision(&r.stock).unwrap_or_default().to_string(),
        resolved: r.resolved,
        status: status_text(r.resolved, l),
        unmeasured: unmeasured_text(r),
        findings: findings_text(r),
        engine: r.engine_version.clone(),
        notes: route.notes.clone(),
        sheet_length: route.sheet_length.clone().unwrap_or_default(),
        validation: validation_status(issues, &route.route_id, l),
        validation_issues: validation_issues_text(issues, &route.route_id, l),
        drawing: route
            .drawing
            .as_ref()
            .map(|d| d.name.clone())
            .unwrap_or_default(),
        department: route.department.clone().unwrap_or_default(),
    }
}

/// Validate the inputs and build the rows in snapshot order.
pub(crate) fn cable_rows(
    snapshot: &ProjectSnapshotDto,
    meta: &ExportMeta,
) -> Result<Vec<CableRow>, ExportError> {
    check_generated_at(&meta.generated_at)?;
    if snapshot.routes.len() != snapshot.results.len() {
        return Err(ExportError::SnapshotMismatch(format!(
            "{} {} {} {}",
            snapshot.routes.len(),
            t(meta.lang, "câbles pour"),
            snapshot.results.len(),
            t(meta.lang, "résultats")
        )));
    }
    for (i, (route, r)) in snapshot.routes.iter().zip(&snapshot.results).enumerate() {
        if route.route_id != r.route_id {
            return Err(ExportError::SnapshotMismatch(format!(
                "{} {i}: {} {} {} {}",
                t(meta.lang, "position"),
                t(meta.lang, "câble"),
                route.route_id,
                t(meta.lang, "et résultat"),
                r.route_id
            )));
        }
    }
    Ok(snapshot
        .routes
        .iter()
        .zip(&snapshot.results)
        .map(|(route, r)| cable_row(route, r, &meta.length_format, &meta.validation, meta.lang))
        .collect())
}

/// `YYYY-MM-DDThh:mm:ss` (a space may replace the `T`), any suffix after it.
/// Returns the parsed `(y, mo, d, h, mi, s)`.
pub(crate) fn check_generated_at(s: &str) -> Result<(u16, u8, u8, u16, u8, u8), ExportError> {
    let bad = || ExportError::InvalidGeneratedAt(s.to_string());
    let b = s.as_bytes();
    if b.len() < 19 || !(b[10] == b'T' || b[10] == b' ') {
        return Err(bad());
    }
    let shape_ok = [4usize, 7].iter().all(|&i| b[i] == b'-')
        && [13usize, 16].iter().all(|&i| b[i] == b':')
        && [0usize, 1, 2, 3, 5, 6, 8, 9, 11, 12, 14, 15, 17, 18]
            .iter()
            .all(|&i| b[i].is_ascii_digit());
    if !shape_ok {
        return Err(bad());
    }
    let n = |a: usize, z: usize| s[a..z].parse::<u32>().map_err(|_| bad());
    let (y, mo, d, h, mi, sec) = (
        n(0, 4)?,
        n(5, 7)?,
        n(8, 10)?,
        n(11, 13)?,
        n(14, 16)?,
        n(17, 19)?,
    );
    if !(1..=12).contains(&mo) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 59 {
        return Err(bad());
    }
    Ok((y as u16, mo as u8, d as u8, h as u16, mi as u8, sec as u8))
}

/// Source column pair for a contribution: (kind label, id, detail).
pub(crate) fn source_parts(
    s: &ContributionSourceDto,
    l: ExportLang,
) -> (&'static str, String, String) {
    match s {
        ContributionSourceDto::Segment { segment_id, source } => {
            (t(l, "Segment"), segment_id.clone(), source.clone())
        }
        ContributionSourceDto::Rule {
            rule_id,
            kind,
            revision,
        } => (
            t(l, "Règle"),
            rule_id.clone(),
            format!("{kind:?} {} {revision}", t(l, "rév.")),
        ),
    }
}
