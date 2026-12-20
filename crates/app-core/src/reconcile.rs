//! Pull sheet reconciliation (spec §9): what the sheet says against what is
//! traced. Pure and read-only: it reports, it never changes a route, a
//! link or a cable type. Every finding names the sheet item and/or route.
//!
//! Links are explicit (spec §9): one sheet item may have several routes and
//! one route may serve several items. A route traced from a sheet line is
//! linked to it; others are linked by the operator. A link whose item left
//! the sheet is kept (a sheet update never removes an assignment) and
//! reported here.

use cablepath_app_dto::ReconFindingDto;
use cablepath_project_store::{PlannedRecord, SheetLinkRecord};

/// Version of the checks below (recorded with the findings).
pub const RECONCILE_RULES_VERSION: &str = "PS-RECON-2026-11-25b";

/// A route as reconciliation sees it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteFacts {
    pub route_id: String,
    /// Traced on the drawing now (else saved but not restored).
    pub traced: bool,
    /// The route's assigned cable type.
    pub cable_type: Option<String>,
    /// The calculation found no stock catalog for it.
    pub catalog_missing: bool,
}

/// Which routes each sheet item refers to.
pub struct Links<'a> {
    routes: &'a [RouteFacts],
    links: &'a [SheetLinkRecord],
}

impl<'a> Links<'a> {
    pub fn new(routes: &'a [RouteFacts], links: &'a [SheetLinkRecord]) -> Self {
        Links { routes, links }
    }

    fn linked(&self, cable_id: &str, route_id: &str) -> bool {
        self.links
            .iter()
            .any(|l| l.cable_id == cable_id && l.route_id == route_id)
    }

    /// Routes of sheet item `cable_id`, in route order.
    pub fn routes_of(&self, cable_id: &str) -> Vec<&'a RouteFacts> {
        self.routes
            .iter()
            .filter(|r| self.linked(cable_id, &r.route_id))
            .collect()
    }

    /// Sheet items a route serves, in sheet order.
    pub fn items_of<'p>(&self, route_id: &str, planned: &'p [PlannedRecord]) -> Vec<&'p str> {
        planned
            .iter()
            .filter(|p| self.linked(&p.cable_id, route_id))
            .map(|p| p.cable_id.as_str())
            .collect()
    }

    /// Items a route is linked to that are no longer on the sheet.
    pub fn stale_items(&self, route_id: &str, planned: &[PlannedRecord]) -> Vec<&'a str> {
        self.links
            .iter()
            .filter(|l| l.route_id == route_id)
            .filter(|l| !planned.iter().any(|p| p.cable_id == l.cable_id))
            .map(|l| l.cable_id.as_str())
            .collect()
    }
}

fn finding(code: &str, cable_id: &str, route_ids: &[&str], message: String) -> ReconFindingDto {
    ReconFindingDto {
        code: code.to_string(),
        cable_id: (!cable_id.is_empty()).then(|| cable_id.to_string()),
        route_ids: route_ids.iter().map(|r| r.to_string()).collect(),
        message,
    }
}

fn key(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Every reconciliation finding, sheet order first, then routes.
/// `sheet_applied`: without a sheet, routes are not "without reference".
pub fn reconcile(
    planned: &[PlannedRecord],
    routes: &[RouteFacts],
    links: &[SheetLinkRecord],
    sheet_applied: bool,
) -> Vec<ReconFindingDto> {
    let links = Links::new(routes, links);
    let mut out = Vec::new();
    for (i, p) in planned.iter().enumerate() {
        let id = p.cable_id.as_str();
        let linked = links.routes_of(id);
        let ids: Vec<&str> = linked.iter().map(|r| r.route_id.as_str()).collect();
        if p.from.trim().is_empty() || p.to.trim().is_empty() {
            let which = match (p.from.trim().is_empty(), p.to.trim().is_empty()) {
                (true, true) => "origine et destination manquantes",
                (true, false) => "origine manquante",
                _ => "destination manquante",
            };
            out.push(finding(
                "MISSING_ENDPOINT",
                id,
                &ids,
                format!("{id} : {which} sur la feuille (ligne {})", p.sheet_row),
            ));
        }
        if !p.from.trim().is_empty()
            && !p.to.trim().is_empty()
            && let Some(first) = planned[..i].iter().find(|q| {
                key(&q.from) == key(&p.from)
                    && key(&q.to) == key(&p.to)
                    && key(&q.cable_type) == key(&p.cable_type)
                    && key(&q.description) == key(&p.description)
            })
        {
            out.push(finding(
                "DUPLICATE_RECORD",
                id,
                &ids,
                format!(
                    "{id} : même origine, destination, type et description que {} (doublon possible)",
                    first.cable_id
                ),
            ));
        }
        if linked.is_empty() {
            out.push(finding(
                "SHEET_ITEM_NO_ROUTE",
                id,
                &[],
                format!("{id} : ligne de la feuille sans parcours tracé"),
            ));
        }
        let q = p.quantity_raw.trim();
        if !q.is_empty() {
            match q.parse::<u32>() {
                Err(_) => out.push(finding(
                    "QUANTITY_UNREADABLE",
                    id,
                    &ids,
                    format!(
                        "{id} : quantité « {q} » illisible sur la feuille (nombre entier attendu)"
                    ),
                )),
                Ok(n) if !linked.is_empty() && n as usize != linked.len() => out.push(finding(
                    "QUANTITY_MISMATCH",
                    id,
                    &ids,
                    format!(
                        "{id} : quantité {n} sur la feuille, {} parcours lié(s)",
                        linked.len()
                    ),
                )),
                Ok(_) => {}
            }
        }
        let sheet_type = p.cable_type.trim();
        if !sheet_type.is_empty() {
            for r in linked.iter().filter(|r| r.traced) {
                if let Some(t) = &r.cable_type
                    && !crate::library::names_match(t, sheet_type)
                {
                    out.push(finding(
                        "CABLE_TYPE_MISMATCH",
                        id,
                        &[&r.route_id],
                        format!(
                            "{} : type « {sheet_type} » sur la feuille, « {t} » sur le parcours",
                            r.route_id
                        ),
                    ));
                }
            }
        }
    }
    for r in routes {
        let items = links.items_of(&r.route_id, planned);
        if sheet_applied && items.is_empty() {
            let stale = links.stale_items(&r.route_id, planned);
            let why = if stale.is_empty() {
                String::new()
            } else {
                format!(" (lié à {}, absent de la feuille)", stale.join(", "))
            };
            out.push(finding(
                "ROUTE_NO_SHEET_REF",
                "",
                &[&r.route_id],
                format!(
                    "{} : parcours sans ligne dans la feuille de tirage{why}",
                    r.route_id
                ),
            ));
        }
        if r.traced && (r.cable_type.is_none() || r.catalog_missing) {
            let why = match &r.cable_type {
                None => "aucun type de câble choisi".to_string(),
                Some(t) => {
                    format!("type « {t} » sans longueurs standard (bibliothèque ou inventaire)")
                }
            };
            let item = items.first().copied().unwrap_or("");
            out.push(finding(
                "UNRESOLVED_ASSIGNMENT",
                item,
                &[&r.route_id],
                format!("{} : {why}", r.route_id),
            ));
        }
    }
    out
}
