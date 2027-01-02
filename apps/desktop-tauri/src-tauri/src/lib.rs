//! Tauri 2 shell. Commands only delegate to `cablepath-app-core`; no calculation
//! or data lives here. The UI sends a route id, never geometry or lengths.
//! Project paths from the UI are checked in app-core (`<name>.cablepath` only).

mod player;

use cablepath_app_core::dmxout::{DmxSender, Shared};
use cablepath_app_core::{
    AppError, InventoryState, PlanSession, ProjectSource, ProjectWorkspace, SyntheticProject,
    create_project as core_create, open_project as core_open,
    save_synthetic_demo as core_save_demo, snapshot,
};
use cablepath_app_dto::intake::{IntakeChoicesDto, IntakeReportDto, IntakeStateDto};
use cablepath_app_dto::{
    CalculationResultDto, ColumnMappingDto, ExportFormatDto, ExportResultDto, InventoryPreviewDto,
    InventoryStatusDto, PlanStateDto, ProjectSnapshotDto, PullSheetPreviewDto, RouteSummary,
    SheetReadDto, SlackPolicyInputDto, WorkspaceStateDto, needs::CableNeedsDto,
};
use std::path::Path;
use std::sync::Mutex;
use tauri::State;

type Boxed = Box<dyn ProjectSource + Send + Sync>;
type Source = Mutex<Boxed>;

// A poisoned lock only means an earlier command panicked; the source is
// replaced wholesale, never partially mutated, so it is still consistent.
fn lock<'a>(source: &'a State<'_, Source>) -> std::sync::MutexGuard<'a, Boxed> {
    source.lock().unwrap_or_else(|e| e.into_inner())
}

/// Builds the new project's full snapshot first and swaps the source in only
/// if that succeeded, so a failure leaves the previous project active.
fn switch_to(source: &State<'_, Source>, next: Boxed) -> Result<ProjectSnapshotDto, AppError> {
    let snap = snapshot(next.as_ref())?;
    *lock(source) = next;
    Ok(snap)
}

/// The active project's routes and results in one call.
#[tauri::command]
fn project_snapshot(source: State<'_, Source>) -> Result<ProjectSnapshotDto, AppError> {
    snapshot(lock(&source).as_ref())
}

#[tauri::command]
fn list_routes(source: State<'_, Source>) -> Vec<RouteSummary> {
    lock(&source).list_routes()
}

#[tauri::command]
fn calculate_route(
    route_id: String,
    source: State<'_, Source>,
) -> Result<CalculationResultDto, AppError> {
    lock(&source).calculate_route(&route_id)
}

/// Create an empty `<name>.cablepath` project and make it the active source.
#[tauri::command]
fn create_project(path: String, source: State<'_, Source>) -> Result<ProjectSnapshotDto, AppError> {
    let project = core_create(Path::new(&path))?;
    switch_to(&source, Box::new(project))
}

/// Open an existing project and make it the active source.
#[tauri::command]
fn open_project(path: String, source: State<'_, Source>) -> Result<ProjectSnapshotDto, AppError> {
    let project = core_open(Path::new(&path))?;
    switch_to(&source, Box::new(project))
}

/// Save the SYNTHETIC demo routes as a new project and make it active.
#[tauri::command]
fn save_synthetic_demo(
    path: String,
    source: State<'_, Source>,
) -> Result<ProjectSnapshotDto, AppError> {
    let project = core_save_demo(Path::new(&path))?;
    switch_to(&source, Box::new(project))
}

// --- Plan (DXF) and traced routes ---
// The UI sends a file path or the snap ids the operator clicked; geometry and
// lengths are computed by app-core (`cablepath-cad` and the engine).

type OpenPlan = Mutex<Option<PlanSession>>;
/// The stock inventory (applied and pending). Held in memory only.
type Stock = Mutex<InventoryState>;

fn lock_stock<'a>(stock: &'a State<'_, Stock>) -> std::sync::MutexGuard<'a, InventoryState> {
    stock.lock().unwrap_or_else(|e| e.into_inner())
}

fn lock_plan<'a>(plan: &'a State<'_, OpenPlan>) -> std::sync::MutexGuard<'a, Option<PlanSession>> {
    plan.lock().unwrap_or_else(|e| e.into_inner())
}

fn no_plan() -> AppError {
    AppError::Plan("aucun plan ouvert".to_string())
}

/// Open the SYNTHETIC venue drawing built into the app.
#[tauri::command]
fn open_demo_plan(
    plan: State<'_, OpenPlan>,
    stock: State<'_, Stock>,
) -> Result<PlanStateDto, AppError> {
    let mut session = PlanSession::demo()?;
    session.set_inventory(lock_stock(&stock).applied().cloned());
    let state = session.state()?;
    *lock_plan(&plan) = Some(session);
    Ok(state)
}

/// The system's file window: a drawing to open, a project folder to open, or
/// the place of a new project. `None` when the operator cancels. Only the
/// chosen path comes back; the core still checks it. `async`: the blocking
/// dialog calls must not run on the main thread.
#[tauri::command(async)]
fn pick_path(kind: String, window: tauri::Window) -> Result<Option<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = window.dialog().file().set_parent(&window);
    let picked = match kind.as_str() {
        "drawing" => dialog
            .add_filter("DWG, DXF", &["dwg", "DWG", "dxf", "DXF"])
            .blocking_pick_file(),
        "ledwall" => dialog
            .add_filter("LED Wall Tool", &["ledwall"])
            .blocking_pick_file(),
        "gdtf" => dialog
            .add_filter("GDTF", &["gdtf", "GDTF"])
            .blocking_pick_file(),
        "mvr" => dialog
            .add_filter("MVR", &["mvr", "MVR"])
            .blocking_pick_file(),
        "avoffice" => dialog
            .add_filter("AV OFFICE", &["avoffice", "AVOFFICE"])
            .blocking_pick_file(),
        "stockcsv" | "inventory" => dialog
            .add_filter("CSV", &["csv", "CSV"])
            .blocking_pick_file(),
        "project" | "slides" => dialog.blocking_pick_folder(),
        "slides-file" => dialog
            .add_filter(
                "PDF, PowerPoint",
                &["pdf", "PDF", "pptx", "PPTX", "ppt", "ppsx", "pps", "pptm"],
            )
            .blocking_pick_file(),
        // The filter makes Windows add `.cablepath` to a typed name; the core
        // completes it anyway (`complete_new_project_path`).
        "new-project" => dialog
            .add_filter("Projet StageBay", &["cablepath"])
            .set_file_name("Projet.cablepath")
            .blocking_save_file(),
        other => {
            return Err(AppError::Prefs(format!(
                "type de fen\u{ea}tre inconnu : {other}"
            )));
        }
    };
    picked
        .map(|p| {
            let path = p
                .into_path()
                .map_err(|e| AppError::Prefs(format!("chemin illisible ; d\u{e9}tail : {e}")))?;
            path.into_os_string()
                .into_string()
                .map_err(|p| AppError::Prefs(format!("chemin illisible : {}", p.to_string_lossy())))
        })
        .transpose()
}

/// Open a DWG or DXF (read only; the file is never changed). `async`: a large
/// DWG takes tens of seconds, which would freeze the window.
#[tauri::command(async)]
fn open_dxf(
    path: String,
    plan: State<'_, OpenPlan>,
    stock: State<'_, Stock>,
) -> Result<PlanStateDto, AppError> {
    let mut session = PlanSession::open_dxf(Path::new(path.trim()))?;
    session.set_inventory(lock_stock(&stock).applied().cloned());
    let state = session.state()?;
    *lock_plan(&plan) = Some(session);
    Ok(state)
}

/// Trace the next route through the picked snap ids.
#[tauri::command]
fn trace_plan_route(
    picks: Vec<String>,
    plan: State<'_, OpenPlan>,
) -> Result<PlanStateDto, AppError> {
    let mut guard = lock_plan(&plan);
    let session = guard.as_mut().ok_or_else(no_plan)?;
    session.trace(&picks)?;
    session.state()
}

/// Remove the last traced route.
#[tauri::command]
fn undo_plan_route(plan: State<'_, OpenPlan>) -> Result<PlanStateDto, AppError> {
    let mut guard = lock_plan(&plan);
    let session = guard.as_mut().ok_or_else(no_plan)?;
    session.undo_last();
    session.state()
}

// --- Stock inventory (staged import: preview, then apply or cancel) ---

/// Read an inventory CSV (read only) and return the review. Nothing is
/// applied yet.
#[tauri::command]
fn preview_inventory(
    path: String,
    stock: State<'_, Stock>,
) -> Result<InventoryPreviewDto, AppError> {
    lock_stock(&stock).preview_path(Path::new(path.trim()))
}

/// Apply the last preview; an open drawing starts using it at once.
#[tauri::command]
fn apply_inventory(
    stock: State<'_, Stock>,
    plan: State<'_, OpenPlan>,
) -> Result<InventoryStatusDto, AppError> {
    let mut stock = lock_stock(&stock);
    let status = stock.apply()?;
    if let Some(session) = lock_plan(&plan).as_mut() {
        session.set_inventory(stock.applied().cloned());
    }
    Ok(status)
}

/// Drop the last preview.
#[tauri::command]
fn cancel_inventory(stock: State<'_, Stock>) {
    lock_stock(&stock).cancel();
}

/// The applied inventory, if any.
#[tauri::command]
fn inventory_status(stock: State<'_, Stock>) -> Option<InventoryStatusDto> {
    lock_stock(&stock).status()
}

/// Set (or clear, with `null`) the cable family of a traced route.
#[tauri::command]
fn set_route_cable_type(
    route_id: String,
    family: Option<String>,
    plan: State<'_, OpenPlan>,
) -> Result<PlanStateDto, AppError> {
    let mut guard = lock_plan(&plan);
    let session = guard.as_mut().ok_or_else(no_plan)?;
    session.set_route_cable_type(&route_id, family.as_deref())?;
    session.state()
}

/// The open drawing's state again (after the inventory changed).
#[tauri::command]
fn plan_state(plan: State<'_, OpenPlan>) -> Result<PlanStateDto, AppError> {
    let guard = lock_plan(&plan);
    guard.as_ref().ok_or_else(no_plan)?.state()
}

