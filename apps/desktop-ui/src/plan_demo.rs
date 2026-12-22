//! Browser demo only: the SYNTHETIC venue drawing is read and traced in the
//! page by the same core crates the desktop backend uses (`cablepath-cad`
//! for geometry, the engine for lengths and totals). The UI code adds nothing.
//! The Tauri build gets these through backend commands instead.

use crate::components::{Loaded, RouteEntry};
use cablepath_app_dto::{CalculationResultDto, PlanDto, TracedPathDto};
use cablepath_cad::{Plan, TracedRoute};
use cablepath_domain as d;
use cablepath_inventory::Inventory;

pub const VENUE_NAME: &str = "synthetic-venue-mm-r2018.dxf";
/// Layers whose lines are cable trays in the demo drawing (a per-project
/// layer mapping replaces this later, M2.5).
pub const ROUTE_LAYERS: &[&str] = &["AV-TRAY"];
const VENUE: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

pub fn venue_plan() -> Result<Plan, String> {
    cablepath_cad::parse_dxf(VENUE, VENUE_NAME).map_err(|e| e.to_string())
}

pub fn plan_dto(plan: &Plan) -> PlanDto {
    cablepath_cad::plan_dto(plan)
}

/// SYNTHETIC stock catalog for traced demo routes (same as the sample).
fn demo_catalog() -> d::StockCatalog {
    d::StockCatalog {
        revision: "CAT-2026-01".into(),
        lengths: [10, 15, 20, 25, 30, 50]
            .iter()
            .map(|m| d::Length::from_um(m * 1_000_000))
            .collect(),
    }
}

/// Trace the next route (`C-001`, `C-002`, ...) from the picked snap ids.
pub fn trace_next(
    plan: &Plan,
    done: &[TracedRoute],
    picks: &[String],
) -> Result<TracedRoute, String> {
    let id = format!("C-{:03}", done.len() + 1);
    cablepath_cad::trace_route(plan, &id, picks, ROUTE_LAYERS).map_err(|e| e.to_string())
}

/// The embedded SYNTHETIC stock inventory (invented ids and names).
pub const DEMO_INVENTORY: &[u8] =
    include_bytes!("../../../crates/inventory/tests/fixtures/synthetic-inventory.csv");

/// Cable family chosen per route id (the demo has no session in a backend).
pub type CableTypes = std::collections::BTreeMap<String, String>;

/// The traced routes calculated by the engine, with the engine's totals.
/// A route with a cable type uses that family's catalog from the applied
/// inventory (none if the family is gone: the core reports it unresolved);
/// the others use the default catalog.
pub fn loaded(traced: &[TracedRoute], inventory: Option<&Inventory>, types: &CableTypes) -> Loaded {
    let default = demo_catalog();
    let results: Vec<d::CalculationResult> = traced
        .iter()
        .map(|t| {
            let catalog = match types.get(&t.route.id) {
                None => Some(default.clone()),
                Some(f) => inventory.and_then(|i| i.catalog(f)),
            };
            d::calculate(&d::CalculationInput {
                route: &t.route,
                rules: &[],
                slack: None,
                catalog: catalog.as_ref(),
                policy: d::SelectionPolicy::SmallestAtLeastRequired,
            })
        })
        .collect();
    let entries = traced
        .iter()
        .zip(&results)
        .map(|(t, r)| {
            let cable_type = types.get(&t.route.id).cloned();
            let connector = cable_type
                .as_deref()
                .and_then(|f| inventory.and_then(|i| i.family(f)))
                .map(|f| f.connector.to_string());
            RouteEntry {
                route_id: t.route.id.clone(),
                label: format!("SYNTHETIC: {}", t.label),
                from: t.from_tag.clone(),
                to: t.to_tag.clone(),
                cable_type,
                connector,
                notes: String::new(),
                traced: true,
                sheet_length: None,
                drawing: None,
                result: CalculationResultDto::from(r),
            }
        })
        .collect();
    Loaded {
        entries,
        synthetic: true,
        summary: (&d::summarize(&results)).into(),
    }
}

pub fn traced_paths(traced: &[TracedRoute]) -> Vec<TracedPathDto> {
    traced
        .iter()
        .map(|t| TracedPathDto {
            route_id: t.route.id.clone(),
            points: t.polyline.iter().map(|p| [p.x, p.y]).collect(),
            picks: Vec::new(),
        })
        .collect()
}
