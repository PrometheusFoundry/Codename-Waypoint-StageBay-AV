//! A project's working state, saved after every change: the registered
//! drawing, the routes traced on it (as picks, re-traced on open), each
//! cable line's type and notes, the pull sheet's planned lines, the applied
//! stock inventory and the slack policies. This is the "real" flow behind
//! the desktop app: open/create project -> import drawing (and pull sheet)
//! -> trace -> inventory and slack -> review the cable list -> export.
//!
//! Originals are registered with the project store (SHA-256, read-only copy
//! by default) and always read back from the registered copy, so a later
//! edit of the user's file cannot change a saved takeoff silently.
//!
//! Nothing is dropped or guessed: a pull sheet line that is not traced yet,
//! or a saved route that no longer traces on the drawing, stays in the cable
//! list (and the exports) as an unresolved line with the reason.
//!
//! A project may hold several drawings (ADR-0011). One is open; the cables of
//! the others are measured on their own drawing and count like the rest.

use crate::{AppError, CableLibrary, InventoryState, PlanSession, ProjectSource, SlackSettings};
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::{ArchiveDto, BackupDto, RestoreDto};
use cablepath_app_dto::{CableDepartmentDto, CableSectionDto, MeasurementSettingsDto};
use cablepath_app_dto::{
    CableTypeInputDto, LibraryExportDto, LibraryImportRowDto, LibraryPreviewDto, ReconFindingDto,
    SheetEditDto, SheetLineDto, SheetLinkDto,
};
use cablepath_app_dto::{
    CalculationResultDto, ColumnMappingDto, ExportFormatDto, ExportResultDto, InventoryPreviewDto,
    ProjectSnapshotDto, PullListDto, PullSheetPreviewDto, RouteDrawingDto, RouteSummary,
    SheetIssueDto, SheetRawLineDto, SheetReadDto, SlackPolicyDto, SlackPolicyInputDto,
    UnrestoredRouteDto, WorkspaceStateDto,
};
use cablepath_app_dto::{SeverityDto, ValidationDispositionDto, ValidationHistoryDto};
use cablepath_app_dto::{ShowCueDto, ShowDto};
use cablepath_app_dto::{SignalDeviceDto, SignalFlowDto, SignalLimitDto, SignalLinkDto};
use cablepath_cad::TracedRoute;
use cablepath_domain::LinearUnit;
use cablepath_domain::measure::{
    Calibration, Code, DrawingScale, MeasurementSettings, ScaleOrigin,
};
use cablepath_domain::{
    CalculationInput, CalculationResult, Finding, Route, SelectionPolicy, Severity, calculate,
    summarize,
};
use cablepath_export::ExportMeta;
use cablepath_project_store::{
    PlannedRecord, ProjectStore, SharedRunRecord, SheetEditRecord, SheetLinkRecord,
    SheetReadingRecord, SlackRecord, SourceCheck, SourcePolicy, TracedRecord, WorkspaceRecord,
};
use cablepath_pullsheet::{ColumnMapping, LineChange, PullSheet, ReadOptions};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod needs;

/// Finding codes added by the workspace for lines that have no route.
pub mod codes {
    pub const ROUTE_NOT_TRACED: &str = "ROUTE_NOT_TRACED";
    pub const ROUTE_NOT_RESTORED: &str = "ROUTE_NOT_RESTORED";
}

/// A staged pull sheet: parsed from the file the operator chose.
struct PendingSheet {
    path: PathBuf,
    /// Worksheet, header line and mapping read (applied the same way).
    options: ReadOptions,
    /// Columns chosen by the operator (now or for the reused reading).
    manual: bool,
    sheet: PullSheet,
}

pub struct ProjectWorkspace {
    dir: PathBuf,
    store: ProjectStore,
    drawing_source_id: Option<String>,
    drawing_name: Option<String>,
    /// The project's drawings in tab order (ADR-0011); the open one is
    /// `drawing_source_id`. Routes of the others are parked in `unrestored`
    /// and measured through `closed`.
    pub(crate) drawings: Vec<String>,
    inventory_source_id: Option<String>,
    pullsheet_source_id: Option<String>,
    next_route_number: u32,
    /// Path of the inventory file last previewed (registered on apply).
    pending_inventory_path: Option<PathBuf>,
    pending_sheet: Option<PendingSheet>,
    /// A library file read and merged into a copy, waiting for "Appliquer".
    pending_library: Option<PendingLibrary>,
    inventory: InventoryState,
    slack: SlackSettings,
    pub(crate) planned: Vec<PlannedRecord>,
    /// Sheet line ↔ route links (spec §9), in the order they were made.
    links: Vec<SheetLinkRecord>,
    /// How the applied sheet was read; offered again for the same header.
    sheet_reading: Option<SheetReadingRecord>,
    /// Manual edits of sheet values (kept apart; a sheet update keeps them).
    sheet_edits: Vec<SheetEditRecord>,
    plan: Option<PlanSession>,
    unrestored: Vec<(TracedRecord, String)>,
    /// Routes of closed drawings as traced there, by route id (ADR-0011).
    /// Their saved record stays in `unrestored`; a route found here is
    /// measured, one that is not has no length. Never saved.
    closed: BTreeMap<String, TracedRoute>,
    /// Closed drawings already traced for `closed`, and those whose file
    /// could not be read (tried again on the next measure).
    closed_read: BTreeSet<String>,
    closed_failed: BTreeSet<String>,
    /// Shared runs (saved once, used by several cables). The open plan
    /// session keeps a copy for tracing; this is the saved list.
    runs: Vec<SharedRunRecord>,
    next_run_number: u32,
    /// The project's cable library (spec §8). The plan session keeps a copy.
    library: CableLibrary,
    pub(crate) notices: Vec<String>,
    /// The unnamed project used while no project is open (`scratch`).
    pub(crate) scratch: bool,
    /// Display and entry preferences (ADR-0004); never changes a length.
    measurement: MeasurementSettings,
    /// Language of exported files (operator preference, French by default).
    export_lang: ExportLang,
    /// Sections of the last imported `.ledwall` file that were not carried over (not saved).
    led_import_notes: Vec<String>,
    /// Files dropped on the project and not applied yet (ADR-0016); removed with it.
    pub(crate) intake: crate::intake::Staging,
}

impl ProjectWorkspace {
    /// The open project's store, for the show file layer (ADR-0010).
    pub(crate) fn store_ref(&self) -> &ProjectStore {
        &self.store
    }
    pub(crate) fn store_mut(&mut self) -> &mut ProjectStore {
        &mut self.store
    }
}

/// True when a record owned by `owner` is traced on the drawing `active`
/// (a record with no owner yet belongs to the open drawing).
fn belongs_to(owner: &Option<String>, active: Option<&str>) -> bool {
    match owner.as_deref() {
        None => true,
        Some(o) => Some(o) == active,
    }
}

/// The shared runs a drawing's plan session may use: its own (ADR-0011).
fn own_runs(runs: &[SharedRunRecord], active: Option<&str>) -> Vec<SharedRunRecord> {
    runs.iter()
        .filter(|r| belongs_to(&r.drawing_source_id, active))
        .cloned()
        .collect()
}

fn store_err(e: cablepath_project_store::StoreError) -> AppError {
    AppError::from(e)
}

/// Read a registered source after checking it still matches its SHA-256.
/// A staged library import: the exact bytes read, the library it was
/// merged into, and the result.
struct PendingLibrary {
    path: PathBuf,
    bytes: Vec<u8>,
    before: Vec<cablepath_project_store::CableTypeRecord>,
    after: CableLibrary,
}

fn read_registered(store: &ProjectStore, id: &str) -> Result<(String, Vec<u8>), AppError> {
    let (source, path) = store.source_with_path(id).map_err(store_err)?;
    match store.verify_source(id).map_err(store_err)? {
        SourceCheck::Matches => {}
        SourceCheck::Missing => {
            return Err(AppError::Store(format!(
                "le fichier source {} ({}) est introuvable : {}",
                source.original_name,
                id,
                path.display()
            )));
        }
        SourceCheck::Changed { .. } => {
            return Err(AppError::Store(format!(
                "le fichier source {} ({}) a changé depuis son enregistrement ; réimportez-le",
                source.original_name, id
            )));
        }
    }
    let bytes = std::fs::read(&path).map_err(|e| {
        AppError::Store(format!(
            "lecture impossible : {} (détail : {e})",
            path.display()
        ))
    })?;
    Ok((source.original_name, bytes))
}

/// A registered drawing, parsed at the scale saved for it. Also returns the
/// file's size in bytes.
fn read_drawing(
    store: &ProjectStore,
    id: &str,
) -> Result<(String, cablepath_cad::Plan, u64), AppError> {
    let (name, bytes) = read_registered(store, id)?;
    crate::memory::ensure_room_for_drawing(&bytes)?;
    let _job = crate::diag::Activity::begin(
        "read_drawing",
        &format!("{name}, {} Mo", bytes.len() / (1024 * 1024)),
    );
    let mut plan =
        cablepath_cad::parse_drawing(&bytes, &name).map_err(|e| AppError::Plan(e.to_string()))?;
    if let Some(scale) = store.drawing_scale(id)? {
        plan.scale = scale;
    }
    Ok((name, plan, bytes.len() as u64))
}

/// The AutoCAD colour index of a department's layer in the annotated DXF.
fn aci_of_department(key: &str) -> i16 {
    match key {
        "electrical" => 2,
        "audio" => 1,
        "video" => 5,
        "lighting" => 6,
        _ => 7,
    }
}

/// The result of a line with no route: unresolved, with the reason.
fn no_route_result(id: &str, code: &'static str, message: String) -> CalculationResult {
    let route = Route {
        id: id.to_string(),
        segments: Vec::new(),
    };
    let mut r = calculate(&CalculationInput {
        route: &route,
        rules: &[],
        slack: None,
        catalog: None,
        policy: SelectionPolicy::JoinFewest,
    });
    r.findings.insert(
        0,
        Finding {
            severity: Severity::Error,
            code,
            subject: id.to_string(),
            message,
        },
    );
    r
}

/// A pull sheet from its bytes: a workbook (by content) or CSV text.
fn read_sheet(bytes: &[u8], options: &ReadOptions) -> Result<PullSheet, AppError> {
    cablepath_pullsheet::read(bytes, options)
        .map_err(|e| AppError::Inventory(format!("feuille de tirage : {e}")))
}

/// A cell as shown in the review: at most 60 characters.
fn shown_cell(c: &str) -> String {
    match c.char_indices().nth(60) {
        Some((i, _)) => format!("{}\u{2026}", &c[..i]),
        None => c.to_string(),
    }
}

fn non_empty(s: &str) -> Option<String> {
    (!s.trim().is_empty()).then(|| s.to_string())
}

fn mapping_dto(m: &ColumnMapping) -> ColumnMappingDto {
    let u = |i: usize| i as u32;
    ColumnMappingDto {
        cable_id: u(m.cable_id),
        from: u(m.from),
        to: u(m.to),
        cable_type: m.cable_type.map(u),
        length: m.length.map(u),
        notes: m.notes.map(u),
        description: m.description.map(u),
        quantity: m.quantity.map(u),
        event: m.event.map(u),
        room: m.room.map(u),
        system: m.system.map(u),
    }
}

/// Columns in the stored order (see [`SheetReadingRecord`]).
fn cols_from_mapping(m: &ColumnMapping) -> [Option<u32>; 11] {
    m.fields().map(|(_, c)| c.map(|c| c as u32))
}

fn mapping_from_cols(c: &[Option<u32>; 11]) -> Option<ColumnMapping> {
    let u = |i: Option<u32>| i.map(|i| i as usize);
    Some(ColumnMapping {
        cable_id: c[0]? as usize,
        from: c[1]? as usize,
        to: c[2]? as usize,
        cable_type: u(c[3]),
        length: u(c[4]),
        notes: u(c[5]),
        description: u(c[6]),
        quantity: u(c[7]),
        event: u(c[8]),
        room: u(c[9]),
        system: u(c[10]),
    })
}

fn mapping_from_dto(m: &ColumnMappingDto) -> ColumnMapping {
    let u = |i: u32| i as usize;
    ColumnMapping {
        cable_id: u(m.cable_id),
        from: u(m.from),
        to: u(m.to),
        cable_type: m.cable_type.map(u),
        length: m.length.map(u),
        notes: m.notes.map(u),
        description: m.description.map(u),
        quantity: m.quantity.map(u),
        event: m.event.map(u),
        room: m.room.map(u),
        system: m.system.map(u),
    }
}

impl ProjectWorkspace {
    /// Create an empty `<name>.cablepath` project.
    pub fn create(path: &Path) -> Result<Self, AppError> {
        let path = crate::complete_new_project_path(path);
        let path = path.as_path();
        crate::check_project_path(path)?;
        let store = ProjectStore::create(path)?;
        Ok(Self::empty(path, store))
    }

    fn empty(path: &Path, store: ProjectStore) -> Self {
        ProjectWorkspace {
            dir: path.to_path_buf(),
            store,
            drawing_source_id: None,
            drawing_name: None,
            drawings: Vec::new(),
            inventory_source_id: None,
            pullsheet_source_id: None,
            next_route_number: 1,
            pending_inventory_path: None,
            pending_sheet: None,
            pending_library: None,
            inventory: InventoryState::new(),
            slack: SlackSettings::new(),
            planned: Vec::new(),
            links: Vec::new(),
            sheet_reading: None,
            sheet_edits: Vec::new(),
            plan: None,
            unrestored: Vec::new(),
            closed: BTreeMap::new(),
            closed_read: BTreeSet::new(),
            closed_failed: BTreeSet::new(),
            runs: Vec::new(),
            next_run_number: 1,
            library: CableLibrary::new(),
            notices: Vec::new(),
            scratch: false,
            measurement: MeasurementSettings::default(),
            export_lang: ExportLang::default(),
            led_import_notes: Vec::new(),
            intake: Default::default(),
        }
    }

