//! Project validation (spec §12): checks computed from the saved project's
//! own state, never a fixed "OK". Pure: it reads the workspace state the UI
//! receives (cable list with the core's findings, reconciliation, sheet
//! lines and edits, drawing scale, opening notices) and adds no length.

use cablepath_app_dto::{SeverityDto, SheetLineDto, ValidationIssueDto, WorkspaceStateDto};
use cablepath_domain::codes as dc;

/// What the panel's button does for an issue.
pub mod fix {
    /// Open the Plans section on the drawing (import or calibrate there).
    pub const OPEN_DRAWING: &str = "open_drawing";
    /// Select the route and frame it on the plan (details panel opens).
    pub const OPEN_ROUTE: &str = "open_route";
    /// Start tracing the pull sheet line on the plan.
    pub const TRACE_LINE: &str = "trace_line";
    /// Open the Takeoff page on that line (sheet values, links, edits).
    pub const OPEN_TAKEOFF: &str = "open_takeoff";
    /// Open Réglages (inventory, slack rules, pull sheet import).
    pub const OPEN_SETTINGS: &str = "open_settings";
    /// Nothing to click: read the message.
    pub const NONE: &str = "none";
}

/// Issue codes added by validation (the core's calculation codes and the
/// reconciliation codes keep their own names).
pub mod codes {
    pub const DRAWING_MISSING: &str = "DRAWING_MISSING";
    pub const DRAWING_UNCALIBRATED: &str = "DRAWING_UNCALIBRATED";
    pub const SCALE_FROM_HEADER: &str = "SCALE_FROM_HEADER";
    pub const CABLE_TYPE_MISSING: &str = "CABLE_TYPE_MISSING";
    pub const ROUTE_ENDPOINT_MISSING: &str = "ROUTE_ENDPOINT_MISSING";
    pub const MEASUREMENT_INVALID: &str = "MEASUREMENT_INVALID";
    pub const LENGTH_INSUFFICIENT: &str = "LENGTH_INSUFFICIENT";
    pub const STANDARD_LENGTHS_MISSING: &str = "STANDARD_LENGTHS_MISSING";
    pub const RULE_NOT_APPROVED: &str = "RULE_NOT_APPROVED";
    pub const ROUTE_NOT_RESTORED: &str = "ROUTE_NOT_RESTORED";
    pub const SHEET_EDIT_STALE: &str = "SHEET_EDIT_STALE";
    pub const PROJECT_FILE: &str = "PROJECT_FILE";
    pub const CALCULATION: &str = "CALCULATION";
    pub const SIGNAL_OVER_LIMIT: &str = "SIGNAL_OVER_LIMIT";
    pub const SIGNAL_UNMEASURED: &str = "SIGNAL_UNMEASURED";
    pub const SIGNAL_NO_LIMIT: &str = "SIGNAL_NO_LIMIT";
    pub const SIGNAL_DEVICE_UNKNOWN: &str = "SIGNAL_DEVICE_UNKNOWN";
}

fn issue(
    severity: SeverityDto,
    code: &str,
    object_kind: &str,
    object_id: Option<&str>,
    message: String,
    action: &str,
    fix: &str,
) -> ValidationIssueDto {
    ValidationIssueDto {
        id: format!("{code}:{}", object_id.unwrap_or(object_kind)),
        severity,
        code: code.to_string(),
        object_kind: object_kind.to_string(),
        object_id: object_id.map(str::to_string),
        message,
        action: action.to_string(),
        fix: fix.to_string(),
        disposition: None,
    }
}

fn sheet_value<'a>(l: &'a SheetLineDto, field: &str) -> Option<&'a str> {
    Some(match field {
        "description" => &l.description,
        "quantity" => &l.quantity,
        "from" => &l.from,
        "to" => &l.to,
        "cable_type" => &l.cable_type,
        "event" => &l.event,
        "room" => &l.room,
        "system" => &l.system,
        "notes" => &l.notes,
        _ => return None,
    })
}