/// Close the drawing; the screen goes back to the active project.
#[tauri::command]
fn close_plan(plan: State<'_, OpenPlan>) {
    *lock_plan(&plan) = None;
}

// --- Project workspace (the real flow, saved after every change) ---
// open/create project -> import drawing -> trace -> inventory + slack ->
// review cable list -> export. All logic is in app-core.

type Workspace = Mutex<Option<ProjectWorkspace>>;

/// The viewer's display list of the last drawing asked for, by source id
/// (the original is immutable once registered, so the id is the cache key).
type ViewCache = Mutex<Option<(String, std::sync::Arc<Vec<u8>>)>>;

fn lock_ws<'a>(
    ws: &'a State<'_, Workspace>,
) -> std::sync::MutexGuard<'a, Option<ProjectWorkspace>> {
    ws.lock().unwrap_or_else(|e| e.into_inner())
}

fn with_ws<T>(
    ws: &State<'_, Workspace>,
    f: impl FnOnce(&mut ProjectWorkspace) -> Result<T, AppError>,
) -> Result<T, AppError> {
    let mut guard = lock_ws(ws);
    let w = guard
        .as_mut()
        .ok_or_else(|| AppError::Store("aucun projet ouvert".to_string()))?;
    f(w)
}

/// [`with_ws`] for the exports of the cable list: the cables of every drawing
/// are measured first, large files included.
fn with_all_measured<T>(
    ws: &State<'_, Workspace>,
    f: impl FnOnce(&ProjectWorkspace) -> Result<T, AppError>,
) -> Result<T, AppError> {
    with_ws(ws, |w| {
        w.measure_all();
        f(w)
    })
}

#[tauri::command]
fn ws_create(path: String, ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    let mut w = ProjectWorkspace::create(Path::new(path.trim()))?;
    w.set_export_lang(export_lang_now());
    let state = w.state()?;
    *lock_ws(&ws) = Some(w);
    Ok(state)
}

// `async`: every drawing with cables is read (see `ws_import_drawing`).
#[tauri::command(async)]
fn ws_open(path: String, ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    let mut w = ProjectWorkspace::open(Path::new(path.trim()))?;
    w.set_export_lang(export_lang_now());
    let state = w.state()?;
    *lock_ws(&ws) = Some(w);
    Ok(state)
}

/// Where the scratch project lives (`<app local data dir>/scratch`).
fn scratch_root(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_local_data_dir()
        .map(|d| d.join("scratch"))
        .map_err(|e| {
            AppError::Store(format!(
                "dossier de travail sans projet introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

/// Close what is open and work without a named project: every workspace stays
/// usable, and the work is kept for the next start (`scratch`).
#[tauri::command(async)]
fn ws_open_scratch(
    app: tauri::AppHandle,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    let root = scratch_root(&app)?;
    let mut guard = lock_ws(&ws);
    *guard = None;
    let mut w = cablepath_app_core::scratch::open_scratch(&root)?;
    w.set_export_lang(export_lang_now());
    let state = w.state()?;
    *guard = Some(w);
    Ok(state)
}

/// Save the work done without a project as the new project `path`, and open it.
#[tauri::command(async)]
fn ws_save_scratch_as(
    path: String,
    app: tauri::AppHandle,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    use cablepath_app_core::scratch;
    let root = scratch_root(&app)?;
    let at = utc_now()?;
    let mut guard = lock_ws(&ws);
    let open = guard
        .as_mut()
        .ok_or_else(|| AppError::Store("aucun projet ouvert".to_string()))?;
    let mut w = scratch::save_scratch_as(open, Path::new(path.trim()), &at)?;
    w.set_export_lang(export_lang_now());
    let state = w.state()?;
    // Assigning closes the scratch, so its folder can be moved.
    *guard = Some(w);
    if let Err(e) = scratch::retire_scratch(&root) {
        // The project is saved; the next work without a project only starts
        // from the same content instead of empty.
        eprintln!("scratch project not set aside: {e}");
    }
    Ok(state)
}

#[tauri::command]
fn ws_state(ws: State<'_, Workspace>) -> Result<Option<WorkspaceStateDto>, AppError> {
    lock_ws(&ws).as_ref().map(|w| w.state()).transpose()
}

#[tauri::command]
fn ws_close(ws: State<'_, Workspace>) {
    *lock_ws(&ws) = None;
}

// `async`: a sync command runs on the main thread, and reading a large DWG
// takes tens of seconds, which would freeze the window.
#[tauri::command(async)]
fn ws_import_drawing(
    path: String,
    copy: bool,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.import_drawing(Path::new(path.trim()), copy))
}

/// Add a drawing to the project and open it (ADR-0011). The routes traced on
/// the drawing that was open stay on it and keep their lengths.
#[tauri::command(async)]
fn ws_add_drawing(
    path: String,
    copy: bool,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.add_drawing(Path::new(path.trim()), copy))
}

/// The whole open drawing for the plan viewer, as one binary display list
/// (`cablepath_view` format; the page gets an `ArrayBuffer`). Display only:
/// nothing measured comes from it. Slow on a big DWG (about 35 s for 85 MB),
/// so it runs off the main thread, holds no lock while it builds, and is
/// kept for the next call.
#[tauri::command(async)]
fn ws_plan_view(
    ws: State<'_, Workspace>,
    cache: State<'_, ViewCache>,
) -> Result<tauri::ipc::Response, AppError> {
    let (id, bytes) = with_ws(&ws, |w| w.open_drawing_bytes())?;
    if let Some((cid, data)) = cache.lock().unwrap_or_else(|e| e.into_inner()).as_ref()
        && *cid == id
    {
        return Ok(tauri::ipc::Response::new(data.as_ref().clone()));
    }
    cablepath_app_core::memory::ensure_room_for_drawing(&bytes)?;
    let _job = cablepath_app_core::diag::Activity::begin(
        "plan_view",
        &format!("{} Mo", bytes.len() / (1024 * 1024)),
    );
    let view = cablepath_view::build_view(&bytes).map_err(|e| AppError::Plan(e.to_string()))?;
    let data = std::sync::Arc::new(view.encode());
    *cache.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, data.clone()));
    Ok(tauri::ipc::Response::new(data.as_ref().clone()))
}

/// Open another drawing of the project.
#[tauri::command(async)]
fn ws_activate_drawing(
    source_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.activate_drawing(&source_id))
}

/// Read the closed drawings that opening the project left out (large files),
/// so their cables are measured.
#[tauri::command(async)]
fn ws_measure_drawings(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.measure_drawings())
}

/// Remove a closed drawing that owns no route or shared run.
#[tauri::command]
fn ws_remove_drawing(
    source_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.remove_drawing(&source_id))
}

#[tauri::command]
fn ws_trace(
    picks: Vec<String>,
    department: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.trace_in(&picks, department.as_deref()))
}

/// Trace a new cable with department and cable type; its id follows the
/// project's ID rule when one is set (ADR-0022).
#[tauri::command]
fn ws_trace_typed(
    picks: Vec<String>,
    department: Option<String>,
    cable_type: Option<String>,
    section: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.trace_with_section(
            &picks,
            department.as_deref(),
            cable_type.as_deref(),
            section.as_deref(),
        )
    })
}

/// Add a section to a cable path department.
#[tauri::command]
fn ws_add_section(
    department: String,
    name: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.add_section(&department, &name))
}

/// Put cables in a section of their department (`None` clears it).
#[tauri::command]
fn ws_set_section_many(
    route_ids: Vec<String>,
    section: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_section_many(&route_ids, section.as_deref()))
}

/// Write the open plan with its traced routes as an SVG (ADR-0022).
#[tauri::command(async)]
fn ws_export_plan_svg(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_plan_svg(&at))
}

/// Write the open plan with its traced routes as a PNG picture (ADR-0022).
#[tauri::command(async)]
fn ws_export_plan_png(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_plan_png(&at))
}

/// The three lines printed on each cable label.
#[tauri::command]
fn ws_label_template(ws: State<'_, Workspace>) -> Result<Vec<String>, AppError> {
    with_ws(&ws, |w| w.label_template())
}

/// Set the cable label lines (fields: cable, from, to, type, connector,
/// length, status, notes, department, route_type).
#[tauri::command]
fn ws_set_label_template(
    lines: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<Vec<String>, AppError> {
    with_ws(&ws, |w| w.set_label_template(&lines))
}

/// The project's cable ID pattern (empty = `C-nnn`).
#[tauri::command]
fn ws_cable_id_pattern(ws: State<'_, Workspace>) -> Result<String, AppError> {
    with_ws(&ws, |w| w.cable_id_pattern())
}

/// Set the cable ID pattern, e.g. `{DEPT}-{TYPE}-{nnn}`.
#[tauri::command]
fn ws_set_cable_id_pattern(
    pattern: String,
    ws: State<'_, Workspace>,
) -> Result<String, AppError> {
    with_ws(&ws, |w| w.set_cable_id_pattern(&pattern))
}

/// Trace a new cable in the department named by the operator ("Other" in
/// the pop-up); the department is created when it is new.
#[tauri::command]
fn ws_trace_named_department(
    picks: Vec<String>,
    name: String,
    color: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.trace_in_named_department(&picks, &name, &color))
}

/// Re-trace an existing route through edited picks (keeps id, type, notes).
#[tauri::command]
fn ws_edit_route(
    route_id: String,
    picks: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.edit_route(&route_id, &picks))
}

/// Make the start of a route (picks 0..=upto) a shared run.
#[tauri::command]
fn ws_create_run(
    route_id: String,
    upto: usize,
    name: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.create_run_from_route(&route_id, upto, &name))
}

/// Edit a shared run's picks; every cable on it is re-measured.
#[tauri::command]
fn ws_edit_run(
    run_id: String,
    picks: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.edit_run(&run_id, &picks))
}

#[tauri::command]
fn ws_rename_run(
    run_id: String,
    name: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.rename_run(&run_id, &name))
}

/// Remove a shared run; its cables keep its points.
#[tauri::command]
fn ws_remove_run(run_id: String, ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.remove_run(&run_id))
}