    /// Open a project and rebuild its workspace. Problems with an original
    /// (missing, changed) or a route that no longer traces are reported in
    /// `notices` / `unrestored`; nothing is guessed or dropped.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        crate::check_project_path(path)?;
        let store = ProjectStore::open(path)?;
        let saved = store.load_workspace()?;
        let marks = store.slack_revision_marks()?;
        let mut ws = Self::empty(path, store);
        ws.measurement = ws.store.load_measurement()?;
        for r in &saved.slack {
            ws.slack.restore(r.family.clone(), r.policy.clone());
        }
        for (family, rev) in marks {
            ws.slack.restore_mark(family, rev);
        }
        ws.slack
            .set_ceiling(ws.store.ceiling()?.map(|c| crate::Ceiling {
                height_um: c.height_um,
                approval: match (c.approved_by, c.approved_date) {
                    (Some(by), Some(date)) => cablepath_domain::Approval::Approved { by, date },
                    _ => cablepath_domain::Approval::Pending,
                },
                revision: c.revision,
            }));
        ws.next_route_number = saved.next_route_number.max(1);
        ws.runs = saved.runs.clone();
        ws.library = CableLibrary::restore(saved.cable_types.clone(), saved.next_type_number);
        ws.next_run_number = saved.next_run_number.max(1);
        ws.planned = saved.planned.clone();
        ws.links = saved.links.clone();
        ws.sheet_reading = saved.sheet_reading.clone();
        ws.sheet_edits = saved.sheet_edits.clone();
        ws.pullsheet_source_id = saved.pullsheet_source_id.clone();
        ws.inventory_source_id = saved.inventory_source_id.clone();
        if let Some(id) = &saved.inventory_source_id {
            match read_registered(&ws.store, id).and_then(|(_, bytes)| {
                ws.inventory.preview_bytes(&bytes)?;
                ws.inventory.apply()
            }) {
                Ok(_) => {}
                Err(e) => ws.notices.push(format!("inventaire non chargé : {e}")),
            }
        }
        ws.drawing_source_id = saved.drawing_source_id.clone();
        ws.drawings = saved.drawings.clone();
        if let Some(id) = &saved.drawing_source_id
            && !ws.drawings.contains(id)
        {
            ws.drawings.insert(0, id.clone());
        }
        // Routes traced on another drawing stay parked, never retraced here.
        let (mine, other): (Vec<TracedRecord>, Vec<TracedRecord>) =
            saved.routes.iter().cloned().partition(|r| {
                belongs_to(&r.drawing_source_id, saved.drawing_source_id.as_deref())
            });
        let parked = ws.parked(other);
        match &saved.drawing_source_id {
            Some(id) => match read_drawing(&ws.store, id) {
                Ok((name, plan, _)) => {
                    ws.drawing_name = Some(name);
                    let mut session = PlanSession::from_plan(plan, false);
                    session.set_inventory(ws.inventory.applied().cloned());
                    session.set_slack_settings(ws.slack.clone());
                    session.set_runs(own_runs(&ws.runs, saved.drawing_source_id.as_deref()));
                    session.set_library(ws.library.types().to_vec());
                    ws.unrestored = session.restore(&mine);
                    ws.unrestored.extend(parked);
                    ws.plan = Some(session);
                }
                Err(e) => {
                    ws.notices.push(format!("plan non chargé : {e}"));
                    ws.unrestored = mine
                        .iter()
                        .map(|r| (r.clone(), "plan non chargé".to_string()))
                        .collect();
                    ws.unrestored.extend(parked);
                }
            },
            None => {
                ws.unrestored = mine
                    .iter()
                    .map(|r| (r.clone(), "aucun plan importé".to_string()))
                    .collect();
                ws.unrestored.extend(parked);
            }
        }
        ws.measure_closed(false);
        Ok(ws)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder name without `.cablepath`.
    pub fn name(&self) -> String {
        self.dir
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn plan(&self) -> Option<&PlanSession> {
        self.plan.as_ref()
    }

    /// The open drawing's source id and original bytes, checked against the
    /// registered hash, for the plan viewer. Cheap enough to hold the lock
    /// for; the (slow) display list is built from these outside any lock.
    pub fn open_drawing_bytes(&self) -> Result<(String, Vec<u8>), AppError> {
        let id = self
            .drawing_source_id
            .clone()
            .ok_or_else(|| AppError::Plan("aucun plan ouvert dans ce projet".to_string()))?;
        let (_, bytes) = read_registered(&self.store, &id)?;
        Ok((id, bytes))
    }

    fn plan_mut(&mut self) -> Result<&mut PlanSession, AppError> {
        self.plan
            .as_mut()
            .ok_or_else(|| AppError::Plan("aucun plan importé dans ce projet".to_string()))
    }

    fn record(&self) -> WorkspaceRecord {
        let mut routes = self
            .plan
            .as_ref()
            .map(PlanSession::records)
            .unwrap_or_default();
        routes.extend(self.unrestored.iter().map(|(r, _)| r.clone()));
        // A route or run with no owner yet belongs to the open drawing; the
        // ones parked from other drawings keep theirs (ADR-0011).
        for r in &mut routes {
            if r.drawing_source_id.is_none() {
                r.drawing_source_id = self.drawing_source_id.clone();
            }
        }
        let mut runs = self.runs.clone();
        for r in &mut runs {
            if r.drawing_source_id.is_none() {
                r.drawing_source_id = self.drawing_source_id.clone();
            }
        }
        WorkspaceRecord {
            drawing_source_id: self.drawing_source_id.clone(),
            drawings: self.drawings.clone(),
            inventory_source_id: self.inventory_source_id.clone(),
            pullsheet_source_id: self.pullsheet_source_id.clone(),
            next_route_number: self.next_route_number,
            routes,
            runs,
            next_run_number: self.next_run_number,
            cable_types: self.library.types().to_vec(),
            next_type_number: self.library.next_number(),
            planned: self.planned.clone(),
            links: self.links.clone(),
            sheet_reading: self.sheet_reading.clone(),
            sheet_edits: self.sheet_edits.clone(),
            slack: self
                .slack
                .iter()
                .map(|(family, policy)| SlackRecord {
                    family: family.clone(),
                    policy: policy.clone(),
                })
                .collect(),
        }
    }

    /// Save the current state. If the save fails, the workspace is reloaded
    /// from the last saved state, so the screen and any export never show a
    /// change the project does not hold (CRITIC DT-022 #3).
    fn commit(&mut self) -> Result<(), AppError> {
        let record = self.record();
        match self.store.save_workspace(&record) {
            Ok(()) => Ok(()),
            Err(e) => {
                let err = AppError::Store(format!(
                    "modification NON enregistrée (annulée) : {}",
                    AppError::from(e)
                ));
                if let Ok(mut fresh) = Self::open(&self.dir) {
                    // What is not in the project file stays with this session: the
                    // dropped files (and their copies), the scratch flag, the language.
                    std::mem::swap(&mut fresh.intake, &mut self.intake);
                    fresh.scratch = self.scratch;
                    fresh.export_lang = self.export_lang;
                    *self = fresh;
                }
                Err(err)
            }
        }
    }

    /// The whole cable list, in pull sheet order first (traced line, or
    /// unrestored, or not traced yet), then traced cables not on the sheet,
    /// then unrestored routes not on the sheet. Same data as the exports.
    pub fn cable_list(&self) -> Result<ProjectSnapshotDto, AppError> {
        let (routes, core) = self.cable_list_parts()?;
        Ok(ProjectSnapshotDto {
            routes,
            results: core.iter().map(CalculationResultDto::from).collect(),
            summary: (&summarize(&core)).into(),
        })
    }

    /// The cable list's lines and their core results, in list order.
    fn cable_list_parts(&self) -> Result<(Vec<RouteSummary>, Vec<CalculationResult>), AppError> {
        let (traced, traced_core) = self.measured_lines()?;
        let unrestored: Vec<&(TracedRecord, String)> = self.unmeasured().collect();
        let mut used = vec![false; traced.len()];
        let mut unrestored_used = vec![false; unrestored.len()];
        let mut routes = Vec::new();
        let mut core = Vec::new();
        let unrestored_line = |(r, reason): &(TracedRecord, String),
                               sheet: Option<&PlannedRecord>| {
            (
                RouteSummary {
                    route_id: r.route_id.clone(),
                    label: format!("non retracé : {reason}"),
                    synthetic: false,
                    from: sheet.and_then(|s| non_empty(&s.from)),
                    to: sheet.and_then(|s| non_empty(&s.to)),
                    cable_type: r.cable_type.clone(),
                    connector: None,
                    notes: r.notes.clone(),
                    traced: false,
                    sheet_length: sheet.and_then(|s| non_empty(&s.length_raw)),
                    drawing: self.route_drawing(r.drawing_source_id.as_deref()),
                    department: r.department.clone(),
                    route_type: r.route_type.clone(),
                    section: r.section.clone(),
                },
                no_route_result(
                    &r.route_id,
                    codes::ROUTE_NOT_RESTORED,
                    format!("route saved but not traced again on the drawing: {reason}"),
                ),
            )
        };
        for p in &self.effective_planned() {
            // Each linked route once, under the first line that links it.
            let mut linked = false;
            for l in self.links.iter().filter(|l| l.cable_id == p.cable_id) {
                if let Some(i) = traced.iter().position(|t| t.route_id == l.route_id) {
                    linked = true;
                    if used[i] {
                        continue;
                    }
                    used[i] = true;
                    let mut line = traced[i].clone();
                    line.from = line.from.or_else(|| non_empty(&p.from));
                    line.to = line.to.or_else(|| non_empty(&p.to));
                    line.sheet_length = non_empty(&p.length_raw);
                    routes.push(line);
                    core.push(traced_core[i].clone());
                } else if let Some(j) = unrestored
                    .iter()
                    .position(|(r, _)| r.route_id == l.route_id)
                {
                    linked = true;
                    if unrestored_used[j] {
                        continue;
                    }
                    unrestored_used[j] = true;
                    let (line, result) = unrestored_line(unrestored[j], Some(p));
                    routes.push(line);
                    core.push(result);
                }
            }
            if !linked {
                routes.push(RouteSummary {
                    route_id: p.cable_id.clone(),
                    label: format!("feuille de tirage, ligne {}", p.sheet_row),
                    synthetic: false,
                    from: non_empty(&p.from),
                    to: non_empty(&p.to),
                    cable_type: non_empty(&p.cable_type),
                    connector: None,
                    notes: p.notes.clone(),
                    traced: false,
                    sheet_length: non_empty(&p.length_raw),
                    drawing: None,
                    department: None,
                    route_type: None,
                    section: None,
                });
                core.push(no_route_result(
                    &p.cable_id,
                    codes::ROUTE_NOT_TRACED,
                    "pull sheet line not traced on the drawing yet".to_string(),
                ));
            }
        }
        for (i, t) in traced.iter().enumerate() {
            if !used[i] {
                routes.push(t.clone());
                core.push(traced_core[i].clone());
            }
        }
        for (j, u) in unrestored.iter().enumerate() {
            if !unrestored_used[j] {
                let (line, result) = unrestored_line(u, None);
                routes.push(line);
                core.push(result);
            }
        }
        Ok((routes, core))
    }

    /// Every measured route and its result: the open drawing's, then those of
    /// the closed drawings, each measured on its own drawing at its own scale
    /// (ADR-0011). Lengths are engine lengths in µm, so drawings in different
    /// units add up. With several drawings the lines follow the drawing list,
    /// whichever one is open.
    fn measured_lines(&self) -> Result<(Vec<RouteSummary>, Vec<CalculationResult>), AppError> {
        let mut lines = Vec::new();
        if let Some(p) = &self.plan {
            let (routes, core) = (p.list_routes(), p.calculate_all());
            if routes.len() != core.len() {
                return Err(AppError::Store(format!(
                    "{} résultats pour {} câbles",
                    core.len(),
                    routes.len()
                )));
            }
            let id = self.drawing_source_id.as_deref();
            let drawing = self.route_drawing(id);
            lines.extend(routes.into_iter().zip(core).map(|(mut r, c)| {
                r.drawing = drawing.clone();
                (self.drawing_position(id), r, c)
            }));
        }
        let inventory = self.inventory.applied();
        for (r, _) in &self.unrestored {
            let Some(t) = self.closed.get(&r.route_id) else {
                continue;
            };
            let family = r.cable_type.as_deref();
            let catalog =
                family.and_then(|f| crate::library::catalog(self.library.types(), inventory, f));
            let result = crate::calculate_traced(
                &t.route,
                self.slack.rise_rule().as_ref(),
                self.slack.for_family(family),
                catalog.as_ref(),
            );
            let id = r.drawing_source_id.as_deref();
            lines.push((
                self.drawing_position(id),
                RouteSummary {
                    route_id: r.route_id.clone(),
                    label: t.label.clone(),
                    synthetic: false,
                    from: t.from_tag.clone(),
                    to: t.to_tag.clone(),
                    cable_type: r.cable_type.clone(),
                    connector: family.and_then(|f| {
                        crate::library::connector(self.library.types(), inventory, f)
                    }),
                    notes: r.notes.clone(),
                    traced: true,
                    sheet_length: None,
                    drawing: self.route_drawing(id),
                    department: r.department.clone(),
                    route_type: r.route_type.clone(),
                    section: r.section.clone(),
                },
                result,
            ));
        }
        lines.sort_by_key(|(at, ..)| *at);
        Ok(lines.into_iter().map(|(_, r, c)| (r, c)).unzip())
    }

    /// Saved routes with no length: not traced again on their drawing, or on
    /// a closed drawing that is not read.
    fn unmeasured(&self) -> impl Iterator<Item = &(TracedRecord, String)> {
        self.unrestored
            .iter()
            .filter(|(r, _)| !self.closed.contains_key(&r.route_id))
    }

    fn drawing_position(&self, id: Option<&str>) -> usize {
        self.drawings
            .iter()
            .position(|d| Some(d.as_str()) == id)
            .unwrap_or(usize::MAX)
    }

    /// The drawing shown beside a cable, once the project has several.
    fn route_drawing(&self, id: Option<&str>) -> Option<RouteDrawingDto> {
        if self.drawings.len() < 2 {
            return None;
        }
        let id = id?;
        let open = self.drawing_source_id.as_deref() == Some(id);
        Some(RouteDrawingDto {
            source_id: id.to_string(),
            name: match &self.drawing_name {
                Some(n) if open => n.clone(),
                _ => self.drawing_label(id),
            },
            open,
        })
    }

    /// Measure the cables of the closed drawings that were not read yet, so
    /// they reach the totals and exports. A large file takes long and a lot
    /// of memory: it is read only when `large` is set. One drawing is held at
    /// a time and only its traced routes are kept. A drawing that cannot be
    /// read, or a route that no longer traces, keeps the reason.
    fn measure_closed(&mut self, large: bool) {
        for id in self.drawings.clone() {
            if self.drawing_source_id.as_ref() == Some(&id) || self.closed_read.contains(&id) {
                continue;
            }
            let records: Vec<TracedRecord> = self
                .unrestored
                .iter()
                .filter(|(r, _)| r.drawing_source_id.as_ref() == Some(&id))
                .map(|(r, _)| r.clone())
                .collect();
            if records.is_empty() {
                continue;
            }
            let bytes = self
                .store
                .source_with_path(&id)
                .ok()
                .and_then(|(_, path)| std::fs::metadata(path).ok())
                .map_or(0, |m| m.len());
            if !large && bytes >= LARGE_DRAWING_BYTES {
                continue;
            }
            let reasons: Vec<(String, String)> = match read_drawing(&self.store, &id) {
                Ok((name, plan, _)) => {
                    let mut session = PlanSession::from_plan(plan, false);
                    session.set_runs(own_runs(&self.runs, Some(&id)));
                    let failed = session.restore(&records);
                    self.keep_closed(&id, session);
                    failed
                        .into_iter()
                        .map(|(r, e)| (r.route_id, format!("plan {name} : {e}")))
                        .collect()
                }
                Err(e) => {
                    let reason = format!("plan {} non chargé : {e}", self.drawing_label(&id));
                    self.closed_failed.insert(id);
                    records
                        .into_iter()
                        .map(|r| (r.route_id, reason.clone()))
                        .collect()
                }
            };
            for (r, reason) in &mut self.unrestored {
                if let Some((_, why)) = reasons.iter().find(|(x, _)| *x == r.route_id) {
                    *reason = why.clone();
                }
            }
        }
    }

    /// Keep the routes traced on drawing `id`, now closed.
    fn keep_closed(&mut self, id: &str, session: PlanSession) {
        for t in session.into_traced() {
            self.closed.insert(t.route.id.clone(), t);
        }
        self.closed_failed.remove(id);
        self.closed_read.insert(id.to_string());
    }

    /// Measure the cables of every closed drawing, large files included.
    /// Called before an export, so no cable is left out of it only because
    /// its drawing is closed. Reads nothing when all are measured.
    pub fn measure_all(&mut self) {
        self.measure_closed(true);
    }

    /// [`Self::measure_all`], then the new state.
    pub fn measure_drawings(&mut self) -> Result<WorkspaceStateDto, AppError> {
        self.measure_all();
        self.state()
    }

    /// The run of show Live Mode reads: the show control cue list, each cue
    /// with its own running length (ADR-0009).
    fn show_dto(&self) -> Result<ShowDto, AppError> {
        let l = self.store.load_cue_list().map_err(store_err)?;
        Ok(ShowDto {
            cues: l
                .cues
                .iter()
                .map(|c| ShowCueDto {
                    name: c.name.clone(),
                    duration_ms: crate::showcontrol::run_ms(c),
                })
                .collect(),
        })
    }

    /// The project's lighting patch.
    pub fn fixtures(&self) -> Result<Vec<cablepath_app_dto::FixtureDto>, AppError> {
        let l = self.store.load_cue_list().map_err(store_err)?;
        Ok(crate::showcontrol::to_dto(&l).fixtures)
    }

    /// Replace the show control cue list and lighting patch (all or nothing)
    /// and return the new state. A bad patch or a cue that names a missing
    /// fixture is refused with the reason; nothing is half saved.
    pub fn set_cue_list(
        &mut self,
        l: &cablepath_app_dto::CueListDto,
    ) -> Result<WorkspaceStateDto, AppError> {
        let rec = crate::showcontrol::to_record(l)?;
        crate::showcontrol::check_saveable(l)?;
        self.store.save_cue_list(&rec).map_err(store_err)?;
        // The list now lives in the cue tables. The old run of show would come
        // back when the last cue is deleted, so it goes.
        self.store
            .save_show(&cablepath_project_store::ShowRecord::default())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the run of show (all or nothing) and return the new state.
    pub fn set_show(&mut self, s: &ShowDto) -> Result<WorkspaceStateDto, AppError> {
        // The old run-of-show card only knows names and lengths: it must not
        // silently flatten a show control cue list into memos.
        let cur = self.store.load_cue_list().map_err(store_err)?;
        if cur
            .cues
            .iter()
            .any(|c| c.kind != "memo" || c.cont != "none" || !c.armed || c.pre_wait_ms != 0)
        {
            return Err(AppError::Rules(
                "ce d\u{e9}roul\u{e9} contient des cues de show control : modifiez-le dans Show Control".into(),
            ));
        }
        let rec = cablepath_project_store::ShowRecord {
            cues: s
                .cues
                .iter()
                .map(|c| (c.name.clone(), c.duration_ms))
                .collect(),
        };
        self.store.save_show(&rec).map_err(store_err)?;
        // Memo-only lists fall back to the run of show, so clear the stored cues
        // and keep the patch.
        self.store
            .save_cue_list(&cablepath_project_store::CueListRecord {
                cues: Vec::new(),
                fixtures: cur.fixtures,
                servers: cur.servers,
                start_ms: cur.start_ms,
            })
            .map_err(store_err)?;
        self.state()
    }

    /// Write the LED wall project's cable schedule (`cables`), parts list (`parts`) or cable labels
    /// (`labels`) as CSV to `<project>/exports/`. `labels:<template id>` prints what that template
    /// covers (its cables and copies); `labels-pdf:<template id>` draws it, on its label sheet or
    /// one label per page. Lengths are the planner's, in the project's units;
    /// an unknown length stays empty. Refused when the project has no LED wall data or nothing to list.
    pub fn export_led(&self, kind: &str, generated_at: &str) -> Result<ExportResultDto, AppError> {
        use cablepath_ledwall as led;
        let Some(json) = self.store.load_led_project().map_err(store_err)? else {
            return Err(AppError::Export("aucun mur LED dans ce projet".into()));
        };
        let p: led::LedProject = serde_json::from_str(&json)
            .map_err(|e| AppError::Export(format!("projet mur LED illisible : {e}")))?;
        let lang = match self.export_lang {
            ExportLang::Fr => led::labels::Lang::Fr,
            ExportLang::En => led::labels::Lang::En,
        };
        let rep = led::analyze(&p);
        let all: Vec<usize> = (0..p.walls.len()).collect();
        if kind == "drawings" {
            let meta = cablepath_export::led_pdf::LedPdfMeta {
                date: generated_at.chars().take(10).collect(),
                revision: p.current_revision().to_string(),
                lang,
            };
            let Some(pdf) = cablepath_export::led_pdf::led_drawing_set_pdf(&p, &rep, &meta) else {
                return Err(AppError::Export(
                    "rien \u{e0} exporter : aucun mur dans ce projet".into(),
                ));
            };
            let path = self.write_export("mur-led-dessins", "pdf", generated_at, &pdf)?;
            return Ok(ExportResultDto {
                path: path.to_string_lossy().into_owned(),
                size_bytes: pdf.len() as u64,
                route_count: p.walls.len() as u32,
                unresolved_count: 0,
            });
        }
        if kind == "pixelmap" {
            let Some(svg) = led::pixel_map::pixel_map_svg(&p) else {
                return Err(AppError::Export(
                    "rien \u{e0} exporter : aucun mur valide dans ce projet".into(),
                ));
            };
            let path =
                self.write_export("mur-led-pixelmap", "svg", generated_at, svg.as_bytes())?;
            return Ok(ExportResultDto {
                path: path.to_string_lossy().into_owned(),
                size_bytes: svg.len() as u64,
                route_count: p.walls.len() as u32,
                unresolved_count: 0,
            });
        }
        if let Some(done) = self.export_comp(kind, &p, &rep, generated_at)? {
            return Ok(done);
        }
        if let Some((what @ ("labels" | "labels-pdf"), id)) = kind.split_once(':') {
            let Some(t) = led::labels::built_ins()
                .into_iter()
                .chain(p.label_templates.iter().cloned())
                .find(|t| t.id == id)
            else {
                return Err(AppError::Export(format!(
                    "mod\u{e8}le d\u{2019}\u{e9}tiquette inconnu : {id}"
                )));
            };
            let filter = led::labels::Filter::for_template(&t);
            let recs = led::labels::records(&p, &rep, &filter, lang);
            if recs.is_empty() {
                return Err(AppError::Export(
                    "rien \u{e0} exporter : aucun \u{e9}l\u{e9}ment dans cette liste".into(),
                ));
            }
            let (ext, bytes) = if what == "labels" {
                ("csv", led::labels::to_csv(&recs).into_bytes())
            } else {
                let sheet = t.sheet_id.as_deref().and_then(led::labels::sheet_preset);
                let pdf = cablepath_export::led_labels_pdf::led_labels_pdf(
                    &t,
                    &recs,
                    sheet.as_ref(),
                    &p.name,
                );
                ("pdf", pdf)
            };
            let path = self.write_export("mur-led-etiquettes", ext, generated_at, &bytes)?;
            return Ok(ExportResultDto {
                path: path.to_string_lossy().into_owned(),
                size_bytes: bytes.len() as u64,
                route_count: recs.len() as u32,
                unresolved_count: 0,
            });
        }
        let (name, rows, unknown, text) = match kind {
            "cables" => {
                let lines = led::schedule::cables(&p, &rep, &all);
                let unknown = lines.iter().filter(|l| l.length.is_none()).count();
                (
                    "mur-led-cables",
                    lines.len(),
                    unknown,
                    led::csv::cables_csv(&lines, p.settings.units, lang),
                )
            }
            "parts" => {
                let lines = led::schedule::bom(&p, &rep, &all, 5);
                (
                    "mur-led-nomenclature",
                    lines.len(),
                    0,
                    led::csv::bom_csv(&lines, lang),
                )
            }
            "labels" => {
                let recs = led::labels::records(&p, &rep, &led::labels::Filter::default(), lang);
                (
                    "mur-led-etiquettes",
                    recs.len(),
                    0,
                    led::labels::to_csv(&recs),
                )
            }
            other => return Err(AppError::Export(format!("export LED inconnu : {other}"))),
        };
        if rows == 0 {
            return Err(AppError::Export(
                "rien \u{e0} exporter : aucun \u{e9}l\u{e9}ment dans cette liste".into(),
            ));
        }
        let path = self.write_export(name, "csv", generated_at, text.as_bytes())?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: text.len() as u64,
            route_count: rows as u32,
            unresolved_count: unknown as u32,
        })
    }

