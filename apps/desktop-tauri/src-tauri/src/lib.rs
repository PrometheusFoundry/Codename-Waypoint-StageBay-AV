//! Tauri 2 shell. Commands only delegate to `cablepath-app-core`; no calculation
//! or data lives here. The UI sends a route id, never geometry or lengths.

use cablepath_app_core::{AppError, ProjectSource, SyntheticProject};
use cablepath_app_dto::{CalculationResultDto, RouteSummary};
use tauri::State;

type Source = Box<dyn ProjectSource + Send + Sync>;

#[tauri::command]
fn list_routes(source: State<'_, Source>) -> Vec<RouteSummary> {
    source.list_routes()
}

#[tauri::command]
fn calculate_route(
    route_id: String,
    source: State<'_, Source>,
) -> Result<CalculationResultDto, AppError> {
    source.calculate_route(&route_id)
}

pub fn run() {
    // SYNTHETIC data only until the SQLite project store exists.
    let source: Source = Box::new(SyntheticProject::new());
    tauri::Builder::default()
        .manage(source)
        .invoke_handler(tauri::generate_handler![list_routes, calculate_route])
        .run(tauri::generate_context!())
        .expect("error while running the CablePath AV desktop shell");
}