/// Cable library (spec §8): add a cable type.
#[tauri::command]
fn ws_create_cable_type(
    input: cablepath_app_dto::CableTypeInputDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.create_cable_type(&input))
}

#[tauri::command]
fn ws_update_cable_type(
    type_id: String,
    input: cablepath_app_dto::CableTypeInputDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.update_cable_type(&type_id, &input))
}

#[tauri::command]
fn ws_duplicate_cable_type(
    type_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.duplicate_cable_type(&type_id))
}

#[tauri::command]
fn ws_archive_cable_type(
    type_id: String,
    archived: bool,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.archive_cable_type(&type_id, archived))
}

/// Read a library file (export or company template): what it would change.
#[tauri::command]
fn ws_preview_library(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::LibraryPreviewDto, AppError> {
    with_ws(&ws, |w| w.preview_library(Path::new(path.trim())))
}

#[tauri::command]
fn ws_apply_library(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    // A safe copy first (spec §13): if it cannot be saved, nothing changes.
    let at = utc_now()?;
    with_ws(&ws, |w| {
        w.create_backup(&at)?;
        w.apply_library()
    })
}

#[tauri::command]
fn ws_cancel_library(ws: State<'_, Workspace>) -> Result<(), AppError> {
    with_ws(&ws, |w| {
        w.cancel_library();
        Ok(())
    })
}

/// Write the library as CSV: to the project's exports (no `dest`) or to a
/// `.csv` path (company template). Never replaces a file.
#[tauri::command]
fn ws_export_library(
    dest: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::LibraryExportDto, AppError> {
    let at = utc_now()?;
    let dest = dest.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    with_ws(&ws, |w| {
        w.export_library(dest.as_deref().map(Path::new), &at)
    })
}

/// Saves a consistent copy of the open project in its `backups/` folder.
#[tauri::command]
fn ws_create_backup(
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::BackupDto>, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| {
        w.create_backup(&at)?;
        w.list_backups()
    })
}

/// Writes a checked `.zip` archive of the open project (`dest` empty: its
/// `archives/` folder).
#[tauri::command]
fn ws_create_archive(
    dest: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::ArchiveDto, AppError> {
    let at = utc_now()?;
    let dest = dest.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    with_ws(&ws, |w| {
        w.create_archive(dest.as_deref().map(Path::new), &at)
    })
}

/// Restores a backup of the open project as a NEW project folder. The open
/// project is not changed and is not switched.
#[tauri::command]
fn ws_restore_backup(
    file_name: String,
    dest: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::RestoreDto, AppError> {
    with_ws(&ws, |w| {
        w.restore_backup(file_name.trim(), Path::new(dest.trim()))
    })
}

/// The open project's backups, each checked read-only.
#[tauri::command]
fn ws_list_backups(
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::BackupDto>, AppError> {
    with_ws(&ws, |w| w.list_backups())
}

#[tauri::command]
fn ws_undo(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.undo_last())
}

/// Edit one sheet value (kept beside the sheet's own value).
#[tauri::command]
fn ws_edit_sheet_value(
    cable_id: String,
    field: String,
    value: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.edit_sheet_value(&cable_id, &field, &value))
}

/// Set De or À on many sheet lines (manual edits), or `value: null` to put
/// the sheet's values back. All or nothing.
#[tauri::command]
fn ws_edit_sheet_values_many(
    cable_ids: Vec<String>,
    field: String,
    value: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.edit_sheet_values_many(&cable_ids, &field, value.as_deref())
    })
}

/// Accept a validation warning (reviewer and reason required; saved with
/// history).
#[tauri::command]
fn ws_accept_issue(
    issue_id: String,
    reviewer: String,
    reason: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.accept_validation_issue(&issue_id, &reviewer, &reason)
    })
}

/// Withdraw a warning's acceptance (the history keeps who withdrew it).
#[tauri::command]
fn ws_withdraw_issue(
    issue_id: String,
    reviewer: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.withdraw_validation_acceptance(&issue_id, &reviewer)
    })
}

/// Remove an edit: back to the sheet's value.
#[tauri::command]
fn ws_revert_sheet_value(
    cable_id: String,
    field: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.revert_sheet_value(&cable_id, &field))
}

#[tauri::command]
fn ws_link_route(
    cable_id: String,
    route_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.link_route(&cable_id, &route_id))
}

#[tauri::command]
fn ws_unlink_route(
    cable_id: String,
    route_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.unlink_route(&cable_id, &route_id))
}

#[tauri::command]
fn ws_remove_route(
    route_id: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.remove_route(&route_id))
}

#[tauri::command]
fn ws_set_cable_type(
    route_id: String,
    family: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_route_cable_type(&route_id, family.as_deref())
    })
}

/// Takeoff bulk assignment: one type (or none) on every listed cable, all
/// or nothing.
#[tauri::command]
fn ws_set_cable_type_many(
    route_ids: Vec<String>,
    family: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_cable_type_many(&route_ids, family.as_deref())
    })
}

/// Put cables in a cable path department (or none), all or nothing (ADR-0012).
#[tauri::command]
fn ws_set_department_many(
    route_ids: Vec<String>,
    department: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_department_many(&route_ids, department.as_deref())
    })
}

/// Set how cables travel (tray, conduit, rack-to-rack, room-to-room, other),
/// all or nothing (ADR-0022). `None` = not set.
#[tauri::command]
fn ws_set_route_type_many(
    route_ids: Vec<String>,
    route_type: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_route_type_many(&route_ids, route_type.as_deref())
    })
}

/// A department's colour and/or visibility on the plan (display only).
#[tauri::command]
fn ws_set_department_style(
    key: String,
    color: Option<String>,
    visible: Option<bool>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_department_style(&key, color.as_deref(), visible)
    })
}

#[tauri::command]
fn ws_add_department(
    name: String,
    color: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.add_department(&name, &color))
}

#[tauri::command]
fn ws_set_notes(
    route_id: String,
    notes: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_route_notes(&route_id, &notes))
}

#[tauri::command]
fn ws_preview_inventory(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<InventoryPreviewDto, AppError> {
    with_ws(&ws, |w| w.preview_inventory(Path::new(path.trim())))
}

#[tauri::command]
fn ws_apply_inventory(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.apply_inventory())
}

#[tauri::command]
fn ws_cancel_inventory(ws: State<'_, Workspace>) -> Result<(), AppError> {
    with_ws(&ws, |w| {
        w.cancel_inventory();
        Ok(())
    })
}

/// Set or remove the ceiling height (ADR-0017).
#[tauri::command]
fn ws_set_ceiling(
    height_um: Option<i64>,
    approved_by: Option<String>,
    approved_date: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_ceiling(height_um, approved_by.as_deref(), approved_date.as_deref())
    })
}

#[tauri::command]
fn ws_set_slack(
    input: SlackPolicyInputDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| {
        w.set_slack(&input)?;
        w.state()
    })
}

#[tauri::command]
fn ws_set_signal_flow(
    flow: cablepath_app_dto::SignalFlowDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_signal_flow(&flow))
}

/// Export the LED wall cable schedule, parts list or labels as CSV (`kind`: cables, parts, labels).
#[tauri::command]
fn ws_export_led(kind: String, ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_led(&kind, &at))
}

/// Import a ledwalltool `.ledwall` file (read only; the original is kept in the project).
#[tauri::command]
fn ws_import_ledwall(
    path: String,
    replace: bool,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.import_ledwall(Path::new(path.trim()), replace))
}

/// The project's equipment library (current revision of each type).
#[tauri::command]
fn ws_equipment_library(
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::equipment::EquipmentTypeDto>, AppError> {
    with_ws(&ws, |w| w.equipment_library())
}

/// Read a `.gdtf` file and stage it against the library. Nothing is written to the library.
#[tauri::command]
fn ws_equipment_stage(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::equipment::StagedEquipmentImportDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.stage_gdtf(Path::new(path.trim()), &at))
}

/// Whether each path exists on this computer, in the order given. Only yes or no comes back:
/// the pre-show check of Live Operations never reads a file (ADR-0018).
#[tauri::command]
fn ws_files_exist(paths: Vec<String>) -> Vec<bool> {
    paths.iter().map(|p| Path::new(p.trim()).exists()).collect()
}

/// The files directly inside a folder of slide pictures. Names only: nothing is opened.
#[tauri::command(async)]
fn ws_slide_folder(dir: String) -> Result<Vec<String>, AppError> {
    cablepath_app_core::diskcheck::files_in(&dir, 2000).map_err(AppError::Prefs)
}