    /// The Comp & Mask exports: `comp-mask` (PNG, LED panels transparent, everything else black),
    /// `comp-template` (labelled SVG for content creators) and `comp-slices` (CSV). `Ok(None)` for
    /// any other kind.
    fn export_comp(
        &self,
        kind: &str,
        p: &cablepath_ledwall::LedProject,
        rep: &cablepath_ledwall::analysis::Report,
        generated_at: &str,
    ) -> Result<Option<ExportResultDto>, AppError> {
        use cablepath_ledwall::comp_edit as ce;
        let nothing = || {
            AppError::Export("rien \u{e0} exporter : aucun mur visible dans la composition".into())
        };
        let (name, ext, bytes): (&str, &str, Vec<u8>) = match kind {
            "comp-mask" => {
                let (w, h, px) = ce::mask_pixels(p, rep).ok_or_else(nothing)?;
                let mut out = Vec::new();
                {
                    let mut enc = png::Encoder::new(&mut out, w, h);
                    enc.set_color(png::ColorType::GrayscaleAlpha);
                    enc.set_depth(png::BitDepth::Eight);
                    let mut wr = enc
                        .write_header()
                        .map_err(|e| AppError::Export(format!("PNG : {e}")))?;
                    wr.write_image_data(&px)
                        .map_err(|e| AppError::Export(format!("PNG : {e}")))?;
                }
                ("mur-led-masque", "png", out)
            }
            "comp-template" => {
                let svg = ce::scene_svg(
                    p,
                    rep,
                    ce::SceneOpts {
                        labels: true,
                        panel_ids: true,
                        ..Default::default()
                    },
                )
                .ok_or_else(nothing)?;
                ("mur-led-gabarit", "svg", svg.into_bytes())
            }
            "comp-slices" => {
                let csv = ce::slices_csv(p, rep);
                if csv.lines().count() < 2 {
                    return Err(nothing());
                }
                ("mur-led-tranches", "csv", csv.into_bytes())
            }
            _ => return Ok(None),
        };
        let path = self.write_export(name, ext, generated_at, &bytes)?;
        Ok(Some(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: p.walls.len() as u32,
            unresolved_count: 0,
        }))
    }

    /// Import a ledwalltool `.ledwall` file as the project's LED wall data. The original is kept in
    /// the project (copied and checksummed like a drawing); the planner's own copy is the converted
    /// one. Refuses to replace existing LED data unless `replace` is set. What the planner does not
    /// model comes back as `led_import_notes`, never silently dropped.
    pub fn import_ledwall(
        &mut self,
        path: &Path,
        replace: bool,
    ) -> Result<WorkspaceStateDto, AppError> {
        let lib = |m: &str| AppError::Rules(m.to_string());
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("ledwall"))
        {
            return Err(lib("fichier .ledwall attendu"));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            lib(&format!(
                "fichier introuvable : {} (d\u{e9}tail : {e})",
                path.display()
            ))
        })?;
        const MAX: u64 = 32 * 1024 * 1024;
        if !meta.is_file() || meta.len() > MAX {
            return Err(lib(
                "fichier .ledwall illisible ou trop gros (32 Mo au plus)",
            ));
        }
        if !replace && self.store.load_led_project().map_err(store_err)?.is_some() {
            return Err(lib(
                "ce projet a d\u{e9}j\u{e0} un mur LED : confirmez le remplacement pour importer",
            ));
        }
        let bytes = crate::read_capped(path, MAX)
            .map_err(|e| lib(&format!("lecture impossible (d\u{e9}tail : {e})")))?;
        let text =
            String::from_utf8(bytes).map_err(|_| lib("fichier .ledwall : texte UTF-8 attendu"))?;
        let rep = cablepath_ledwall::import::import_ledwall(&text)
            .map_err(|e| lib(&format!("fichier .ledwall refus\u{e9} : {e}")))?;
        let json = serde_json::to_string(&rep.project)
            .map_err(|e| lib(&format!("projet mur LED : {e}")))?;
        // Keep the original with the project before replacing anything.
        self.store
            .register_source(path, SourcePolicy::Copy)
            .map_err(store_err)?;
        self.store
            .save_led_project(Some(&json))
            .map_err(store_err)?;
        self.led_import_notes = rep
            .skipped
            .into_iter()
            .chain(
                rep.unknown_models
                    .into_iter()
                    .map(|m| format!("processor model {m}")),
            )
            .chain(
                rep.bad_overrides
                    .into_iter()
                    .map(|k| format!("cable length {k}")),
            )
            .collect();
        self.state()
    }

    /// Replace the LED wall project. The text must parse as a planner project; the stored form is
    /// the canonical re-serialisation, so a hand-edited file cannot slip in unknown shapes.
    /// `None` removes it.
    pub fn set_led_project(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = match json {
            None => None,
            Some(j) => {
                let p: cablepath_ledwall::LedProject = serde_json::from_str(j)
                    .map_err(|e| AppError::Rules(format!("projet mur LED refus\u{e9} : {e}")))?;
                Some(
                    serde_json::to_string(&p)
                        .map_err(|e| AppError::Rules(format!("projet mur LED : {e}")))?,
                )
            }
        };
        self.store
            .save_led_project(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the equipment document. The text must parse as `cablepath_gear::Gear`; the stored
    /// form is the canonical re-serialisation. `None` removes it.
    pub fn set_gear(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = match json {
            None => None,
            Some(j) => {
                let g: cablepath_gear::Gear = serde_json::from_str(j)
                    .map_err(|e| AppError::Rules(format!("\u{e9}quipement refus\u{e9} : {e}")))?;
                Some(
                    serde_json::to_string(&g)
                        .map_err(|e| AppError::Rules(format!("\u{e9}quipement : {e}")))?,
                )
            }
        };
        // Locked devices refuse changes whatever page sent them.
        let next = match &canonical {
            None => Default::default(),
            Some(j) => serde_json::from_str(j)
                .map_err(|e| AppError::Rules(format!("\u{e9}quipement : {e}")))?,
        };
        cablepath_gear::Gear::check_locks(&self.stored_gear()?, &next).map_err(AppError::Rules)?;
        self.store
            .save_gear(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the rigging document. The text must parse as
    /// `cablepath_rigging::project::RiggingProject`; the stored form is its canonical
    /// re-serialisation. `None` removes it.
    pub fn set_rigging(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = match json {
            None => None,
            Some(j) => {
                let p: cablepath_rigging::project::RiggingProject = serde_json::from_str(j)
                    .map_err(|e| AppError::Rules(format!("rigging refus\u{e9} : {e}")))?;
                if p.format != cablepath_rigging::project::FORMAT {
                    return Err(AppError::Rules(format!(
                        "rigging : format {} non pris en charge",
                        p.format
                    )));
                }
                Some(
                    serde_json::to_string(&p)
                        .map_err(|e| AppError::Rules(format!("rigging : {e}")))?,
                )
            }
        };
        self.store
            .save_rigging(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the audio strips document. The text must parse as
    /// `cablepath_audio::scene::Scene`; the stored form is its canonical re-serialisation.
    /// `None` removes it.
    pub fn set_audio_strips(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = match json {
            None => None,
            Some(j) => Some(
                cablepath_audio::scene::Scene::parse(j)
                    .map_err(|e| AppError::Rules(format!("audio refus\u{e9} : {e}")))?
                    .to_json(),
            ),
        };
        self.store
            .save_audio_strips(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the network routes document (`cablepath_signalnet::RouteBook`).
    /// `None` removes it.
    pub fn set_net_routes(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = match json {
            None => None,
            Some(j) => Some(
                cablepath_signalnet::RouteBook::parse(j)
                    .map_err(|e| AppError::Rules(format!("routes refus\u{e9}es : {e}")))?
                    .to_json(),
            ),
        };
        self.store
            .save_net_routes(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Run every stored rigging setup. Empty report when nothing is stored.
    pub fn rigging_report(&self) -> Result<cablepath_rigging::project::Report, AppError> {
        let doc = match self.store.load_rigging().map_err(store_err)? {
            None => cablepath_rigging::project::RiggingProject::default(),
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Rules(format!("rigging illisible : {e}")))?,
        };
        Ok(cablepath_rigging::project::analyze(&doc))
    }

    fn read_avoffice(path: &std::path::Path) -> Result<cablepath_avoffice::Project, AppError> {
        let bytes = std::fs::read(path)
            .map_err(|e| AppError::Rules(format!("AV OFFICE : lecture impossible ({e})")))?;
        cablepath_avoffice::parse(&bytes)
            .map_err(|e| AppError::Rules(format!("AV OFFICE : fichier refus\u{e9} ({e})")))
    }

    pub(crate) fn stored_gear(&self) -> Result<cablepath_gear::Gear, AppError> {
        match self.store.load_gear().map_err(store_err)? {
            None => Ok(cablepath_gear::Gear::default()),
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Rules(format!("\u{e9}quipement illisible : {e}"))),
        }
    }

    pub(crate) fn stored_racks(&self) -> Result<cablepath_rack::Racks, AppError> {
        match self.store.load_racks().map_err(store_err)? {
            None => Ok(cablepath_rack::Racks::default()),
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Rules(format!("baies illisibles : {e}"))),
        }
    }

    fn stored_ip_plan(&self) -> Result<cablepath_ipplan::IpPlan, AppError> {
        match self.store.load_ip_plan().map_err(store_err)? {
            None => Ok(cablepath_ipplan::IpPlan::default()),
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Rules(format!("plan IP illisible : {e}"))),
        }
    }

    /// The stored LED wall project, or an empty one named like the imported project.
    pub(crate) fn stored_led_project(
        &self,
        name: &str,
    ) -> Result<cablepath_ledwall::LedProject, AppError> {
        match self.store.load_led_project().map_err(store_err)? {
            None => Ok(cablepath_ledwall::LedProject {
                name: name.to_string(),
                ..Default::default()
            }),
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Rules(format!("projet mur LED illisible : {e}"))),
        }
    }

    /// Stage an `.avoffice` file against the stored Gear. Reads the file, writes nothing.
    pub fn avoffice_preview(
        &self,
        path: &std::path::Path,
    ) -> Result<cablepath_app_dto::AvofficePreviewDto, AppError> {
        use cablepath_app_dto::{AvofficeItemDto, AvofficePatchDto, AvofficePreviewDto};
        let project = Self::read_avoffice(path)?;
        let gear = self.stored_gear()?;
        let pv = crate::avoffice_import::preview(&project, &gear);
        let mut gear_after = gear.clone();
        crate::avoffice_import::apply(&pv, &mut gear_after);
        let ex = crate::avoffice_import::preview_extra(
            &project,
            &self.stored_racks()?,
            &self.stored_ip_plan()?,
            &gear_after,
            &self.stored_led_project(&project.info.name)?,
        );
        Ok(AvofficePreviewDto {
            project_name: project.info.name.clone(),
            new_items: pv
                .new_items
                .iter()
                .map(|i| AvofficeItemDto {
                    id: i.id.clone(),
                    name: i.name.clone(),
                    ports: i.ports().count(),
                })
                .collect(),
            already_present: pv.already_present.clone(),
            patches: pv
                .patches
                .iter()
                .map(|p| AvofficePatchDto {
                    from: format!("{}:{}", p.from.item, p.from.port),
                    to: format!("{}:{}", p.to.item, p.to.port),
                })
                .collect(),
            rejected: pv.rejected.clone(),
            ports_without_signal: pv.ports_without_signal,
            warnings: pv
                .reader_warnings
                .iter()
                .map(|w| format!("{w:?}"))
                .collect(),
            racks: ex
                .new_racks
                .iter()
                .map(|r| AvofficeItemDto {
                    id: r.id.clone(),
                    name: r.name.clone(),
                    ports: usize::from(r.units),
                })
                .collect(),
            walls: ex
                .new_walls
                .iter()
                .map(|w| AvofficeItemDto {
                    id: w.id.clone(),
                    name: format!(
                        "{} \u{b7} {}\u{d7}{} \u{b7} {}",
                        w.wall.name, w.wall.cols, w.wall.rows, w.panel.name
                    ),
                    ports: w.removed_tiles_not_applied,
                })
                .collect(),
            networks: ex
                .new_networks
                .iter()
                .map(|n| AvofficeItemDto {
                    id: n.id.clone(),
                    name: format!("{} \u{b7} {}", n.name, n.cidr),
                    ports: 0,
                })
                .collect(),
            networks_assumed_24: ex.networks_assumed_24.clone(),
            extra_present: ex
                .racks_present
                .iter()
                .chain(ex.networks_present.iter())
                .chain(ex.walls_present.iter())
                .cloned()
                .collect(),
            extra_rejected: ex
                .racks_rejected
                .iter()
                .chain(ex.networks_rejected.iter())
                .chain(ex.screens_rejected.iter())
                .cloned()
                .collect(),
            slots_placed: ex.slots_placed,
            slots_unplaced: ex.slots_unplaced.clone(),
        })
    }

    /// Apply the import again from the file, leaving out the devices in `skip` (and every
    /// cable that touches one). Repeatable: devices already present are never added twice.
    pub fn avoffice_apply(
        &mut self,
        path: &std::path::Path,
        skip: &[String],
    ) -> Result<WorkspaceStateDto, AppError> {
        let project = Self::read_avoffice(path)?;
        let mut gear = self.stored_gear()?;
        let mut pv = crate::avoffice_import::preview(&project, &gear);
        pv.new_items.retain(|i| !skip.contains(&i.id));
        pv.patches
            .retain(|p| !skip.contains(&p.from.item) && !skip.contains(&p.to.item));
        crate::avoffice_import::apply(&pv, &mut gear);
        cablepath_gear::Gear::check_locks(&self.stored_gear()?, &gear).map_err(AppError::Rules)?;
        let mut racks = self.stored_racks()?;
        let mut plan = self.stored_ip_plan()?;
        let mut led = self.stored_led_project(&project.info.name)?;
        let ex = crate::avoffice_import::preview_extra(&project, &racks, &plan, &gear, &led);
        crate::avoffice_import::apply_extra(&ex, skip, &mut racks, &mut plan, &mut led);
        let gear = serde_json::to_string(&gear)
            .map_err(|e| AppError::Rules(format!("\u{e9}quipement : {e}")))?;
        let racks = (!ex.new_racks.is_empty())
            .then(|| serde_json::to_string(&racks))
            .transpose()
            .map_err(|e| AppError::Rules(format!("baies : {e}")))?;
        let plan = (!ex.new_networks.is_empty())
            .then(|| serde_json::to_string(&plan))
            .transpose()
            .map_err(|e| AppError::Rules(format!("plan IP : {e}")))?;
        let led = (!ex.new_walls.is_empty())
            .then(|| serde_json::to_string(&led))
            .transpose()
            .map_err(|e| AppError::Rules(format!("mur LED : {e}")))?;
        // One transaction: the file is imported whole or not at all.
        self.store
            .save_intake(cablepath_project_store::IntakeDocs {
                gear: Some(&gear),
                racks: racks.as_deref(),
                ip_plan: plan.as_deref(),
                led_project: led.as_deref(),
                ..Default::default()
            })
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the rack document. The text must parse as `cablepath_rack::Racks`; the stored
    /// form is the canonical re-serialisation. Placements of unknown items are kept (the
    /// rack check reports them), never dropped. `None` removes the document.
    pub fn set_racks(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = canonical_doc::<cablepath_rack::Racks>(json, "baies")?;
        self.store
            .save_racks(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the IP plan document (`cablepath_ipplan::IpPlan`). `None` removes it.
    pub fn set_ip_plan(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = canonical_doc::<cablepath_ipplan::IpPlan>(json, "plan IP")?;
        self.store
            .save_ip_plan(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    /// Replace the gear list document (`cablepath_gearlist::GearList`). `None` removes it.
    pub fn set_gear_list(&mut self, json: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        let canonical = canonical_doc::<cablepath_gearlist::GearList>(json, "liste mat\u{e9}riel")?;
        self.store
            .save_gear_list(canonical.as_deref())
            .map_err(store_err)?;
        self.state()
    }

    fn signal_flow_dto(&self) -> Result<SignalFlowDto, AppError> {
        let r = self.store.load_signal_flow().map_err(store_err)?;
        Ok(SignalFlowDto {
            devices: r
                .devices
                .into_iter()
                .map(|(id, name)| SignalDeviceDto { id, name })
                .collect(),
            links: r
                .links
                .into_iter()
                .map(|(cable_id, from, to, signal)| SignalLinkDto {
                    cable_id,
                    from,
                    to,
                    signal,
                })
                .collect(),
            limits: r
                .limits_um
                .into_iter()
                .map(|(signal, max_um)| SignalLimitDto { signal, max_um })
                .collect(),
        })
    }

    /// Replace the signal flow (all or nothing) and return the new state.
    pub fn set_signal_flow(&mut self, f: &SignalFlowDto) -> Result<WorkspaceStateDto, AppError> {
        let rec = cablepath_project_store::SignalFlowRecord {
            devices: f
                .devices
                .iter()
                .map(|d| (d.id.clone(), d.name.clone()))
                .collect(),
            links: f
                .links
                .iter()
                .map(|l| {
                    (
                        l.cable_id.clone(),
                        l.from.clone(),
                        l.to.clone(),
                        l.signal.clone(),
                    )
                })
                .collect(),
            limits_um: f
                .limits
                .iter()
                .map(|l| (l.signal.clone(), l.max_um))
                .collect(),
        };
        self.store.save_signal_flow(&rec).map_err(store_err)?;
        self.state()
    }

    /// Everything the project screen shows.
    pub fn state(&self) -> Result<WorkspaceStateDto, AppError> {
        let (routes, core) = self.cable_list_parts()?;
        let takeoff_groups = crate::grouping::takeoff_groups(&routes, &core);
        let cable_list = ProjectSnapshotDto {
            routes,
            results: core.iter().map(CalculationResultDto::from).collect(),
            summary: (&summarize(&core)).into(),
        };
        let untraced_count = cable_list.routes.iter().filter(|r| !r.traced).count() as u32;
        let plan = match &self.plan {
            Some(p) => {
                let mut st = p.state()?;
                // One list everywhere: the drawing's takeoff shows the whole
                // cable list, untraced lines included.
                st.snapshot = cable_list.clone();
                Some(st)
            }
            None => None,
        };
        let mut st = WorkspaceStateDto {
            project_name: self.name(),
            project_path: self.dir.to_string_lossy().into_owned(),
            scratch: self.scratch,
            drawing_source_id: self.drawing_source_id.clone(),
            drawing_name: self.drawing_name.clone(),
            drawings: self.drawing_dtos(),
            plan,
            inventory: self.inventory.status(),
            inventory_source_id: self.inventory_source_id.clone(),
            slack: self.slack.list(),
            ceiling: self.slack.ceiling().map(|c| {
                let (approved_by, approved_date) = match &c.approval {
                    cablepath_domain::Approval::Approved { by, date } => {
                        (Some(by.clone()), Some(date.clone()))
                    }
                    cablepath_domain::Approval::Pending => (None, None),
                };
                cablepath_app_dto::CeilingDto {
                    height_um: c.height_um,
                    approved_by,
                    approved_date,
                    revision: c.revision,
                }
            }),
            pullsheet_source_id: self.pullsheet_source_id.clone(),
            planned_count: self.planned.len() as u32,
            untraced_count,
            cable_list,
            unrestored: self
                .unmeasured()
                .map(|(r, reason)| UnrestoredRouteDto {
                    route_id: r.route_id.clone(),
                    picks: r.picks.clone(),
                    cable_type: r.cable_type.clone(),
                    reason: reason.clone(),
                    drawing_source_id: r.drawing_source_id.clone(),
                    unmeasured: self.not_read(r),
                })
                .collect(),
            notices: self.notices.clone(),
            measurement: (&self.measurement).into(),
            library: self
                .library
                .dtos(self.inventory.applied(), &self.route_types()),
            sheet_lines: self
                .planned
                .iter()
                .map(|p| sheet_line(p, &self.sheet_edits))
                .collect(),
            sheet_links: self
                .links
                .iter()
                .map(|l| SheetLinkDto {
                    cable_id: l.cable_id.clone(),
                    route_id: l.route_id.clone(),
                })
                .collect(),
            reconciliation: self.reconciliation()?,
            takeoff_groups,
            departments: self.department_dtos()?,
            sections: self.section_dtos()?,
            validation: Vec::new(),
            pull_list: Default::default(),
            validation_history: Vec::new(),
            signal_flow: self.signal_flow_dto()?,
            show: self.show_dto()?,
            cue_list: crate::showcontrol::to_dto(&self.store.load_cue_list().map_err(store_err)?),
            cue_problems: Vec::new(),
            led_project: self.store.load_led_project().map_err(store_err)?,
            gear: self.store.load_gear().map_err(store_err)?,
            racks: self.store.load_racks().map_err(store_err)?,
            ip_plan: self.store.load_ip_plan().map_err(store_err)?,
            gear_list: self.store.load_gear_list().map_err(store_err)?,
            rigging: self.store.load_rigging().map_err(store_err)?,
            audio_strips: self.store.load_audio_strips().map_err(store_err)?,
            net_routes: self.store.load_net_routes().map_err(store_err)?,
            led_import_notes: self.led_import_notes.clone(),
        };
        st.cue_problems = crate::showcontrol::problems(&st.cue_list);
        st.pull_list = self.pull_list_of(&st.cable_list.summary);
        st.validation = crate::validation::validate(&st);
        let accepted: Vec<_> = self
            .store
            .load_dispositions()?
            .into_iter()
            .map(|d| {
                (
                    d.issue_id,
                    d.message,
                    ValidationDispositionDto {
                        reviewer: d.reviewer,
                        reason: d.reason,
                        accepted_at: d.accepted_at,
                    },
                )
            })
            .collect();
        crate::validation::apply_dispositions(&mut st.validation, &accepted);
        st.validation_history = self
            .store
            .disposition_history()?
            .into_iter()
            .map(|h| ValidationHistoryDto {
                issue_id: h.issue_id,
                code: h.code,
                message: h.message,
                action: h.action,
                reviewer: h.reviewer,
                reason: h.reason,
                recorded_at: h.recorded_at,
            })
            .collect();
        Ok(st)
    }

    /// The pull list of a takeoff summary against the applied inventory.
    fn pull_list_of(&self, summary: &cablepath_app_dto::TakeoffSummaryDto) -> PullListDto {
        let needed: Vec<cablepath_inventory::NeededLine> = summary
            .stock
            .iter()
            .map(|l| cablepath_inventory::NeededLine {
                catalog_revision: l.catalog_revision.clone(),
                length_um: l.length_um,
                count: l.count,
            })
            .collect();
        let p = cablepath_inventory::pull_list(self.inventory.applied(), &needed);
        PullListDto::build(&p, summary.unresolved_route_ids.len() as u32)
    }

    /// Accept a warning (implementation plan §7): reviewer and reason are
    /// required, the store stamps the time, and the acceptance is appended
    /// to the history. Only a warning shown now can be accepted: an error is
    /// corrected, never accepted; an info needs nothing. The acceptance holds
    /// for this exact message: if the warning changes, it is open again.
    pub fn accept_validation_issue(
        &mut self,
        issue_id: &str,
        reviewer: &str,
        reason: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let (reviewer, reason) = (reviewer.trim(), reason.trim());
        if reviewer.is_empty() {
            return Err(AppError::Rules(
                "acceptation refusée : indiquez le nom du réviseur".into(),
            ));
        }
        if reason.is_empty() {
            return Err(AppError::Rules(
                "acceptation refusée : indiquez la raison".into(),
            ));
        }
        let st = self.state()?;
        let issue = st
            .validation
            .iter()
            .find(|i| i.id == issue_id)
            .ok_or_else(|| {
                AppError::Rules(format!(
                    "acceptation refusée : {issue_id} n'est plus signalé (déjà corrigé ?)"
                ))
            })?;
        match issue.severity {
            SeverityDto::Warning => {}
            SeverityDto::Error => {
                return Err(AppError::Rules(format!(
                    "acceptation refusée : {} est une erreur ; corrigez-la (une erreur ne s'accepte pas)",
                    issue.code
                )));
            }
            SeverityDto::Info => {
                return Err(AppError::Rules(format!(
                    "acceptation refusée : {} est une information, rien à accepter",
                    issue.code
                )));
            }
        }
        self.store
            .accept_issue(&issue.id, &issue.code, &issue.message, reviewer, reason)?;
        self.state()
    }

    /// Withdraw an acceptance: the warning is open again; the history keeps
    /// who withdrew it. Works even when the warning is no longer shown.
    pub fn withdraw_validation_acceptance(
        &mut self,
        issue_id: &str,
        reviewer: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let reviewer = reviewer.trim();
        if reviewer.is_empty() {
            return Err(AppError::Rules(
                "retrait refusé : indiquez le nom du réviseur".into(),
            ));
        }
        if !self.store.withdraw_issue(issue_id, reviewer)? {
            return Err(AppError::Rules(format!(
                "retrait refusé : aucune acceptation pour {issue_id}"
            )));
        }
        self.state()
    }

    /// The pull sheet against the routes (spec §9). Read-only.
    pub fn reconciliation(&self) -> Result<Vec<ReconFindingDto>, AppError> {
        let (traced, results) = self.measured_lines()?;
        let mut routes: Vec<crate::reconcile::RouteFacts> = traced
            .iter()
            .enumerate()
            .map(|(i, t)| crate::reconcile::RouteFacts {
                route_id: t.route_id.clone(),
                traced: true,
                cable_type: t.cable_type.clone(),
                catalog_missing: results.get(i).is_some_and(|r| {
                    r.findings
                        .iter()
                        .any(|f| f.code == cablepath_domain::codes::STOCK_CATALOG_MISSING)
                }),
            })
            .collect();
        routes.extend(
            self.unmeasured()
                .map(|(r, _)| crate::reconcile::RouteFacts {
                    route_id: r.route_id.clone(),
                    traced: false,
                    cable_type: r.cable_type.clone(),
                    catalog_missing: false,
                }),
        );
        Ok(crate::reconcile::reconcile(
            &self.effective_planned(),
            &routes,
            &self.links,
            self.pullsheet_source_id.is_some(),
        ))
    }

    /// The project's measurement settings.
    pub fn measurement(&self) -> &MeasurementSettings {
        &self.measurement
    }

    /// Save new measurement settings (validated). Display only: no length
    /// changes, so nothing is re-traced.
    /// Sets the language of the files written from now on (the operator's
    /// preference; nothing about the project changes).
    pub fn set_export_lang(&mut self, lang: ExportLang) {
        self.export_lang = lang;
    }

    /// The language exports are written in.
    pub fn export_lang(&self) -> ExportLang {
        self.export_lang
    }

    pub fn set_measurement(
        &mut self,
        dto: &MeasurementSettingsDto,
    ) -> Result<WorkspaceStateDto, AppError> {
        let s = MeasurementSettings::try_from(dto).map_err(AppError::Plan)?;
        self.store.save_measurement(&s)?;
        self.measurement = s;
        self.state()
    }

    fn drawing_id(&self) -> Result<String, AppError> {
        match (&self.drawing_source_id, &self.plan) {
            (Some(id), Some(_)) => Ok(id.clone()),
            _ => Err(AppError::Plan("aucun plan importé".to_string())),
        }
    }

    /// Apply a scale to the open drawing: saved first (with its history),
    /// then every route is re-measured from its picks.
    fn apply_scale(&mut self, scale: Option<DrawingScale>) -> Result<WorkspaceStateDto, AppError> {
        let id = self.drawing_id()?;
        self.store.set_drawing_scale(&id, scale.as_ref())?;
        let plan = self.plan.as_mut().expect("checked by drawing_id");
        let effective = match scale {
            Some(s) => s,
            None => cablepath_cad::header_scale(plan.plan().um_per_unit),
        };
        let failed = plan.set_scale(effective);
        self.unrestored.extend(failed);
        self.commit()?;
        self.state()
    }

    /// Confirm the drawing's units (e.g. `mm`, `in`): one drawing unit is
    /// one of these. Used when the file does not declare them, or declares
    /// them wrongly. Every route is re-measured.
    pub fn confirm_drawing_units(&mut self, unit: &str) -> Result<WorkspaceStateDto, AppError> {
        let unit = LinearUnit::from_code(unit)
            .ok_or_else(|| AppError::Plan(format!("unité inconnue : « {unit} »")))?;
        self.apply_scale(Some(DrawingScale::Units {
            unit,
            origin: ScaleOrigin::UserConfirmed,
        }))
    }

    /// Calibrate the drawing from two picked points (drawing coordinates)
    /// and the real distance between them, typed in any unit (a bare
    /// number uses the project's input unit). Every route is re-measured.
    pub fn calibrate_drawing(
        &mut self,
        a: [f64; 2],
        b: [f64; 2],
        known: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let parsed = self
            .measurement
            .parse(known)
            .map_err(|e| AppError::Plan(format!("distance connue : {e}")))?;
        let cal = Calibration::from_points((a[0], a[1]), (b[0], b[1]), &parsed)
            .map_err(|e| AppError::Plan(format!("étalonnage : {e}")))?;
        self.apply_scale(Some(DrawingScale::Calibrated(cal)))
    }

    /// Drop the confirmed unit or calibration: back to the file header (or
    /// unknown, so every length is unresolved again).
    pub fn clear_drawing_scale(&mut self) -> Result<WorkspaceStateDto, AppError> {
        self.apply_scale(None)
    }

    /// Import (or replace) the project's drawing: the DXF is registered
    /// (read-only copy when `copy`), parsed from the registered file, and
    /// every existing route is traced again on it. Routes that no longer
    /// trace are kept as unrestored. On a parse error nothing changes.
    pub fn import_drawing(
        &mut self,
        path: &Path,
        copy: bool,
    ) -> Result<WorkspaceStateDto, AppError> {
        let (id, name, plan, bytes) = self.register_and_parse(path, copy)?;
        // Replacing the open drawing keeps today's behaviour: its routes are
        // retraced with the same picks on the new one. An already known
        // drawing is simply opened.
        if self.drawings.contains(&id) && self.drawing_source_id.as_ref() != Some(&id) {
            return self.install_plan(id, name, plan, bytes, false);
        }
        self.install_plan(id, name, plan, bytes, true)
    }

    /// Add a drawing to the project and open it. The routes traced on the
    /// drawing that was open stay on it, saved and measured; nothing is
    /// retraced.
    pub fn add_drawing(&mut self, path: &Path, copy: bool) -> Result<WorkspaceStateDto, AppError> {
        let (id, name, plan, bytes) = self.register_and_parse(path, copy)?;
        if self.drawing_source_id.as_ref() == Some(&id) {
            return self.state();
        }
        self.install_plan(id, name, plan, bytes, false)
    }

    /// Open another drawing of the project. Parsed first: if it cannot be
    /// read (missing or changed original) nothing changes.
    pub fn activate_drawing(&mut self, source_id: &str) -> Result<WorkspaceStateDto, AppError> {
        if !self.drawings.iter().any(|d| d == source_id) {
            return Err(AppError::Plan(format!("plan inconnu : {source_id}")));
        }
        if self.drawing_source_id.as_deref() == Some(source_id) {
            return self.state();
        }
        let (name, plan, bytes) = read_drawing(&self.store, source_id)?;
        self.install_plan(source_id.to_string(), name, plan, bytes, false)
    }

    /// Remove a drawing from the project. Refused for the open drawing and
    /// for any drawing that still has routes or shared runs: traced routes
    /// are never deleted by this command.
    pub fn remove_drawing(&mut self, source_id: &str) -> Result<WorkspaceStateDto, AppError> {
        if !self.drawings.iter().any(|d| d == source_id) {
            return Err(AppError::Plan(format!("plan inconnu : {source_id}")));
        }
        if self.drawing_source_id.as_deref() == Some(source_id) {
            return Err(AppError::Plan(
                "ce plan est ouvert : ouvrez un autre plan d'abord".to_string(),
            ));
        }
        let owned = self
            .unrestored
            .iter()
            .filter(|(r, _)| r.drawing_source_id.as_deref() == Some(source_id))
            .count();
        let runs = self
            .runs
            .iter()
            .filter(|r| r.drawing_source_id.as_deref() == Some(source_id))
            .count();
        if owned + runs > 0 {
            return Err(AppError::Plan(format!(
                "ce plan porte {owned} câble(s) et {runs} parcours commun(s) : retirez-les d'abord"
            )));
        }
        self.drawings.retain(|d| d != source_id);
        self.commit()?;
        self.state()
    }

    /// Register a drawing file (a copy or a link) and read it.
    fn register_and_parse(
        &mut self,
        path: &Path,
        copy: bool,
    ) -> Result<(String, String, cablepath_cad::Plan, u64), AppError> {
        // Check the file the same way as opening a drawing (path, size, DXF).
        PlanSession::open_dxf(path)?;
        let policy = if copy {
            SourcePolicy::Copy
        } else {
            SourcePolicy::Link
        };
        let reg = self.store.register_source(path, policy)?;
        // A scale set earlier for this exact file (same registered id) still
        // applies; a different file starts from its own header.
        let (name, plan, bytes) = read_drawing(&self.store, &reg.source.id)?;
        Ok((reg.source.id, name, plan, bytes))
    }

    /// The drawing list for the screen: names, which is open, counts.
    fn drawing_dtos(&self) -> Vec<cablepath_app_dto::DrawingDto> {
        let traced = self.plan.as_ref().map_or(0, |p| p.list_routes().len()) as u32;
        self.drawings
            .iter()
            .map(|id| {
                let active = self.drawing_source_id.as_deref() == Some(id.as_str());
                let parked = self
                    .unrestored
                    .iter()
                    .filter(|(r, _)| r.drawing_source_id.as_deref() == Some(id.as_str()))
                    .count() as u32;
                cablepath_app_dto::DrawingDto {
                    source_id: id.clone(),
                    name: if active {
                        self.drawing_name.clone().unwrap_or_else(|| id.clone())
                    } else {
                        self.drawing_label(id)
                    },
                    active,
                    route_count: parked + if active { traced } else { 0 },
                    run_count: self
                        .runs
                        .iter()
                        .filter(|r| r.drawing_source_id.as_deref() == Some(id.as_str()))
                        .count() as u32,
                }
            })
            .collect()
    }

    /// File name of a registered drawing (its id when it cannot be read).
    fn drawing_label(&self, id: &str) -> String {
        self.store
            .source_with_path(id)
            .map(|(s, _)| s.original_name)
            .unwrap_or_else(|_| id.to_string())
    }

    /// True for a route whose closed drawing was not read yet.
    fn not_read(&self, r: &TracedRecord) -> bool {
        r.drawing_source_id.as_ref().is_some_and(|d| {
            self.drawing_source_id.as_ref() != Some(d)
                && self.drawings.contains(d)
                && !self.closed_read.contains(d)
                && !self.closed_failed.contains(d)
        })
    }

    /// Routes of other drawings, with the reason they have no length until
    /// their drawing is read ([`Self::measure_closed`]).
    fn parked(&self, records: Vec<TracedRecord>) -> Vec<(TracedRecord, String)> {
        records
            .into_iter()
            .map(|r| {
                let reason = match r.drawing_source_id.as_deref() {
                    Some(d) => {
                        format!(
                            "tracé sur le plan {}, pas encore mesuré",
                            self.drawing_label(d)
                        )
                    }
                    None => "plan inconnu".to_string(),
                };
                (r, reason)
            })
            .collect()
    }

    /// Make `plan` the open drawing. With `replace` the routes of the open
    /// drawing are retraced onto it (same picks, with a notice); otherwise
    /// they stay on their drawing and the target's own routes are restored.
    fn install_plan(
        &mut self,
        id: String,
        name: String,
        plan: cablepath_cad::Plan,
        bytes: u64,
        replace: bool,
    ) -> Result<WorkspaceStateDto, AppError> {
        let old = self.drawing_source_id.clone();
        let mut records = self
            .plan
            .as_ref()
            .map(PlanSession::records)
            .unwrap_or_default();
        for r in &mut records {
            if r.drawing_source_id.is_none() {
                r.drawing_source_id = old.clone();
            }
        }
        // The drawing that closes keeps its measured routes.
        if let (false, Some(o), Some(p)) = (replace, &old, self.plan.take()) {
            self.keep_closed(o, p);
        }
        let mut reasons: BTreeMap<String, String> = BTreeMap::new();
        for (r, why) in self.unrestored.drain(..) {
            reasons.insert(r.route_id.clone(), why);
            records.push(r);
        }
        let from = if replace {
            old.as_deref()
        } else {
            Some(id.as_str())
        };
        let (mut mine, other): (Vec<TracedRecord>, Vec<TracedRecord>) = records
            .into_iter()
            .partition(|r| belongs_to(&r.drawing_source_id, from));
        if replace {
            // They move to the new drawing and get its id when saved.
            for r in &mut mine {
                r.drawing_source_id = None;
            }
            for r in &mut self.runs {
                if r.drawing_source_id == old {
                    r.drawing_source_id = None;
                }
            }
        }
        let retraced = mine.len();
        let mut session = PlanSession::from_plan(plan, false);
        session.set_inventory(self.inventory.applied().cloned());
        session.set_slack_settings(self.slack.clone());
        session.set_runs(own_runs(
            &self.runs,
            if replace { None } else { Some(id.as_str()) },
        ));
        session.set_library(self.library.types().to_vec());
        self.unrestored = session.restore(&mine);
        for r in &mine {
            self.closed.remove(&r.route_id);
        }
        self.closed_read.remove(&id);
        self.closed_failed.remove(&id);
        let mut parked = self.parked(other);
        for (r, why) in &mut parked {
            // A route that failed on a drawing already read keeps the reason.
            if !self.not_read(r)
                && let Some(w) = reasons.remove(&r.route_id)
            {
                *why = w;
            }
        }
        self.unrestored.extend(parked);
        self.plan = Some(session);
        let changed = replace && old.as_ref().is_some_and(|o| *o != id);
        self.notices.clear();
        if let Some(n) = large_drawing_notice(&name, bytes) {
            self.notices.push(n);
        }
        if changed && retraced > 0 {
            let failed = self
                .unrestored
                .iter()
                .filter(|(r, _)| r.drawing_source_id.is_none())
                .count();
            self.notices.push(format!(
                "nouveau plan {name} : {} câble(s) retracé(s) avec les mêmes points ; vérifiez les longueurs (CRITIC DT-022 #6)",
                retraced - failed
            ));
        }
        // The drawing list: a replaced drawing gives its place to the new one.
        if !self.drawings.contains(&id) {
            match old
                .as_ref()
                .and_then(|o| self.drawings.iter().position(|d| d == o))
            {
                Some(i) if replace => self.drawings[i] = id.clone(),
                _ => self.drawings.push(id.clone()),
            }
        }
        self.drawing_source_id = Some(id);
        self.drawing_name = Some(name);
        for (r, _) in &mut self.unrestored {
            if r.drawing_source_id.is_none() {
                r.drawing_source_id = self.drawing_source_id.clone();
            }
        }
        self.measure_closed(false);
        self.commit()?;
        self.state()
    }

    /// Trace the next `C-nnn` cable through the picked snap ids. Ids are
    /// never reused, even after a delete.
    pub fn trace(&mut self, picks: &[String]) -> Result<WorkspaceStateDto, AppError> {
        self.trace_in(picks, None)
    }

    /// Trace a new cable in the department a typed name stands for, creating
    /// it (in `color`) when it does not exist. An invalid name or colour is
    /// refused before anything is traced or created.
    pub fn trace_in_named_department(
        &mut self,
        picks: &[String],
        name: &str,
        color: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 40 {
            return Err(AppError::Inventory(
                "nom de département : 1 à 40 caractères".into(),
            ));
        }
        cablepath_project_store::check_cable_color(color).map_err(store_err)?;
        // Check the picks first so a bad trace leaves no new department.
        self.plan_mut()?;
        let dept = self
            .store
            .ensure_cable_department(name, color)
            .map_err(store_err)?;
        self.trace_in(picks, Some(&dept.key))
    }

    /// Trace a new cable and put it in a department (`None`: unassigned).
    /// An unknown department is refused before anything is traced.
    pub fn trace_in(
        &mut self,
        picks: &[String],
        department: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if let Some(key) = department {
            let known = self.store.cable_departments().map_err(store_err)?;
            if !known.iter().any(|d| d.key == key) {
                return Err(AppError::Inventory(format!("département inconnu : {key}")));
            }
        }
        let mut reserved: Vec<String> = self
            .unrestored
            .iter()
            .map(|(r, _)| r.route_id.clone())
            .collect();
        reserved.extend(self.planned.iter().map(|p| p.cable_id.clone()));
        reserved.push(format!("C-{:03}", self.next_route_number.saturating_sub(1)));
        let plan = self.plan_mut()?;
        let id = plan.next_route_id(&reserved);
        plan.trace_as(&id, picks)?;
        plan.set_departments(std::slice::from_ref(&id), department)?;
        if let Some(n) = id.strip_prefix("C-").and_then(|n| n.parse::<u32>().ok()) {
            self.next_route_number = self.next_route_number.max(n + 1);
        }
        self.commit()?;
        self.state()
    }

    /// The three lines printed on each cable label.
    pub fn label_template(&self) -> Result<Vec<String>, AppError> {
        Ok(self.store.label_lines().map_err(store_err)?.to_vec())
    }

    /// Set the label lines (1 to 80 characters each; first line is bold).
    /// A `{field}` that labels do not have is refused, so a typo never
    /// prints as literal text.
    pub fn set_label_template(&mut self, lines: &[String]) -> Result<Vec<String>, AppError> {
        for l in lines {
            let unknown = cablepath_export::unknown_fields(l);
            if !unknown.is_empty() {
                return Err(AppError::Export(format!(
                    "champ d'étiquette inconnu : {} (champs : {})",
                    unknown.join(", "),
                    cablepath_export::LABEL_FIELDS.join(", ")
                )));
            }
        }
        Ok(self
            .store
            .set_label_lines(lines)
            .map_err(store_err)?
            .to_vec())
    }

    /// The project's cable ID pattern (empty = `C-nnn`).
    pub fn cable_id_pattern(&self) -> Result<String, AppError> {
        self.store.cable_id_pattern().map_err(store_err)
    }

    /// Set the cable ID pattern, e.g. `{DEPT}-{TYPE}-{nnn}`. Cables that
    /// already have an id keep it.
    pub fn set_cable_id_pattern(&mut self, pattern: &str) -> Result<String, AppError> {
        self.store.set_cable_id_pattern(pattern).map_err(store_err)
    }

    /// Trace a new cable with its department and cable type known, issuing
    /// its id from the project's pattern (`AUD-XLR-001`). Without a pattern,
    /// or when the pattern needs a department or type that is not given, the
    /// cable gets the next `C-nnn` (the type is still applied). Everything is
    /// checked before anything is traced.
    pub fn trace_with_rule(
        &mut self,
        picks: &[String],
        department: Option<&str>,
        cable_type: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        use cablepath_project_store::cable_ids;
        let pattern = self.store.cable_id_pattern().map_err(store_err)?;
        let mut dept_code = None;
        if let Some(key) = department {
            let known = self.store.cable_departments().map_err(store_err)?;
            let d = known
                .iter()
                .find(|d| d.key == key)
                .ok_or_else(|| AppError::Inventory(format!("département inconnu : {key}")))?;
            dept_code = Some(d.key.clone());
        }
        let family = match cable_type.map(str::trim).filter(|t| !t.is_empty()) {
            Some(t) => self.plan_mut()?.check_cable_type(t)?,
            None => None,
        };
        let prefix = if pattern.is_empty() {
            None
        } else {
            cable_ids::prefix_of(&pattern, dept_code.as_deref(), family.as_deref())
        };
        let Some(prefix) = prefix else {
            self.trace_in(picks, department)?;
            if let Some(f) = &family {
                // the cable just traced is the last one of the open plan
                let id = self
                    .plan_mut()?
                    .records()
                    .last()
                    .map(|r| r.route_id.clone())
                    .ok_or_else(|| AppError::Plan("aucun câble tracé".into()))?;
                self.plan_mut()?.set_route_cable_type(&id, Some(f))?;
                self.commit()?;
            }
            return self.state();
        };
        let mut reserved: Vec<String> = self
            .unrestored
            .iter()
            .map(|(r, _)| r.route_id.clone())
            .collect();
        reserved.extend(self.planned.iter().map(|p| p.cable_id.clone()));
        let traced: Vec<String> = self
            .plan_mut()?
            .records()
            .into_iter()
            .map(|r| r.route_id)
            .collect();
        let floor = reserved
            .iter()
            .chain(traced.iter())
            .filter_map(|id| {
                let rest = id.strip_prefix(prefix.as_str())?;
                let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
                digits.parse::<u32>().ok()
            })
            .max()
            .unwrap_or(0);
        let mut floor = floor;
        let id = loop {
            let n = self
                .store
                .issue_cable_number(&prefix, floor)
                .map_err(store_err)?;
            let id = cable_ids::render(&pattern, &prefix, n);
            if !reserved.contains(&id) && !self.plan_mut()?.has_route(&id) {
                break id;
            }
            floor = n;
        };
        let plan = self.plan_mut()?;
        plan.trace_as(&id, picks)?;
        plan.set_departments(std::slice::from_ref(&id), department)?;
        if let Some(f) = &family {
            plan.set_route_cable_type(&id, Some(f))?;
        }
        self.commit()?;
        self.state()
    }

    /// Trace a pull sheet line: the route takes the sheet's cable id, its
    /// notes, and its cable type when that exact family (ignoring case) is
    /// in the applied inventory; otherwise the type is left for the
    /// operator to pick, with a notice. Nothing is matched loosely.
    pub fn trace_planned(
        &mut self,
        cable_id: &str,
        picks: &[String],
    ) -> Result<WorkspaceStateDto, AppError> {
        let p = self
            .effective_planned()
            .into_iter()
            .find(|p| p.cable_id == cable_id)
            .ok_or_else(|| AppError::UnknownRoute(cable_id.to_string()))?;
        if self.unrestored.iter().any(|(r, _)| r.route_id == cable_id) {
            return Err(AppError::Plan(format!(
                "le câble {cable_id} a un tracé enregistré non retracé : retirez-le d'abord"
            )));
        }
        let family = crate::library::assignable(
            self.library.types(),
            self.inventory.applied(),
            &p.cable_type,
        )
        .filter(|_| !p.cable_type.trim().is_empty());
        let plan = self.plan_mut()?;
        plan.trace_as(cable_id, picks)?;
        if let Some(f) = &family {
            plan.set_route_cable_type(cable_id, Some(f))?;
        }
        plan.set_route_notes(cable_id, &p.notes)?;
        self.add_link(cable_id, cable_id);
        if family.is_none() && !p.cable_type.trim().is_empty() {
            self.notices.push(format!(
                "{cable_id} : type « {} » de la feuille absent de la bibliothèque et de l'inventaire ; choisissez le type de câble",
                p.cable_type.trim()
            ));
        }
        self.commit()?;
        self.state()
    }

    pub fn undo_last(&mut self) -> Result<WorkspaceStateDto, AppError> {
        let before = self.route_ids();
        self.plan_mut()?.undo_last();
        let after = self.route_ids();
        self.links
            .retain(|l| !before.contains(&l.route_id) || after.contains(&l.route_id));
        self.commit()?;
        self.state()
    }

    /// Every route id: traced, then saved but not restored.
    fn route_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .plan
            .as_ref()
            .map(|p| p.list_routes().into_iter().map(|r| r.route_id).collect())
            .unwrap_or_default();
        ids.extend(self.unrestored.iter().map(|(r, _)| r.route_id.clone()));
        ids
    }

    fn add_link(&mut self, cable_id: &str, route_id: &str) {
        if !self
            .links
            .iter()
            .any(|l| l.cable_id == cable_id && l.route_id == route_id)
        {
            self.links.push(SheetLinkRecord {
                cable_id: cable_id.to_string(),
                route_id: route_id.to_string(),
            });
        }
    }

    /// The sheet lines with the operator's edits applied: what tracing,
    /// the cable list and reconciliation read. The sheet's own values stay
    /// untouched in `planned`.
    fn effective_planned(&self) -> Vec<PlannedRecord> {
        let mut out = self.planned.clone();
        for e in &self.sheet_edits {
            if let Some(p) = out.iter_mut().find(|p| p.cable_id == e.cable_id)
                && let Some(v) = sheet_field_mut(p, &e.field)
            {
                *v = e.value.clone();
            }
        }
        out
    }

    /// Edit one value of a sheet line (spec §9: original and edited values
    /// stay apart). The sheet's value is kept; the edit is saved beside it
    /// and recorded in the edit history. Editing back to the sheet's value
    /// removes the edit. The cable id and the sheet's length (evidence
    /// only) cannot be edited.
    pub fn edit_sheet_value(
        &mut self,
        cable_id: &str,
        field: &str,
        value: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let label = sheet_field_label(field).ok_or_else(|| {
            AppError::Plan(format!("champ « {field} » non modifiable sur la feuille"))
        })?;
        let mut line = self
            .planned
            .iter()
            .find(|p| p.cable_id == cable_id)
            .cloned()
            .ok_or_else(|| AppError::Plan(format!("ligne {cable_id} absente de la feuille")))?;
        let value = value.trim().to_string();
        let original = sheet_field_mut(&mut line, field)
            .map(|v| v.clone())
            .unwrap_or_default();
        let at = self
            .sheet_edits
            .iter()
            .position(|e| e.cable_id == cable_id && e.field == field);
        match at {
            _ if value == original && at.is_none() => {
                return Err(AppError::Plan(format!(
                    "{cable_id} · {label} : valeur identique à la feuille, rien à modifier"
                )));
            }
            Some(i) if value == original => {
                self.sheet_edits.remove(i);
            }
            Some(i) => {
                self.sheet_edits[i].value = value;
                self.sheet_edits[i].original = original;
            }
            None => self.sheet_edits.push(SheetEditRecord {
                cable_id: cable_id.to_string(),
                field: field.to_string(),
                value,
                original,
            }),
        }
        self.commit()?;
        self.state()
    }

    /// Set De or À on many pull sheet lines in one save (spec §10 bulk
    /// source/destination editing). Each change is a manual edit (9f): the
    /// sheet's own value is kept and the edit history records it.
    /// `value: None` puts the sheet's value back on the listed lines.
    /// All or nothing: refused for an empty selection, a field other than
    /// `from`/`to`, or an id that is not a pull sheet line (a traced
    /// route's De/À come from the drawing; named in the message). Lines
    /// already at that value are left as they are; refused when no line
    /// would change.
    pub fn edit_sheet_values_many(
        &mut self,
        cable_ids: &[String],
        field: &str,
        value: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if cable_ids.is_empty() {
            return Err(AppError::Plan("aucun câble sélectionné".into()));
        }
        if field != "from" && field != "to" {
            return Err(AppError::Plan(format!(
                "champ « {field} » : seuls De et À se modifient en lot"
            )));
        }
        let label = if field == "from" { "De" } else { "À" };
        let not_sheet: Vec<&str> = cable_ids
            .iter()
            .filter(|id| !self.planned.iter().any(|p| &p.cable_id == *id))
            .map(String::as_str)
            .collect();
        if !not_sheet.is_empty() {
            return Err(AppError::Plan(format!(
                "{label} non modifié : pas des lignes de la feuille de tirage ({}). Pour un parcours tracé, De et À viennent du plan",
                not_sheet.join(", ")
            )));
        }
        let value = value.map(|v| v.trim().to_string());
        let mut edits = self.sheet_edits.clone();
        let mut changed = 0usize;
        let mut seen: Vec<&str> = Vec::new();
        for id in cable_ids {
            if seen.contains(&id.as_str()) {
                continue;
            }
            seen.push(id);
            let mut line = self
                .planned
                .iter()
                .find(|p| &p.cable_id == id)
                .cloned()
                .expect("checked above");
            let original = sheet_field_mut(&mut line, field)
                .map(|v| v.clone())
                .unwrap_or_default();
            let at = edits
                .iter()
                .position(|e| &e.cable_id == id && e.field == field);
            match (value.as_ref(), at) {
                (None, Some(i)) => {
                    edits.remove(i);
                    changed += 1;
                }
                (None, None) => {}
                (Some(v), Some(i)) if *v == original => {
                    edits.remove(i);
                    changed += 1;
                }
                (Some(v), None) if *v == original => {}
                (Some(v), Some(i)) => {
                    if edits[i].value != *v {
                        edits[i].value = v.clone();
                        edits[i].original = original;
                        changed += 1;
                    }
                }
                (Some(v), None) => {
                    edits.push(SheetEditRecord {
                        cable_id: id.clone(),
                        field: field.to_string(),
                        value: v.clone(),
                        original,
                    });
                    changed += 1;
                }
            }
        }
        if changed == 0 {
            return Err(AppError::Plan(match value {
                Some(_) => format!("{label} : déjà cette valeur sur chaque ligne, rien à modifier"),
                None => format!("{label} : aucune modification à annuler sur ces lignes"),
            }));
        }
        self.sheet_edits = edits;
        self.commit()?;
        self.state()
    }

    /// Remove an edit: the value is the sheet's again (recorded in the
    /// edit history).
    pub fn revert_sheet_value(
        &mut self,
        cable_id: &str,
        field: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let i = self
            .sheet_edits
            .iter()
            .position(|e| e.cable_id == cable_id && e.field == field)
            .ok_or_else(|| {
                AppError::Plan(format!(
                    "{cable_id} · {} : aucune modification à annuler",
                    sheet_field_label(field).unwrap_or(field)
                ))
            })?;
        self.sheet_edits.remove(i);
        self.commit()?;
        self.state()
    }

    /// Link a pull sheet line to a route (spec §9: one line may have
    /// several routes, one route may serve several lines).
    pub fn link_route(
        &mut self,
        cable_id: &str,
        route_id: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        if !self.planned.iter().any(|p| p.cable_id == cable_id) {
            return Err(AppError::Plan(format!(
                "ligne {cable_id} absente de la feuille de tirage"
            )));
        }
        if !self.route_ids().iter().any(|r| r == route_id) {
            return Err(AppError::UnknownRoute(route_id.to_string()));
        }
        if self
            .links
            .iter()
            .any(|l| l.cable_id == cable_id && l.route_id == route_id)
        {
            return Err(AppError::Plan(format!(
                "{route_id} est déjà lié à la ligne {cable_id}"
            )));
        }
        self.add_link(cable_id, route_id);
        self.commit()?;
        self.state()
    }

    /// Remove one link. The route and the line stay. A route traced from a
    /// line keeps that line (it carries its id): remove the route instead.
    pub fn unlink_route(
        &mut self,
        cable_id: &str,
        route_id: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        if cable_id == route_id {
            return Err(AppError::Plan(format!(
                "{route_id} porte l'identifiant de la ligne : retirez le parcours plutôt que le lien"
            )));
        }
        let before = self.links.len();
        self.links
            .retain(|l| !(l.cable_id == cable_id && l.route_id == route_id));
        if self.links.len() == before {
            return Err(AppError::Plan(format!(
                "{route_id} n'est pas lié à la ligne {cable_id}"
            )));
        }
        self.commit()?;
        self.state()
    }

    /// Remove one cable's route (traced or unrestored). A pull sheet line
    /// stays on the list as "not traced"; it leaves only with a new sheet.
    pub fn remove_route(&mut self, route_id: &str) -> Result<WorkspaceStateDto, AppError> {
        if let Some(i) = self
            .unrestored
            .iter()
            .position(|(r, _)| r.route_id == route_id)
        {
            self.unrestored.remove(i);
            self.closed.remove(route_id);
        } else {
            self.plan_mut()?.remove_route(route_id)?;
        }
        // The route is gone, so are its own links (lines stay).
        self.links.retain(|l| l.route_id != route_id);
        self.commit()?;
        self.state()
    }

    /// Edit a traced route: re-trace it through new picks (moved, inserted
    /// or deleted points). The route keeps its id, cable type and notes and
    /// is re-measured; on error nothing changes.
    pub fn edit_route(
        &mut self,
        route_id: &str,
        picks: &[String],
    ) -> Result<WorkspaceStateDto, AppError> {
        self.plan_mut()?.retrace(route_id, picks)?;
        self.commit()?;
        self.state()
    }

    /// Make the start of a traced route a shared run: its picks up to
    /// `upto` (index, at least 1) become run `PC-nn` and the route uses it
    /// through a `s:PC-nn` pick. The route's geometry and length do not
    /// change; other cables can then use the run.
    pub fn create_run_from_route(
        &mut self,
        route_id: &str,
        upto: usize,
        name: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        let picks = self.plan_mut()?.route_picks(route_id)?.to_vec();
        if picks
            .iter()
            .any(|p| p.starts_with(cablepath_app_dto::picks::RUN_PREFIX))
        {
            return Err(AppError::Plan(format!(
                "le câble {route_id} utilise déjà un parcours commun"
            )));
        }
        if upto < 1 || upto >= picks.len() {
            return Err(AppError::Plan(
                "un parcours commun va du premier point à un point suivant du tracé".to_string(),
            ));
        }
        let run_id = format!("PC-{:02}", self.next_run_number);
        let name = name.trim();
        if name.chars().count() > 80 {
            return Err(AppError::Plan(
                "nom trop long (80 caractères au plus)".to_string(),
            ));
        }
        let mut runs = self.runs.clone();
        runs.push(SharedRunRecord {
            run_id: run_id.clone(),
            name: if name.is_empty() {
                run_id.clone()
            } else {
                name.to_string()
            },
            picks: picks[..=upto].to_vec(),
            drawing_source_id: self.drawing_source_id.clone(),
        });
        let mut route = vec![cablepath_app_dto::picks::run_pick_id(&run_id, false)];
        route.extend(picks[upto + 1..].iter().cloned());
        let active = self.drawing_source_id.clone();
        let plan = self.plan_mut()?;
        plan.replace_runs(own_runs(&runs, active.as_deref()))?;
        if let Err(e) = plan.retrace(route_id, &route) {
            // Cannot happen (same points), but never leave half a change.
            let old = own_runs(&self.runs, active.as_deref());
            self.plan_mut()?.replace_runs(old)?;
            return Err(e);
        }
        self.runs = runs;
        self.next_run_number += 1;
        self.commit()?;
        self.state()
    }

    /// Edit a shared run's picks: every cable on it is re-measured. All or
    /// nothing (see `PlanSession::replace_runs`).
    pub fn edit_run(
        &mut self,
        run_id: &str,
        picks: &[String],
    ) -> Result<WorkspaceStateDto, AppError> {
        let mut runs = self.runs.clone();
        let run = runs
            .iter_mut()
            .find(|r| r.run_id == run_id)
            .ok_or_else(|| AppError::Plan(format!("parcours commun inconnu : {run_id}")))?;
        let active = self.drawing_source_id.clone();
        // It could not be traced on the open drawing, and its cables would
        // keep a length measured on the old points.
        if !belongs_to(&run.drawing_source_id, active.as_deref()) {
            return Err(AppError::Plan(format!(
                "le parcours commun {run_id} est sur un autre plan : ouvrez ce plan pour le modifier"
            )));
        }
        run.picks = picks.to_vec();
        self.plan_mut()?
            .replace_runs(own_runs(&runs, active.as_deref()))?;
        self.runs = runs;
        self.commit()?;
        self.state()
    }

    /// Rename a shared run (display only).
    pub fn rename_run(&mut self, run_id: &str, name: &str) -> Result<WorkspaceStateDto, AppError> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(AppError::Plan(
                "nom requis (80 caractères au plus)".to_string(),
            ));
        }
        let run = self
            .runs
            .iter_mut()
            .find(|r| r.run_id == run_id)
            .ok_or_else(|| AppError::Plan(format!("parcours commun inconnu : {run_id}")))?;
        run.name = name.to_string();
        if let Some(plan) = self.plan.as_mut() {
            plan.set_runs(own_runs(&self.runs, self.drawing_source_id.as_deref()));
        }
        self.commit()?;
        self.state()
    }

    /// Remove a shared run. Cables that used it keep its points as their
    /// own (same geometry, same lengths). Refused while an unrestored route
    /// uses it, since that route could not be re-traced to check it.
    pub fn remove_run(&mut self, run_id: &str) -> Result<WorkspaceStateDto, AppError> {
        if !self.runs.iter().any(|r| r.run_id == run_id) {
            return Err(AppError::Plan(format!(
                "parcours commun inconnu : {run_id}"
            )));
        }
        if let Some((r, _)) = self.unrestored.iter().find(|(r, _)| {
            cablepath_app_dto::picks::runs_used(&r.picks)
                .iter()
                .any(|x| x == run_id)
        }) {
            return Err(AppError::Plan(format!(
                "le câble non restauré {} utilise {run_id} : retirez-le d'abord",
                r.route_id
            )));
        }
        let runs: Vec<SharedRunRecord> = self
            .runs
            .iter()
            .filter(|r| r.run_id != run_id)
            .cloned()
            .collect();
        if let Some(plan) = self.plan.as_mut() {
            plan.inline_run(run_id);
            plan.replace_runs(own_runs(&runs, self.drawing_source_id.as_deref()))?;
        }
        self.runs = runs;
        self.commit()?;
        self.state()
    }

    /// Cable type of every route (traced and unrestored), for counts.
    fn route_types(&self) -> Vec<Option<String>> {
        let mut v: Vec<Option<String>> = self
            .plan
            .as_ref()
            .map(|p| p.cable_types().to_vec())
            .unwrap_or_default();
        v.extend(self.unrestored.iter().map(|(r, _)| r.cable_type.clone()));
        v
    }

    /// Push the library to the plan session, save, and return the state.
    fn library_changed(&mut self) -> Result<WorkspaceStateDto, AppError> {
        if let Some(plan) = self.plan.as_mut() {
            plan.set_library(self.library.types().to_vec());
        }
        self.commit()?;
        self.state()
    }

    /// Add a cable type to the project library.
    pub fn create_cable_type(
        &mut self,
        input: &CableTypeInputDto,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.library.create(input, &self.measurement)?;
        self.library_changed()
    }

    /// Edit a cable type (revision + 1). A rename follows on every route
    /// that uses the type; their lengths are recalculated with the new
    /// standard lengths.
    pub fn update_cable_type(
        &mut self,
        type_id: &str,
        input: &CableTypeInputDto,
    ) -> Result<WorkspaceStateDto, AppError> {
        let new = input.name.trim().to_string();
        // A rename carries the type's own slack rule along; check first so
        // a refusal changes nothing.
        let mut slack = self.slack.clone();
        if let Some(old) = self
            .library
            .types()
            .iter()
            .find(|t| t.type_id == type_id)
            .map(|t| t.name.clone())
        {
            slack.rename(&old, &new)?;
        }
        let old = self.library.update(type_id, input, &self.measurement)?;
        if slack != self.slack {
            self.slack = slack;
            if let Some(plan) = self.plan.as_mut() {
                plan.set_slack_settings(self.slack.clone());
            }
        }
        if old != new {
            if let Some(plan) = self.plan.as_mut() {
                plan.rename_cable_type(&old, &new);
            }
            for (r, _) in &mut self.unrestored {
                if r.cable_type
                    .as_deref()
                    .is_some_and(|t| crate::library::names_match(t, &old))
                {
                    r.cable_type = Some(new.clone());
                }
            }
        }
        self.library_changed()
    }

    pub fn duplicate_cable_type(&mut self, type_id: &str) -> Result<WorkspaceStateDto, AppError> {
        self.library.duplicate(type_id)?;
        self.library_changed()
    }

    /// Archive or restore a cable type. Routes keep an archived type.
    pub fn archive_cable_type(
        &mut self,
        type_id: &str,
        archived: bool,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.library.set_archived(type_id, archived)?;
        self.library_changed()
    }

    /// Read a library file (export or company template) and show what it
    /// would change. Nothing is applied. A file with any bad row cannot be
    /// applied: the preview lists every error.
    pub fn preview_library(&mut self, path: &Path) -> Result<LibraryPreviewDto, AppError> {
        self.pending_library = None;
        let bytes = read_library_file(path)?;
        let file_name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut after = self.library.clone();
        // Every problem at once: unreadable rows, then what the merge
        // refuses among the readable ones, in file order.
        let (rows, errors) = match crate::library_csv::parse(&bytes, &self.measurement) {
            Err(fatal) => (Vec::new(), fatal),
            Ok((rows, mut errors)) => match after.import(&rows, &self.measurement) {
                Ok(outcomes) if errors.is_empty() => (outcomes, errors),
                Ok(_) => {
                    crate::library_csv::sort_by_line(&mut errors);
                    (Vec::new(), errors)
                }
                Err(more) => {
                    errors.extend(more);
                    crate::library_csv::sort_by_line(&mut errors);
                    (Vec::new(), errors)
                }
            },
        };
        let named: Vec<String> = rows.iter().map(|r| r.type_id.clone()).collect();
        let preview = LibraryPreviewDto {
            file_name,
            rows: rows
                .iter()
                .map(|o| LibraryImportRowDto {
                    line: o.line,
                    type_id: o.type_id.clone(),
                    name: o.name.clone(),
                    change: o.change.code().to_string(),
                    fields: o.fields.clone(),
                })
                .collect(),
            kept: if errors.is_empty() {
                self.library
                    .types()
                    .iter()
                    .filter(|t| !named.contains(&t.type_id))
                    .map(|t| format!("{} {}", t.type_id, t.name))
                    .collect()
            } else {
                Vec::new()
            },
            errors,
        };
        if preview.can_apply() {
            self.pending_library = Some(PendingLibrary {
                path: path.to_path_buf(),
                bytes,
                before: self.library.types().to_vec(),
                after,
            });
        }
        Ok(preview)
    }

    /// Apply the staged library file in one step. Refused when the file or
    /// the project's library changed since the preview. The file is kept in
    /// the project as a read-only source copy (unless it already is in it).
    pub fn apply_library(&mut self) -> Result<WorkspaceStateDto, AppError> {
        let pending = self.pending_library.take().ok_or_else(|| {
            lib_err("aucun aperçu à appliquer : prévisualisez d'abord un fichier")
        })?;
        if read_library_file(&pending.path)? != pending.bytes {
            return Err(lib_err(
                "le fichier a changé depuis l'aperçu ; prévisualisez-le à nouveau",
            ));
        }
        if self.library.types() != pending.before.as_slice() {
            return Err(lib_err(
                "la bibliothèque a changé depuis l'aperçu ; prévisualisez à nouveau",
            ));
        }
        let inside = std::fs::canonicalize(&pending.path)
            .ok()
            .zip(std::fs::canonicalize(&self.dir).ok())
            .is_some_and(|(f, d)| f.starts_with(d));
        if !inside {
            self.store
                .register_source(&pending.path, SourcePolicy::Copy)
                .map_err(store_err)?;
        }
        // Renames cannot happen here (types are matched by name), so the
        // routes keep their type names.
        self.library = pending.after;
        self.library_changed()
    }

    pub fn cancel_library(&mut self) {
        self.pending_library = None;
    }

    /// Write the library as CSV: to `<project>/exports/` (`dest: None`) or
    /// to `dest`, a `.csv` path outside the project (a company template).
    /// Never replaces an existing file.
    pub fn export_library(
        &self,
        dest: Option<&Path>,
        generated_at: &str,
    ) -> Result<LibraryExportDto, AppError> {
        if self.library.types().is_empty() {
            return Err(AppError::Export(
                "la bibliothèque est vide : rien à exporter".into(),
            ));
        }
        let csv = crate::library_csv::to_csv(self.library.types(), &self.measurement);
        let path = match dest {
            None => self.write_export("bibliotheque", "csv", generated_at, csv.as_bytes())?,
            Some(p) => {
                if !p.is_absolute() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("csv"))
                {
                    return Err(AppError::Export(format!(
                        "chemin refusé : un fichier .csv avec un chemin absolu est attendu ({})",
                        p.display()
                    )));
                }
                if !p.parent().is_some_and(Path::is_dir) {
                    return Err(AppError::Export(format!(
                        "dossier introuvable : {}",
                        p.parent().unwrap_or(p).display()
                    )));
                }
                write_new_file(p, csv.as_bytes())?;
                p.to_path_buf()
            }
        };
        Ok(LibraryExportDto {
            path: path.to_string_lossy().into_owned(),
            type_count: self.library.types().len() as u32,
        })
    }

    /// Saves a consistent copy of the project in `<project>/backups/`
    /// (never replaced, never deleted by the app) and checks it read-only.
    pub fn create_backup(&self, generated_at: &str) -> Result<BackupDto, AppError> {
        let info = self
            .store
            .create_backup(&self.name(), &stamp_dash(generated_at))
            .map_err(store_err)?;
        Ok(backup_dto(info))
    }

    /// The project's backups, each checked read-only.
    pub fn list_backups(&self) -> Result<Vec<BackupDto>, AppError> {
        Ok(self
            .store
            .list_backups()
            .map_err(store_err)?
            .into_iter()
            .map(backup_dto)
            .collect())
    }

    /// Writes a project archive: one checked `.zip` with the database, the
    /// stored originals, the exports and a SHA-256 manifest. `dest: None`
    /// goes to `<project>/archives/`; otherwise an absolute `.zip` path that
    /// does not exist yet. Read back and verified before it is accepted.
    pub fn create_archive(
        &self,
        dest: Option<&Path>,
        generated_at: &str,
    ) -> Result<ArchiveDto, AppError> {
        let info = self
            .store
            .create_archive(dest, &self.name(), &stamp_dash(generated_at))
            .map_err(store_err)?;
        Ok(ArchiveDto {
            path: info.path.to_string_lossy().into_owned(),
            files: info.files,
            bytes: info.bytes,
        })
    }

    /// Restores one of this project's backups (by file name) as a NEW
    /// project folder `dest` (`<name>.cablepath`, absolute, must not exist).
    /// The open project and the backup are never changed.
    pub fn restore_backup(&self, file_name: &str, dest: &Path) -> Result<RestoreDto, AppError> {
        crate::check_project_path(dest)?;
        let plain = !file_name.is_empty()
            && !file_name.contains(['/', '\\'])
            && file_name != "."
            && file_name != "..";
        let listed = self.store.list_backups().map_err(store_err)?;
        let Some(info) = listed.iter().find(|i| plain && i.file_name == file_name) else {
            return Err(AppError::Store(format!(
                "sauvegarde introuvable : {file_name}"
            )));
        };
        let same = |a: &Path, b: &Path| {
            std::fs::canonicalize(a)
                .ok()
                .zip(std::fs::canonicalize(b).ok())
                .is_some_and(|(x, y)| x == y)
        };
        if same(dest, &self.dir) {
            return Err(AppError::Store(
                "la restauration ne remplace jamais le projet ouvert : choisissez un nouveau dossier".into(),
            ));
        }
        let rep = cablepath_project_store::restore_backup(&info.path, dest).map_err(store_err)?;
        Ok(RestoreDto {
            path: rep.dest.to_string_lossy().into_owned(),
            copied_files: rep.copied_files,
            bad_copies: rep.bad_copies,
        })
    }

    pub fn set_route_cable_type(
        &mut self,
        route_id: &str,
        family: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.assign_type(std::slice::from_ref(&route_id.to_string()), family)?;
        self.commit()?;
        self.state()
    }

    /// Bulk assignment from the takeoff (spec §10): the same cable type (or
    /// none) on every listed cable, in one save. All or nothing: an empty
    /// selection, a cable not traced on the drawing, an unknown id or an
    /// unknown type is refused and nothing changes.
    pub fn set_cable_type_many(
        &mut self,
        route_ids: &[String],
        family: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if route_ids.is_empty() {
            return Err(AppError::Inventory("aucun câble sélectionné".into()));
        }
        let traced: Vec<String> = self
            .measured_lines()?
            .0
            .into_iter()
            .map(|r| r.route_id)
            .collect();
        let listed: Vec<String> = self
            .cable_list()?
            .routes
            .into_iter()
            .map(|r| r.route_id)
            .collect();
        let untraced: Vec<&str> = route_ids
            .iter()
            .filter(|id| !traced.contains(id) && listed.contains(id))
            .map(String::as_str)
            .collect();
        if !untraced.is_empty() {
            return Err(AppError::Inventory(format!(
                "type non attribué : câble(s) sans parcours tracé ({}). Tracez-les d'abord ou retirez-les de la sélection",
                untraced.join(", ")
            )));
        }
        self.assign_type(route_ids, family)?;
        self.commit()?;
        self.state()
    }

    /// Set the type of measured cables, on the open drawing or a closed one.
    /// Everything is checked first: a refusal changes nothing.
    fn assign_type(&mut self, route_ids: &[String], family: Option<&str>) -> Result<(), AppError> {
        let (closed, open): (Vec<String>, Vec<String>) = route_ids
            .iter()
            .cloned()
            .partition(|id| self.closed.contains_key(id));
        let name =
            crate::plan::assignable_type(self.library.types(), self.inventory.applied(), family)?;
        if !open.is_empty() {
            self.plan_mut()?.set_cable_type_many(&open, family)?;
        }
        for (r, _) in &mut self.unrestored {
            if closed.contains(&r.route_id) {
                r.cable_type = name.clone();
            }
        }
        Ok(())
    }

    fn section_dtos(&self) -> Result<Vec<CableSectionDto>, AppError> {
        Ok(self
            .store
            .cable_sections()
            .map_err(store_err)?
            .into_iter()
            .map(|s| CableSectionDto {
                department: s.department,
                name: s.name,
            })
            .collect())
    }

    /// Add a section to a department (a name already there is kept, not
    /// doubled).
    pub fn add_section(
        &mut self,
        department: &str,
        name: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.store
            .add_cable_section(department, name)
            .map_err(store_err)?;
        self.state()
    }

    /// The section as the store spells it, when the department has it.
    fn checked_section(&self, department: &str, section: &str) -> Result<String, AppError> {
        let wanted = section
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        self.store
            .cable_sections()
            .map_err(store_err)?
            .into_iter()
            .find(|s| s.department == department && s.name.to_lowercase() == wanted)
            .map(|s| s.name)
            .ok_or_else(|| {
                AppError::Inventory(format!("section inconnue dans ce département : {section}"))
            })
    }

    /// Put the listed cables in a section of their department (`None` clears
    /// it). All or nothing: a cable without a department, or whose
    /// department has no such section, refuses the whole change.
    pub fn set_section_many(
        &mut self,
        route_ids: &[String],
        section: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if route_ids.is_empty() {
            return Err(AppError::Inventory("aucun câble sélectionné".into()));
        }
        let (parked, open): (Vec<String>, Vec<String>) = route_ids
            .iter()
            .cloned()
            .partition(|id| self.unrestored.iter().any(|(r, _)| &r.route_id == id));
        let mut chosen: Option<String> = None;
        if let Some(name) = section {
            for id in &open {
                let dept = self
                    .plan
                    .as_ref()
                    .ok_or_else(|| AppError::UnknownRoute(id.clone()))?
                    .department_of(id)?
                    .ok_or_else(|| {
                        AppError::Inventory(format!(
                            "{id} n'a pas de département : choisissez-en un d'abord"
                        ))
                    })?;
                chosen = Some(self.checked_section(&dept, name)?);
            }
            for (r, _) in &self.unrestored {
                if parked.contains(&r.route_id) {
                    let dept = r.department.clone().ok_or_else(|| {
                        AppError::Inventory(format!(
                            "{} n'a pas de département : choisissez-en un d'abord",
                            r.route_id
                        ))
                    })?;
                    chosen = Some(self.checked_section(&dept, name)?);
                }
            }
        }
        if !open.is_empty() {
            self.plan_mut()?.set_sections(&open, chosen.as_deref())?;
        }
        for (r, _) in &mut self.unrestored {
            if parked.contains(&r.route_id) {
                r.section = chosen.clone();
            }
        }
        self.commit()?;
        self.state()
    }

    /// Trace a new cable in a department and, when given, one of its
    /// sections (made if the department has none of that name).
    pub fn trace_with_section(
        &mut self,
        picks: &[String],
        department: Option<&str>,
        cable_type: Option<&str>,
        section: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        let Some(name) = section.filter(|s| !s.trim().is_empty()) else {
            return self.trace_with_rule(picks, department, cable_type);
        };
        let dept = department
            .ok_or_else(|| AppError::Inventory("une section demande un département".into()))?;
        // A section typed in the pop-up is made with the cable; a bad name or
        // department is refused before anything is traced.
        self.plan_mut()?;
        let name = self
            .store
            .add_cable_section(dept, name)
            .map_err(store_err)?
            .name;
        self.trace_with_rule(picks, department, cable_type)?;
        let id = self
            .plan_mut()?
            .last_route_id()
            .ok_or_else(|| AppError::Inventory("aucun câble tracé".into()))?;
        self.set_section_many(&[id], Some(&name))
    }

    fn department_dtos(&self) -> Result<Vec<CableDepartmentDto>, AppError> {
        Ok(self
            .store
            .cable_departments()
            .map_err(store_err)?
            .into_iter()
            .map(|d| CableDepartmentDto {
                key: d.key,
                name_fr: d.name_fr,
                name_en: d.name_en,
                color: d.color,
                visible: d.visible,
            })
            .collect())
    }

    /// Put cables in a department, or take them out (`None`), in one save.
    /// All or nothing: an empty selection, an unknown cable or an unknown
    /// department is refused and nothing changes. Works on the open drawing
    /// and on closed ones.
    pub fn set_department_many(
        &mut self,
        route_ids: &[String],
        department: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if route_ids.is_empty() {
            return Err(AppError::Inventory("aucun câble sélectionné".into()));
        }
        if let Some(key) = department {
            let known = self.store.cable_departments().map_err(store_err)?;
            if !known.iter().any(|d| d.key == key) {
                return Err(AppError::Inventory(format!("département inconnu : {key}")));
            }
        }
        let (parked, open): (Vec<String>, Vec<String>) = route_ids
            .iter()
            .cloned()
            .partition(|id| self.unrestored.iter().any(|(r, _)| &r.route_id == id));
        for id in &open {
            if !self.plan.as_ref().is_some_and(|p| p.has_route(id)) {
                return Err(AppError::UnknownRoute(id.clone()));
            }
        }
        if !open.is_empty() {
            self.plan_mut()?.set_departments(&open, department)?;
        }
        for (r, _) in &mut self.unrestored {
            if parked.contains(&r.route_id) {
                r.department = department.map(str::to_string);
            }
        }
        self.commit()?;
        self.state()
    }

    /// Set how cables travel (`tray`, `conduit`, `rack_to_rack`,
    /// `room_to_room`, `other:<text>`, or `None` for not set), in one save.
    /// All or nothing: an empty selection, an unknown cable or an invalid
    /// value is refused and nothing changes.
    pub fn set_route_type_many(
        &mut self,
        route_ids: &[String],
        route_type: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        if route_ids.is_empty() {
            return Err(AppError::Inventory("aucun câble sélectionné".into()));
        }
        let value = cablepath_project_store::check_route_type(route_type).map_err(store_err)?;
        let (parked, open): (Vec<String>, Vec<String>) = route_ids
            .iter()
            .cloned()
            .partition(|id| self.unrestored.iter().any(|(r, _)| &r.route_id == id));
        for id in &open {
            if !self.plan.as_ref().is_some_and(|p| p.has_route(id)) {
                return Err(AppError::UnknownRoute(id.clone()));
            }
        }
        if !open.is_empty() {
            self.plan_mut()?.set_route_types(&open, value.as_deref())?;
        }
        for (r, _) in &mut self.unrestored {
            if parked.contains(&r.route_id) {
                r.route_type = value.clone();
            }
        }
        self.commit()?;
        self.state()
    }

    /// Colour and visibility of a department (display only).
    pub fn set_department_style(
        &mut self,
        key: &str,
        color: Option<&str>,
        visible: Option<bool>,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.store
            .set_cable_department_style(key, color, visible)
            .map_err(store_err)?;
        self.state()
    }

    /// Add a department to the project (name 1 to 40 characters).
    pub fn add_department(
        &mut self,
        name: &str,
        color: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.store
            .add_cable_department(name, color)
            .map_err(store_err)?;
        self.state()
    }

    pub fn set_route_notes(
        &mut self,
        route_id: &str,
        notes: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        if self.closed.contains_key(route_id) {
            let notes = crate::plan::clean_notes(notes)?;
            for (r, _) in &mut self.unrestored {
                if r.route_id == route_id {
                    r.notes = notes.clone();
                }
            }
        } else {
            self.plan_mut()?.set_route_notes(route_id, notes)?;
        }
        self.commit()?;
        self.state()
    }

    pub fn set_slack(&mut self, input: &SlackPolicyInputDto) -> Result<SlackPolicyDto, AppError> {
        let dto = self.slack.set(input)?;
        if let Some(plan) = self.plan.as_mut() {
            plan.set_slack_settings(self.slack.clone());
        }
        self.commit()?;
        Ok(dto)
    }

    /// Set (`height_um` Some) or remove the ceiling height (ADR-0017). A
    /// height without approver and date is saved but excluded from every
    /// length, with a warning, like any rule.
    pub fn set_ceiling(
        &mut self,
        height_um: Option<i64>,
        approved_by: Option<&str>,
        approved_date: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        const MAX_UM: i64 = 100_000_000; // 100 m
        if let Some(h) = height_um
            && !(1..=MAX_UM).contains(&h)
        {
            return Err(AppError::Rules(
                "la hauteur de plafond doit \u{ea}tre comprise entre 0 et 100 m".into(),
            ));
        }
        let clean = |s: Option<&'_ str>| -> Option<String> {
            s.map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let (by, date) = (clean(approved_by), clean(approved_date));
        let saved = self
            .store
            .set_ceiling(height_um, by.as_deref(), date.as_deref())?;
        self.slack.set_ceiling(saved.map(|c| crate::Ceiling {
            height_um: c.height_um,
            approval: match (c.approved_by, c.approved_date) {
                (Some(by), Some(date)) => cablepath_domain::Approval::Approved { by, date },
                _ => cablepath_domain::Approval::Pending,
            },
            revision: c.revision,
        }));
        if let Some(plan) = self.plan.as_mut() {
            plan.set_slack_settings(self.slack.clone());
        }
        self.commit()?;
        self.state()
    }

    pub fn remove_slack(&mut self, family: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        self.slack.remove(family);
        if let Some(plan) = self.plan.as_mut() {
            plan.set_slack_settings(self.slack.clone());
        }
        self.commit()?;
        self.state()
    }

    /// Stage an inventory CSV (nothing applied yet).
    pub fn preview_inventory(&mut self, path: &Path) -> Result<InventoryPreviewDto, AppError> {
        self.pending_inventory_path = None;
        let preview = self.inventory.preview_path(path)?;
        self.pending_inventory_path = Some(path.to_path_buf());
        Ok(preview)
    }

    /// Apply the staged inventory: the CSV is registered (read-only copy)
    /// so the project can be reopened with exactly the same stock.
    pub fn apply_inventory(&mut self) -> Result<WorkspaceStateDto, AppError> {
        let path = self.pending_inventory_path.clone().ok_or_else(|| {
            AppError::Inventory(
                "aucun aperçu à appliquer : prévisualisez d'abord un fichier".into(),
            )
        })?;
        let reg = self.store.register_source(&path, SourcePolicy::Copy)?;
        // The registered copy must be the file that was previewed.
        let (_, bytes) = read_registered(&self.store, &reg.source.id)?;
        let mut check = InventoryState::new();
        check.preview_bytes(&bytes)?;
        let registered = check.apply()?.revision;
        if self.inventory.pending_revision() != Some(registered) {
            self.cancel_inventory();
            return Err(AppError::Inventory(
                "le fichier a changé entre l'aperçu et l'application ; prévisualisez-le à nouveau"
                    .into(),
            ));
        }
        self.inventory.apply()?;
        self.pending_inventory_path = None;
        self.inventory_source_id = Some(reg.source.id);
        if let Some(plan) = self.plan.as_mut() {
            plan.set_inventory(self.inventory.applied().cloned());
        }
        self.commit()?;
        self.state()
    }

    pub fn cancel_inventory(&mut self) {
        self.pending_inventory_path = None;
        self.inventory.cancel();
    }

    /// Stage a pull sheet (CSV, or the first visible worksheet of a
    /// workbook). `mapping: None` maps the columns from the headers.
    /// Nothing changes until `apply_pullsheet`.
    pub fn preview_pullsheet(
        &mut self,
        path: &Path,
        mapping: Option<&ColumnMappingDto>,
    ) -> Result<PullSheetPreviewDto, AppError> {
        self.preview_pullsheet_sheet(path, mapping, None)
    }

    /// As [`Self::preview_pullsheet`], reading worksheet `sheet` of a
    /// workbook (.xlsx, .xlsm, .xlsb, .xls, .ods; ADR-0005).
    pub fn preview_pullsheet_sheet(
        &mut self,
        path: &Path,
        mapping: Option<&ColumnMappingDto>,
        worksheet: Option<&str>,
    ) -> Result<PullSheetPreviewDto, AppError> {
        self.preview_pullsheet_with(
            path,
            &SheetReadDto {
                sheet: worksheet.map(str::to_string),
                header_line: None,
                mapping: mapping.cloned(),
                ..Default::default()
            },
        )
    }

    /// Stage a pull sheet read with the operator's choices: worksheet,
    /// header line (a title above it is skipped) and column mapping. When
    /// the required columns cannot be found, the preview lists them with
    /// the sheet's first lines and nothing is staged: the operator maps
    /// the columns and previews again.
    pub fn preview_pullsheet_with(
        &mut self,
        path: &Path,
        read: &SheetReadDto,
    ) -> Result<PullSheetPreviewDto, AppError> {
        self.pending_sheet = None;
        let shown = path.display().to_string();
        if !path.is_absolute() || !is_sheet_file(path) || crate::is_remote_path(path) {
            return Err(AppError::Inventory(format!(
                "chemin refusé : indiquez le chemin absolu local d'un fichier .csv, .xlsx, .xls, .ods ou .pdf ({shown})"
            )));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            AppError::Inventory(format!("fichier introuvable : {shown} (détail : {e})"))
        })?;
        if !meta.is_file() || meta.len() > MAX_SHEET_BYTES {
            return Err(AppError::Inventory(format!(
                "ce n'est pas un fichier de 16 Mo au plus : {shown}"
            )));
        }
        let bytes = crate::read_capped(path, MAX_SHEET_BYTES).map_err(|e| {
            AppError::Inventory(format!("lecture impossible : {shown} (détail : {e})"))
        })?;
        let options = ReadOptions {
            sheet: read.sheet.clone(),
            header_line: read.header_line.map(|l| l as usize),
            mapping: read.mapping.as_ref().map(mapping_from_dto),
        };
        // The last applied sheet's reading, offered again only when the
        // operator chose nothing and the header line reads the same names.
        let saved = self
            .sheet_reading
            .as_ref()
            .filter(|_| read.header_line.is_none() && read.mapping.is_none() && !read.ignore_saved);
        let mut reading_note = None;
        let mut reused = false;
        let mut manual = None;
        let reused_sheet = saved.and_then(|r| {
            let mapping = mapping_from_cols(&r.columns)?;
            let opts = ReadOptions {
                sheet: read.sheet.clone().or_else(|| r.worksheet.clone()),
                header_line: Some(r.header_line as usize),
                mapping: Some(mapping),
            };
            match cablepath_pullsheet::read(&bytes, &opts) {
                Ok(s) if s.headers == r.headers => Some(s),
                _ => None,
            }
        });
        let sheet = match (saved, reused_sheet) {
            (Some(r), Some(s)) => {
                reused = true;
                manual = Some(r.manual);
                reading_note = Some(format!(
                    "lecture de la feuille appliquée reprise : en-tête ligne {}, colonnes {} (mêmes noms de colonnes)",
                    r.header_line,
                    if r.manual {
                        "choisies à la main"
                    } else {
                        "reconnues"
                    }
                ));
                s
            }
            (Some(r), None) => {
                reading_note = Some(format!(
                    "lecture de la feuille appliquée non reprise : l'en-tête ligne {} n'a plus les mêmes noms ; colonnes détectées à nouveau",
                    r.header_line
                ));
                read_sheet(&bytes, &options)?
            }
            (None, _) => read_sheet(&bytes, &options)?,
        };
        let current: Vec<cablepath_pullsheet::SheetRow> = self
            .planned
            .iter()
            .map(|p| cablepath_pullsheet::SheetRow {
                row: p.sheet_row as usize,
                cable_id: p.cable_id.clone(),
                from: p.from.clone(),
                to: p.to.clone(),
                cable_type: p.cable_type.clone(),
                length_raw: p.length_raw.clone(),
                notes: p.notes.clone(),
                description: p.description.clone(),
                quantity_raw: p.quantity_raw.clone(),
                event: p.event.clone(),
                room: p.room.clone(),
                system: p.system.clone(),
            })
            .collect();
        let changes = cablepath_pullsheet::diff(&current, &sheet.rows);
        let ids = |f: fn(&LineChange) -> Option<&str>| -> Vec<String> {
            changes.iter().filter_map(f).map(str::to_string).collect()
        };
        let route_ids = self.route_ids();
        let has_route = |id: &str| {
            self.links
                .iter()
                .any(|l| l.cable_id == id && route_ids.contains(&l.route_id))
        };
        let traced_changed: Vec<String> = changes
            .iter()
            .filter_map(|c| match c {
                LineChange::Changed { after, .. } => Some(after.cable_id.as_str()),
                LineChange::Removed(r) => Some(r.cable_id.as_str()),
                LineChange::Added(_) => None,
            })
            .filter(|id| has_route(id))
            .map(str::to_string)
            .collect();
        let traced_not_in_sheet = self
            .measured_lines()?
            .0
            .into_iter()
            .map(|r| r.route_id)
            .filter(|id| {
                let in_sheet = |c: &str| sheet.rows.iter().any(|r| r.cable_id == c);
                !in_sheet(id)
                    && !self
                        .links
                        .iter()
                        .any(|l| &l.route_id == id && in_sheet(&l.cable_id))
            })
            .collect();
        let edits_affected: Vec<String> = self
            .sheet_edits
            .iter()
            .filter_map(|e| {
                let mut new = sheet
                    .rows
                    .iter()
                    .find(|r| r.cable_id == e.cable_id)
                    .map(planned_from_row)?;
                let now = sheet_field_mut(&mut new, &e.field)?.clone();
                (now != e.original).then(|| {
                    format!(
                        "{} · {} : modifié à la main en « {} » ; la feuille passe de « {} » à « {} » (la modification est conservée)",
                        e.cable_id,
                        sheet_field_label(&e.field).unwrap_or(&e.field),
                        e.value,
                        e.original,
                        now
                    )
                })
            })
            .collect();
        let dto = PullSheetPreviewDto {
            revision: sheet.revision.clone(),
            encoding: sheet.encoding.to_string(),
            delimiter: match sheet.delimiter {
                Some('\t') => "tabulation".to_string(),
                Some(c) => c.to_string(),
                None => String::new(),
            },
            sheet: sheet.sheet.clone(),
            sheets: sheet.sheets.clone(),
            header_line: sheet.header_line as u32,
            head: sheet
                .head
                .iter()
                .map(|(line, cells)| SheetRawLineDto {
                    line: *line as u32,
                    cells: cells.iter().map(|c| shown_cell(c)).collect(),
                })
                .collect(),
            missing: sheet.missing.clone(),
            ambiguous: sheet.ambiguous.clone(),
            reused,
            reading_note,
            headers: sheet.headers.clone(),
            mapping: mapping_dto(&sheet.mapping),
            auto_mapped: sheet.auto_mapped,
            row_count: sheet.rows.len() as u32,
            issues: sheet
                .issues
                .iter()
                .map(|i| SheetIssueDto {
                    row: i.row as u32,
                    message: i.message.clone(),
                })
                .collect(),
            added: ids(|c| match c {
                LineChange::Added(r) => Some(&r.cable_id),
                _ => None,
            }),
            removed: ids(|c| match c {
                LineChange::Removed(r) => Some(&r.cable_id),
                _ => None,
            }),
            changed: ids(|c| match c {
                LineChange::Changed { after, .. } => Some(&after.cable_id),
                _ => None,
            }),
            traced_not_in_sheet,
            unchanged: changes.is_empty(),
            traced_changed,
            edits_affected,
        };
        if sheet.missing.is_empty() {
            // Applied exactly as previewed: same worksheet, header line and
            // columns (re-read from the registered copy).
            self.pending_sheet = Some(PendingSheet {
                path: path.to_path_buf(),
                options: ReadOptions {
                    sheet: sheet.sheet.clone(),
                    header_line: Some(sheet.header_line),
                    mapping: Some(sheet.mapping.clone()),
                },
                manual: manual.unwrap_or(!sheet.auto_mapped),
                sheet,
            });
        }
        Ok(dto)
    }

    /// Apply the staged pull sheet: registered (read-only copy), re-read
    /// from the copy with the same mapping, and its lines replace the
    /// planned list. Traced routes are never removed by a new sheet.
    pub fn apply_pullsheet(&mut self) -> Result<WorkspaceStateDto, AppError> {
        let unconfirmed = self
            .pending_sheet
            .as_ref()
            .filter(|p| p.sheet.auto_mapped && !p.sheet.ambiguous.is_empty())
            .map(|p| p.sheet.ambiguous.join(" ; "));
        if let Some(why) = unconfirmed {
            return Err(AppError::Inventory(format!(
                "correspondance des colonnes à confirmer avant d'appliquer ({why})"
            )));
        }
        let pending = self.pending_sheet.take().ok_or_else(|| {
            AppError::Inventory("aucun aperçu de feuille de tirage à appliquer".into())
        })?;
        let reg = self
            .store
            .register_source(&pending.path, SourcePolicy::Copy)?;
        let (_, bytes) = read_registered(&self.store, &reg.source.id)?;
        let sheet = read_sheet(&bytes, &pending.options)?;
        let reading = SheetReadingRecord {
            worksheet: sheet.sheet.clone(),
            header_line: sheet.header_line as u32,
            headers: sheet.headers.clone(),
            manual: pending.manual,
            columns: cols_from_mapping(&sheet.mapping),
        };
        if sheet.revision != pending.sheet.revision {
            return Err(AppError::Inventory(
                "le fichier a changé entre l'aperçu et l'application ; prévisualisez-le à nouveau"
                    .into(),
            ));
        }
        // The sheet's values replace the lines; manual edits are kept apart
        // and still apply (never overwritten by an update).
        self.planned = sheet.rows.iter().map(planned_from_row).collect();
        // A line carrying a route's id is that route's line (as before
        // links were explicit). Links are only added here, never removed.
        let ids = self.route_ids();
        let same: Vec<String> = self
            .planned
            .iter()
            .filter(|p| ids.contains(&p.cable_id))
            .map(|p| p.cable_id.clone())
            .collect();
        for id in same {
            self.add_link(&id, &id);
        }
        self.pullsheet_source_id = Some(reg.source.id);
        self.sheet_reading = Some(reading);
        self.commit()?;
        self.state()
    }

    pub fn cancel_pullsheet(&mut self) {
        self.pending_sheet = None;
    }

    /// `<project>/exports/` (not created here).
    pub(crate) fn exports_dir(&self) -> PathBuf {
        self.dir.join("exports")
    }

    /// Write `bytes` to `<project>/exports/<project>-<kind>-<stamp>.<ext>`,
    /// at a free name (`-1`, `-2`... when taken): never overwrites.
    pub(crate) fn write_export(
        &self,
        kind: &str,
        ext: &str,
        generated_at: &str,
        bytes: &[u8],
    ) -> Result<PathBuf, AppError> {
        let stamp = stamp(generated_at);
        let safe_name: String = self
            .name()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let out_dir = self.dir.join("exports");
        std::fs::create_dir_all(&out_dir).map_err(export_io)?;
        let mut n = 0;
        loop {
            let name = if n == 0 {
                format!("{safe_name}-{kind}-{stamp}.{ext}")
            } else {
                format!("{safe_name}-{kind}-{stamp}-{n}.{ext}")
            };
            let candidate = out_dir.join(name);
            match write_new_file(&candidate, bytes) {
                Ok(()) => return Ok(candidate),
                Err(_) if candidate.exists() && n < 999 => n += 1,
                Err(e) => return Err(e),
            }
        }
    }

    /// Write the takeoff to `<project>/exports/`. `generated_at` is the
    /// caller's clock (ISO `YYYY-MM-DDThh:mm:ss...`); the crate reads none.
    /// Every line of the cable list is exported; untraced and unrestored
    /// lines are unresolved with empty lengths, never filled.
    pub fn export(
        &self,
        format: ExportFormatDto,
        generated_at: &str,
    ) -> Result<ExportResultDto, AppError> {
        let snap = self.cable_list()?;
        if snap.routes.is_empty() {
            return Err(AppError::Export(
                "rien à exporter : importez un plan et tracez des câbles, ou importez une feuille de tirage".into(),
            ));
        }
        self.write_takeoff(&snap, format, generated_at, "takeoff")
    }

    /// The takeoff reduced to `route_ids`, in list order. An id that is not in
    /// the cable list is refused.
    fn selection_snapshot(&self, route_ids: &[String]) -> Result<ProjectSnapshotDto, AppError> {
        let (routes, core) = self.cable_list_parts()?;
        let unknown: Vec<&str> = route_ids
            .iter()
            .filter(|id| !routes.iter().any(|r| &r.route_id == *id))
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            return Err(AppError::Export(format!(
                "câble(s) absent(s) de la liste : {}",
                unknown.join(", ")
            )));
        }
        let (routes, core): (Vec<_>, Vec<_>) = routes
            .into_iter()
            .zip(core)
            .filter(|(r, _)| route_ids.contains(&r.route_id))
            .unzip();
        Ok(ProjectSnapshotDto {
            routes,
            results: core.iter().map(CalculationResultDto::from).collect(),
            summary: (&summarize(&core)).into(),
        })
    }

    /// Write cable labels as a PDF on an Avery sheet to
    /// `<project>/exports/etiquettes-<stamp>.pdf`. `route_ids` empty means every
    /// cable. A cable the takeoff cannot resolve is labelled `?`, never with a
    /// length. Unknown sheet or zero copies is refused; nothing is written.
    pub fn export_labels(
        &self,
        generated_at: &str,
        route_ids: &[String],
        sheet_id: &str,
        copies: u32,
        start_slot: u32,
    ) -> Result<ExportResultDto, AppError> {
        let sheet = cablepath_labels::preset(sheet_id)
            .ok_or_else(|| AppError::Export(format!("planche inconnue : {sheet_id}")))?;
        if copies == 0 {
            return Err(AppError::Export("zéro étiquette demandée".into()));
        }
        let snap = if route_ids.is_empty() {
            self.cable_list()?
        } else {
            self.selection_snapshot(route_ids)?
        };
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: false,
            approved: false,
            length_format: *self.measurement.display(),
            lang: self.export_lang,
            validation: Vec::new(),
        };
        let records = cablepath_export::label_records(&snap, &meta, copies)
            .map_err(|e| AppError::Export(format!("export impossible : {e}")))?;
        let template = self.store.label_lines().map_err(store_err)?;
        let bytes = cablepath_export::label_sheet_pdf_with(
            &records,
            sheet,
            start_slot,
            &meta.project_name,
            &template,
        );
        let path = self.write_export("etiquettes", "pdf", generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: snap.summary.route_count,
            unresolved_count: snap.summary.unresolved_route_ids.len() as u32,
        })
    }

    /// Export only the listed cables (takeoff selection, spec §10), in cable
    /// list order, with totals computed by the core for those cables only.
    /// Written as `takeoff-selection-…`. An empty selection or an id not in
    /// the cable list is refused; nothing is written.
    pub fn export_selection(
        &self,
        format: ExportFormatDto,
        generated_at: &str,
        route_ids: &[String],
    ) -> Result<ExportResultDto, AppError> {
        if route_ids.is_empty() {
            return Err(AppError::Export("aucun câble sélectionné".into()));
        }
        let snap = self.selection_snapshot(route_ids)?;
        self.write_takeoff(&snap, format, generated_at, "takeoff-selection")
    }

    /// Write the pull list ("liste de sortie") as CSV to
    /// `<project>/exports/liste-de-sortie-<stamp>.csv`. Refused when the
    /// takeoff has no resolved cable; never replaces a file.
    pub fn export_pull_list(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        let snap = self.cable_list()?;
        let list = self.pull_list_of(&snap.summary);
        if list.lines.is_empty() && list.outside.is_empty() {
            return Err(AppError::Export(
                "liste de sortie vide : aucun câble résolu dans la liste".into(),
            ));
        }
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: false,
            approved: false,
            length_format: *self.measurement.display(),
            lang: self.export_lang,
            // The pull list carries no validation column.
            validation: Vec::new(),
        };
        let bytes = cablepath_export::pull_list_to_csv(&list, &meta)
            .map_err(|e| AppError::Export(format!("export impossible : {e}")))?;
        let path = self.write_export("liste-de-sortie", "csv", generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: snap.summary.route_count,
            unresolved_count: snap.summary.unresolved_route_ids.len() as u32,
        })
    }

    /// The printable cue sheet (PDF) of the project's cue list, written to the
    /// project's exports. An empty list is refused rather than printing a blank page.
    pub fn export_cue_sheet(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        let rec = self.store.load_cue_list().map_err(store_err)?;
        if rec.cues.is_empty() {
            return Err(AppError::Export(
                "feuille de cues vide : ajoutez des cues d'abord".into(),
            ));
        }
        let list = crate::showcontrol::to_dto(&rec);
        let meta = cablepath_export::cue_sheet::CueSheetMeta {
            title: self.name(),
            date: generated_at.chars().take(10).collect(),
            revision: String::new(),
            french: self.export_lang == cablepath_app_dto::i18n_msg::ExportLang::Fr,
        };
        let bytes = cablepath_export::cue_sheet::cue_sheet_pdf(&list, &meta);
        let path = self.write_export("feuille-de-cues", "pdf", generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: 0,
            unresolved_count: 0,
        })
    }

    /// Write the equipment patch list as CSV to
    /// `<project>/exports/liste-de-patch-<stamp>.csv`. Refused when nothing is
    /// patched; never replaces a file. `route_count` is the number of patches.
    pub fn export_gear_patch(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        let gear: cablepath_gear::Gear = match self.store.load_gear().map_err(store_err)? {
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Export(format!("\u{e9}quipement illisible : {e}")))?,
            None => Default::default(),
        };
        let rows = gear.patch_list();
        if rows.is_empty() {
            return Err(AppError::Export(
                "liste de patch vide : aucun port patch\u{e9}".into(),
            ));
        }
        let bytes = cablepath_gear::patch_list_csv(&rows).into_bytes();
        let path = self.write_export("liste-de-patch", "csv", generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: rows.len() as u32,
            unresolved_count: 0,
        })
    }

    /// CSV of one list page: `racks`, `ip` or `gearlist`, to `<project>/exports/`. Refused
    /// when the list is empty or the kind is unknown; an existing file is never replaced.
    pub fn export_list(&self, kind: &str, generated_at: &str) -> Result<ExportResultDto, AppError> {
        fn read<T: serde::de::DeserializeOwned + Default>(
            what: &str,
            doc: Result<Option<String>, cablepath_project_store::StoreError>,
        ) -> Result<T, AppError> {
            match doc.map_err(store_err)? {
                Some(j) => serde_json::from_str(&j)
                    .map_err(|e| AppError::Export(format!("{what} illisible : {e}"))),
                None => Ok(T::default()),
            }
        }
        let gear: cablepath_gear::Gear = read("\u{e9}quipement", self.store.load_gear())?;
        let (name, rows, csv) = match kind {
            "racks" => {
                let r: cablepath_rack::Racks = read("baies", self.store.load_racks())?;
                let n = r.racks.iter().map(|k| k.placements.len()).sum::<usize>();
                ("baies", n, cablepath_rack::rack_list_csv(&r, &gear))
            }
            "ip" => {
                let p: cablepath_ipplan::IpPlan = read("plan IP", self.store.load_ip_plan())?;
                let rows = cablepath_ipplan::sorted(p.list(&gear));
                let csv = cablepath_ipplan::ip_list_csv(&p, &rows);
                ("liste-ip", rows.len(), csv)
            }
            "gearlist" => {
                let l: cablepath_gearlist::GearList =
                    read("liste de mat\u{e9}riel", self.store.load_gear_list())?;
                let rows = l.merged(&gear);
                let csv = cablepath_gearlist::gear_list_csv(&rows);
                ("liste-materiel", rows.len(), csv)
            }
            other => return Err(AppError::Export(format!("liste inconnue : {other}"))),
        };
        if rows == 0 {
            return Err(AppError::Export("liste vide : rien \u{e0} exporter".into()));
        }
        let path = self.write_export(name, "csv", generated_at, csv.as_bytes())?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: csv.len() as u64,
            route_count: rows as u32,
            unresolved_count: 0,
        })
    }

    /// Write the open plan with its traced routes as one SVG to
    /// `<project>/exports/<name>-plan-<stamp>.svg`. Refused when no drawing is
    /// open or no cable is traced; never replaces a file. Lengths are the
    /// takeoff's; an unresolved cable is dashed and marked `?`.
    pub fn export_plan_svg(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        self.export_plan_as(generated_at, false)
    }

    /// The same drawing as a PNG picture (`<name>-plan-<stamp>.png`, 2000 px on the
    /// longer side at most), drawn offline from the SVG. Text uses the fonts
    /// installed on the machine.
    pub fn export_plan_png(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        self.export_plan_as(generated_at, true)
    }

    fn export_plan_as(&self, generated_at: &str, png: bool) -> Result<ExportResultDto, AppError> {
        let state = self
            .plan()
            .ok_or_else(|| AppError::Export("aucun plan ouvert".into()))?
            .state()?;
        if state.traced.is_empty() {
            return Err(AppError::Export(
                "rien à exporter : tracez au moins un câble".into(),
            ));
        }
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: state.synthetic,
            approved: false,
            length_format: *self.measurement.display(),
            lang: self.export_lang,
            validation: Vec::new(),
        };
        let fail =
            |e: cablepath_export::ExportError| AppError::Export(format!("export impossible : {e}"));
        let svg = cablepath_export::plan_svg(&state, &meta).map_err(fail)?;
        let (bytes, ext) = if png {
            (cablepath_export::plan_png(&svg, 2000).map_err(fail)?, "png")
        } else {
            (svg.into_bytes(), "svg")
        };
        let path = self.write_export("plan", ext, generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: state.snapshot.summary.route_count,
            unresolved_count: state.snapshot.summary.unresolved_route_ids.len() as u32,
        })
    }

    /// Write every sub-diagram of the equipment patch (VIDEO, NETWORK, ...) as one SVG sheet to
    /// `<project>/exports/schemas-de-patch-<stamp>.svg`. Refused when no patch joins library
    /// ports; never replaces a file. `route_count` is the number of sub-diagrams.
    pub fn export_patch_diagrams(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        self.export_patch_diagrams_as(generated_at, false)
    }

    /// Same sheets as a vector PDF (one landscape page per diagram), to
    /// `<project>/exports/schemas-de-patch-<stamp>.pdf`.
    pub fn export_patch_diagrams_pdf(
        &self,
        generated_at: &str,
    ) -> Result<ExportResultDto, AppError> {
        self.export_patch_diagrams_as(generated_at, true)
    }

    fn export_patch_diagrams_as(
        &self,
        generated_at: &str,
        pdf: bool,
    ) -> Result<ExportResultDto, AppError> {
        use cablepath_library::{diagram, gear_link, layout, svg};
        let gear: cablepath_gear::Gear = match self.store.load_gear().map_err(store_err)? {
            Some(j) => serde_json::from_str(&j)
                .map_err(|e| AppError::Export(format!("\u{e9}quipement illisible : {e}")))?,
            None => Default::default(),
        };
        let names: std::collections::BTreeMap<String, String> = gear
            .items
            .iter()
            .map(|i| (i.id.clone(), i.name.clone()))
            .collect();
        let groups: std::collections::BTreeMap<String, String> = gear
            .items
            .iter()
            .map(|i| (i.id.clone(), i.group.clone()))
            .collect();
        let wires = gear_link::wires(&gear);
        let subs =
            diagram::with_pinned_wires(diagram::with_master(&wires), &gear.diagram_pos, &wires);
        if subs.iter().all(|s| s.devices.is_empty()) {
            return Err(AppError::Export(
                "aucun sch\u{e9}ma : aucun patch entre ports de la biblioth\u{e8}que".into(),
            ));
        }
        let laid: Vec<_> = subs
            .iter()
            .map(|s| {
                let pins = gear
                    .diagram_pos
                    .get(s.diagram.label())
                    .cloned()
                    .unwrap_or_default();
                (
                    s.diagram,
                    layout::layout_with(s, &names, &pins).with_frames(&groups),
                )
            })
            .collect();
        let (bytes, ext) = if pdf {
            use cablepath_export::diagram_pdf::{
                DiagramEdge, DiagramFrame, DiagramMeta, DiagramNode, DiagramPage, diagrams_pdf,
            };
            let name = self.name();
            let pages: Vec<DiagramPage> = laid
                .iter()
                .map(|(d, l)| DiagramPage {
                    heading: format!("{name} \u{b7} {}", d.label()),
                    width: l.width,
                    height: l.height,
                    frames: l
                        .frames
                        .iter()
                        .map(|f| DiagramFrame {
                            x: f.x,
                            y: f.y,
                            w: f.w,
                            h: f.h,
                            label: f.label.clone(),
                        })
                        .collect(),
                    nodes: l
                        .nodes
                        .iter()
                        .map(|n| DiagramNode {
                            x: n.x,
                            y: n.y,
                            w: layout::NODE_W,
                            h: layout::NODE_H,
                            label: n.label.clone(),
                        })
                        .collect(),
                    edges: l
                        .edges
                        .iter()
                        .filter_map(|e| {
                            Some(DiagramEdge {
                                curve: e.curve()?,
                                rgb: svg::rgb(e.family.diagram()),
                                label: format!(
                                    "{} \u{b7} {}",
                                    e.family.label(),
                                    e.wires.join(", ")
                                ),
                                label_at: e.label_at,
                            })
                        })
                        .collect(),
                })
                .collect();
            let date = generated_at.get(..10).unwrap_or(generated_at).to_string();
            let meta = DiagramMeta { title: name, date };
            (diagrams_pdf(&pages, &meta), "pdf")
        } else {
            (svg::sheet(&self.name(), &laid).into_bytes(), "svg")
        };
        let path = self.write_export("schemas-de-patch", ext, generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: laid.len() as u32,
            unresolved_count: 0,
        })
    }

    /// Write a copy of the imported drawing with every traced cable drawn on
    /// the `STAGEBAY-ROUTES` layer, to
    /// `<project>/exports/<name>-annotations-<stamp>.dxf` (spec §14). Each
    /// cable gets its path and a label (id, cable type, required length in
    /// the project's display format; "non résolu" when unresolved, never a
    /// guessed figure). The stored original is read, verified and never
    /// changed; an existing file is never replaced. Refused without a
    /// drawing or without traced cables.
    pub fn export_annotated_dxf(&self, generated_at: &str) -> Result<ExportResultDto, AppError> {
        let source_id = self
            .drawing_source_id
            .as_ref()
            .ok_or_else(|| AppError::Plan("aucun plan importé dans ce projet".into()))?;
        let session = self
            .plan
            .as_ref()
            .ok_or_else(|| AppError::Plan("aucun plan importé dans ce projet".into()))?;
        let state = session.state()?;
        if state.traced.is_empty() {
            return Err(AppError::Export(
                "aucun câble tracé à annoter sur le plan".into(),
            ));
        }
        let fmt = *self.measurement.display();
        let mut notes = Vec::new();
        for t in &state.traced {
            let row = state
                .snapshot
                .routes
                .iter()
                .find(|r| r.route_id == t.route_id);
            let res = state
                .snapshot
                .results
                .iter()
                .find(|r| r.route_id == t.route_id);
            let len = match res.and_then(|r| r.required_length_um) {
                Some(um) => cablepath_domain::measure::format_length(um, &fmt).text,
                None => cablepath_export::texts::t(self.export_lang, "non résolu").to_string(),
            };
            let ty = row.and_then(|r| r.cable_type.as_deref()).unwrap_or("-");
            notes.push(cablepath_cad::Annotation {
                polyline: t
                    .points
                    .iter()
                    .map(|p| cablepath_cad::Pt { x: p[0], y: p[1] })
                    .collect(),
                label: format!("{} {} {}", t.route_id, ty, len),
                department: row
                    .and_then(|r| r.department.as_deref())
                    .map(|k| (k.to_string(), aci_of_department(k))),
            });
        }
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for p in notes.iter().flat_map(|a| a.polyline.iter()) {
            lo = lo.min(p.x.min(p.y));
            hi = hi.max(p.x.max(p.y));
        }
        let height = ((hi - lo) / 150.0).max(f64::MIN_POSITIVE);
        let (_, bytes) = read_registered(&self.store, source_id)?;
        let dxf =
            cablepath_cad::drawing_as_dxf(&bytes).map_err(|e| AppError::Export(e.to_string()))?;
        let out = cablepath_cad::annotate_dxf(&dxf, &notes, height)
            .map_err(|e| AppError::Export(e.to_string()))?;
        let path = self.write_export("annotations", "dxf", generated_at, &out)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: out.len() as u64,
            route_count: notes.len() as u32,
            unresolved_count: state
                .snapshot
                .results
                .iter()
                .filter(|r| !r.resolved)
                .count() as u32,
        })
    }

    fn write_takeoff(
        &self,
        snap: &ProjectSnapshotDto,
        format: ExportFormatDto,
        generated_at: &str,
        kind: &str,
    ) -> Result<ExportResultDto, AppError> {
        // The export names each cable's department in the project's export
        // language (the lists use keys).
        let mut named = snap.clone();
        let names = self.store.cable_departments().map_err(store_err)?;
        for r in &mut named.routes {
            if let Some(key) = r.department.take() {
                let name = names
                    .iter()
                    .find(|d| d.key == key)
                    .map(|d| match self.export_lang {
                        ExportLang::En => d.name_en.clone(),
                        _ => d.name_fr.clone(),
                    })
                    .unwrap_or(key);
                // A cable in a section reads `Sound > Main stage`.
                r.department = Some(match r.section.as_deref().filter(|s| !s.is_empty()) {
                    Some(sec) => format!("{name} > {sec}"),
                    None => name,
                });
            }
        }
        let snap = &named;
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: false,
            approved: false,
            // Exports use the project's display format (spec 7A); exact µm
            // columns stay alongside.
            length_format: *self.measurement.display(),
            lang: self.export_lang,
            // The project's validation with the reviewer acceptances (spec
            // §12, §14): each cable's status and the validation report.
            validation: self.state()?.validation,
        };
        let (bytes, ext) = match format {
            ExportFormatDto::Csv => (cablepath_export::to_csv(snap, &meta), "csv"),
            ExportFormatDto::Xlsx => (cablepath_export::to_xlsx(snap, &meta), "xlsx"),
            ExportFormatDto::Pdf => (cablepath_export::to_pdf(snap, &meta), "pdf"),
            ExportFormatDto::Json => (cablepath_export::to_json(snap, &meta), "json"),
        };
        let bytes = bytes.map_err(|e| AppError::Export(format!("export impossible : {e}")))?;
        let path = self.write_export(kind, ext, generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: snap.summary.route_count,
            unresolved_count: snap.summary.unresolved_route_ids.len() as u32,
        })
    }
}

