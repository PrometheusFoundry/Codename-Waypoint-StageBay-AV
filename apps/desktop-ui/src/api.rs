//! Boundary to the Tauri backend (`list_routes`, `calculate_route`) and, in
//! the demo build only, the synthetic fixtures. The UI never fabricates data.

use cablepath_app_dto::{
    CalculationResultDto, ExportResultDto, InventoryPreviewDto, InventoryStatusDto, PlanStateDto,
    ProjectSnapshotDto, PullSheetPreviewDto, RouteSummary, SheetReadDto, SlackPolicyInputDto,
    WorkspaceStateDto, needs::CableNeedsDto,
};

/// Strict parse of a `calculate_route` payload (explicit `null` required for
/// the length keys; a missing key is an error).
pub fn parse_result(json: &str) -> Result<CalculationResultDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Strict parse of a project snapshot (both lists required).
pub fn parse_snapshot(json: &str) -> Result<ProjectSnapshotDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

pub fn parse_route_list(json: &str) -> Result<Vec<RouteSummary>, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of the `calculate_route` command. Tauri maps the JS key `routeId`
/// to the Rust argument `route_id`.
// shortcut: routeId is pinned on the UI side only, the real IPC is covered by the manual window check; upgrade when a scripted window test exists
pub fn calculate_route_args(route_id: &str) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id })
}

/// Arguments of the project commands (`create_project`, `open_project`,
/// `save_synthetic_demo`): the `.cablepath` folder path, checked by the core.
pub fn project_path_args(path: &str) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

/// Strict parse of a plan command's reply (drawing, traced paths, snapshot).
pub fn parse_plan_state(json: &str) -> Result<PlanStateDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of `open_dxf`: the DXF file path, checked by the core.
pub fn open_dxf_args(path: &str) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

/// Arguments of `trace_plan_route`: the snap ids clicked, in order.
pub fn trace_args(picks: &[String]) -> serde_json::Value {
    serde_json::json!({ "picks": picks })
}

/// Arguments of `ws_trace`: the picks and the department the new cable goes
/// in (`null` = none).
pub fn ws_trace_args(picks: &[String], department: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "picks": picks, "department": department })
}

/// Arguments of `ws_trace_typed`: like `ws_trace`, and the id follows the
/// project's ID rule (ADR-0022); `cable_type` is optional.
pub fn ws_trace_typed_args(
    picks: &[String],
    department: Option<&str>,
    cable_type: Option<&str>,
    section: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({
        "picks": picks,
        "department": department,
        "cableType": cable_type,
        "section": section
    })
}

/// Arguments of `ws_add_section`.
pub fn ws_add_section_args(department: &str, name: &str) -> serde_json::Value {
    serde_json::json!({ "department": department, "name": name })
}

/// Arguments of `ws_set_section_many` (`section` null clears it).
pub fn ws_section_many_args(route_ids: &[String], section: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "routeIds": route_ids, "section": section })
}

/// Arguments of `ws_trace_named_department`: the cable goes in the department
/// the operator typed (created in `color` if new).
pub fn ws_trace_named_args(picks: &[String], name: &str, color: &str) -> serde_json::Value {
    serde_json::json!({ "picks": picks, "name": name, "color": color })
}

/// Arguments of `ws_set_department_many` (`department` null clears it).
pub fn ws_department_many_args(
    route_ids: &[String],
    department: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({ "routeIds": route_ids, "department": department })
}

/// Arguments of `ws_set_route_type_many` (`route_type` null clears it).
pub fn ws_route_type_many_args(
    route_ids: &[String],
    route_type: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({ "routeIds": route_ids, "routeType": route_type })
}

/// Arguments of `ws_set_department_style`: colour `#rrggbb` and/or visibility.
pub fn ws_department_style_args(
    key: &str,
    color: Option<&str>,
    visible: Option<bool>,
) -> serde_json::Value {
    serde_json::json!({ "key": key, "color": color, "visible": visible })
}

/// Arguments of `ws_set_ceiling`: height in µm (`null` removes it) and the
/// approval (both or neither).
pub fn ws_set_ceiling_args(
    height_um: Option<i64>,
    approved_by: Option<&str>,
    approved_date: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({ "heightUm": height_um, "approvedBy": approved_by, "approvedDate": approved_date })
}

/// Arguments of `ws_add_department`.
pub fn ws_add_department_args(name: &str, color: &str) -> serde_json::Value {
    serde_json::json!({ "name": name, "color": color })
}

/// Strict parse of `preview_inventory`'s reply (the staged review).
pub fn parse_inventory_preview(json: &str) -> Result<InventoryPreviewDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Strict parse of the applied inventory's status.
pub fn parse_inventory_status(json: &str) -> Result<InventoryStatusDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of `preview_inventory`: the CSV path, checked by the core.
pub fn preview_inventory_args(path: &str) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

/// Arguments of `set_route_cable_type`: the route and its family (`null`
/// returns to the default catalog). Tauri maps `routeId` to `route_id`.
pub fn cable_type_args(route_id: &str, family: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id, "family": family })
}

/// Strict parse of a `ws_*` command's reply (the whole project screen state).
pub fn parse_workspace_state(json: &str) -> Result<WorkspaceStateDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Strict parse of `ws_export`'s reply.
pub fn parse_export_result(json: &str) -> Result<ExportResultDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Strict parse of `ws_cable_needs`'s reply.
pub fn parse_cable_needs(json: &str) -> Result<CableNeedsDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of `ws_create` / `ws_open`: the `.cablepath` folder path.
pub fn ws_path_args(path: &str) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