/// Turn a PDF or PowerPoint deck into slide pictures inside the open project;
/// returns the deck's name, one file per slide and its notes. Off the window's
/// thread: a long deck takes time.
#[tauri::command]
async fn ws_slide_document(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<(String, Vec<String>, Vec<String>), AppError> {
    use cablepath_app_core::{pdf_slides, pptx_slides};
    let root = with_ws(&ws, |w| Ok(w.dir().join("slides")))?;
    tauri::async_runtime::spawn_blocking(move || {
        if pptx_slides::is_powerpoint(&path) {
            pptx_slides::render_pptx(&path, &root)
        } else {
            pdf_slides::render_pdf(&path, &root)
        }
    })
    .await
    .map_err(|e| AppError::Prefs(e.to_string()))?
    .map(|r| (r.deck, r.files, r.notes))
    .map_err(AppError::Prefs)
}

/// The speaker remote, only while the operator has it switched on.
#[derive(Default)]
struct SpeakerRemote(std::sync::Mutex<Option<cablepath_app_core::speaker_remote::Remote>>);

/// Switch the speaker remote on: a small web page on the local network. Returns
/// its address and access code. A new switch-on gives a new code.
#[tauri::command(async)]
fn remote_start(remote: State<'_, SpeakerRemote>) -> Result<(String, String), AppError> {
    use cablepath_app_core::speaker_remote::{Remote, lan_address};
    let mut slot = remote
        .0
        .lock()
        .map_err(|_| AppError::Network("t\u{e9}l\u{e9}commande verrouill\u{e9}e".into()))?;
    *slot = None;
    let r = Remote::start(std::net::Ipv4Addr::UNSPECIFIED.into()).map_err(AppError::Network)?;
    let host = lan_address().map_or_else(
        || "<adresse-de-cet-ordinateur>".to_string(),
        |ip| ip.to_string(),
    );
    let answer = (
        format!("http://{host}:{}/#{}", r.port, r.code),
        r.code.clone(),
    );
    *slot = Some(r);
    Ok(answer)
}

#[tauri::command(async)]
fn remote_stop(remote: State<'_, SpeakerRemote>) {
    if let Ok(mut slot) = remote.0.lock() {
        *slot = None;
    }
}

/// The devices that reached the remote with the right code, with the
/// operator's verdict on each ("pending", "allowed" or "refused").
#[tauri::command]
fn remote_devices(
    remote: State<'_, SpeakerRemote>,
) -> Vec<cablepath_app_core::speaker_remote::DeviceInfo> {
    remote
        .0
        .lock()
        .ok()
        .and_then(|slot| slot.as_ref().map(cablepath_app_core::speaker_remote::Remote::devices))
        .unwrap_or_default()
}

/// The operator's answer for one waiting or known device.
#[tauri::command]
fn remote_decide(ip: String, allow: bool, remote: State<'_, SpeakerRemote>) {
    if let Ok(slot) = remote.0.lock()
        && let Some(r) = slot.as_ref()
    {
        r.decide(&ip, allow);
    }
}

/// Let new devices in without asking (off every time the remote is switched on).
#[tauri::command]
fn remote_set_auto(on: bool, remote: State<'_, SpeakerRemote>) {
    if let Ok(slot) = remote.0.lock()
        && let Some(r) = slot.as_ref()
    {
        r.set_auto_allow(on);
    }
}

/// Is the firewall rule for the remote in place? "allowed", "missing" or
/// "unsupported" (not Windows). Changes nothing.
#[tauri::command(async)]
fn remote_firewall_status() -> String {
    cablepath_app_core::remote_firewall::status().code().to_string()
}

/// Add or remove the firewall rule for the remote. Only ever called from the
/// operator's own click; Windows shows its administrator prompt.
#[tauri::command(async)]
fn remote_firewall_set(add: bool) -> Result<String, AppError> {
    cablepath_app_core::remote_firewall::set(add)
        .map(|s| s.code().to_string())
        .map_err(AppError::Network)
}

/// Give the remote the slide to show and take its presses (`next`, `previous`).
#[tauri::command]
fn remote_sync(
    state: cablepath_app_core::speaker_remote::SlideState,
    remote: State<'_, SpeakerRemote>,
) -> Vec<String> {
    let Ok(slot) = remote.0.lock() else {
        return Vec::new();
    };
    slot.as_ref().map_or_else(Vec::new, |r| {
        r.sync(state)
            .into_iter()
            .map(|p| p.text().to_string())
            .collect()
    })
}

/// Read an `.mvr` scene into patch rows. The original is copied into the project; the patch is
/// not touched (the screen plans and applies the accepted rows).
#[tauri::command]
fn ws_mvr_read(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::mvr::MvrPreviewDto, AppError> {
    with_ws(&ws, |w| w.read_mvr_scene(Path::new(path.trim())))
}

/// The staged import still waiting for a decision, if any.
#[tauri::command]
fn ws_equipment_pending(
    ws: State<'_, Workspace>,
) -> Result<Option<cablepath_app_dto::equipment::StagedEquipmentImportDto>, AppError> {
    with_ws(&ws, |w| w.pending_equipment_import())
}

/// Accept or skip one staged row, or every row when `position` is `None`.
#[tauri::command]
fn ws_equipment_decide(
    batch: String,
    position: Option<i64>,
    accept: bool,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::equipment::StagedEquipmentImportDto, AppError> {
    with_ws(&ws, |w| match position {
        Some(p) => w.decide_equipment_row(&batch, p, accept),
        None => w.decide_equipment_all(&batch, accept),
    })
}

/// Write the accepted rows in one transaction.
#[tauri::command]
fn ws_equipment_apply(
    batch: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::equipment::EquipmentApplyDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.apply_equipment_import(&batch, &at))
}

/// Close a staged import without writing anything to the library.
#[tauri::command]
fn ws_equipment_discard(batch: String, ws: State<'_, Workspace>) -> Result<(), AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.discard_equipment_import(&batch, &at))
}

#[tauri::command]
fn ws_set_gear(
    gear: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_gear(gear.as_deref()))
}

/// The project's stock catalogue (the whole product export).
#[tauri::command]
fn ws_stock_catalogue(
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::stock::StockItemDto>, AppError> {
    with_ws(&ws, |w| w.stock_catalogue())
}

/// Read a product export CSV and stage it against the catalogue. Nothing is written to it.
#[tauri::command]
fn ws_stock_stage(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::stock::StagedStockImportDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.stage_stock_csv(Path::new(path.trim()), &at))
}

/// The staged catalogue import still waiting for a decision, if any.
#[tauri::command]
fn ws_stock_pending(
    ws: State<'_, Workspace>,
) -> Result<Option<cablepath_app_dto::stock::StagedStockImportDto>, AppError> {
    with_ws(&ws, |w| w.pending_stock_import())
}

/// Accept or skip one staged row, or every row when `position` is `None`.
#[tauri::command]
fn ws_stock_decide(
    batch: String,
    position: Option<i64>,
    accept: bool,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::stock::StagedStockImportDto, AppError> {
    with_ws(&ws, |w| match position {
        Some(p) => w.decide_stock_row(&batch, p, accept),
        None => w.decide_stock_all(&batch, accept),
    })
}

/// Write the accepted rows in one transaction.
#[tauri::command]
fn ws_stock_apply(
    batch: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::equipment::EquipmentApplyDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.apply_stock_import(&batch, &at))
}

/// Close a staged catalogue import without writing anything.
#[tauri::command]
fn ws_stock_discard(batch: String, ws: State<'_, Workspace>) -> Result<(), AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.discard_stock_import(&batch, &at))
}

#[tauri::command]
fn ws_set_net_routes(
    routes: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_net_routes(routes.as_deref()))
}

#[tauri::command]
fn ws_set_audio_strips(
    strips: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_audio_strips(strips.as_deref()))
}

#[tauri::command]
fn ws_set_rigging(
    rigging: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_rigging(rigging.as_deref()))
}

/// Run every stored rigging setup and return the report as JSON text.
#[tauri::command]
fn ws_rigging_report(ws: State<'_, Workspace>) -> Result<String, AppError> {
    with_ws(&ws, |w| {
        let r = w.rigging_report()?;
        serde_json::to_string(&r).map_err(|e| AppError::Rules(format!("rigging : {e}")))
    })
}

/// Stage an `.avoffice` file against the project's equipment. Writes nothing.
#[tauri::command]
fn ws_avoffice_preview(
    path: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::AvofficePreviewDto, AppError> {
    with_ws(&ws, |w| w.avoffice_preview(Path::new(path.trim())))
}

/// Add the staged devices and cables to the equipment, except the devices in `skip`.
#[tauri::command]
fn ws_avoffice_apply(
    path: String,
    skip: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.avoffice_apply(Path::new(path.trim()), &skip))
}

#[tauri::command]
fn ws_set_racks(
    racks: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_racks(racks.as_deref()))
}

#[tauri::command]
fn ws_set_gear_list(
    list: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_gear_list(list.as_deref()))
}

#[tauri::command]
fn ws_set_ip_plan(
    plan: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_ip_plan(plan.as_deref()))
}

#[tauri::command]
fn ws_set_led_project(
    project: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_led_project(project.as_deref()))
}

#[tauri::command]
fn ws_set_show(
    show: cablepath_app_dto::ShowDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_show(&show))
}

#[tauri::command]
fn ws_set_cue_list(
    cue_list: cablepath_app_dto::CueListDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_cue_list(&cue_list))
}

/// Put lighting frames on the local network (Art-Net / sACN). The screen only
/// calls this while its "Envoyer sur le réseau" switch is on.
#[tauri::command]
fn dmx_send(
    frames: Vec<cablepath_app_dto::FrameDto>,
    out: State<'_, DmxSender>,
) -> Result<usize, AppError> {
    out.send(&frames).map_err(AppError::Network)
}

/// Send one OSC message to the StageBay Media Server (this machine by default, UDP 53100).
/// The screen only calls this while its "Piloter le serveur média (OSC)" switch is on.
#[tauri::command]
fn osc_send(
    address: String,
    args: Vec<String>,
    host: Option<String>,
    port: Option<u16>,
    out: State<'_, OscOut>,
) -> Result<String, AppError> {
    let mut guard = out
        .0
        .lock()
        .map_err(|_| AppError::Network("Sortie OSC verrouill\u{e9}e.".into()))?;
    if guard.is_none() {
        *guard = Some(cablepath_app_core::dmxout::OscSender::new().map_err(AppError::Network)?);
    }
    guard
        .as_ref()
        .expect("sender was just created")
        .send(
            host.as_deref().unwrap_or(""),
            port.unwrap_or(cablepath_app_core::dmxout::MEDIA_SERVER_OSC_PORT),
            &address,
            &args,
        )
        .map(|to| to.to_string())
        .map_err(AppError::Network)
}

/// The console link (Behringer X32/M32 over OSC). Off at every start.
struct AudioLink(std::sync::Mutex<Option<cablepath_app_core::audiolink::Link>>);

/// Connect to a console on the local network. Only IPv4 literals on a private
/// range are accepted; a second call replaces the first link.
#[tauri::command]
fn audio_connect(
    host: String,
    port: Option<u16>,
    link: State<'_, AudioLink>,
) -> Result<cablepath_app_dto::AudioLinkDto, AppError> {
    let new = cablepath_app_core::audiolink::Link::connect(
        &host,
        port.unwrap_or(cablepath_app_core::audiolink::X32_PORT),
    )
    .map_err(AppError::Network)?;
    let mut g = link
        .0
        .lock()
        .map_err(|_| AppError::Network("Liaison console verrouill\u{e9}e.".into()))?;
    *g = None; // stop the old link before the new one speaks
    let snap = new.snapshot();
    *g = Some(new);
    Ok(snap)
}