/// `generated_at` as digits only (`YYYYMMDDhhmmss`).
/// `YYYYMMDD-HHMMSS` from an ISO UTC time (sortable, safe in a file name).
/// Largest pull sheet the reader takes.
pub(crate) const MAX_SHEET_BYTES: u64 = 16 * 1024 * 1024;

/// Is this a file name the pull sheet reader takes?
pub(crate) fn is_sheet_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["csv", "txt", "xlsx", "xlsm", "xlsb", "xls", "ods", "pdf"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    })
}

fn stamp_dash(generated_at: &str) -> String {
    let d = stamp(generated_at);
    if d.len() >= 14 {
        format!("{}-{}", &d[..8], &d[8..14])
    } else {
        d
    }
}

fn backup_dto(i: cablepath_project_store::BackupInfo) -> BackupDto {
    BackupDto {
        file_name: i.file_name,
        path: i.path.to_string_lossy().into_owned(),
        bytes: i.bytes,
        schema_version: i.schema_version,
        ok: i.ok,
        problem: i.problem,
    }
}

fn stamp(generated_at: &str) -> String {
    generated_at
        .chars()
        .take(19)
        .filter(char::is_ascii_digit)
        .collect()
}

fn export_io(e: std::io::Error) -> AppError {
    AppError::Export(format!("écriture impossible (détail : {e})"))
}

