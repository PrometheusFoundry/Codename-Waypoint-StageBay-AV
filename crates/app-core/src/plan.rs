//! An open DXF drawing and the cable routes traced on it. Geometry and
//! lengths come from `cablepath-cad` and the engine; the shell only forwards
//! snap ids picked by the operator. Traced routes live in memory for now
//! (saving them in the project store is the next M2.3 slice).

use crate::{AppError, ProjectSource, RouteSummary, SlackSettings, calculate_traced};
use cablepath_app_dto::{CalculationResultDto, PlanStateDto, TracedPathDto};
use cablepath_app_dto::{SlackPolicyDto, SlackPolicyInputDto};
use cablepath_cad::{Plan, TracedRoute};
use cablepath_domain::{CalculationResult, StockCatalog};
use cablepath_inventory::Inventory;
use std::path::Path;

/// Layers whose lines are cable trays until per-project layer mapping
/// exists (M2.5).
pub const DEFAULT_ROUTE_LAYERS: &[&str] = &["AV-TRAY"];
/// Largest DXF read into memory (the file is parsed whole).
pub const MAX_DXF_BYTES: u64 = 256 * 1024 * 1024;

const DEMO_NAME: &str = "synthetic-venue-mm-r2018.dxf";
const DEMO_DXF: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

pub struct PlanSession {
    plan: Plan,
    synthetic: bool,
    route_layers: Vec<String>,
    catalog: StockCatalog,
    traced: Vec<TracedRoute>,
    /// Cable family of each traced route (same order as `traced`); `None`
    /// uses the default catalog.
    cable_types: Vec<Option<String>>,
    /// The applied stock inventory, when there is one.
    inventory: Option<Inventory>,
    /// Percentage slack per cable type (ADR-0003).
    slack: SlackSettings,
}

fn plan_error(e: impl std::fmt::Display) -> AppError {
    AppError::Plan(e.to_string())
}

impl PlanSession {
    fn new(plan: Plan, synthetic: bool) -> Self {
        PlanSession {
            plan,
            synthetic,
            route_layers: DEFAULT_ROUTE_LAYERS.iter().map(|s| s.to_string()).collect(),
            catalog: crate::standard_catalog(),
            traced: Vec::new(),
            cable_types: Vec::new(),
            inventory: None,
            slack: SlackSettings::new(),
        }
    }

    /// The SYNTHETIC venue drawing built into the app.
    pub fn demo() -> Result<Self, AppError> {
        let plan = cablepath_cad::parse_dxf(DEMO_DXF, DEMO_NAME).map_err(plan_error)?;
        Ok(Self::new(plan, true))
    }

    /// Read a DXF exported from AutoCAD. The file is only read, never
    /// changed or copied; it must be an absolute path to a `.dxf` file.
    pub fn open_dxf(path: &Path) -> Result<Self, AppError> {
        let shown = path.display().to_string();
        let is_dxf = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dxf"));
        if !path.is_absolute() || !is_dxf {
            return Err(AppError::Plan(format!(
                "chemin refusé : indiquez le chemin absolu d'un fichier .dxf ({shown})"
            )));
        }
        let meta = std::fs::metadata(path)
            .map_err(|e| AppError::Plan(format!("fichier introuvable : {shown} (détail : {e})")))?;
        if !meta.is_file() {
            return Err(AppError::Plan(format!("ce n'est pas un fichier : {shown}")));
        }
        if meta.len() > MAX_DXF_BYTES {
            return Err(AppError::Plan(format!(
                "fichier trop volumineux ({} Mo, limite {} Mo) : {shown}",
                meta.len() / (1024 * 1024),
                MAX_DXF_BYTES / (1024 * 1024)
            )));
        }
        let bytes = std::fs::read(path)
            .map_err(|e| AppError::Plan(format!("lecture impossible : {shown} (détail : {e})")))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(shown);
        let plan = cablepath_cad::parse_dxf(&bytes, &name).map_err(plan_error)?;
        Ok(Self::new(plan, false))
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn traced(&self) -> &[TracedRoute] {
        &self.traced
    }

    /// Use `inventory` (or none) for the cable families of this drawing. A
    /// route whose family is not in it is then calculated without a catalog
    /// and stays unresolved (`STOCK_CATALOG_MISSING`); it is never moved to
    /// another catalog silently.
    pub fn set_inventory(&mut self, inventory: Option<Inventory>) {
        self.inventory = inventory;
    }

    /// Set (or clear, with `None`) the cable family of a traced route. The
    /// family must be in the applied inventory.
    pub fn set_route_cable_type(
        &mut self,
        route_id: &str,
        family: Option<&str>,
    ) -> Result<(), AppError> {
        let i = self
            .traced
            .iter()
            .position(|t| t.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))?;
        if let Some(f) = family {
            let known = self
                .inventory
                .as_ref()
                .is_some_and(|inv| inv.family(f).is_some());
            if !known {
                return Err(AppError::Inventory(format!(
                    "type de câble inconnu : {f} (appliquez d'abord un inventaire qui le contient)"
                )));
            }
        }
        self.cable_types[i] = family.map(str::to_string);
        Ok(())
    }