#[tauri::command]
fn audio_disconnect(link: State<'_, AudioLink>) -> Result<(), AppError> {
    let mut g = link
        .0
        .lock()
        .map_err(|_| AppError::Network("Liaison console verrouill\u{e9}e.".into()))?;
    *g = None;
    Ok(())
}

/// The strips as last heard from the console; `connected: false` when off.
#[tauri::command]
fn audio_snapshot(link: State<'_, AudioLink>) -> Result<cablepath_app_dto::AudioLinkDto, AppError> {
    let g = link
        .0
        .lock()
        .map_err(|_| AppError::Network("Liaison console verrouill\u{e9}e.".into()))?;
    Ok(g.as_ref().map(|l| l.snapshot()).unwrap_or_default())
}

/// The one running NDI preview. Its helper process ends when this is dropped.
struct NdiPreview(std::sync::Mutex<Option<cablepath_app_core::ndirecv::Preview>>);

fn preview_slot(
    p: &NdiPreview,
) -> Result<std::sync::MutexGuard<'_, Option<cablepath_app_core::ndirecv::Preview>>, AppError> {
    p.0.lock()
        .map_err(|_| AppError::Network("NDI indisponible.".into()))
}

#[tauri::command]
fn ndi_preview_start(
    source: String,
    address: String,
    preview: State<'_, NdiPreview>,
) -> Result<cablepath_app_dto::NdiPreviewDto, AppError> {
    let mut g = preview_slot(&preview)?;
    *g = None;
    let me = std::env::current_exe().map_err(|e| AppError::Network(e.to_string()))?;
    let mut new = cablepath_app_core::ndirecv::Preview::start(&me, &source, &address)
        .map_err(AppError::Network)?;
    let status = new.status();
    *g = Some(new);
    Ok(status)
}

/// Monitors the computer reports now (read only).
#[tauri::command]
fn list_monitors(app: tauri::AppHandle) -> Vec<cablepath_app_dto::MonitorDto> {
    player::displays(&app)
        .into_iter()
        .map(|d| cablepath_app_dto::MonitorDto {
            id: d.id,
            width: d.width,
            height: d.height,
            primary: d.primary,
        })
        .collect()
}

#[tauri::command]
fn ndi_preview_stop(preview: State<'_, NdiPreview>) -> Result<(), AppError> {
    *preview_slot(&preview)? = None;
    Ok(())
}

#[tauri::command]
fn ndi_preview_status(
    preview: State<'_, NdiPreview>,
) -> Result<cablepath_app_dto::NdiPreviewDto, AppError> {
    Ok(preview_slot(&preview)?
        .as_mut()
        .map(|p| p.status())
        .unwrap_or_default())
}

/// NDI discovery (ADR-0019). Off at every start.
struct NdiListener(std::sync::Mutex<Option<cablepath_app_core::ndiwatch::NdiWatch>>);

fn ndi_slot(
    l: &NdiListener,
) -> Result<std::sync::MutexGuard<'_, Option<cablepath_app_core::ndiwatch::NdiWatch>>, AppError> {
    l.0.lock()
        .map_err(|_| AppError::Network("\u{c9}coute NDI verrouill\u{e9}e.".into()))
}

/// Switch the NDI listener on. `card` is the local IPv4 of the network card,
/// empty for the default. A second call replaces the first listener.
#[tauri::command]
fn ndi_start(
    card: String,
    ndi: State<'_, NdiListener>,
) -> Result<cablepath_app_dto::NdiStatusDto, AppError> {
    let mut g = ndi_slot(&ndi)?;
    *g = None;
    let new = cablepath_app_core::ndiwatch::NdiWatch::start(&card).map_err(AppError::Network)?;
    let status = new.status();
    *g = Some(new);
    Ok(status)
}

#[tauri::command]
fn ndi_stop(ndi: State<'_, NdiListener>) -> Result<(), AppError> {
    *ndi_slot(&ndi)? = None;
    Ok(())
}

#[tauri::command]
fn ndi_status(ndi: State<'_, NdiListener>) -> Result<cablepath_app_dto::NdiStatusDto, AppError> {
    Ok(ndi_slot(&ndi)?
        .as_ref()
        .map(|w| w.status())
        .unwrap_or_default())
}

/// Lighting monitor (ADR-0019). Off at every start.
struct DmxListener(std::sync::Mutex<Option<cablepath_app_core::dmxwatch::DmxWatch>>);

fn dmx_slot(
    l: &DmxListener,
) -> Result<std::sync::MutexGuard<'_, Option<cablepath_app_core::dmxwatch::DmxWatch>>, AppError> {
    l.0.lock()
        .map_err(|_| AppError::Network("Moniteur DMX verrouill\u{e9}.".into()))
}

#[tauri::command]
fn dmx_watch_start(
    card: String,
    first: u16,
    dmx: State<'_, DmxListener>,
) -> Result<cablepath_app_dto::DmxStatusDto, AppError> {
    let mut g = dmx_slot(&dmx)?;
    *g = None;
    let new =
        cablepath_app_core::dmxwatch::DmxWatch::start(&card, first).map_err(AppError::Network)?;
    let status = new.status();
    *g = Some(new);
    Ok(status)
}

#[tauri::command]
fn dmx_watch_stop(dmx: State<'_, DmxListener>) -> Result<(), AppError> {
    *dmx_slot(&dmx)? = None;
    Ok(())
}

#[tauri::command]
fn dmx_watch_status(
    dmx: State<'_, DmxListener>,
) -> Result<cablepath_app_dto::DmxStatusDto, AppError> {
    Ok(dmx_slot(&dmx)?
        .as_ref()
        .map(|w| w.status())
        .unwrap_or_default())
}

#[tauri::command]
fn audio_set(
    kind: String,
    n: usize,
    what: String,
    value: f32,
    link: State<'_, AudioLink>,
) -> Result<(), AppError> {
    let g = link
        .0
        .lock()
        .map_err(|_| AppError::Network("Liaison console verrouill\u{e9}e.".into()))?;
    g.as_ref()
        .ok_or_else(|| AppError::Network("Console non connect\u{e9}e.".into()))?
        .set(&kind, n, &what, value)
        .map_err(AppError::Network)
}

/// Media server control (ADR-0014). Every server is off at every start; the
/// screen switches one on, and nothing is sent to one that is off.
struct ServerNetState(std::sync::Mutex<cablepath_app_core::servernet::ServerNet>);

fn with_net<T>(
    st: &State<'_, ServerNetState>,
    f: impl FnOnce(&mut cablepath_app_core::servernet::ServerNet) -> T,
) -> Result<T, AppError> {
    let mut g =
        st.0.lock()
            .map_err(|_| AppError::Network("Contr\u{f4}le des serveurs verrouill\u{e9}.".into()))?;
    Ok(f(&mut g))
}

#[tauri::command]
fn server_set_on(id: String, on: bool, st: State<'_, ServerNetState>) -> Result<(), AppError> {
    with_net(&st, |n| n.set_on(&id, on))
}

#[tauri::command]
fn server_status(
    server: cablepath_app_dto::ServerDto,
    st: State<'_, ServerNetState>,
) -> Result<cablepath_app_dto::ServerStatusDto, AppError> {
    with_net(&st, |n| n.status(&server))
}

#[tauri::command]
fn server_browse(
    server: cablepath_app_dto::ServerDto,
    st: State<'_, ServerNetState>,
) -> Result<Vec<cablepath_app_dto::BrowseElementDto>, AppError> {
    with_net(&st, |n| n.browse(&server))?.map_err(AppError::Network)
}

#[tauri::command]
fn server_run(
    servers: Vec<cablepath_app_dto::ServerDto>,
    items: Vec<cablepath_showctl::servers::Item>,
    st: State<'_, ServerNetState>,
) -> Result<Vec<cablepath_app_dto::ItemOutcomeDto>, AppError> {
    with_net(&st, |n| n.run(&servers, &items))
}

/// Commands run so far this session and how far each got (newest first).
#[tauri::command]
fn server_ledger(
    st: State<'_, ServerNetState>,
) -> Result<Vec<cablepath_app_dto::showcontrol::CommandRecordDto>, AppError> {
    with_net(&st, |n| n.ledger_rows())
}

/// The lazily opened OSC output.
struct OscOut(std::sync::Mutex<Option<cablepath_app_core::dmxout::OscSender>>);

#[tauri::command]
fn sf_state(
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.showfile_state())
}

#[tauri::command]
fn sf_create_master(
    info: cablepath_app_dto::showfile::ShowInfoDto,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_create_master(&info, &actor))
}

#[tauri::command]
fn sf_update_info(
    info: cablepath_app_dto::showfile::ShowInfoDto,
    actor: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_update_info(&info, &actor, &note))
}

#[tauri::command]
fn sf_add_department(
    department: cablepath_app_dto::showfile::DepartmentDto,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_add_department(&department, &actor))
}

#[tauri::command]
fn sf_seed_templates(
    keys: Vec<String>,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_seed_templates(&keys, &actor))
}

#[tauri::command]
fn sf_update_department(
    department: cablepath_app_dto::showfile::DepartmentDto,
    actor: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_update_department(&department, &actor, &note))
}

#[tauri::command]
fn sf_set_department_archived(
    id: String,
    archived: bool,
    base_revision: i64,
    actor: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| {
        w.sf_set_department_archived(&id, archived, base_revision, &actor, &note)
    })
}

#[tauri::command]
fn sf_put_record(
    record: cablepath_app_dto::showfile::ShowRecordWriteDto,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.sf_put_record(&record, &actor))
}

#[tauri::command]
fn sf_delete_record(
    id: String,
    base_revision: i64,
    actor: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| {
        w.sf_delete_record(&id, base_revision, &actor, &note)
    })
}