/// Write `bytes` to `dest` without ever replacing a file: a temporary file
/// next to it is published with `create_new` + rename (fails if `dest`
/// exists; no hard links, so exFAT/FAT drives and shares work).
fn write_new_file(dest: &Path, bytes: &[u8]) -> Result<(), AppError> {
    let dir = dest
        .parent()
        .ok_or_else(|| AppError::Export(format!("chemin refusé : {}", dest.display())))?;
    let tmp = dir.join(format!(
        ".{}.part",
        dest.file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default()
    ));
    std::fs::write(&tmp, bytes).map_err(export_io)?;
    let linked = cablepath_project_store::publish_new_file(&tmp, dest);
    let _ = std::fs::remove_file(&tmp);
    linked.map_err(|e| {
        if e.kind() == std::io::ErrorKind::AlreadyExists {
            AppError::Export(format!(
                "le fichier existe déjà, il n'est jamais remplacé : {}",
                dest.display()
            ))
        } else {
            export_io(e)
        }
    })
}

fn lib_err(m: &str) -> AppError {
    AppError::Plan(m.to_string())
}

/// The bytes of a library file (absolute path, bounded size).
fn read_library_file(path: &Path) -> Result<Vec<u8>, AppError> {
    if !path.is_absolute() {
        return Err(lib_err(&format!(
            "chemin refusé : un chemin absolu est attendu ({})",
            path.display()
        )));
    }
    let meta = std::fs::metadata(path).map_err(|e| {
        lib_err(&format!(
            "fichier introuvable : {} (détail : {e})",
            path.display()
        ))
    })?;
    if !meta.is_file() {
        return Err(lib_err(&format!("pas un fichier : {}", path.display())));
    }
    if meta.len() > crate::library_csv::MAX_BYTES as u64 {
        return Err(lib_err(&format!(
            "fichier trop gros ({} octets, limite {})",
            meta.len(),
            crate::library_csv::MAX_BYTES
        )));
    }
    crate::read_capped(path, crate::library_csv::MAX_BYTES as u64)
        .map_err(|e| lib_err(&format!("lecture impossible (détail : {e})")))
}