    /// The catalog route `i` is calculated with: the default one, or its
    /// family's catalog from the inventory (`None` if that family is gone).
    fn catalog_for(&self, i: usize) -> Option<StockCatalog> {
        match &self.cable_types[i] {
            None => Some(self.catalog.clone()),
            Some(f) => self.inventory.as_ref().and_then(|inv| inv.catalog(f)),
        }
    }

    /// Set a slack policy (default with `family: None`).
    pub fn set_slack(&mut self, input: &SlackPolicyInputDto) -> Result<SlackPolicyDto, AppError> {
        self.slack.set(input)
    }

    pub fn remove_slack(&mut self, family: Option<&str>) {
        self.slack.remove(family);
    }

    pub fn slack_policies(&self) -> Vec<SlackPolicyDto> {
        self.slack.list()
    }

    pub fn slack_settings(&self) -> &SlackSettings {
        &self.slack
    }

    /// Replace the slack settings (when a project is opened).
    pub fn set_slack_settings(&mut self, slack: SlackSettings) {
        self.slack = slack;
    }

    fn calculate_index(&self, i: usize) -> CalculationResult {
        calculate_traced(
            &self.traced[i].route,
            self.slack.for_family(self.cable_types[i].as_deref()),
            self.catalog_for(i).as_ref(),
        )
    }

    /// Trace the next route (`C-001`, `C-002`, ...) through the picked snap
    /// ids. On error nothing is added.
    pub fn trace(&mut self, picks: &[String]) -> Result<(), AppError> {
        let id = format!("C-{:03}", self.traced.len() + 1);
        let layers: Vec<&str> = self.route_layers.iter().map(String::as_str).collect();
        let route =
            cablepath_cad::trace_route(&self.plan, &id, picks, &layers).map_err(plan_error)?;
        self.traced.push(route);
        self.cable_types.push(None);
        Ok(())
    }

    /// Remove the last traced route, if any.
    pub fn undo_last(&mut self) {
        self.traced.pop();
        self.cable_types.pop();
    }

    /// Everything the plan view shows, with the engine's results and totals.
    pub fn state(&self) -> Result<PlanStateDto, AppError> {
        Ok(PlanStateDto {
            plan: cablepath_cad::plan_dto(&self.plan),
            synthetic: self.synthetic,
            route_layers: self.route_layers.clone(),
            traced: self
                .traced
                .iter()
                .map(|t| TracedPathDto {
                    route_id: t.route.id.clone(),
                    points: t.polyline.iter().map(|p| [p.x, p.y]).collect(),
                })
                .collect(),
            snapshot: crate::snapshot(self)?,
        })
    }
}

impl ProjectSource for PlanSession {
    fn list_routes(&self) -> Vec<RouteSummary> {
        self.traced
            .iter()
            .zip(&self.cable_types)
            .map(|(t, cable_type)| RouteSummary {
                route_id: t.route.id.clone(),
                label: if self.synthetic {
                    format!("SYNTHETIC: {}", t.label)
                } else {
                    t.label.clone()
                },
                synthetic: self.synthetic,
                from: t.from_tag.clone(),
                to: t.to_tag.clone(),
                cable_type: cable_type.clone(),
                connector: cable_type.as_ref().and_then(|f| {
                    self.inventory
                        .as_ref()
                        .and_then(|inv| inv.family(f))
                        .map(|f| f.connector.to_string())
                }),
            })
            .collect()
    }

    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError> {
        let i = self
            .traced
            .iter()
            .position(|t| t.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))?;
        Ok(CalculationResultDto::from(&self.calculate_index(i)))
    }

    fn calculate_all(&self) -> Vec<CalculationResult> {
        (0..self.traced.len())
            .map(|i| self.calculate_index(i))
            .collect()
    }
}