/// Arguments of `ws_import_drawing`: the DXF path and whether to copy it
/// into the project (`false` links the original).
pub fn ws_import_args(path: &str, copy: bool) -> serde_json::Value {
    serde_json::json!({ "path": path, "copy": copy })
}

/// Arguments of `ws_activate_drawing` / `ws_remove_drawing` (Tauri maps
/// `sourceId` to `source_id`).
pub fn ws_drawing_args(source_id: &str) -> serde_json::Value {
    serde_json::json!({ "sourceId": source_id })
}

/// Arguments of `ws_remove_route` (Tauri maps `routeId` to `route_id`).
pub fn ws_remove_route_args(route_id: &str) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id })
}

/// Arguments of `ws_edit_sheet_value` (`value: None`: `ws_revert_sheet_value`).
pub fn ws_sheet_edit_args(cable_id: &str, field: &str, value: Option<&str>) -> serde_json::Value {
    match value {
        Some(v) => serde_json::json!({ "cableId": cable_id, "field": field, "value": v }),
        None => serde_json::json!({ "cableId": cable_id, "field": field }),
    }
}

/// Arguments of `ws_link_route` / `ws_unlink_route`.
pub fn ws_link_args(cable_id: &str, route_id: &str) -> serde_json::Value {
    serde_json::json!({ "cableId": cable_id, "routeId": route_id })
}

/// Arguments of `ws_set_notes`.
pub fn ws_notes_args(route_id: &str, notes: &str) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id, "notes": notes })
}

/// Arguments of `ws_set_slack`: the policy under the key `input`.
pub fn ws_slack_args(input: &SlackPolicyInputDto) -> serde_json::Value {
    serde_json::json!({ "input": input })
}

/// Arguments of `ws_set_signal_flow`.
pub fn ws_signal_flow_args(flow: &cablepath_app_dto::SignalFlowDto) -> serde_json::Value {
    serde_json::json!({ "flow": flow })
}

/// Arguments of `ws_set_cue_list`.
pub fn ws_cue_list_args(cue_list: &cablepath_app_dto::CueListDto) -> serde_json::Value {
    serde_json::json!({ "cueList": cue_list })
}

/// Arguments of `ws_set_led_project`: the planner project as JSON text, or null to remove it.
pub fn ws_led_project_args(project: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "project": project })
}

/// Arguments of `ws_set_gear`: the equipment document as JSON text, or null to remove it.
/// Arguments of `ws_set_racks`: the rack document as JSON text, or null to remove it.
pub fn ws_racks_args(racks: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "racks": racks })
}

/// Arguments of `ws_set_gear_list`: the gear list as JSON text, or null to remove it.
pub fn ws_gear_list_args(list: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "list": list })
}

/// Arguments of `ws_set_ip_plan`: the IP plan as JSON text, or null to remove it.
pub fn ws_ip_plan_args(plan: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "plan": plan })
}

pub fn ws_gear_args(gear: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "gear": gear })
}

/// Arguments of `ws_set_audio_strips`: the strips document as JSON text, or null to remove it.
pub fn ws_audio_strips_args(strips: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "strips": strips })
}

/// Arguments of `ws_set_rigging`: the rigging document as JSON text, or null to remove it.
pub fn ws_rigging_args(rigging: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "rigging": rigging })
}

/// Arguments of `ws_avoffice_apply`: the file and the device ids to leave out.
pub fn ws_avoffice_apply_args(path: &str, skip: &[String]) -> serde_json::Value {
    serde_json::json!({ "path": path, "skip": skip })
}

/// Arguments of `ws_import_ledwall`.
pub fn ws_import_ledwall_args(path: &str, replace: bool) -> serde_json::Value {
    serde_json::json!({ "path": path, "replace": replace })
}

/// Arguments of `ws_set_measurement`.
pub fn ws_measurement_args(m: &cablepath_app_dto::MeasurementSettingsDto) -> serde_json::Value {
    serde_json::json!({ "settings": m })
}

/// Arguments of `ws_calibrate_drawing`: drawing coordinates and the typed
/// distance (any unit).
pub fn ws_calibrate_args(a: [f64; 2], b: [f64; 2], known: &str) -> serde_json::Value {
    serde_json::json!({ "a": a, "b": b, "known": known })
}

/// Arguments of `ws_remove_slack`: `null` is the default policy.
pub fn ws_remove_slack_args(family: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "family": family })
}

/// Strict parse of `ws_preview_pullsheet`'s reply.
pub fn parse_pullsheet_preview(json: &str) -> Result<PullSheetPreviewDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of `ws_preview_pullsheet`: the file path and how to read it
/// (`null`: the first visible worksheet, the header found among the first
/// lines, the columns detected from the header names).
pub fn ws_preview_pullsheet_args(path: &str, read: &SheetReadDto) -> serde_json::Value {
    serde_json::json!({
        "path": path,
        "mapping": read.mapping,
        "sheet": read.sheet,
        "headerLine": read.header_line,
        "ignoreSaved": read.ignore_saved,
    })
}

/// Arguments of `ws_trace_planned`: the sheet's cable id and the snap ids.
pub fn ws_trace_planned_args(cable_id: &str, picks: &[String]) -> serde_json::Value {
    serde_json::json!({ "cableId": cable_id, "picks": picks })
}

/// Arguments of `ws_edit_route`: the route id and its edited picks.
pub fn ws_edit_route_args(route_id: &str, picks: &[String]) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id, "picks": picks })
}

/// Arguments of `ws_create_run`: the route, the last pick of the run
/// (index) and its name.
pub fn ws_create_run_args(route_id: &str, upto: usize, name: &str) -> serde_json::Value {
    serde_json::json!({ "routeId": route_id, "upto": upto, "name": name })
}