/// A sheet row as a planned line, values as written.
fn planned_from_row(r: &cablepath_pullsheet::SheetRow) -> PlannedRecord {
    PlannedRecord {
        cable_id: r.cable_id.clone(),
        from: r.from.clone(),
        to: r.to.clone(),
        cable_type: r.cable_type.clone(),
        length_raw: r.length_raw.clone(),
        notes: r.notes.clone(),
        sheet_row: r.row as i64,
        description: r.description.clone(),
        quantity_raw: r.quantity_raw.clone(),
        event: r.event.clone(),
        room: r.room.clone(),
        system: r.system.clone(),
    }
}

/// Sheet fields an operator may edit, with their French names. Not the
/// cable id (the line's identity) nor the length (evidence only).
const EDITABLE_SHEET_FIELDS: [(&str, &str); 9] = [
    ("description", "désignation"),
    ("quantity", "quantité"),
    ("from", "origine"),
    ("to", "destination"),
    ("cable_type", "type de câble"),
    ("event", "événement"),
    ("room", "salle"),
    ("system", "système"),
    ("notes", "notes"),
];

fn sheet_field_label(field: &str) -> Option<&'static str> {
    EDITABLE_SHEET_FIELDS
        .iter()
        .find(|(k, _)| *k == field)
        .map(|(_, l)| *l)
}