#[tauri::command]
fn sf_state_for(
    person: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ShowFileStateDto, AppError> {
    with_ws(&ws, |w| w.showfile_state_for(&person))
}

#[tauri::command]
fn sf_permissions(
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::PermissionsDto, AppError> {
    with_ws(&ws, |w| w.sf_permissions())
}

#[tauri::command]
fn sf_add_grant(
    grant: cablepath_app_dto::showfile::GrantDto,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::PermissionsDto, AppError> {
    with_ws(&ws, |w| w.sf_add_grant(&grant, &actor))
}

#[tauri::command]
fn sf_revoke_grant(
    id: i64,
    actor: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::PermissionsDto, AppError> {
    with_ws(&ws, |w| w.sf_revoke_grant(id, &actor))
}

#[tauri::command]
fn sf_change_inbox(
    person: String,
    dept: Option<String>,
    open_only: bool,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ChangeInboxDto, AppError> {
    with_ws(&ws, |w| {
        w.sf_change_inbox(&person, dept.as_deref(), open_only)
    })
}

#[tauri::command]
fn sf_acknowledge(
    notification_id: i64,
    outcome: String,
    person: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ChangeInboxDto, AppError> {
    with_ws(&ws, |w| {
        w.sf_acknowledge(notification_id, &outcome, &person, &note)
    })
}

#[tauri::command]
fn sf_export_report(
    person: String,
    dept: Option<String>,
    format: ExportFormatDto,
    generated_at: String,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::ReportFileDto, AppError> {
    with_ws(&ws, |w| {
        w.sf_export_report(&person, dept.as_deref(), format, &generated_at)
    })
}

#[tauri::command]
fn sf_activity(
    person: String,
    filter: cablepath_app_dto::showfile::ActivityFilterDto,
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::showfile::ActivityEventDto>, AppError> {
    with_ws(&ws, |w| w.sf_activity(&person, &filter))
}

#[tauri::command]
fn sf_record_revisions(
    person: String,
    id: String,
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::showfile::RevisionDto>, AppError> {
    with_ws(&ws, |w| w.sf_record_revisions(&person, &id))
}

#[tauri::command]
fn sf_diff_revisions(
    person: String,
    id: String,
    a: i64,
    b: i64,
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::showfile::FieldDiffDto>, AppError> {
    with_ws(&ws, |w| w.sf_diff_revisions(&person, &id, a, b))
}

/// What restoring a past revision would change and who may be affected, and
/// whether `person` may do it. Writes nothing.
#[tauri::command]
fn sf_preview_revert(
    person: String,
    id: String,
    to_revision: i64,
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::RevertPreviewDto, AppError> {
    with_ws(&ws, |w| w.sf_preview_revert(&person, &id, to_revision))
}

/// Restore a past revision as a new one (history is kept). Returns the new
/// revision number.
#[tauri::command]
fn sf_revert_record(
    person: String,
    id: String,
    to_revision: i64,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<i64, AppError> {
    with_ws(&ws, |w| {
        w.sf_revert_record(&id, to_revision, &person, &note)
    })
}

/// One-click production package: copies what the exporters can produce now
/// into `exports/package-<stamp>/` with a hashed manifest.
#[tauri::command(async)]
fn ws_produce_package(
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::showfile::PackageReportDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.produce_package(&at).map(Into::into))
}

#[tauri::command]
fn sf_checkouts(
    person: String,
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::showfile::CheckoutDto>, AppError> {
    with_ws(&ws, |w| w.sf_checkouts(&person))
}

#[tauri::command]
fn sf_checkout_of(
    person: String,
    id: String,
    ws: State<'_, Workspace>,
) -> Result<Option<cablepath_app_dto::showfile::CheckoutDto>, AppError> {
    with_ws(&ws, |w| w.sf_checkout_of(&person, &id))
}

/// Advisory "I am working on this record" note; blocks nobody.
#[tauri::command]
fn sf_check_out(
    person: String,
    id: String,
    note: String,
    ws: State<'_, Workspace>,
) -> Result<(), AppError> {
    with_ws(&ws, |w| w.sf_check_out(&id, &person, &note))
}

#[tauri::command]
fn sf_check_in(person: String, id: String, ws: State<'_, Workspace>) -> Result<(), AppError> {
    with_ws(&ws, |w| w.sf_check_in(&id, &person))
}

#[tauri::command]
fn sf_take_over(
    person: String,
    id: String,
    reason: String,
    ws: State<'_, Workspace>,
) -> Result<(), AppError> {
    with_ws(&ws, |w| w.sf_take_over(&id, &person, &reason))
}

/// Which generated documents still match the project data.
#[tauri::command]
fn ws_document_states(
    ws: State<'_, Workspace>,
) -> Result<Vec<cablepath_app_dto::showfile::DocStateDto>, AppError> {
    with_ws(&ws, |w| w.document_states())
}

/// Compatibility findings (rack and port-level included) and what depends on each device.
#[tauri::command]
fn ws_equipment_checks(
    ws: State<'_, Workspace>,
) -> Result<cablepath_app_dto::checks::ChecksDto, AppError> {
    with_ws(&ws, |w| w.equipment_checks())
}

#[tauri::command]
fn ws_remove_slack(
    family: Option<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.remove_slack(family.as_deref()))
}

/// Confirm the open drawing's units (`mm`, `in`, ...); re-measures routes.
#[tauri::command]
fn ws_confirm_drawing_units(
    unit: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.confirm_drawing_units(&unit))
}

/// Two-point calibration: drawing coordinates and the real distance as
/// typed (any unit). Re-measures routes.
#[tauri::command]
fn ws_calibrate_drawing(
    a: [f64; 2],
    b: [f64; 2],
    known: String,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.calibrate_drawing(a, b, &known))
}

/// Back to the file header scale (or unknown).
#[tauri::command]
fn ws_clear_drawing_scale(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.clear_drawing_scale())
}

/// Save the project's measurement settings (display and entry only).
#[tauri::command]
fn ws_set_measurement(
    settings: cablepath_app_dto::MeasurementSettingsDto,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.set_measurement(&settings))
}

/// UTC `YYYY-MM-DDThh:mm:ssZ` from the system clock (the export crate
/// reads no clock; this is the only place the time comes from). A clock
/// before 1970 is an error, never a 1970 stamp.
fn utc_now() -> Result<String, AppError> {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .map_err(|_| AppError::Export("horloge système invalide : export refusé".into()))?;
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    Ok(format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        rem % 3_600 / 60,
        rem % 60
    ))
}

#[tauri::command(async)]
fn ws_export(
    format: ExportFormatDto,
    ws: State<'_, Workspace>,
) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_all_measured(&ws, |w| w.export(format, &at))
}

/// Export only the selected cables of the takeoff.
#[tauri::command(async)]
fn ws_export_selection(
    format: ExportFormatDto,
    route_ids: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_all_measured(&ws, |w| w.export_selection(format, &at, &route_ids))
}

/// Export the pull list ("liste de sortie") as CSV.
#[tauri::command(async)]
fn ws_export_pull_list(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_all_measured(&ws, |w| w.export_pull_list(&at))
}

/// Cables needed per department and category (ADR-0015).
#[tauri::command(async)]
fn ws_cable_needs(ws: State<'_, Workspace>) -> Result<CableNeedsDto, AppError> {
    with_all_measured(&ws, |w| w.cable_needs())
}

/// Export the cable needs as CSV (`kind`: summary, cables).
#[tauri::command(async)]
fn ws_export_cable_needs(
    ws: State<'_, Workspace>,
    kind: String,
) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_all_measured(&ws, |w| w.export_cable_needs(&kind, &at))
}

/// Export the rack list, the IP list or the gear list as CSV (`kind`: racks, ip, gearlist).
#[tauri::command(async)]
fn ws_export_list(ws: State<'_, Workspace>, kind: String) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_list(&kind, &at))
}

/// Write the printable cue sheet (PDF) of the project's cue list.
#[tauri::command(async)]
fn ws_export_cue_sheet(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_cue_sheet(&at))
}

/// Export the equipment patch list as CSV.
#[tauri::command(async)]
fn ws_export_gear_patch(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_gear_patch(&at))
}

/// Export racks, IP list and gear list as one PDF.
#[tauri::command(async)]
fn ws_export_documentation(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_documentation(&at))
}

/// Publish racks, IP networks and gear list cases as index records of the show file.
/// Returns a one-line French summary.
#[tauri::command]
fn ws_publish_documentation(actor: String, ws: State<'_, Workspace>) -> Result<String, AppError> {
    with_ws(&ws, |w| {
        let r = w.sf_publish_documentation(None, &actor)?;
        Ok(format!(
            "{} ajout\u{e9}(s), {} modifi\u{e9}(s), {} inchang\u{e9}(s), {} retir\u{e9}(s)",
            r.added, r.updated, r.unchanged, r.removed
        ))
    })
}

/// Export the patch sub-diagrams as one SVG sheet.
#[tauri::command(async)]
fn ws_export_patch_diagrams(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_patch_diagrams(&at))
}

/// Export the patch sub-diagrams as a vector PDF (one page per diagram).
#[tauri::command(async)]
fn ws_export_patch_diagrams_pdf(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_patch_diagrams_pdf(&at))
}

/// Write cable labels as a PDF on an Avery sheet (`route_ids` empty = all cables).
#[tauri::command(async)]
fn ws_export_labels(
    route_ids: Vec<String>,
    sheet_id: String,
    copies: u32,
    start_slot: u32,
    ws: State<'_, Workspace>,
) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_all_measured(&ws, |w| {
        w.export_labels(&at, &route_ids, &sheet_id, copies, start_slot)
    })
}

/// Write a copy of the drawing with the traced cables on their own layer.
#[tauri::command]
fn ws_export_annotated_dxf(ws: State<'_, Workspace>) -> Result<ExportResultDto, AppError> {
    let at = utc_now()?;
    with_ws(&ws, |w| w.export_annotated_dxf(&at))
}