fn rank(s: SeverityDto) -> u8 {
    match s {
        SeverityDto::Error => 0,
        SeverityDto::Warning => 1,
        SeverityDto::Info => 2,
    }
}

/// Metres with millimetre digits from integer µm (display only).
fn metres(um: i64) -> String {
    format!("{}.{:03} m", um / 1_000_000, (um % 1_000_000) / 1_000)
}

/// Signal flow findings: links against the limits the user entered. Lengths
/// come from resolved, traced cables only; any other cable is "unmeasured".
fn signal_issues(st: &WorkspaceStateDto) -> Vec<ValidationIssueDto> {
    use cablepath_signalflow::{Device, Finding, Link};
    use std::collections::BTreeMap;
    let f = &st.signal_flow;
    let devices: Vec<Device> = f
        .devices
        .iter()
        .map(|d| Device {
            id: d.id.clone(),
            name: d.name.clone(),
        })
        .collect();
    let links: Vec<Link> = f
        .links
        .iter()
        .map(|l| Link {
            cable_id: l.cable_id.clone(),
            from: l.from.clone(),
            to: l.to.clone(),
            signal: l.signal.clone(),
        })
        .collect();
    let lengths: BTreeMap<String, i64> = st
        .cable_list
        .routes
        .iter()
        .zip(&st.cable_list.results)
        .filter(|(r, res)| r.traced && res.resolved)
        .filter_map(|(r, res)| res.required_length_um.map(|l| (r.route_id.clone(), l)))
        .collect();
    let limits: BTreeMap<String, i64> = f
        .limits
        .iter()
        .map(|l| (l.signal.clone(), l.max_um))
        .collect();
    cablepath_signalflow::check(&devices, &links, &lengths, &limits)
        .into_iter()
        .map(|x| match x {
            Finding::OverLimit { cable_id, length_um, max_um } => issue(
                SeverityDto::Error,
                codes::SIGNAL_OVER_LIMIT,
                "cable",
                Some(&cable_id),
                format!("{cable_id} : {} d\u{e9}passe la limite du signal ({}).", metres(length_um), metres(max_um)),
                "Raccourcissez le parcours, changez de support de signal ou corrigez la limite.",
                fix::OPEN_ROUTE,
            ),
            Finding::Unmeasured { cable_id } => issue(
                SeverityDto::Info,
                codes::SIGNAL_UNMEASURED,
                "cable",
                Some(&cable_id),
                format!("{cable_id} : pas de longueur mesur\u{e9}e, limite du signal non v\u{e9}rifi\u{e9}e."),
                "Tracez ce c\u{e2}ble sur le plan.",
                fix::OPEN_TAKEOFF,
            ),
            Finding::NoLimit { cable_id, signal } => issue(
                SeverityDto::Info,
                codes::SIGNAL_NO_LIMIT,
                "cable",
                Some(&cable_id),
                format!("{cable_id} : aucune limite saisie pour le signal {signal}, rien n'est v\u{e9}rifi\u{e9}."),
                "Saisissez la limite de ce signal (fiche du fabricant).",
                fix::NONE,
            ),
            Finding::UnknownDevice { cable_id, device } => issue(
                SeverityDto::Error,
                codes::SIGNAL_DEVICE_UNKNOWN,
                "cable",
                Some(&cable_id),
                format!("{cable_id} : l'appareil {device} n'existe pas dans le flux de signal."),
                "Ajoutez l'appareil ou corrigez la liaison.",
                fix::NONE,
            ),
        })
        .collect()
}