/// Arguments of `ws_edit_run`: the run id and its edited picks.
pub fn ws_edit_run_args(run_id: &str, picks: &[String]) -> serde_json::Value {
    serde_json::json!({ "runId": run_id, "picks": picks })
}

/// Arguments of `ws_rename_run`.
pub fn ws_rename_run_args(run_id: &str, name: &str) -> serde_json::Value {
    serde_json::json!({ "runId": run_id, "name": name })
}

/// Arguments of `ws_remove_run`.
pub fn ws_remove_run_args(run_id: &str) -> serde_json::Value {
    serde_json::json!({ "runId": run_id })
}

/// Arguments of `ws_create_cable_type`.
pub fn ws_create_cable_type_args(
    input: &cablepath_app_dto::CableTypeInputDto,
) -> serde_json::Value {
    serde_json::json!({ "input": input })
}

/// Arguments of `ws_update_cable_type`.
pub fn ws_update_cable_type_args(
    type_id: &str,
    input: &cablepath_app_dto::CableTypeInputDto,
) -> serde_json::Value {
    serde_json::json!({ "typeId": type_id, "input": input })
}

/// Arguments of `ws_duplicate_cable_type`.
pub fn ws_duplicate_cable_type_args(type_id: &str) -> serde_json::Value {
    serde_json::json!({ "typeId": type_id })
}

/// Arguments of `ws_archive_cable_type`.
pub fn ws_archive_cable_type_args(type_id: &str, archived: bool) -> serde_json::Value {
    serde_json::json!({ "typeId": type_id, "archived": archived })
}

/// Arguments of `ws_preview_library`: the library file (export or template).
pub fn ws_preview_library_args(path: &str) -> serde_json::Value {
    serde_json::json!({ "path": path })
}

/// Arguments of `ws_export_library`: `None` writes to the project's
/// exports, `Some(path)` to that `.csv` (company template).
pub fn ws_export_library_args(dest: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "dest": dest.map(str::trim).filter(|d| !d.is_empty()) })
}

/// Strict parse of a library import preview.
pub fn parse_library_preview(json: &str) -> Result<cablepath_app_dto::LibraryPreviewDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Strict parse of a written library file.
pub fn parse_library_export(json: &str) -> Result<cablepath_app_dto::LibraryExportDto, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

/// Arguments of `ws_export`: `"csv"`, `"xlsx"`, `"pdf"` or `"json"`.
pub fn ws_export_args(format: &str) -> serde_json::Value {
    serde_json::json!({ "format": format })
}

/// Arguments of `ws_edit_sheet_values_many` (`value: null` puts the
/// sheet's values back).
pub fn ws_sheet_edit_many_args(
    cable_ids: &[String],
    field: &str,
    value: Option<&str>,
) -> serde_json::Value {
    serde_json::json!({ "cableIds": cable_ids, "field": field, "value": value })
}

/// Arguments of `ws_accept_issue`.
pub fn ws_accept_issue_args(issue_id: &str, reviewer: &str, reason: &str) -> serde_json::Value {
    serde_json::json!({ "issueId": issue_id, "reviewer": reviewer, "reason": reason })
}

/// Arguments of `ws_withdraw_issue`.
pub fn ws_withdraw_issue_args(issue_id: &str, reviewer: &str) -> serde_json::Value {
    serde_json::json!({ "issueId": issue_id, "reviewer": reviewer })
}

/// Arguments of `ws_export_selection`.
pub fn ws_export_selection_args(format: &str, route_ids: &[String]) -> serde_json::Value {
    serde_json::json!({ "format": format, "routeIds": route_ids })
}

/// Arguments of `ws_export_labels` (empty `route_ids` = every cable).
pub fn ws_export_labels_args(
    route_ids: &[String],
    sheet_id: &str,
    copies: u32,
    start_slot: u32,
) -> serde_json::Value {
    serde_json::json!({ "routeIds": route_ids, "sheetId": sheet_id, "copies": copies, "startSlot": start_slot })
}

/// Arguments of `ws_set_cable_type_many` (`family` null clears the type).
pub fn ws_cable_type_many_args(route_ids: &[String], family: Option<&str>) -> serde_json::Value {
    serde_json::json!({ "routeIds": route_ids, "family": family })
}

/// Today as `YYYY-MM-DD` from the browser clock (local time), to prefill the
/// approval date. Empty outside the desktop build (the form then asks).
#[cfg(not(feature = "tauri"))]
pub fn today_iso() -> String {
    String::new()
}

/// Synthetic fixtures generated by the core (`crates/app-dto` tests). Compiled
/// only with the `demo` feature and never into the Tauri build.
#[cfg(all(feature = "demo", not(feature = "tauri")))]
pub fn fixture_results() -> Result<Vec<CalculationResultDto>, String> {
    const RESOLVED: &str = include_str!("../fixtures/resolved.json");
    const UNRESOLVED: &str = include_str!("../fixtures/unresolved.json");
    const STOCK_INVALID: &str = include_str!("../fixtures/stock-invalid.json");
    [RESOLVED, UNRESOLVED, STOCK_INVALID]
        .iter()
        .map(|s| parse_result(s))
        .collect()
}

/// The whole synthetic project (routes, results and core totals), generated
/// by `crates/app-core` tests. Demo build only.
#[cfg(all(feature = "demo", not(feature = "tauri")))]
pub fn fixture_snapshot() -> Result<ProjectSnapshotDto, String> {
    parse_snapshot(include_str!("../fixtures/snapshot.json"))
}