#[tauri::command]
fn ws_trace_planned(
    cable_id: String,
    picks: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<WorkspaceStateDto, AppError> {
    with_ws(&ws, |w| w.trace_planned(&cable_id, &picks))
}

/// Stage a pull sheet (CSV or workbook). `null` everywhere: first visible
/// worksheet, header found among the first lines, columns from the names.
#[tauri::command]
fn ws_preview_pullsheet(
    path: String,
    mapping: Option<ColumnMappingDto>,
    sheet: Option<String>,
    header_line: Option<u32>,
    ignore_saved: Option<bool>,
    ws: State<'_, Workspace>,
) -> Result<PullSheetPreviewDto, AppError> {
    let read = SheetReadDto {
        sheet,
        header_line,
        mapping,
        ignore_saved: ignore_saved.unwrap_or(false),
    };
    with_ws(&ws, |w| {
        w.preview_pullsheet_with(Path::new(path.trim()), &read)
    })
}

#[tauri::command]
fn ws_apply_pullsheet(ws: State<'_, Workspace>) -> Result<WorkspaceStateDto, AppError> {
    // A safe copy first (spec §13): if it cannot be saved, nothing changes.
    let at = utc_now()?;
    with_ws(&ws, |w| {
        w.create_backup(&at)?;
        w.apply_pullsheet()
    })
}

#[tauri::command]
fn ws_cancel_pullsheet(ws: State<'_, Workspace>) -> Result<(), AppError> {
    with_ws(&ws, |w| {
        w.cancel_pullsheet();
        Ok(())
    })
}

// --- Project intake (ADR-0016): dropped files are staged, reviewed, then applied ---
// `async`: reading a list, a plan or a PDF must not freeze the window.

#[tauri::command(async)]
fn ws_intake_state(ws: State<'_, Workspace>) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| w.intake_state())
}

#[tauri::command(async)]
fn ws_intake_write(
    session: String,
    upload: String,
    name: String,
    offset: u64,
    data: String,
    last: bool,
    ws: State<'_, Workspace>,
) -> Result<(), AppError> {
    with_ws(&ws, |w| {
        w.intake_write(&session, &upload, &name, offset, &data, last)
    })
}

#[tauri::command(async)]
fn ws_intake_add(
    session: String,
    paths: Vec<String>,
    ws: State<'_, Workspace>,
) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| w.intake_add(&session, &paths))
}

/// The system's file window for several files to drop on the project; empty when cancelled.
#[tauri::command(async)]
fn pick_intake_files(window: tauri::Window) -> Result<Vec<String>, AppError> {
    use tauri_plugin_dialog::DialogExt;
    window
        .dialog()
        .file()
        .set_parent(&window)
        .blocking_pick_files()
        .unwrap_or_default()
        .into_iter()
        .map(|p| {
            let path = p
                .into_path()
                .map_err(|e| AppError::Prefs(format!("chemin illisible ; d\u{e9}tail : {e}")))?;
            path.into_os_string()
                .into_string()
                .map_err(|p| AppError::Prefs(format!("chemin illisible : {}", p.to_string_lossy())))
        })
        .collect()
}

#[tauri::command(async)]
#[allow(clippy::too_many_arguments)]
fn ws_intake_set(
    session: String,
    file: String,
    kind: Option<String>,
    sheet: Option<String>,
    header: Option<u32>,
    quantity: Option<u32>,
    name: Option<u32>,
    ws: State<'_, Workspace>,
) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| {
        w.intake_set(
            &session,
            &file,
            kind.as_deref(),
            sheet.as_deref(),
            header,
            quantity,
            name,
        )
    })
}

#[tauri::command(async)]
fn ws_intake_tick(
    session: String,
    file: String,
    on: bool,
    ws: State<'_, Workspace>,
) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| w.intake_tick(&session, &file, on))
}

#[tauri::command(async)]
fn ws_intake_remove(
    session: String,
    file: String,
    ws: State<'_, Workspace>,
) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| w.intake_remove(&session, &file))
}

#[tauri::command(async)]
fn ws_intake_discard(
    session: String,
    ws: State<'_, Workspace>,
) -> Result<IntakeStateDto, AppError> {
    with_ws(&ws, |w| w.intake_discard(&session))
}

#[tauri::command(async)]
fn ws_intake_apply(
    choices: IntakeChoicesDto,
    ws: State<'_, Workspace>,
) -> Result<IntakeReportDto, AppError> {
    // The core makes a backup at this time, after its checks and before any write.
    let at = utc_now()?;
    with_ws(&ws, |w| w.intake_apply(&choices, &at))
}

/// Is the process `pid` still running? When the system cannot say, it is taken to be.
fn process_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        let proc = std::path::Path::new("/proc");
        !proc.join("self").exists() || proc.join(pid.to_string()).exists()
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        // `ps -p` answers 1 for no such process; anything else is not proof.
        std::process::Command::new("/bin/ps")
            .args(["-p", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .status()
            .map_or(true, |s| s.code() != Some(1))
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, ERROR_INVALID_PARAMETER, GetLastError};
        use windows_sys::Win32::System::Threading::{
            OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
        };
        // SAFETY: a query-only handle, closed at once; no pointer is passed.
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return GetLastError() != ERROR_INVALID_PARAMETER;
            }
            CloseHandle(handle);
            true
        }
    }
}