fn sheet_field_mut<'a>(p: &'a mut PlannedRecord, field: &str) -> Option<&'a mut String> {
    Some(match field {
        "description" => &mut p.description,
        "quantity" => &mut p.quantity_raw,
        "from" => &mut p.from,
        "to" => &mut p.to,
        "cable_type" => &mut p.cable_type,
        "event" => &mut p.event,
        "room" => &mut p.room,
        "system" => &mut p.system,
        "notes" => &mut p.notes,
        _ => return None,
    })
}

fn sheet_line(p: &PlannedRecord, edits: &[SheetEditRecord]) -> SheetLineDto {
    SheetLineDto {
        edits: edits
            .iter()
            .filter(|e| e.cable_id == p.cable_id)
            .map(|e| SheetEditDto {
                field: e.field.clone(),
                value: e.value.clone(),
                original: e.original.clone(),
            })
            .collect(),
        cable_id: p.cable_id.clone(),
        sheet_row: p.sheet_row.max(0) as u32,
        description: p.description.clone(),
        quantity: p.quantity_raw.clone(),
        from: p.from.clone(),
        to: p.to.clone(),
        cable_type: p.cable_type.clone(),
        length: p.length_raw.clone(),
        event: p.event.clone(),
        room: p.room.clone(),
        system: p.system.clone(),
        notes: p.notes.clone(),
    }
}

