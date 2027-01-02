//! An open DXF drawing and the cable routes traced on it. Geometry and
//! lengths come from `cablepath-cad` and the engine; the shell only forwards
//! snap ids picked by the operator. A project workspace saves the picks,
//! cable types and notes, and re-traces them on open (`crate::workspace`).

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
    /// Snap ids picked for each traced route (same order as `traced`).
    picks: Vec<Vec<String>>,
    /// Operator's note on each cable line (same order as `traced`).
    notes: Vec<String>,
    /// Department of each traced route (same order as `traced`), by
    /// `cable_departments.key`; `None` while unassigned (ADR-0012).
    departments: Vec<Option<String>>,
    /// Route type per route (ADR-0022); `None` = not set.
    route_types: Vec<Option<String>>,
    /// Section per route (migration 54); `None` = no section.
    sections: Vec<Option<String>>,
    /// The applied stock inventory, when there is one.
    inventory: Option<Inventory>,
    /// Percentage slack per cable type (ADR-0003).
    slack: SlackSettings,
    /// Shared runs of the project (a copy kept by the workspace in sync):
    /// a `s:<run id>` pick expands to the run's picks before tracing.
    runs: Vec<cablepath_project_store::SharedRunRecord>,
    /// The project's cable library (a copy kept in sync by the workspace).
    library: Vec<cablepath_project_store::CableTypeRecord>,
}

fn plan_error(e: impl std::fmt::Display) -> AppError {
    AppError::Plan(e.to_string())
}

/// An operator's note as saved: trimmed, at most 500 characters.
pub(crate) fn clean_notes(notes: &str) -> Result<String, AppError> {
    let notes = notes.trim();
    if notes.chars().count() > 500 {
        return Err(AppError::Plan(
            "note trop longue (500 caractères au plus)".to_string(),
        ));
    }
    Ok(notes.to_string())
}

/// The canonical name of a cable type that can be assigned (`None` clears).
pub(crate) fn assignable_type(
    library: &[cablepath_project_store::CableTypeRecord],
    inventory: Option<&Inventory>,
    family: Option<&str>,
) -> Result<Option<String>, AppError> {
    family
        .map(|f| {
            crate::library::assignable(library, inventory, f).ok_or_else(|| {
                AppError::Inventory(format!(
                    "type de câble inconnu ou archivé : {f} (bibliothèque de câbles ou inventaire appliqué)"
                ))
            })
        })
        .transpose()
}

impl PlanSession {
    /// A session on an already parsed drawing (from a registered source).
    pub fn from_plan(plan: Plan, synthetic: bool) -> Self {
        Self::new(plan, synthetic)
    }

