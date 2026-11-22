//! Tauri 2 shell. Commands only delegate to `cablepath-app-core`; no calculation
//! or data lives here. The UI sends a route id, never geometry or lengths.
//! Project paths from the UI are checked in app-core (`<name>.cablepath` only).

use cablepath_app_core::{
    AppError, PlanSession, ProjectSource, SyntheticProject, create_project as core_create,
    open_project as core_open, save_synthetic_demo as core_save_demo, snapshot,
};
use cablepath_app_dto::{CalculationResultDto, PlanStateDto, ProjectSnapshotDto, RouteSummary};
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

fn lock_plan<'a>(plan: &'a State<'_, OpenPlan>) -> std::sync::MutexGuard<'a, Option<PlanSession>> {
    plan.lock().unwrap_or_else(|e| e.into_inner())
}

fn no_plan() -> AppError {
    AppError::Plan("aucun plan ouvert".to_string())
}

/// Open the SYNTHETIC venue drawing built into the app.
#[tauri::command]
fn open_demo_plan(plan: State<'_, OpenPlan>) -> Result<PlanStateDto, AppError> {
    let session = PlanSession::demo()?;
    let state = session.state()?;
    *lock_plan(&plan) = Some(session);
    Ok(state)
}

/// Open a DXF exported from AutoCAD (read only; the file is never changed).
#[tauri::command]
fn open_dxf(path: String, plan: State<'_, OpenPlan>) -> Result<PlanStateDto, AppError> {
    let session = PlanSession::open_dxf(Path::new(path.trim()))?;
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

/// Close the drawing; the screen goes back to the active project.
#[tauri::command]
fn close_plan(plan: State<'_, OpenPlan>) {
    *lock_plan(&plan) = None;
}

pub fn run() {
    // Starts on SYNTHETIC data; open_project switches to a saved project.
    let source: Source = Mutex::new(Box::new(SyntheticProject::new()));
    tauri::Builder::default()
        .manage(source)
        .manage::<OpenPlan>(Mutex::new(None))
        .invoke_handler(tauri::generate_handler![
            list_routes,
            calculate_route,
            project_snapshot,
            create_project,
            open_project,
            save_synthetic_demo,
            open_demo_plan,
            open_dxf,
            trace_plan_route,
            undo_plan_route,
            close_plan
        ])
        .run(tauri::generate_context!())
        .expect("error while running the CablePath AV desktop shell");
}