/// A drawing at or above this size is read slowly and with a lot of memory
/// (a real 85 MB DWG took about 30 s and 3.5 GB; ADR-0008).
pub const LARGE_DRAWING_BYTES: u64 = 30 * 1024 * 1024;

/// The warning shown after reading a large drawing, `None` for a small one.
/// A DWG is converted to DXF in memory first, so it is named as the slower case.
pub fn large_drawing_notice(name: &str, bytes: u64) -> Option<String> {
    if bytes < LARGE_DRAWING_BYTES {
        return None;
    }
    let dwg = name.to_ascii_lowercase().ends_with(".dwg");
    Some(format!(
        "gros dessin {name} ({} Mo) : la lecture prend plusieurs dizaines de secondes et beaucoup de mémoire{}",
        bytes / (1024 * 1024),
        if dwg {
            " (le DWG est converti en DXF en mémoire)"
        } else {
            ""
        }
    ))
}

/// Parse a JSON document as `T` and return its canonical text, or a French refusal.
fn canonical_doc<T: serde::Serialize + serde::de::DeserializeOwned>(
    json: Option<&str>,
    what: &str,
) -> Result<Option<String>, AppError> {
    match json {
        None => Ok(None),
        Some(j) => {
            let v: T = serde_json::from_str(j)
                .map_err(|e| AppError::Rules(format!("{what} refus\u{e9} : {e}")))?;
            serde_json::to_string(&v)
                .map(Some)
                .map_err(|e| AppError::Rules(format!("{what} : {e}")))
        }
    }
}

#[cfg(test)]
mod large_drawing_tests {
    use super::*;

    #[test]
    fn only_drawings_from_30_mib_get_a_notice() {
        assert_eq!(large_drawing_notice("a.dxf", LARGE_DRAWING_BYTES - 1), None);
        let dxf = large_drawing_notice("a.dxf", LARGE_DRAWING_BYTES).unwrap();
        assert!(dxf.contains("30 Mo") && !dxf.contains("converti"), "{dxf}");
        let dwg = large_drawing_notice("PLAN.DWG", 85 * 1024 * 1024).unwrap();
        assert!(dwg.contains("85 Mo") && dwg.contains("converti"), "{dwg}");
    }
}