    fn new(plan: Plan, synthetic: bool) -> Self {
        PlanSession {
            plan,
            synthetic,
            route_layers: DEFAULT_ROUTE_LAYERS.iter().map(|s| s.to_string()).collect(),
            catalog: crate::standard_catalog(),
            traced: Vec::new(),
            cable_types: Vec::new(),
            picks: Vec::new(),
            notes: Vec::new(),
            departments: Vec::new(),
            route_types: Vec::new(),
            sections: Vec::new(),
            inventory: None,
            slack: SlackSettings::new(),
            runs: Vec::new(),
            library: Vec::new(),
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
        let is_drawing = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("dxf") || e.eq_ignore_ascii_case("dwg"));
        if !path.is_absolute() || !is_drawing {
            return Err(AppError::Plan(format!(
                "chemin refusé : indiquez le chemin absolu d'un fichier .dxf ou .dwg ({shown})"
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
        let bytes = crate::read_capped(path, MAX_DXF_BYTES)
            .map_err(|e| AppError::Plan(format!("lecture impossible : {shown} (détail : {e})")))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or(shown);
        crate::memory::ensure_room_for_drawing(&bytes)?;
        let _job = crate::diag::Activity::begin(
            "open_dxf",
            &format!("{name}, {} Mo", bytes.len() / (1024 * 1024)),
        );
        let plan = cablepath_cad::parse_drawing(&bytes, &name).map_err(plan_error)?;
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

    /// Use the project's cable library (types and their standard lengths).
    pub fn set_library(&mut self, library: Vec<cablepath_project_store::CableTypeRecord>) {
        self.library = library;
    }

    /// Set (or clear, with `None`) the cable type of a traced route: an
    /// active library type, or an inventory family. The route stores the
    /// canonical name.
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
        let name = assignable_type(&self.library, self.inventory.as_ref(), family)?;
        self.cable_types[i] = name;
        Ok(())
    }

    /// Set (or clear) the cable type of several traced routes at once. Every
    /// id and the type are checked first: on any refusal nothing changes.
    pub fn set_cable_type_many(
        &mut self,
        route_ids: &[String],
        family: Option<&str>,
    ) -> Result<(), AppError> {
        let mut at = Vec::with_capacity(route_ids.len());
        for id in route_ids {
            let i = self
                .traced
                .iter()
                .position(|t| &t.route.id == id)
                .ok_or_else(|| AppError::UnknownRoute(id.clone()))?;
            at.push(i);
        }
        let name = assignable_type(&self.library, self.inventory.as_ref(), family)?;
        for i in at {
            self.cable_types[i] = name.clone();
        }
        Ok(())
    }

    /// Rename a cable type on every route that uses it (library rename).
    pub fn rename_cable_type(&mut self, old: &str, new: &str) {
        for t in self.cable_types.iter_mut().flatten() {
            if crate::library::names_match(t, old) {
                *t = new.to_string();
            }
        }
    }

    /// Cable type of each traced route (same order as the routes).
    pub fn cable_types(&self) -> &[Option<String>] {
        &self.cable_types
    }

    /// The catalog route `i` is calculated with: the default one, or its
    /// family's catalog from the inventory (`None` if that family is gone).
    fn catalog_for(&self, i: usize) -> Option<StockCatalog> {
        match &self.cable_types[i] {
            // The built-in catalog is SYNTHETIC: only the demo drawing uses
            // it. On a real drawing a cable with no type has no stock
            // catalog and stays unresolved (STOCK_CATALOG_MISSING) until the
            // operator picks its type; no stock length is ever invented.
            None if self.synthetic => Some(self.catalog.clone()),
            None => None,
            Some(f) => crate::library::catalog(&self.library, self.inventory.as_ref(), f),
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
            self.slack.rise_rule().as_ref(),
            self.slack.for_family(self.cable_types[i].as_deref()),
            self.catalog_for(i).as_ref(),
        )
    }

    /// Trace the next route (`C-001`, `C-002`, ...) through the picked snap
    /// ids. On error nothing is added.
    pub fn trace(&mut self, picks: &[String]) -> Result<(), AppError> {
        let id = self.next_route_id(&[]);
        self.trace_as(&id, picks)
    }

    /// The next free `C-nnn` id, above every traced id and every id in
    /// `reserved` (routes that could not be restored keep theirs).
    pub fn next_route_id(&self, reserved: &[String]) -> String {
        let n = self
            .traced
            .iter()
            .map(|t| t.route.id.as_str())
            .chain(reserved.iter().map(String::as_str))
            .filter_map(|id| id.strip_prefix("C-")?.parse::<u32>().ok())
            .max()
            .unwrap_or(0);
        format!("C-{:03}", n + 1)
    }

    /// Trace a route with a given id through the picked snap ids. On error
    /// nothing is added.
    pub fn trace_as(&mut self, id: &str, picks: &[String]) -> Result<(), AppError> {
        if self.traced.iter().any(|t| t.route.id == id) {
            return Err(AppError::Plan(format!("le câble {id} existe déjà")));
        }
        let route = self.trace_expanded(id, picks, &self.runs)?;
        self.traced.push(route);
        self.cable_types.push(None);
        self.picks.push(picks.to_vec());
        self.notes.push(String::new());
        self.departments.push(None);
        self.route_types.push(None);
        self.sections.push(None);
        Ok(())
    }

    /// Re-trace an existing route through new picks, in place: the route
    /// keeps its id, position in the list, cable type and notes, and is
    /// re-measured from the new picks. On error the route is unchanged.
    pub fn retrace(&mut self, route_id: &str, picks: &[String]) -> Result<(), AppError> {
        let i = self.index(route_id)?;
        let route = self.trace_expanded(route_id, picks, &self.runs)?;
        self.traced[i] = route;
        self.picks[i] = picks.to_vec();
        Ok(())
    }

    /// Trace `picks` after expanding shared-run picks with `runs`.
    fn trace_expanded(
        &self,
        id: &str,
        picks: &[String],
        runs: &[cablepath_project_store::SharedRunRecord],
    ) -> Result<TracedRoute, AppError> {
        let expanded = cablepath_app_dto::picks::expand_runs(picks, |r| {
            runs.iter()
                .find(|x| x.run_id == r)
                .map(|x| x.picks.as_slice())
        })
        .map_err(|p| AppError::Plan(format!("parcours commun inconnu : {p}")))?;
        let layers: Vec<&str> = self.route_layers.iter().map(String::as_str).collect();
        cablepath_cad::trace_route(&self.plan, id, &expanded, &layers).map_err(plan_error)
    }

    /// The shared runs this session traces with.
    pub fn runs(&self) -> &[cablepath_project_store::SharedRunRecord] {
        &self.runs
    }

    /// Set the shared runs before any route is traced (opening a project).
    pub fn set_runs(&mut self, runs: Vec<cablepath_project_store::SharedRunRecord>) {
        self.runs = runs;
    }

    /// Replace the shared runs and re-trace every route that uses one. All
    /// or nothing: if a run does not trace on this drawing, or a route
    /// using it no longer traces, nothing changes and the error names it.
    pub fn replace_runs(
        &mut self,
        runs: Vec<cablepath_project_store::SharedRunRecord>,
    ) -> Result<(), AppError> {
        for r in &runs {
            if r.picks
                .iter()
                .any(|p| p.starts_with(cablepath_app_dto::picks::RUN_PREFIX))
            {
                return Err(AppError::Plan(format!(
                    "le parcours commun {} ne peut pas contenir un autre parcours commun",
                    r.run_id
                )));
            }
            self.trace_expanded(&r.run_id, &r.picks, &runs)
                .map_err(|e| AppError::Plan(format!("parcours commun {} : {e}", r.run_id)))?;
        }
        let mut retraced = Vec::new();
        for (i, picks) in self.picks.iter().enumerate() {
            if cablepath_app_dto::picks::runs_used(picks).is_empty() {
                continue;
            }
            let id = &self.traced[i].route.id;
            let t = self
                .trace_expanded(id, picks, &runs)
                .map_err(|e| AppError::Plan(format!("câble {id} : {e}")))?;
            retraced.push((i, t));
        }
        for (i, t) in retraced {
            self.traced[i] = t;
        }
        self.runs = runs;
        Ok(())
    }

    /// Traced routes that use shared run `run_id`.
    pub fn routes_using(&self, run_id: &str) -> Vec<String> {
        self.picks
            .iter()
            .zip(&self.traced)
            .filter(|(p, _)| {
                cablepath_app_dto::picks::runs_used(p)
                    .iter()
                    .any(|r| r == run_id)
            })
            .map(|(_, t)| t.route.id.clone())
            .collect()
    }

    /// Replace each use of `run_id` in the routes' picks by the run's own
    /// picks (the geometry and lengths are unchanged).
    pub fn inline_run(&mut self, run_id: &str) {
        let Some(run) = self.runs.iter().find(|r| r.run_id == run_id).cloned() else {
            return;
        };
        for picks in &mut self.picks {
            let mut out = Vec::with_capacity(picks.len());
            for p in picks.drain(..) {
                match cablepath_app_dto::picks::parse_run_pick(&p) {
                    Some((id, rev)) if id == run_id => {
                        if rev {
                            out.extend(run.picks.iter().rev().cloned());
                        } else {
                            out.extend(run.picks.iter().cloned());
                        }
                    }
                    _ => out.push(p),
                }
            }
            *picks = out;
        }
    }

    /// The picks saved for a traced route.
    pub fn route_picks(&self, route_id: &str) -> Result<&[String], AppError> {
        Ok(&self.picks[self.index(route_id)?])
    }

    /// Each shared run for the plan view: points to draw, measured length
    /// (`None` while any leg is unresolved) and the cables that use it.
    pub fn shared_run_dtos(&self) -> Vec<cablepath_app_dto::SharedRunDto> {
        self.runs
            .iter()
            .map(|r| {
                let traced = self.trace_expanded(&r.run_id, &r.picks, &self.runs).ok();
                let measured_um = traced.as_ref().and_then(|t| {
                    t.route
                        .segments
                        .iter()
                        .try_fold(0_i64, |acc, s| match &s.status {
                            cablepath_domain::SegmentStatus::Measured(l) => acc
                                .checked_add(l.um())
                                .filter(|v| *v <= cablepath_domain::MAX_EXACT_UM),
                            cablepath_domain::SegmentStatus::Unresolved { .. } => None,
                        })
                });
                cablepath_app_dto::SharedRunDto {
                    run_id: r.run_id.clone(),
                    name: r.name.clone(),
                    picks: r.picks.clone(),
                    points: traced
                        .map(|t| t.polyline.iter().map(|p| [p.x, p.y]).collect())
                        .unwrap_or_default(),
                    measured_um,
                    used_by: self.routes_using(&r.run_id),
                }
            })
            .collect()
    }

    /// Remove the last traced route, if any.
    pub fn undo_last(&mut self) {
        self.traced.pop();
        self.cable_types.pop();
        self.picks.pop();
        self.notes.pop();
        self.departments.pop();
        self.route_types.pop();
        self.sections.pop();
    }

    /// Remove one traced route by id.
    pub fn remove_route(&mut self, route_id: &str) -> Result<(), AppError> {
        let i = self.index(route_id)?;
        self.traced.remove(i);
        self.cable_types.remove(i);
        self.picks.remove(i);
        self.notes.remove(i);
        self.departments.remove(i);
        self.route_types.remove(i);
        self.sections.remove(i);
        Ok(())
    }

    pub(crate) fn has_route(&self, route_id: &str) -> bool {
        self.traced.iter().any(|t| t.route.id == route_id)
    }

    fn index(&self, route_id: &str) -> Result<usize, AppError> {
        self.traced
            .iter()
            .position(|t| t.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))
    }

    /// Set the operator's note on a cable line (trimmed; at most 500 chars).
    pub fn set_route_notes(&mut self, route_id: &str, notes: &str) -> Result<(), AppError> {
        let i = self.index(route_id)?;
        self.notes[i] = clean_notes(notes)?;
        Ok(())
    }

    /// Put the listed routes in a department (`None` clears it). The key is
    /// checked by the workspace, which knows the department list.
    pub(crate) fn set_departments(
        &mut self,
        route_ids: &[String],
        key: Option<&str>,
    ) -> Result<(), AppError> {
        let idx = route_ids
            .iter()
            .map(|id| self.index(id))
            .collect::<Result<Vec<_>, _>>()?;
        for i in idx {
            if self.departments[i].as_deref() != key {
                // A section belongs to one department.
                self.sections[i] = None;
            }
            self.departments[i] = key.map(str::to_string);
        }
        Ok(())
    }

    /// The stored name for a cable type (library or inventory family), or an
    /// error when it is unknown or archived. Used to refuse before tracing.
    pub(crate) fn check_cable_type(&self, family: &str) -> Result<Option<String>, AppError> {
        assignable_type(&self.library, self.inventory.as_ref(), Some(family))
    }

    /// Set the route type of the listed routes (`None` = not set). The value
    /// is checked by the workspace.
    pub(crate) fn set_route_types(
        &mut self,
        route_ids: &[String],
        value: Option<&str>,
    ) -> Result<(), AppError> {
        let idx = route_ids
            .iter()
            .map(|id| self.index(id))
            .collect::<Result<Vec<_>, _>>()?;
        for i in idx {
            self.route_types[i] = value.map(str::to_string);
        }
        Ok(())
    }

    /// Set the section of the listed routes (`None` = no section). The
    /// workspace checks that the section belongs to each route's department.
    pub(crate) fn set_sections(
        &mut self,
        route_ids: &[String],
        value: Option<&str>,
    ) -> Result<(), AppError> {
        let idx = route_ids
            .iter()
            .map(|id| self.index(id))
            .collect::<Result<Vec<_>, _>>()?;
        for i in idx {
            self.sections[i] = value.map(str::to_string);
        }
        Ok(())
    }

    /// The id of the route traced last.
    pub(crate) fn last_route_id(&self) -> Option<String> {
        self.traced.last().map(|t| t.route.id.clone())
    }

    /// The department of a traced route, if it has one.
    pub(crate) fn department_of(&self, route_id: &str) -> Result<Option<String>, AppError> {
        Ok(self.departments[self.index(route_id)?].clone())
    }

    /// The traced routes alone, without the drawing: what is needed to
    /// calculate them again once this drawing is closed (ADR-0011).
    pub(crate) fn into_traced(self) -> Vec<TracedRoute> {
        self.traced
    }

    /// The traced routes as they are saved: picks, cable type and notes.
    pub fn records(&self) -> Vec<cablepath_project_store::TracedRecord> {
        (0..self.traced.len())
            .map(|i| cablepath_project_store::TracedRecord {
                route_id: self.traced[i].route.id.clone(),
                picks: self.picks[i].clone(),
                cable_type: self.cable_types[i].clone(),
                notes: self.notes[i].clone(),
                drawing_source_id: None,
                department: self.departments[i].clone(),
                route_type: self.route_types[i].clone(),
                section: self.sections[i].clone(),
            })
            .collect()
    }

    /// Replace the drawing scale (confirmed unit, calibration, or the file
    /// header) and re-measure every traced route from its saved picks.
    /// Routes that no longer trace are returned with the reason.
    pub fn set_scale(
        &mut self,
        scale: cablepath_domain::DrawingScale,
    ) -> Vec<(cablepath_project_store::TracedRecord, String)> {
        let records = self.records();
        self.plan.scale = scale;
        self.traced.clear();
        self.cable_types.clear();
        self.picks.clear();
        self.notes.clear();
        self.departments.clear();
        self.route_types.clear();
        self.sections.clear();
        self.restore(&records)
    }

    /// Re-trace saved routes on this drawing. A record that cannot be traced
    /// (the drawing changed) is returned with the reason; it is never
    /// dropped or guessed. A cable type is restored as saved, even if the
    /// current inventory lacks it (the engine then flags the route).
    pub fn restore(
        &mut self,
        records: &[cablepath_project_store::TracedRecord],
    ) -> Vec<(cablepath_project_store::TracedRecord, String)> {
        let mut failed = Vec::new();
        for r in records {
            match self.trace_as(&r.route_id, &r.picks) {
                Ok(()) => {
                    let i = self.traced.len() - 1;
                    self.cable_types[i] = r.cable_type.clone();
                    self.notes[i] = r.notes.clone();
                    self.departments[i] = r.department.clone();
                    self.route_types[i] = r.route_type.clone();
                    self.sections[i] = r.section.clone();
                }
                Err(e) => failed.push((r.clone(), e.to_string())),
            }
        }
        failed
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
                .zip(&self.picks)
                .map(|(t, picks)| TracedPathDto {
                    route_id: t.route.id.clone(),
                    points: t.polyline.iter().map(|p| [p.x, p.y]).collect(),
                    picks: picks.clone(),
                })
                .collect(),
            snapshot: crate::snapshot(self)?,
            shared_runs: self.shared_run_dtos(),
        })
    }
}

impl ProjectSource for PlanSession {
    fn list_routes(&self) -> Vec<RouteSummary> {
        self.traced
            .iter()
            .zip(&self.cable_types)
            .zip(&self.notes)
            .zip(&self.departments)
            .zip(&self.route_types)
            .zip(&self.sections)
            .map(
                |(((((t, cable_type), notes), department), route_type), section)| RouteSummary {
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
                        crate::library::connector(&self.library, self.inventory.as_ref(), f)
                    }),
                    notes: notes.clone(),
                    traced: true,
                    sheet_length: None,
                    drawing: None,
                    department: department.clone(),
                    route_type: route_type.clone(),
                    section: section.clone(),
                },
            )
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