/// Every issue of the project, errors first, then warnings, then
/// information; inside a severity, in the order checked (drawing, cables in
/// list order, pull sheet, files). One issue per code and object.
pub fn validate(st: &WorkspaceStateDto) -> Vec<ValidationIssueDto> {
    use SeverityDto::*;
    let mut out: Vec<ValidationIssueDto> = Vec::new();
    fn push(out: &mut Vec<ValidationIssueDto>, i: ValidationIssueDto) {
        if !out.iter().any(|o| o.id == i.id) {
            out.push(i);
        }
    }

    // Drawing and calibration.
    match &st.plan {
        None => push(
            &mut out,
            issue(
                Info,
                codes::DRAWING_MISSING,
                "drawing",
                None,
                "Aucun plan import\u{e9} : aucun parcours ne peut \u{ea}tre mesur\u{e9}.".into(),
                "Importez le plan DXF export\u{e9} d'AutoCAD LT (section Plans).",
                fix::OPEN_DRAWING,
            ),
        ),
        Some(p) => match p.plan.scale_kind.as_str() {
            "unknown" | "" => push(
                &mut out,
                issue(
                    Error,
                    codes::DRAWING_UNCALIBRATED,
                    "drawing",
                    Some(&p.plan.file_name),
                    format!(
                        "Plan {} non \u{e9}talonn\u{e9} : unit\u{e9}s inconnues, aucune longueur n'est calcul\u{e9}e.",
                        p.plan.file_name
                    ),
                    "Confirmez l'unit\u{e9} du dessin ou \u{e9}talonnez avec deux points de distance connue.",
                    fix::OPEN_DRAWING,
                ),
            ),
            "file_header" => push(
                &mut out,
                issue(
                    Info,
                    codes::SCALE_FROM_HEADER,
                    "drawing",
                    Some(&p.plan.file_name),
                    format!(
                        "\u{c9}chelle de {} lue dans l'en-t\u{ea}te du fichier ({}), ni confirm\u{e9}e ni \u{e9}talonn\u{e9}e.",
                        p.plan.file_name, p.plan.units_label
                    ),
                    "V\u{e9}rifiez une cote connue du plan (outil \u{c9}talonner) ou confirmez l'unit\u{e9}.",
                    fix::OPEN_DRAWING,
                ),
            ),
            _ => {}
        },
    }

    // Cables, in list order, from the core's own results.
    let routes = &st.cable_list.routes;
    let results = &st.cable_list.results;
    for (r, res) in routes.iter().zip(results) {
        let id = r.route_id.as_str();
        if !r.traced {
            if res
                .findings
                .iter()
                .any(|f| f.code == codes::ROUTE_NOT_RESTORED)
            {
                push(
                    &mut out,
                    issue(
                        Error,
                        codes::ROUTE_NOT_RESTORED,
                        "route",
                        Some(id),
                        format!(
                            "{id} : parcours enregistr\u{e9} mais non retrac\u{e9} sur le plan actuel ({})",
                            r.label
                        ),
                        "Retracez le c\u{e2}ble sur le plan, ou retirez le parcours enregistr\u{e9} (section Plans).",
                        fix::OPEN_DRAWING,
                    ),
                );
            }
            // Untraced sheet lines are reported by the reconciliation below.
            continue;
        }
        let no_type = r.cable_type.is_none();
        if no_type {
            push(
                &mut out,
                issue(
                    Warning,
                    codes::CABLE_TYPE_MISSING,
                    "route",
                    Some(id),
                    format!(
                        "{id} : aucun type de c\u{e2}ble attribu\u{e9}, longueur requise non calcul\u{e9}e."
                    ),
                    "Choisissez le type de c\u{e2}ble (d\u{e9}tails du parcours, ou Takeoff en lot).",
                    fix::OPEN_ROUTE,
                ),
            );
        }
        if r.from.is_none() || r.to.is_none() {
            let which = match (&r.from, &r.to) {
                (None, None) => "origine et destination",
                (None, _) => "origine (De)",
                _ => "destination (\u{c0})",
            };
            push(
                &mut out,
                issue(
                    Warning,
                    codes::ROUTE_ENDPOINT_MISSING,
                    "route",
                    Some(id),
                    format!("{id} : {which} sans rep\u{e8}re d'\u{e9}quipement."),
                    "Terminez le parcours sur un bloc \u{e9}quipement (TAG) ou liez-le \u{e0} sa ligne de feuille.",
                    fix::OPEN_ROUTE,
                ),
            );
        }
        for f in &res.findings {
            let c = f.code.as_str();
            let (sev, code, msg, action, fx) = if [
                dc::ROUTE_EMPTY,
                dc::SEGMENT_UNRESOLVED,
                dc::SEGMENT_DUPLICATE,
                dc::SEGMENT_ZERO_LENGTH,
                dc::NEGATIVE_LENGTH,
                dc::ROUTE_NO_LENGTH,
                dc::ARITHMETIC_OVERFLOW,
            ]
            .contains(&c)
            {
                (
                    Error,
                    codes::MEASUREMENT_INVALID,
                    format!("{id} : mesure invalide ({c}) : {}", f.message),
                    "Modifiez le parcours (points, \u{e9}chelle) jusqu'\u{e0} une mesure compl\u{e8}te.",
                    fix::OPEN_ROUTE,
                )
            } else if c == dc::STOCK_EXCEEDS_MAX {
                (
                    Error,
                    codes::LENGTH_INSUFFICIENT,
                    format!(
                        "{id} : aucune longueur standard n'atteint la longueur requise ({})",
                        f.message
                    ),
                    "Ajoutez une longueur plus grande au type (biblioth\u{e8}que ou inventaire), ou un raccord approuv\u{e9}.",
                    fix::OPEN_ROUTE,
                )
            } else if c == dc::STOCK_CATALOG_MISSING || c == dc::STOCK_CATALOG_INVALID {
                if no_type {
                    continue;
                }
                (
                    Error,
                    codes::STANDARD_LENGTHS_MISSING,
                    format!(
                        "{id} : type {} sans longueurs standard utilisables",
                        r.cable_type.as_deref().unwrap_or("")
                    ),
                    "Ajoutez des longueurs \u{e0} ce type (Biblioth\u{e8}que) ou appliquez l'inventaire (R\u{e9}glages).",
                    fix::OPEN_SETTINGS,
                )
            } else if c == dc::RULE_NOT_APPROVED || c == dc::SLACK_POLICY_INVALID {
                // One issue per rule, not per cable.
                push(
                    &mut out,
                    issue(
                        Warning,
                        codes::RULE_NOT_APPROVED,
                        "rule",
                        Some(&f.subject),
                        format!("R\u{e8}gle {} : {}", f.subject, f.message),
                        "Approuvez la r\u{e8}gle (nom et date) ou corrigez-la dans R\u{e9}glages.",
                        fix::OPEN_SETTINGS,
                    ),
                );
                continue;
            } else if c == dc::STOCK_JOINED {
                (
                    Info,
                    dc::STOCK_JOINED,
                    format!("{id} : {}", f.message),
                    "V\u{e9}rifiez que le raccord de longueurs est acceptable sur place.",
                    fix::OPEN_ROUTE,
                )
            } else if f.severity == Error {
                (
                    Error,
                    codes::CALCULATION,
                    format!("{id} : {c} : {}", f.message),
                    "Ouvrez le d\u{e9}tail du calcul du parcours.",
                    fix::OPEN_ROUTE,
                )
            } else {
                continue;
            };
            let mut i = issue(sev, code, "route", Some(id), msg, action, fx);
            // Same code twice on one route (two segments): one issue.
            i.id = format!("{code}:{id}");
            push(&mut out, i);
        }
    }

    // Pull sheet against routes.
    for f in &st.reconciliation {
        let line = f.cable_id.as_deref();
        let route = f.route_ids.first().map(String::as_str);
        // Already reported on the route itself (no type, no lengths).
        if f.code == "UNRESOLVED_ASSIGNMENT"
            && route.is_some_and(|r| {
                out.iter().any(|i| {
                    i.object_id.as_deref() == Some(r)
                        && (i.code == codes::CABLE_TYPE_MISSING
                            || i.code == codes::STANDARD_LENGTHS_MISSING)
                })
            })
        {
            continue;
        }
        let (sev, kind, obj, action, fx) = match f.code.as_str() {
            "SHEET_ITEM_NO_ROUTE" => (
                Warning,
                "sheet_line",
                line,
                "Tracez ce c\u{e2}ble sur le plan, ou liez-le \u{e0} un parcours existant.",
                fix::TRACE_LINE,
            ),
            "ROUTE_NO_SHEET_REF" => (
                Info,
                "route",
                route,
                "Liez le parcours \u{e0} sa ligne de feuille (d\u{e9}tails du parcours).",
                fix::OPEN_ROUTE,
            ),
            "MISSING_ENDPOINT" | "QUANTITY_UNREADABLE" => (
                Warning,
                "sheet_line",
                line,
                "Corrigez la valeur par une modification manuelle (Takeoff, ou revue de la feuille).",
                fix::OPEN_TAKEOFF,
            ),
            "DUPLICATE_RECORD" => (
                Warning,
                if line.is_some() {
                    "sheet_line"
                } else {
                    "route"
                },
                line.or(route),
                "V\u{e9}rifiez s'il s'agit d'un doublon ; retirez le lien ou le parcours en trop.",
                fix::OPEN_TAKEOFF,
            ),
            // Type and quantity mismatches, unresolved assignment.
            _ => (
                Warning,
                if route.is_some() {
                    "route"
                } else {
                    "sheet_line"
                },
                route.or(line),
                "Comparez la feuille et le parcours, puis corrigez l'un ou l'autre.",
                if route.is_some() {
                    fix::OPEN_ROUTE
                } else {
                    fix::OPEN_TAKEOFF
                },
            ),
        };
        let mut i = issue(sev, &f.code, kind, obj, f.message.clone(), action, fx);
        i.id = format!(
            "{}:{}:{}",
            f.code,
            line.unwrap_or(""),
            f.route_ids.join(",")
        );
        push(&mut out, i);
    }

    // Manual edits made against a sheet value that has changed since.
    for l in &st.sheet_lines {
        for e in &l.edits {
            if sheet_value(l, &e.field).is_some_and(|now| now != e.original) {
                let mut i = issue(
                    Warning,
                    codes::SHEET_EDIT_STALE,
                    "sheet_line",
                    Some(&l.cable_id),
                    format!(
                        "{} \u{b7} {} : modifi\u{e9} en \u{ab} {} \u{bb} quand la feuille disait \u{ab} {} \u{bb} ; elle dit maintenant \u{ab} {} \u{bb}.",
                        l.cable_id,
                        e.field,
                        e.value,
                        e.original,
                        sheet_value(l, &e.field).unwrap_or("")
                    ),
                    "Gardez la modification (modifiez-la \u{e0} nouveau) ou r\u{e9}tablissez la valeur de la feuille.",
                    fix::OPEN_TAKEOFF,
                );
                i.id = format!("{}:{}:{}", codes::SHEET_EDIT_STALE, l.cable_id, e.field);
                push(&mut out, i);
            }
        }
    }

    // Files and loading problems found while opening.
    for (n, text) in st.notices.iter().enumerate() {
        let missing = text.contains("non charg\u{e9}");
        let mut i = issue(
            if missing { Error } else { Warning },
            codes::PROJECT_FILE,
            "project",
            None,
            text.clone(),
            if missing {
                "Remettez l'original dans le dossier du projet, ou r\u{e9}importez-le."
            } else {
                "V\u{e9}rifiez le point signal\u{e9}."
            },
            fix::NONE,
        );
        i.id = format!("{}:{n}", codes::PROJECT_FILE);
        push(&mut out, i);
    }

    for i in signal_issues(st) {
        push(&mut out, i);
    }

    out.sort_by_key(|i| rank(i.severity));
    out
}

/// Mark the warnings a reviewer accepted. An acceptance applies only to a
/// warning whose id and message are unchanged since it was given; a changed
/// or new warning stays open. Errors and info are never marked.
pub fn apply_dispositions(
    issues: &mut [ValidationIssueDto],
    accepted: &[(String, String, cablepath_app_dto::ValidationDispositionDto)],
) {
    for i in issues.iter_mut() {
        i.disposition = (i.severity == SeverityDto::Warning)
            .then(|| {
                accepted
                    .iter()
                    .find(|(id, msg, _)| *id == i.id && *msg == i.message)
                    .map(|(_, _, d)| d.clone())
            })
            .flatten();
    }
}