/// The keyboard shortcuts file of this computer (an operator preference,
/// never project data): `<app config dir>/shortcuts.txt`.
fn shortcuts_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join("shortcuts.txt"))
        .map_err(|e| {
            AppError::Prefs(format!(
                "dossier de pr\u{e9}f\u{e9}rences introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

/// The saved shortcuts text, or `None` before the first change.
#[tauri::command]
fn load_shortcuts(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    cablepath_app_core::prefs::load_text(&shortcuts_path(&app)?)
}

/// Saves the shortcuts text (the UI's keymap format, size-capped).
#[tauri::command]
fn save_shortcuts(text: String, app: tauri::AppHandle) -> Result<(), AppError> {
    cablepath_app_core::prefs::save_text(&shortcuts_path(&app)?, &text)
}

/// Library corrections of this computer (never project data).
fn library_overrides_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    Ok(shortcuts_path(app)?.with_file_name("library-overrides.json"))
}

#[tauri::command]
fn load_library_overrides(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    cablepath_app_core::prefs::load_library_overrides(&library_overrides_path(&app)?)
}

#[tauri::command]
fn save_library_overrides(text: String, app: tauri::AppHandle) -> Result<(), AppError> {
    cablepath_app_core::prefs::save_library_overrides(&library_overrides_path(&app)?, &text)
}

/// Language of exported files, an operator preference (0 French, 1 English, default English).
/// Applied to every workspace as it opens and to the open one when changed.
static EXPORT_LANG: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(1);

fn export_lang_now() -> cablepath_app_dto::i18n_msg::ExportLang {
    use cablepath_app_dto::i18n_msg::ExportLang;
    match EXPORT_LANG.load(std::sync::atomic::Ordering::Relaxed) {
        1 => ExportLang::En,
        _ => ExportLang::Fr,
    }
}

fn apply_export_lang(lang: cablepath_app_dto::i18n_msg::ExportLang, ws: &State<'_, Workspace>) {
    use cablepath_app_dto::i18n_msg::ExportLang;
    EXPORT_LANG.store(
        u8::from(lang == ExportLang::En),
        std::sync::atomic::Ordering::Relaxed,
    );
    if let Some(w) = lock_ws(ws).as_mut() {
        w.set_export_lang(lang);
    }
}

fn export_language_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join("export-language.txt"))
        .map_err(|e| {
            AppError::Prefs(format!(
                "dossier de pr\u{e9}f\u{e9}rences introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

/// The saved export language (`fr` or `en`), applied from now on; `None`
/// before any choice (English).
#[tauri::command]
fn load_export_language(
    app: tauri::AppHandle,
    ws: State<'_, Workspace>,
) -> Result<Option<String>, AppError> {
    let text = cablepath_app_core::prefs::load_text(&export_language_path(&app)?)?;
    if let Some(lang) = text
        .as_deref()
        .and_then(cablepath_app_dto::i18n_msg::ExportLang::from_code)
    {
        apply_export_lang(lang, &ws);
    }
    Ok(text)
}

/// Choose the language of the files exported from now on (`fr` or `en`) and
/// keep the choice on this computer.
#[tauri::command]
fn set_export_language(
    code: String,
    app: tauri::AppHandle,
    ws: State<'_, Workspace>,
) -> Result<(), AppError> {
    let lang = cablepath_app_dto::i18n_msg::ExportLang::from_code(&code)
        .ok_or_else(|| AppError::Prefs(format!("langue d'export inconnue : {code}")))?;
    apply_export_lang(lang, &ws);
    cablepath_app_core::prefs::save_text(&export_language_path(&app)?, lang.code())
}

/// The saved interface language (`<app config dir>/language.txt`).
fn language_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join("language.txt"))
        .map_err(|e| {
            AppError::Prefs(format!(
                "dossier de pr\u{e9}f\u{e9}rences introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

#[tauri::command]
fn load_language(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    cablepath_app_core::prefs::load_text(&language_path(&app)?)
}

#[tauri::command]
fn save_language(text: String, app: tauri::AppHandle) -> Result<(), AppError> {
    cablepath_app_core::prefs::save_text(&language_path(&app)?, &text)
}

/// The saved layout (`<app config dir>/layout.txt`): pane widths and text size.
fn layout_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join("layout.txt"))
        .map_err(|e| {
            AppError::Prefs(format!(
                "dossier de pr\u{e9}f\u{e9}rences introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

#[tauri::command]
fn load_layout(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    cablepath_app_core::prefs::load_text(&layout_path(&app)?)
}

#[tauri::command]
fn save_layout(text: String, app: tauri::AppHandle) -> Result<(), AppError> {
    cablepath_app_core::prefs::save_text(&layout_path(&app)?, &text)
}

/// The last project opened or created (`<app config dir>/last-project.txt`):
/// one absolute path, reopened at start.
fn last_project_path(app: &tauri::AppHandle) -> Result<std::path::PathBuf, AppError> {
    use tauri::Manager;
    app.path()
        .app_config_dir()
        .map(|d| d.join("last-project.txt"))
        .map_err(|e| {
            AppError::Prefs(format!(
                "dossier de pr\u{e9}f\u{e9}rences introuvable ; d\u{e9}tail : {e}"
            ))
        })
}

#[tauri::command]
fn load_last_project(app: tauri::AppHandle) -> Result<Option<String>, AppError> {
    cablepath_app_core::prefs::load_text(&last_project_path(&app)?)
}

#[tauri::command]
fn save_last_project(text: String, app: tauri::AppHandle) -> Result<(), AppError> {
    cablepath_app_core::prefs::save_text(&last_project_path(&app)?, &text)
}

pub fn run() {
    // Panics and jobs the system ended go to a log (release builds have no console).
    let logs = log_dir();
    cablepath_app_core::diag::report_previous_run(&logs);
    cablepath_app_core::diag::install(logs);
    cablepath_app_core::memory::set_probe(free_memory);
    // Starts on SYNTHETIC data; open_project switches to a saved project.
    let source: Source = Mutex::new(Box::new(SyntheticProject::new()));
    let lighting = Shared::default();
    tauri::Builder::default()
        // Must be the first plugin: a second launch hands over to the
        // running window instead of failing on the shared WebView2 profile.
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            use tauri::Manager;
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
                player::started_again(&w, args, &cwd);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol(player::SCHEME, player::serve)
        .register_asynchronous_uri_scheme_protocol(player::ENGINE_SCHEME, player::serve)
        .plugin(player::blackout_key())
        .on_window_event(player::on_window_event)
        .manage(source)
        .manage(DmxSender::new(lighting.clone()))
        .manage(OscOut(std::sync::Mutex::new(None)))
        .manage(AudioLink(std::sync::Mutex::new(None)))
        .manage(SpeakerRemote::default())
        .manage(NdiListener(std::sync::Mutex::new(None)))
        .manage(NdiPreview(std::sync::Mutex::new(None)))
        .manage(DmxListener(std::sync::Mutex::new(None)))
        .manage(ServerNetState(std::sync::Mutex::new(
            cablepath_app_core::servernet::ServerNet::new(),
        )))
        .manage::<OpenPlan>(Mutex::new(None))
        .manage::<Stock>(Mutex::new(InventoryState::new()))
        .manage::<Workspace>(Mutex::new(None))
        .manage::<ViewCache>(Mutex::new(None))
        .setup(move |app| {
            // Copies of dropped files left by a run that did not end normally.
            cablepath_app_core::sweep_intake_staging(&std::env::temp_dir(), &process_alive);
            // So imports see the corrections before the first page asks for them. An
            // unreadable file is reported when the UI loads it.
            if let Ok(path) = library_overrides_path(app.handle()) {
                let _ = cablepath_app_core::prefs::load_library_overrides(&path);
            }
            player::set_up(app, lighting)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            list_routes,
            load_library_overrides,
            save_library_overrides,
            calculate_route,
            project_snapshot,
            create_project,
            open_project,
            save_synthetic_demo,
            open_demo_plan,
            open_dxf,
            pick_path,
            trace_plan_route,
            undo_plan_route,
            preview_inventory,
            apply_inventory,
            cancel_inventory,
            inventory_status,
            set_route_cable_type,
            plan_state,
            close_plan,
            ws_create,
            ws_open,
            ws_state,
            ws_close,
            ws_open_scratch,
            ws_save_scratch_as,
            ws_import_drawing,
            ws_plan_view,
            ws_add_drawing,
            ws_activate_drawing,
            ws_measure_drawings,
            ws_remove_drawing,
            ws_trace,
            ws_trace_typed,
            ws_add_section,
            ws_set_section_many,
            ws_cable_id_pattern,
            ws_label_template,
            ws_export_plan_svg,
            ws_export_plan_png,
            ws_set_label_template,
            ws_set_cable_id_pattern,
            ws_trace_named_department,
            ws_edit_route,
            ws_create_cable_type,
            ws_update_cable_type,
            ws_duplicate_cable_type,
            ws_archive_cable_type,
            ws_preview_library,
            ws_apply_library,
            ws_cancel_library,
            ws_export_library,
            ws_create_run,
            ws_edit_run,
            ws_rename_run,
            ws_remove_run,
            ws_undo,
            ws_remove_route,
            ws_link_route,
            ws_unlink_route,
            ws_edit_sheet_value,
            ws_edit_sheet_values_many,
            ws_accept_issue,
            ws_withdraw_issue,
            ws_revert_sheet_value,
            ws_set_cable_type,
            ws_set_cable_type_many,
            ws_set_department_many,
            ws_set_route_type_many,
            ws_set_department_style,
            ws_add_department,
            ws_set_notes,
            ws_preview_inventory,
            ws_apply_inventory,
            ws_cancel_inventory,
            ws_set_slack,
            ws_set_ceiling,
            ws_set_signal_flow,
            ws_set_led_project,
            ws_set_gear,
            ws_set_rigging,
            ws_set_audio_strips,
            ws_set_net_routes,
            ws_rigging_report,
            ws_avoffice_preview,
            ws_avoffice_apply,
            ws_set_racks,
            ws_set_ip_plan,
            ws_set_gear_list,
            ws_export_documentation,
            ws_publish_documentation,
            ws_export_led,
            ws_import_ledwall,
            ws_equipment_library,
            ws_equipment_stage,
            ws_mvr_read,
            ws_files_exist,
            ws_slide_folder,
            ws_slide_document,
            remote_start,
            remote_stop,
            remote_sync,
            remote_devices,
            remote_decide,
            remote_set_auto,
            remote_firewall_status,
            remote_firewall_set,
            ws_equipment_pending,
            ws_equipment_decide,
            ws_equipment_apply,
            ws_equipment_discard,
            ws_stock_catalogue,
            ws_stock_stage,
            ws_stock_pending,
            ws_stock_decide,
            ws_stock_apply,
            ws_stock_discard,
            ws_set_show,
            ws_set_cue_list,
            dmx_send,
            osc_send,
            audio_connect,
            audio_disconnect,
            audio_snapshot,
            audio_set,
            ndi_start,
            ndi_stop,
            ndi_status,
            list_monitors,
            ndi_preview_start,
            ndi_preview_stop,
            ndi_preview_status,
            dmx_watch_start,
            dmx_watch_stop,
            dmx_watch_status,
            server_set_on,
            server_status,
            server_browse,
            server_run,
            sf_state,
            sf_create_master,
            sf_update_info,
            sf_add_department,
            sf_seed_templates,
            sf_update_department,
            sf_set_department_archived,
            sf_put_record,
            sf_delete_record,
            sf_state_for,
            sf_permissions,
            sf_add_grant,
            sf_revoke_grant,
            sf_change_inbox,
            sf_acknowledge,
            sf_activity,
            sf_record_revisions,
            sf_diff_revisions,
            sf_preview_revert,
            sf_revert_record,
            ws_produce_package,
            ws_equipment_checks,
            ws_document_states,
            sf_checkouts,
            server_ledger,
            sf_checkout_of,
            sf_check_out,
            sf_check_in,
            sf_take_over,
            sf_export_report,
            ws_remove_slack,
            ws_confirm_drawing_units,
            ws_calibrate_drawing,
            ws_clear_drawing_scale,
            ws_set_measurement,
            ws_export,
            ws_export_selection,
            ws_export_pull_list,
            ws_cable_needs,
            ws_export_cable_needs,
            ws_export_cue_sheet,
            ws_export_gear_patch,
            ws_export_list,
            ws_export_patch_diagrams,
            ws_export_patch_diagrams_pdf,
            ws_export_annotated_dxf,
            ws_export_labels,
            ws_trace_planned,
            ws_preview_pullsheet,
            ws_apply_pullsheet,
            ws_intake_state,
            ws_intake_write,
            ws_intake_add,
            pick_intake_files,
            ws_intake_set,
            ws_intake_tick,
            ws_intake_remove,
            ws_intake_discard,
            ws_intake_apply,
            ws_cancel_pullsheet,
            ws_create_backup,
            ws_list_backups,
            ws_restore_backup,
            ws_create_archive,
            load_shortcuts,
            save_shortcuts,
            load_language,
            save_language,
            load_export_language,
            set_export_language,
            load_layout,
            save_layout,
            load_last_project,
            save_last_project
        ])
        .build(tauri::generate_context!())
        .expect("error while running the StageBay desktop shell")
        .run(|app, event| {
            // The process ends without dropping its state: remove the dropped copies.
            if let tauri::RunEvent::Exit = event {
                use tauri::Manager;
                let ws = app.state::<Workspace>();
                if let Some(w) = lock_ws(&ws).as_mut() {
                    w.release_intake();
                }
            }
        });
}

/// `StageBay <version> · <commit> <date>`: which build is running.
fn window_title() -> String {
    format!(
        "StageBay {} \u{b7} {}",
        env!("CARGO_PKG_VERSION"),
        env!("STAGEBAY_BUILD")
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn window_title_names_the_version_and_the_build() {
        let t = super::window_title();
        assert!(t.starts_with("StageBay 0.1.0 \u{b7} "), "{t}");
        assert!(t.len() > "StageBay 0.1.0 \u{b7} ".len(), "{t}");
    }

    #[test]
    fn utc_now_is_iso_seconds() {
        let t = super::utc_now().unwrap();
        assert_eq!(t.len(), 20, "{t}");
        assert!(
            t.ends_with('Z') && &t[4..5] == "-" && &t[10..11] == "T",
            "{t}"
        );
        assert!(t.as_str() >= "2026-01-01T00:00:00Z", "{t}");
    }
}

/// Free physical memory in bytes (Windows: the system's own figure).
#[cfg(windows)]
fn free_memory() -> Option<u64> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut s: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    s.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    // SAFETY: `s` is a zeroed MEMORYSTATUSEX with its length set, as the call requires.
    (unsafe { GlobalMemoryStatusEx(&mut s) } != 0).then_some(s.ullAvailPhys)
}

#[cfg(not(windows))]
fn free_memory() -> Option<u64> {
    None
}

/// `<app local data>/logs` (the same folder Tauri calls the app local data dir: the
/// identifier under `%LOCALAPPDATA%` on Windows, `~/.local/share` on Linux), found from the
/// environment because the log must work before the window exists. Falls back to temp.
fn log_dir() -> std::path::PathBuf {
    let id = "com.cablepath.av";
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_DATA_HOME"))
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share"))
        });
    match base {
        Some(b) => b.join(id).join("logs"),
        None => std::env::temp_dir().join("StageBay-logs"),
    }
}