#[cfg(feature = "tauri")]
mod tauri_ipc {
    use super::*;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        /// `window.__TAURI__.core.invoke` (needs `app.withGlobalTauri: true`).
        #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
        async fn tauri_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;
    }

    /// The backend's message, in the window's language: core errors are French
    /// sentences, mapped to English by template when the window is English.
    fn js_to_string(v: &JsValue) -> String {
        let text = v.as_string().unwrap_or_else(|| {
            js_sys::JSON::stringify(v)
                .ok()
                .and_then(|s| s.as_string())
                .unwrap_or_else(|| "unknown error from the Tauri backend".to_string())
        });
        crate::i18n_msg::tr_msg(&text)
    }

    async fn invoke_json(cmd: &str, args: serde_json::Value) -> Result<String, String> {
        let args = js_sys::JSON::parse(&args.to_string()).map_err(|e| js_to_string(&e))?;
        let out = tauri_invoke(cmd, args)
            .await
            .map_err(|e| js_to_string(&e))?;
        js_sys::JSON::stringify(&out)
            .map_err(|e| js_to_string(&e))?
            .as_string()
            .ok_or_else(|| "backend returned a non-JSON value".to_string())
    }

    pub async fn list_routes() -> Result<Vec<RouteSummary>, String> {
        parse_route_list(&invoke_json("list_routes", serde_json::json!({})).await?)
    }

    pub async fn calculate_route(route_id: &str) -> Result<CalculationResultDto, String> {
        parse_result(&invoke_json("calculate_route", calculate_route_args(route_id)).await?)
    }

    /// The active project's routes and results in one call.
    pub async fn project_snapshot() -> Result<ProjectSnapshotDto, String> {
        parse_snapshot(&invoke_json("project_snapshot", serde_json::json!({})).await?)
    }

    /// `create_project`, `open_project` or `save_synthetic_demo`; each returns
    /// the new active project's snapshot (routes and results together).
    pub async fn project_command(cmd: &str, path: &str) -> Result<ProjectSnapshotDto, String> {
        parse_snapshot(&invoke_json(cmd, project_path_args(path)).await?)
    }

    /// `open_demo_plan`, `open_dxf`, `trace_plan_route` or `undo_plan_route`:
    /// each returns the open drawing with its traced routes and results.
    pub async fn plan_command(cmd: &str, args: serde_json::Value) -> Result<PlanStateDto, String> {
        parse_plan_state(&invoke_json(cmd, args).await?)
    }

    pub async fn preview_inventory(path: &str) -> Result<InventoryPreviewDto, String> {
        parse_inventory_preview(
            &invoke_json("preview_inventory", preview_inventory_args(path)).await?,
        )
    }

    pub async fn apply_inventory() -> Result<InventoryStatusDto, String> {
        parse_inventory_status(&invoke_json("apply_inventory", serde_json::json!({})).await?)
    }

    /// The applied inventory, or `None` (the backend returns `null`).
    pub async fn inventory_status() -> Result<Option<InventoryStatusDto>, String> {
        let json = invoke_json("inventory_status", serde_json::json!({})).await?;
        if json == "null" {
            return Ok(None);
        }
        parse_inventory_status(&json).map(Some)
    }

    pub async fn cancel_inventory() -> Result<(), String> {
        tauri_invoke("cancel_inventory", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    #[wasm_bindgen]
    extern "C" {
        /// `apps/desktop-ui/viewer.js`: parses the display list, draws it.
        #[wasm_bindgen(js_namespace = ["window", "sbView"], js_name = load, catch)]
        fn sb_load(buffer: &JsValue) -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_namespace = ["window", "sbView"], js_name = unload)]
        fn sb_unload();
        #[wasm_bindgen(js_namespace = ["window", "sbView"], js_name = draw)]
        fn sb_draw(
            canvas: &JsValue,
            x: f64,
            y: f64,
            w: f64,
            h: f64,
            hidden: &JsValue,
            budget_ms: f64,
        ) -> JsValue;
    }

    /// Read the whole open drawing for the viewer: the backend builds the
    /// display list (slow on a big DWG), the page parses it. Returns the
    /// layer list and extents as JSON.
    pub async fn plan_view() -> Result<String, String> {
        let out = tauri_invoke("ws_plan_view", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        let info = sb_load(&out).map_err(|e| js_to_string(&e))?;
        js_sys::JSON::stringify(&info)
            .map_err(|e| js_to_string(&e))?
            .as_string()
            .ok_or_else(|| "viewer returned no layer list".to_string())
    }

    pub fn plan_view_unload() {
        sb_unload();
    }

    /// Draw the display list under the SVG. `vb` is the SVG view box.
    /// Returns false when the time budget stopped the picture early.
    pub fn plan_view_draw(
        canvas: &JsValue,
        vb: [f64; 4],
        hidden: &[String],
        budget_ms: f64,
    ) -> bool {
        let names = js_sys::Array::new();
        for h in hidden {
            names.push(&JsValue::from_str(h));
        }
        let r = sb_draw(canvas, vb[0], vb[1], vb[2], vb[3], &names, budget_ms);
        js_sys::Reflect::get(&r, &JsValue::from_str("complete"))
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(true)
    }

    /// A `ws_*` command that returns the whole project state.
    pub async fn ws_command(
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<WorkspaceStateDto, String> {
        parse_workspace_state(&invoke_json(cmd, args).await?)
    }

    /// Put lighting frames on the local network; returns how many were sent.
    pub async fn dmx_send(frames: &[cablepath_app_dto::FrameDto]) -> Result<usize, String> {
        let json = invoke_json("dmx_send", serde_json::json!({ "frames": frames })).await?;
        json.parse::<usize>().map_err(|e| e.to_string())
    }

    /// Connect to a console at a local IPv4 address (default X32 port 10023).
    pub async fn audio_connect(
        host: &str,
        port: u16,
    ) -> Result<cablepath_app_dto::AudioLinkDto, String> {
        let json = invoke_json(
            "audio_connect",
            serde_json::json!({ "host": host, "port": port }),
        )
        .await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn audio_disconnect() -> Result<(), String> {
        invoke_json("audio_disconnect", serde_json::json!({}))
            .await
            .map(|_| ())
    }

    pub async fn audio_snapshot() -> Result<cablepath_app_dto::AudioLinkDto, String> {
        let json = invoke_json("audio_snapshot", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn ndi_start(card: &str) -> Result<cablepath_app_dto::NdiStatusDto, String> {
        let json = invoke_json("ndi_start", serde_json::json!({ "card": card })).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn ndi_stop() -> Result<(), String> {
        invoke_json("ndi_stop", serde_json::json!({}))
            .await
            .map(|_| ())
    }

    pub async fn ndi_status() -> Result<cablepath_app_dto::NdiStatusDto, String> {
        let json = invoke_json("ndi_status", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn ndi_preview_start(
        source: &str,
        address: &str,
    ) -> Result<cablepath_app_dto::NdiPreviewDto, String> {
        let json = invoke_json(
            "ndi_preview_start",
            serde_json::json!({ "source": source, "address": address }),
        )
        .await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn list_monitors() -> Result<Vec<cablepath_app_dto::MonitorDto>, String> {
        let json = invoke_json("list_monitors", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn ndi_preview_stop() -> Result<(), String> {
        invoke_json("ndi_preview_stop", serde_json::json!({}))
            .await
            .map(|_| ())
    }

    pub async fn ndi_preview_status() -> Result<cablepath_app_dto::NdiPreviewDto, String> {
        let json = invoke_json("ndi_preview_status", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn dmx_watch_start(
        card: &str,
        first: u16,
    ) -> Result<cablepath_app_dto::DmxStatusDto, String> {
        let json = invoke_json(
            "dmx_watch_start",
            serde_json::json!({ "card": card, "first": first }),
        )
        .await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn dmx_watch_stop() -> Result<(), String> {
        invoke_json("dmx_watch_stop", serde_json::json!({}))
            .await
            .map(|_| ())
    }

    pub async fn dmx_watch_status() -> Result<cablepath_app_dto::DmxStatusDto, String> {
        let json = invoke_json("dmx_watch_status", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// `what`: `fader`, `on` (1 open, 0 muted) or `pan`.
    pub async fn audio_set(kind: &str, n: usize, what: &str, value: f32) -> Result<(), String> {
        invoke_json(
            "audio_set",
            serde_json::json!({ "kind": kind, "n": n, "what": what, "value": value }),
        )
        .await
        .map(|_| ())
    }

    /// Send one OSC message to the StageBay Media Server; returns where it went.
    pub async fn osc_send(address: &str, args: &[String]) -> Result<String, String> {
        let json = invoke_json(
            "osc_send",
            serde_json::json!({ "address": address, "args": args }),
        )
        .await?;
        Ok(json.trim_matches('"').to_string())
    }

    /// Switch a media server on or off. Every server is off at every start.
    pub async fn server_set_on(id: &str, on: bool) -> Result<(), String> {
        invoke_json("server_set_on", serde_json::json!({ "id": id, "on": on }))
            .await
            .map(|_| ())
    }

    pub async fn server_status(
        server: &cablepath_app_dto::ServerDto,
    ) -> Result<cablepath_app_dto::ServerStatusDto, String> {
        let json = invoke_json("server_status", serde_json::json!({ "server": server })).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn server_browse(
        server: &cablepath_app_dto::ServerDto,
    ) -> Result<Vec<cablepath_app_dto::BrowseElementDto>, String> {
        let json = invoke_json("server_browse", serde_json::json!({ "server": server })).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// Hand a message to the media player (`window.stagebayMedia`, set by
    /// media-server-slot.js). `Ok(false)` when the player is not running yet.
    pub fn media_send(msg: &serde_json::Value) -> Result<bool, String> {
        let f = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("stagebayMedia"))
            .map_err(|e| js_to_string(&e))?;
        let Some(f) = f.dyn_ref::<js_sys::Function>() else {
            return Ok(false);
        };
        let arg = js_sys::JSON::parse(&msg.to_string()).map_err(|e| js_to_string(&e))?;
        let out = f
            .call1(&JsValue::NULL, &arg)
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_bool().unwrap_or(false))
    }

    /// Run the actions of one server cue; one outcome per action.
    pub async fn server_run(
        servers: &[cablepath_app_dto::ServerDto],
        items: &[cablepath_showctl::servers::Item],
    ) -> Result<Vec<cablepath_app_dto::ItemOutcomeDto>, String> {
        let json = invoke_json(
            "server_run",
            serde_json::json!({ "servers": servers, "items": items }),
        )
        .await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// The open project's state, or `None` (the backend returns `null`).
    pub async fn ws_state() -> Result<Option<WorkspaceStateDto>, String> {
        let json = invoke_json("ws_state", serde_json::json!({})).await?;
        if json == "null" {
            return Ok(None);
        }
        parse_workspace_state(&json).map(Some)
    }

    pub async fn ws_close() -> Result<(), String> {
        tauri_invoke("ws_close", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    pub async fn ws_preview_inventory(path: &str) -> Result<InventoryPreviewDto, String> {
        parse_inventory_preview(
            &invoke_json("ws_preview_inventory", preview_inventory_args(path)).await?,
        )
    }

    pub async fn ws_cancel_inventory() -> Result<(), String> {
        tauri_invoke("ws_cancel_inventory", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    pub async fn ws_export(format: &str) -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export", ws_export_args(format)).await?)
    }

    /// The plan with its traced routes as a picture: `svg` or `png`.
    pub async fn ws_export_plan(kind: &str) -> Result<ExportResultDto, String> {
        let cmd = if kind == "png" {
            "ws_export_plan_png"
        } else {
            "ws_export_plan_svg"
        };
        parse_export_result(&invoke_json(cmd, serde_json::json!({})).await?)
    }

    pub async fn ws_export_selection(
        format: &str,
        route_ids: &[String],
    ) -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json(
                "ws_export_selection",
                ws_export_selection_args(format, route_ids),
            )
            .await?,
        )
    }

    pub async fn ws_export_led(kind: &str) -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json("ws_export_led", serde_json::json!({ "kind": kind })).await?,
        )
    }

    pub async fn ws_export_cue_sheet() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_cue_sheet", serde_json::json!({})).await?)
    }

    pub async fn ws_export_pull_list() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_pull_list", serde_json::json!({})).await?)
    }

    /// Cables needed per department and category (ADR-0015).
    pub async fn ws_cable_needs() -> Result<CableNeedsDto, String> {
        parse_cable_needs(&invoke_json("ws_cable_needs", serde_json::json!({})).await?)
    }

    /// CSV of the cable needs: "summary" or "cables".
    pub async fn ws_export_cable_needs(kind: &str) -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json("ws_export_cable_needs", serde_json::json!({ "kind": kind })).await?,
        )
    }

    /// CSV of a list page: "racks", "ip" or "gearlist".
    pub async fn ws_export_list(kind: &str) -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json("ws_export_list", serde_json::json!({ "kind": kind })).await?,
        )
    }

    pub async fn ws_export_documentation() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_documentation", serde_json::json!({})).await?)
    }

    /// One-line summary of what publishing the documentation records did.
    pub async fn ws_publish_documentation(actor: &str) -> Result<String, String> {
        let text = invoke_json(
            "ws_publish_documentation",
            serde_json::json!({ "actor": actor }),
        )
        .await?;
        serde_json::from_str(&text).map_err(|e| format!("r\u{e9}ponse illisible : {e}"))
    }

    pub async fn ws_export_patch_diagrams() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_patch_diagrams", serde_json::json!({})).await?)
    }

    pub async fn ws_export_patch_diagrams_pdf() -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json("ws_export_patch_diagrams_pdf", serde_json::json!({})).await?,
        )
    }

    pub async fn ws_export_gear_patch() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_gear_patch", serde_json::json!({})).await?)
    }

    pub async fn ws_export_labels(
        route_ids: &[String],
        sheet_id: &str,
        copies: u32,
        start_slot: u32,
    ) -> Result<ExportResultDto, String> {
        parse_export_result(
            &invoke_json(
                "ws_export_labels",
                ws_export_labels_args(route_ids, sheet_id, copies, start_slot),
            )
            .await?,
        )
    }

    pub async fn ws_equipment_library()
    -> Result<Vec<cablepath_app_dto::equipment::EquipmentTypeDto>, String> {
        serde_json::from_str(&invoke_json("ws_equipment_library", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    pub async fn ws_equipment_pending()
    -> Result<Option<cablepath_app_dto::equipment::StagedEquipmentImportDto>, String> {
        serde_json::from_str(&invoke_json("ws_equipment_pending", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    /// Read an `.mvr` scene into patch rows (nothing is written to the patch).
    pub async fn ws_mvr_read(path: &str) -> Result<cablepath_app_dto::mvr::MvrPreviewDto, String> {
        serde_json::from_str(
            &invoke_json("ws_mvr_read", serde_json::json!({ "path": path })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// Whether each path exists on this computer (yes or no only, nothing is read).
    pub async fn ws_files_exist(paths: &[String]) -> Result<Vec<bool>, String> {
        serde_json::from_str(
            &invoke_json("ws_files_exist", serde_json::json!({ "paths": paths })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// Switch the speaker remote on: (address, access code).
    pub async fn remote_start() -> Result<(String, String), String> {
        serde_json::from_str(&invoke_json("remote_start", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    pub async fn remote_stop() -> Result<(), String> {
        tauri_invoke("remote_stop", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// The devices that reached the remote with the right code.
    pub async fn remote_devices() -> Result<Vec<cablepath_liveops::remote::DeviceInfo>, String> {
        serde_json::from_str(&invoke_json("remote_devices", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    /// Allow or refuse one device.
    pub async fn remote_decide(ip: &str, allow: bool) -> Result<(), String> {
        invoke_json(
            "remote_decide",
            serde_json::json!({ "ip": ip, "allow": allow }),
        )
        .await
        .map(|_| ())
    }

    /// Let new devices in without asking.
    pub async fn remote_set_auto(on: bool) -> Result<(), String> {
        invoke_json("remote_set_auto", serde_json::json!({ "on": on }))
            .await
            .map(|_| ())
    }

    /// "allowed", "missing" or "unsupported": is the firewall rule in place?
    pub async fn remote_firewall_status() -> Result<String, String> {
        serde_json::from_str(&invoke_json("remote_firewall_status", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    /// Add or remove the firewall rule (Windows asks for administrator rights).
    pub async fn remote_firewall_set(add: bool) -> Result<String, String> {
        serde_json::from_str(
            &invoke_json("remote_firewall_set", serde_json::json!({ "add": add })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// Publish what the remote shows and take its presses.
    pub async fn remote_sync(
        state: &cablepath_liveops::remote::SlideState,
    ) -> Result<Vec<String>, String> {
        serde_json::from_str(
            &invoke_json("remote_sync", serde_json::json!({ "state": state })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// The files directly inside a folder of slide pictures.
    pub async fn ws_slide_folder(dir: &str) -> Result<Vec<String>, String> {
        serde_json::from_str(
            &invoke_json("ws_slide_folder", serde_json::json!({ "dir": dir })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// Turn a PDF or PowerPoint into slide pictures: name, files, notes.
    pub async fn ws_slide_document(
        path: &str,
    ) -> Result<(String, Vec<String>, Vec<String>), String> {
        serde_json::from_str(
            &invoke_json("ws_slide_document", serde_json::json!({ "path": path })).await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_equipment_stage(
        path: &str,
    ) -> Result<cablepath_app_dto::equipment::StagedEquipmentImportDto, String> {
        serde_json::from_str(
            &invoke_json("ws_equipment_stage", serde_json::json!({ "path": path })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// `position: None` decides every row that has something to accept.
    pub async fn ws_equipment_decide(
        batch: &str,
        position: Option<i64>,
        accept: bool,
    ) -> Result<cablepath_app_dto::equipment::StagedEquipmentImportDto, String> {
        serde_json::from_str(
            &invoke_json(
                "ws_equipment_decide",
                serde_json::json!({ "batch": batch, "position": position, "accept": accept }),
            )
            .await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_equipment_apply(
        batch: &str,
    ) -> Result<cablepath_app_dto::equipment::EquipmentApplyDto, String> {
        serde_json::from_str(
            &invoke_json("ws_equipment_apply", serde_json::json!({ "batch": batch })).await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_equipment_discard(batch: &str) -> Result<(), String> {
        invoke_json(
            "ws_equipment_discard",
            serde_json::json!({ "batch": batch }),
        )
        .await
        .map(|_| ())
    }

    pub async fn ws_stock_catalogue() -> Result<Vec<cablepath_app_dto::stock::StockItemDto>, String>
    {
        serde_json::from_str(&invoke_json("ws_stock_catalogue", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    /// Stage an `.avoffice` file against the project's equipment. Writes nothing.
    pub async fn ws_avoffice_preview(
        path: &str,
    ) -> Result<cablepath_app_dto::AvofficePreviewDto, String> {
        serde_json::from_str(
            &invoke_json("ws_avoffice_preview", serde_json::json!({ "path": path })).await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_stock_pending()
    -> Result<Option<cablepath_app_dto::stock::StagedStockImportDto>, String> {
        serde_json::from_str(&invoke_json("ws_stock_pending", serde_json::json!({})).await?)
            .map_err(|e| e.to_string())
    }

    pub async fn ws_stock_stage(
        path: &str,
    ) -> Result<cablepath_app_dto::stock::StagedStockImportDto, String> {
        serde_json::from_str(
            &invoke_json("ws_stock_stage", serde_json::json!({ "path": path })).await?,
        )
        .map_err(|e| e.to_string())
    }

    /// `position: None` decides every row that has something to accept.
    pub async fn ws_stock_decide(
        batch: &str,
        position: Option<i64>,
        accept: bool,
    ) -> Result<cablepath_app_dto::stock::StagedStockImportDto, String> {
        serde_json::from_str(
            &invoke_json(
                "ws_stock_decide",
                serde_json::json!({ "batch": batch, "position": position, "accept": accept }),
            )
            .await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_stock_apply(
        batch: &str,
    ) -> Result<cablepath_app_dto::equipment::EquipmentApplyDto, String> {
        serde_json::from_str(
            &invoke_json("ws_stock_apply", serde_json::json!({ "batch": batch })).await?,
        )
        .map_err(|e| e.to_string())
    }

    pub async fn ws_stock_discard(batch: &str) -> Result<(), String> {
        invoke_json("ws_stock_discard", serde_json::json!({ "batch": batch }))
            .await
            .map(|_| ())
    }

    pub async fn ws_export_annotated_dxf() -> Result<ExportResultDto, String> {
        parse_export_result(&invoke_json("ws_export_annotated_dxf", serde_json::json!({})).await?)
    }

    pub async fn ws_preview_library(
        path: &str,
    ) -> Result<cablepath_app_dto::LibraryPreviewDto, String> {
        parse_library_preview(
            &invoke_json("ws_preview_library", ws_preview_library_args(path)).await?,
        )
    }

    pub async fn ws_cancel_library() -> Result<(), String> {
        tauri_invoke("ws_cancel_library", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    pub async fn ws_export_library(
        dest: Option<String>,
    ) -> Result<cablepath_app_dto::LibraryExportDto, String> {
        parse_library_export(
            &invoke_json("ws_export_library", ws_export_library_args(dest.as_deref())).await?,
        )
    }

    pub async fn ws_preview_pullsheet(
        path: &str,
        read: &SheetReadDto,
    ) -> Result<PullSheetPreviewDto, String> {
        parse_pullsheet_preview(
            &invoke_json(
                "ws_preview_pullsheet",
                ws_preview_pullsheet_args(path, read),
            )
            .await?,
        )
    }

    pub async fn ws_cancel_pullsheet() -> Result<(), String> {
        tauri_invoke("ws_cancel_pullsheet", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// Current UTC time as `YYYY-MM-DDThh:mm:ssZ` from the JS clock (the
    /// caller supplies it to reports; the core never reads a clock).
    pub fn now_iso() -> String {
        let s: String = js_sys::Date::new_0().to_iso_string().into();
        format!("{}Z", s.chars().take(19).collect::<String>())
    }

    /// A backend command whose answer is any JSON shape of the app DTOs.
    pub async fn sf_call<T: serde::de::DeserializeOwned>(
        cmd: &str,
        args: serde_json::Value,
    ) -> Result<T, String> {
        let text = invoke_json(cmd, args).await?;
        serde_json::from_str(&text).map_err(|e| format!("r\u{e9}ponse illisible : {e}"))
    }

    /// Local date `YYYY-MM-DD` from the JS clock.
    pub fn today_iso() -> String {
        let d = js_sys::Date::new_0();
        format!(
            "{:04}-{:02}-{:02}",
            d.get_full_year(),
            d.get_month() + 1,
            d.get_date()
        )
    }

    /// Saves a backup of the open project, then returns every backup.
    pub async fn ws_create_backup() -> Result<Vec<cablepath_app_dto::BackupDto>, String> {
        let json = invoke_json("ws_create_backup", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// Restores a backup as a new project folder; the open project is
    /// unchanged.
    pub async fn ws_restore_backup(
        file_name: &str,
        dest: &str,
    ) -> Result<cablepath_app_dto::RestoreDto, String> {
        let json = invoke_json(
            "ws_restore_backup",
            serde_json::json!({ "fileName": file_name, "dest": dest }),
        )
        .await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// Writes a project archive (`dest` empty: the project's `archives/`).
    pub async fn ws_create_archive(
        dest: Option<&str>,
    ) -> Result<cablepath_app_dto::ArchiveDto, String> {
        let json = invoke_json("ws_create_archive", serde_json::json!({ "dest": dest })).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    pub async fn ws_list_backups() -> Result<Vec<cablepath_app_dto::BackupDto>, String> {
        let json = invoke_json("ws_list_backups", serde_json::json!({})).await?;
        serde_json::from_str(&json).map_err(|e| e.to_string())
    }

    /// The saved shortcuts text of this computer, `None` before any change.
    pub async fn load_shortcuts() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_shortcuts", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    pub async fn save_shortcuts(text: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "text": text }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("save_shortcuts", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// The library corrections of this computer, `None` before the first one.
    pub async fn load_library_overrides() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_library_overrides", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    pub async fn save_library_overrides(text: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "text": text }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("save_library_overrides", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// The saved language text of this computer, `None` before any choice.
    pub async fn load_language() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_language", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    /// The saved export language (`fr` or `en`), applied by the backend.
    pub async fn load_export_language() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_export_language", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    /// Chooses the language of the files exported from now on.
    pub async fn set_export_language(code: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "code": code }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("set_export_language", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    pub async fn save_language(text: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "text": text }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("save_language", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// The saved layout text (pane widths, text size), `None` before any choice.
    pub async fn load_layout() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_layout", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    pub async fn save_layout(text: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "text": text }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("save_layout", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    /// The system's file window (`drawing`, `project` or `new-project`);
    /// `None` when the operator cancels.
    pub async fn pick_path(kind: &str) -> Result<Option<String>, String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "kind": kind }).to_string())
            .map_err(|e| js_to_string(&e))?;
        let out = tauri_invoke("pick_path", args)
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    /// The saved path of the last project, `None` before any was opened.
    pub async fn load_last_project() -> Result<Option<String>, String> {
        let out = tauri_invoke("load_last_project", js_sys::Object::new().into())
            .await
            .map_err(|e| js_to_string(&e))?;
        Ok(out.as_string())
    }

    pub async fn save_last_project(text: &str) -> Result<(), String> {
        let args = js_sys::JSON::parse(&serde_json::json!({ "text": text }).to_string())
            .map_err(|e| js_to_string(&e))?;
        tauri_invoke("save_last_project", args)
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }

    pub async fn close_plan() -> Result<(), String> {
        // Returns nothing (`undefined`), so it is not parsed as JSON.
        tauri_invoke("close_plan", js_sys::Object::new().into())
            .await
            .map(|_| ())
            .map_err(|e| js_to_string(&e))
    }
}

#[cfg(feature = "tauri")]
pub use tauri_ipc::{
    apply_inventory, audio_connect, audio_disconnect, audio_set, audio_snapshot, calculate_route,
    cancel_inventory, close_plan, dmx_send, dmx_watch_start, dmx_watch_status, dmx_watch_stop,
    inventory_status, list_routes, load_export_language, load_language, load_last_project,
    load_layout, load_library_overrides, load_shortcuts, media_send, ndi_preview_start,
    list_monitors, ndi_preview_status, ndi_preview_stop, ndi_start, ndi_status, ndi_stop, now_iso, osc_send,
    pick_path, plan_command, plan_view, plan_view_draw, plan_view_unload, preview_inventory,
    project_command, project_snapshot, remote_decide, remote_devices, remote_firewall_set,
    remote_firewall_status, remote_set_auto, remote_start, remote_stop, remote_sync, save_language,
    save_last_project, save_layout, save_library_overrides, save_shortcuts, server_browse,
    server_run, server_set_on, server_status, set_export_language, sf_call, today_iso,
    ws_avoffice_preview, ws_cable_needs, ws_cancel_inventory, ws_cancel_library,
    ws_cancel_pullsheet, ws_close, ws_command, ws_create_archive, ws_create_backup,
    ws_equipment_apply, ws_equipment_decide, ws_equipment_discard, ws_equipment_library,
    ws_equipment_pending, ws_equipment_stage, ws_export, ws_export_annotated_dxf,
    ws_export_cable_needs, ws_export_cue_sheet, ws_export_documentation, ws_export_gear_patch,
    ws_export_labels, ws_export_led, ws_export_library, ws_export_list, ws_export_patch_diagrams,
    ws_export_patch_diagrams_pdf, ws_export_plan, ws_export_pull_list, ws_export_selection,
    ws_files_exist, ws_list_backups, ws_mvr_read, ws_preview_inventory, ws_preview_library,
    ws_preview_pullsheet, ws_publish_documentation, ws_restore_backup, ws_slide_document,
    ws_slide_folder, ws_state, ws_stock_apply, ws_stock_catalogue, ws_stock_decide,
    ws_stock_discard, ws_stock_pending, ws_stock_stage,
};
