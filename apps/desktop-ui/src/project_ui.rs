//! The saved-project parts of the screen: import bar, warnings and
//! unrestored cables, cable notes and delete, slack policies (Réglages) and
//! export. Everything shown comes from the backend's `WorkspaceStateDto`; the
//! page never computes a length. The only conversion is the operator's typed
//! feet-inches text into exact micrometres (`format::parse_feet_inches`).

use crate::components::Help;
use crate::format::{
    UnitMode, feet_inches_exact, format_feet_inches, format_length, format_percent_bp, format_um,
    parse_feet_inches, parse_percent_bp,
};
use crate::i18n::{fr, tr};
use crate::icons;
use cablepath_app_dto::{
    ColumnMappingDto, ExportResultDto, MeasurementSettingsDto, PullSheetPreviewDto, SheetReadDto,
    SlackPolicyDto, SlackPolicyInputDto, UnrestoredRouteDto,
};
use leptos::prelude::*;

/// Handles of the saved-project screens, created once by the entry component
/// (outside the reactive body) so typed text survives screen rebuilds.
#[derive(Clone, Copy)]
pub struct ProjectCtl {
    /// A project is open (the `ws_*` commands are in use).
    pub open: Signal<bool>,
    /// A drawing is imported (something can be exported).
    pub export_ready: Signal<bool>,
    pub busy: RwSignal<bool>,
    /// File name of the registered drawing.
    pub drawing_name: RwSignal<Option<String>>,
    /// The project's drawings in tab order (ADR-0011).
    pub drawings: RwSignal<Vec<cablepath_app_dto::DrawingDto>>,
    /// Pick a file and add it as a new drawing; open or remove one by id.
    pub on_add_drawing: Callback<()>,
    pub on_activate_drawing: Callback<String>,
    pub on_remove_drawing: Callback<String>,
    /// Read the closed drawings left out when the project opened.
    pub on_measure_drawings: Callback<()>,
    /// Pick a file that takes the open drawing's place (cables retraced).
    pub on_replace_drawing: Callback<()>,
    /// Warnings found while opening (changed or missing originals...).
    pub notices: RwSignal<Vec<String>>,
    pub unrestored: RwSignal<Vec<UnrestoredRouteDto>>,
    /// Last command error of the project bar.
    pub error: RwSignal<Option<String>>,
    pub on_remove_route: Callback<String>,
    /// (sheet line id, route id).
    pub on_link: Callback<(String, String)>,
    pub on_unlink: Callback<(String, String)>,
    /// (sheet line id, field, value): edit; value `None` reverts.
    pub on_sheet_edit: Callback<(String, String, Option<String>)>,
    /// (route id, notes), saved on blur or Enter.
    pub on_set_notes: Callback<(String, String)>,
    pub slack: RwSignal<Vec<SlackPolicyDto>>,
    pub slack_error: RwSignal<Option<String>>,
    /// Signal flow (devices, links, limits) as saved, and the last refusal.
    pub signal_flow: RwSignal<cablepath_app_dto::SignalFlowDto>,
    pub signal_error: RwSignal<Option<String>>,
    /// The running show, shared by the Cues page and the live view.
    pub runner: crate::show_run::ShowRunner,
    /// Show control cue list and patch as saved, their problems, the last refusal and the save.
    pub cue_list: RwSignal<cablepath_app_dto::CueListDto>,
    pub cue_problems: RwSignal<Vec<cablepath_app_dto::CueProblemDto>>,
    pub cue_error: RwSignal<Option<String>>,
    pub on_set_cue_list: Callback<cablepath_app_dto::CueListDto>,
    /// Saves the whole flow (all or nothing).
    pub on_set_signal_flow: Callback<cablepath_app_dto::SignalFlowDto>,
    /// The LED wall project as saved (JSON text of the planner's format), its last refusal, and the save.
    pub led_project: RwSignal<Option<String>>,
    pub led_error: RwSignal<Option<String>>,
    /// Equipment document (JSON of `cablepath_gear::Gear`), saved with the project.
    pub gear: RwSignal<Option<String>>,
    pub gear_error: RwSignal<Option<String>>,
    /// Last export of the equipment patch list.
    pub gear_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_gear: Callback<()>,
    /// Last CSV export of a list page ("racks", "ip", "gearlist") and the export itself.
    pub list_export: RwSignal<Option<(&'static str, Result<ExportResultDto, String>)>>,
    pub on_export_list: Callback<&'static str>,
    /// Documentation PDF (racks, IP list, gear list) and the publish into the show file.
    pub docs_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_docs: Callback<()>,
    pub docs_publish: RwSignal<Option<Result<String, String>>>,
    pub on_publish_docs: Callback<String>,
    /// Patch diagrams export; `true` = PDF, `false` = SVG.
    pub on_export_diagrams: Callback<bool>,
    pub on_set_gear: Callback<Option<String>>,
    /// Rigging document (JSON of `cablepath_rigging::project::RiggingProject`), its last refusal and the save.
    pub rigging: RwSignal<Option<String>>,
    pub rigging_error: RwSignal<Option<String>>,
    pub on_set_rigging: Callback<Option<String>>,
    /// Audio strips document (JSON of `cablepath_audio::scene::Scene`), its last refusal and the save.
    pub audio_strips: RwSignal<Option<String>>,
    pub audio_strips_error: RwSignal<Option<String>>,
    pub on_set_audio_strips: Callback<Option<String>>,
    /// Network routes document (`cablepath_signalnet::RouteBook`), its last refusal and the save.
    pub net_routes: RwSignal<Option<String>>,
    pub net_routes_error: RwSignal<Option<String>>,
    pub on_set_net_routes: Callback<Option<String>>,
    /// Applies a staged `.avoffice` import: (file path, device ids to leave out).
    pub on_avoffice_apply: Callback<(String, Vec<String>)>,
    /// Rack planner document (`cablepath_rack::Racks`) and IP plan (`cablepath_ipplan::IpPlan`).
    pub racks: RwSignal<Option<String>>,
    pub racks_error: RwSignal<Option<String>>,
    pub on_set_racks: Callback<Option<String>>,
    pub ip_plan: RwSignal<Option<String>>,
    pub ip_plan_error: RwSignal<Option<String>>,
    pub on_set_ip_plan: Callback<Option<String>>,
    /// Gear list document (`cablepath_gearlist::GearList`): cases, bundles, spares.
    pub gear_list: RwSignal<Option<String>>,
    pub gear_list_error: RwSignal<Option<String>>,
    pub on_set_gear_list: Callback<Option<String>>,
    pub on_set_led_project: Callback<Option<String>>,
    /// Result of the last LED CSV export and the export itself (`"cables"`, `"parts"` or `"labels"`).
    /// Imports a ledwalltool `.ledwall` file: (path, replace existing LED data). Notes list what was not carried over.
    pub on_import_ledwall: Callback<(String, bool)>,
    pub led_import_notes: RwSignal<Vec<String>>,
    pub led_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_led: Callback<String>,
    pub on_set_slack: Callback<SlackPolicyInputDto>,
    /// Height in µm (`None` removes it), approver and date (both or neither).
    pub on_set_ceiling: Callback<(Option<i64>, Option<String>, Option<String>)>,
    pub on_remove_slack: Callback<Option<String>>,
    /// Department colour and visibility: (key, `#rrggbb`, shown).
    pub on_department_style: Callback<(String, Option<String>, Option<bool>)>,
    /// New department: (name, `#rrggbb`).
    pub on_department_add: Callback<(String, String)>,
    /// Add a section to a department: (department key, name).
    pub on_section_add: Callback<(String, String)>,
    pub export_result: RwSignal<Option<Result<ExportResultDto, String>>>,
    /// `"csv"`, `"xlsx"`, `"pdf"`, `"json"`, or the plan picture `"svg"` / `"png"`.
    pub on_export: Callback<&'static str>,
    /// Takeoff bulk actions (spec §10).
    pub takeoff: crate::takeoff::TakeoffCtl,
    /// Pull sheet line being traced on the canvas (its cable id).
    pub planned: RwSignal<Option<String>>,
    /// "Tracer ce c\u{e2}ble" on an untraced sheet line.
    pub on_trace_planned: Callback<String>,
    pub on_cancel_trace: Callback<()>,
    /// Traced route being edited on the canvas (its id).
    pub editing: RwSignal<Option<String>>,
    /// "Modifier le tracé" on a traced route: its picks load in the Route tool.
    pub on_edit_route: Callback<String>,
    /// Traced routes of the open drawing with their picks.
    pub traced: RwSignal<Vec<cablepath_app_dto::TracedPathDto>>,
    /// Shared runs (same signal as the workspace's).
    pub runs: RwSignal<Vec<cablepath_app_dto::SharedRunDto>>,
    pub editing_run: RwSignal<Option<String>>,
    /// Display units (same signal as the workspace's).
    pub units: RwSignal<crate::format::UnitMode>,
    pub run_error: RwSignal<Option<String>>,
    /// (route id, last pick index of the run, name).
    pub on_create_run: Callback<(String, usize, String)>,
    pub on_edit_run: Callback<String>,
    pub on_remove_run: Callback<String>,
    /// Pull sheet import: path field, staged review, status.
    pub sheet_path: RwSignal<String>,
    pub sheet_preview: RwSignal<Option<PullSheetPreviewDto>>,
    pub sheet_error: RwSignal<Option<String>>,
    pub sheet_applied: RwSignal<bool>,
    pub planned_count: RwSignal<u32>,
    pub untraced_count: RwSignal<u32>,
    pub on_sheet_preview: Callback<String>,
    /// Re-preview the same file: worksheet, header line or columns.
    pub on_sheet_read: Callback<SheetReadDto>,
    pub on_sheet_apply: Callback<()>,
    pub on_sheet_cancel: Callback<()>,
    /// Project measurement settings (ADR-0004) and their save.
    pub measurement: RwSignal<MeasurementSettingsDto>,
    pub measurement_error: RwSignal<Option<String>>,
    pub on_set_measurement: Callback<MeasurementSettingsDto>,
    /// Drawing scale: confirm a unit (`mm`, `in`, ...) or clear back to the
    /// file header.
    pub scale_error: RwSignal<Option<String>>,
    pub on_confirm_units: Callback<String>,
    pub on_clear_scale: Callback<()>,
    /// Cable library (spec §8).
    pub library: crate::library_ui::LibraryCtl,
    /// The applied pull sheet's lines, as written (spec §9).
    pub sheet_lines: RwSignal<Vec<cablepath_app_dto::SheetLineDto>>,
    /// Pull sheet against routes (read-only findings).
    pub reconciliation: RwSignal<Vec<cablepath_app_dto::ReconFindingDto>>,
    /// Sheet line ↔ route links.
    pub sheet_links: RwSignal<Vec<cablepath_app_dto::SheetLinkDto>>,
    /// Project validation (spec §12), from each saved state.
    pub validation: RwSignal<Vec<cablepath_app_dto::ValidationIssueDto>>,
    /// Pull list from the applied inventory (computed by the core).
    pub pull_list: RwSignal<cablepath_app_dto::PullListDto>,
    pub pull_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_pull: Callback<()>,
    /// DXF copy of the drawing with the traced cables drawn on it (§14).
    pub annot_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_annot: Callback<()>,
    /// Cable labels on an Avery sheet (PDF).
    pub labels_export: RwSignal<Option<Result<ExportResultDto, String>>>,
    pub on_export_labels: Callback<()>,
    /// Sheet, copies and first free label chosen for the labels PDF.
    pub label_opts: RwSignal<crate::label_ui::LabelOpts>,
    /// Cables in the takeoff (for the labels preview).
    pub label_count: Signal<usize>,
    /// Accepting warnings (reviewer, reason) and their history.
    pub review: crate::validation_ui::ValidationReview,
}

impl ProjectCtl {
    /// Handles that do nothing (tests and the build without a backend).
    pub fn inert(open: bool, export_ready: bool) -> Self {
        ProjectCtl {
            open: Signal::stored(open),
            export_ready: Signal::stored(export_ready),
            busy: RwSignal::new(false),
            drawing_name: RwSignal::new(None),
            drawings: RwSignal::new(Vec::new()),
            on_add_drawing: Callback::new(|()| {}),
            on_activate_drawing: Callback::new(|_: String| {}),
            on_remove_drawing: Callback::new(|_: String| {}),
            on_measure_drawings: Callback::new(|_| {}),
            on_replace_drawing: Callback::new(|()| {}),
            notices: RwSignal::new(Vec::new()),
            unrestored: RwSignal::new(Vec::new()),
            error: RwSignal::new(None),
            on_remove_route: Callback::new(|_: String| {}),
            on_link: Callback::new(|_: (String, String)| {}),
            on_sheet_edit: Callback::new(|_: (String, String, Option<String>)| {}),
            on_unlink: Callback::new(|_: (String, String)| {}),
            on_set_notes: Callback::new(|_: (String, String)| {}),
            slack: RwSignal::new(Vec::new()),
            slack_error: RwSignal::new(None),
            signal_flow: RwSignal::new(Default::default()),
            signal_error: RwSignal::new(None),
            runner: crate::show_run::ShowRunner::new(),
            cue_list: RwSignal::new(Default::default()),
            cue_problems: RwSignal::new(Vec::new()),
            cue_error: RwSignal::new(None),
            on_set_cue_list: Callback::new(|_: cablepath_app_dto::CueListDto| {}),
            on_set_signal_flow: Callback::new(|_: cablepath_app_dto::SignalFlowDto| {}),
            led_project: RwSignal::new(None),
            led_error: RwSignal::new(None),
            gear: RwSignal::new(None),
            gear_error: RwSignal::new(None),
            gear_export: RwSignal::new(None),
            on_export_gear: Callback::new(|_: ()| {}),
            list_export: RwSignal::new(None),
            on_export_list: Callback::new(|_: &'static str| {}),
            docs_export: RwSignal::new(None),
            on_export_docs: Callback::new(|_: ()| {}),
            docs_publish: RwSignal::new(None),
            on_publish_docs: Callback::new(|_: String| {}),
            on_export_diagrams: Callback::new(|_: bool| {}),
            on_set_gear: Callback::new(|_: Option<String>| {}),
            rigging: RwSignal::new(None),
            rigging_error: RwSignal::new(None),
            on_set_rigging: Callback::new(|_: Option<String>| {}),
            audio_strips: RwSignal::new(None),
            audio_strips_error: RwSignal::new(None),
            on_set_audio_strips: Callback::new(|_: Option<String>| {}),
            net_routes: RwSignal::new(None),
            net_routes_error: RwSignal::new(None),
            on_set_net_routes: Callback::new(|_: Option<String>| {}),
            on_avoffice_apply: Callback::new(|_: (String, Vec<String>)| {}),
            racks: RwSignal::new(None),
            racks_error: RwSignal::new(None),
            on_set_racks: Callback::new(|_: Option<String>| {}),
            ip_plan: RwSignal::new(None),
            ip_plan_error: RwSignal::new(None),
            on_set_ip_plan: Callback::new(|_: Option<String>| {}),
            gear_list: RwSignal::new(None),
            gear_list_error: RwSignal::new(None),
            on_set_gear_list: Callback::new(|_: Option<String>| {}),
            on_set_led_project: Callback::new(|_: Option<String>| {}),
            on_import_ledwall: Callback::new(|_: (String, bool)| {}),
            led_import_notes: RwSignal::new(Vec::new()),
            led_export: RwSignal::new(None),
            on_export_led: Callback::new(|_: String| {}),
            on_set_slack: Callback::new(|_: SlackPolicyInputDto| {}),
            on_set_ceiling: Callback::new(|_: (Option<i64>, Option<String>, Option<String>)| {}),
            on_remove_slack: Callback::new(|_: Option<String>| {}),
            on_department_style: Callback::new(|_: (String, Option<String>, Option<bool>)| {}),
            on_department_add: Callback::new(|_: (String, String)| {}),
            on_section_add: Callback::new(|_: (String, String)| {}),
            export_result: RwSignal::new(None),
            on_export: Callback::new(|_: &'static str| {}),
            takeoff: crate::takeoff::TakeoffCtl::inert(),
            planned: RwSignal::new(None),
            on_trace_planned: Callback::new(|_: String| {}),
            on_cancel_trace: Callback::new(|_: ()| {}),
            editing: RwSignal::new(None),
            on_edit_route: Callback::new(|_: String| {}),
            traced: RwSignal::new(Vec::new()),
            runs: RwSignal::new(Vec::new()),
            editing_run: RwSignal::new(None),
            units: RwSignal::new(crate::format::UnitMode::default()),
            run_error: RwSignal::new(None),
            on_create_run: Callback::new(|_: (String, usize, String)| {}),
            on_edit_run: Callback::new(|_: String| {}),
            on_remove_run: Callback::new(|_: String| {}),
            sheet_path: RwSignal::new(String::new()),
            sheet_preview: RwSignal::new(None),
            sheet_error: RwSignal::new(None),
            sheet_applied: RwSignal::new(false),
            planned_count: RwSignal::new(0),
            untraced_count: RwSignal::new(0),
            on_sheet_preview: Callback::new(|_: String| {}),
            on_sheet_read: Callback::new(|_: SheetReadDto| {}),
            on_sheet_apply: Callback::new(|_: ()| {}),
            on_sheet_cancel: Callback::new(|_: ()| {}),
            measurement: RwSignal::new(MeasurementSettingsDto::default()),
            measurement_error: RwSignal::new(None),
            on_set_measurement: Callback::new(|_: MeasurementSettingsDto| {}),
            scale_error: RwSignal::new(None),
            on_confirm_units: Callback::new(|_: String| {}),
            on_clear_scale: Callback::new(|_: ()| {}),
            library: crate::library_ui::LibraryCtl::inert(open),
            sheet_lines: RwSignal::new(Vec::new()),
            reconciliation: RwSignal::new(Vec::new()),
            sheet_links: RwSignal::new(Vec::new()),
            validation: RwSignal::new(Vec::new()),
            pull_list: RwSignal::new(Default::default()),
            pull_export: RwSignal::new(None),
            on_export_pull: Callback::new(|_: ()| {}),
            annot_export: RwSignal::new(None),
            on_export_annot: Callback::new(|_: ()| {}),
            labels_export: RwSignal::new(None),
            on_export_labels: Callback::new(|_: ()| {}),
            label_opts: RwSignal::new(Default::default()),
            label_count: Signal::stored(0),
            review: crate::validation_ui::ValidationReview::inert(),
        }
    }
}

// --- Import bar and warnings -------------------------------------------

/// Close the open project, or save the unnamed work as one.
#[component]
pub fn ProjectEndButton(
    busy: Signal<bool>,
    scratch: Signal<bool>,
    on_close: Callback<()>,
    on_save_scratch: Callback<()>,
) -> impl IntoView {
    view! {
            {move || if scratch.get() {
                view! { <button type="button" data-testid="save-scratch" disabled=move || busy.get()
                    on:click=move |_| on_save_scratch.run(())>{icons::download()}{tr("Enregistrer comme projet\u{2026}")}</button> }.into_any()
            } else {
                view! { <button type="button" data-testid="close-project" disabled=move || busy.get()
                    on:click=move |_| on_close.run(())>{icons::close()}{tr("Fermer le projet")}</button> }.into_any()
            }}
    }
}

/// Command strip of an open project: open a drawing, "Copier dans le projet",
/// and replace. Undo is in the "Édition" menu.
#[component]
pub fn DrawingImportBar(
    path: RwSignal<String>,
    copy: RwSignal<bool>,
    busy: Signal<bool>,
    reading: Signal<bool>,
    on_pick: Callback<()>,
    /// Replace the open drawing (absent: none is open yet).
    #[prop(optional_no_strip)]
    on_replace: Option<Signal<Option<Callback<()>>>>,
    on_import: Callback<(String, bool)>,
) -> impl IntoView {
    view! {
        <section aria-label=tr("Plan du projet") class="project-toolbar plan-toolbar" data-testid="import-bar">
            <h3>{tr("Dessin")}</h3>
            <button type="button" data-testid="pick-drawing" disabled=move || busy.get()
                on:click=move |_| on_pick.run(())>{icons::folder()}{tr("Ouvrir un DWG ou DXF")}</button>
            <label class="check-inline">
                <input type="checkbox" data-testid="dxf-copy"
                    prop:checked=move || copy.get()
                    on:change=move |ev| copy.set(event_target_checked(&ev)) />
                <span>{tr("Copier dans le projet")}</span>
            </label>
            <crate::plan::DrawingPathField path=path>
                <button type="button" data-testid="import-dxf"
                    disabled=move || busy.get() || path.with(|p| p.trim().is_empty())
                    on:click=move |_| on_import.run((path.get_untracked(), copy.get_untracked()))>
                    {tr("Importer")}
                </button>
            </crate::plan::DrawingPathField>
            <Show when=move || reading.get()><crate::plan::ReadingNote /></Show>
            {move || on_replace.and_then(|r| r.get()).map(|cb| view! {
                <button type="button" data-testid="replace-drawing" disabled=move || busy.get()
                    title=tr("Mettre une nouvelle version \u{e0} la place du plan ouvert : ses c\u{e2}bles sont retrac\u{e9}s avec les m\u{ea}mes points, longueurs \u{e0} v\u{e9}rifier")
                    on:click=move |_| cb.run(())>{tr("Remplacer le plan ouvert")}</button>
            })}
        </section>
    }
}

/// Drawing name, opening warnings, unrestored cables (each with "Retirer")
/// and the last command error. Nothing here is ever hidden.
#[component]
pub fn WorkspaceNotices(ctl: ProjectCtl) -> impl IntoView {
    let drawing = move || {
        match ctl.drawing_name.get() {
        Some(n) => view! { <p class="small" data-testid="ws-drawing">{tr("Dessin du projet : ")}<span class="mono">{n}</span></p> }.into_any(),
        None => view! { <p class="muted small" data-testid="ws-drawing">{tr("Aucun dessin import\u{e9} dans ce projet.")}</p> }.into_any(),
    }
    };
    let notices = move || {
        let list = ctl.notices.get();
        (!list.is_empty()).then(|| {
            let items = list
                .into_iter()
                .map(|n| view! { <li>{crate::i18n_msg::tr_msg(&n)}</li> })
                .collect_view();
            view! {
                <div class="warn-note" role="status" data-testid="ws-notices">
                    <p class="warn-title">{icons::alert_triangle()}{tr("Avertissements \u{e0} l'ouverture")}</p>
                    <ul>{items}</ul>
                </div>
            }
        })
    };
    let unrestored = move || {
        let mut list = ctl.unrestored.get();
        list.retain(|u| !u.unmeasured);
        (!list.is_empty()).then(|| {
            let n = list.len();
            let rows = list
                .into_iter()
                .map(|u| {
                    let id = u.route_id.clone();
                    let aria = format!("{} {}", tr("Retirer le c\u{e2}ble"), u.route_id);
                    let picks = u.picks.len();
                    view! {
                        <li data-unrestored=u.route_id.clone()>
                            <span class="mono">{u.route_id.clone()}</span>
                            <span class="muted small">{format!("{picks} {}", tr("point(s)"))}</span>
                            <span class="grow">{u.reason.clone()}</span>
                            <button type="button" class="btn" aria-label=aria
                                disabled=move || ctl.busy.get()
                                on:click=move |_| ctl.on_remove_route.run(id.clone())>{tr("Retirer")}</button>
                        </li>
                    }
                })
                .collect_view();
            view! {
                <div class="blockers" role="alert" data-testid="unrestored">
                    <h3>{format!("{n} {}", tr("c\u{e2}ble(s) non restaur\u{e9}(s) sur le dessin"))}</h3>
                    <p class="small">{tr("Conserv\u{e9}s dans le projet, sans longueur : ils ne sont perdus que si vous les retirez.")}</p>
                    <ul class="unrestored-list">{rows}</ul>
                </div>
            }
        })
    };
    // Cables of a large closed drawing: nothing failed, but they count
    // nowhere until it is read.
    let parked = move || {
        let n = ctl
            .unrestored
            .with(|u| u.iter().filter(|u| u.unmeasured).count());
        (n > 0).then(|| {
            view! {
                <div class="warn-note confirm-inline" role="status" data-testid="parked-cables">
                    <span>{format!("{n} {}", tr("c\u{e2}ble(s) sur un gros plan pas encore lu : absents des totaux. Un export les mesure d'abord."))}</span>
                    <button type="button" class="btn" data-testid="measure-drawings" disabled=move || ctl.busy.get()
                        on:click=move |_| ctl.on_measure_drawings.run(())>{tr("Mesurer ces c\u{e2}bles")}</button>
                </div>
            }
        })
    };
    let editing = move || {
        ctl.editing.get().map(|id| {
            view! {
                <div class="warn-note confirm-inline" role="status" data-testid="edit-route-banner">
                    <span>{format!("{} {id} : {}", tr("Modification du trac\u{e9} de"), tr("glissez un point pour le d\u{e9}placer, cliquez un point pour ins\u{e9}rer apr\u{e8}s, Alt+clic pour le supprimer, puis Terminer. Type et notes sont conserv\u{e9}s."))}</span>
                    <button type="button" class="btn" data-testid="edit-route-cancel"
                        on:click=move |_| ctl.on_cancel_trace.run(())>{tr("Annuler la modification")}</button>
                </div>
            }
        })
    };
    let editing_run = move || {
        ctl.editing_run.get().map(|id| {
            view! {
                <div class="warn-note confirm-inline" role="status" data-testid="edit-run-banner">
                    <span>{format!("{} {id} : {}", tr("Modification du parcours commun"), tr("chaque c\u{e2}ble qui l'utilise sera remesur\u{e9} \u{e0} Terminer."))}</span>
                    <button type="button" class="btn" data-testid="edit-run-cancel"
                        on:click=move |_| ctl.on_cancel_trace.run(())>{tr("Annuler la modification")}</button>
                </div>
            }
        })
    };
    let tracing = move || {
        ctl.planned.get().map(|id| {
            view! {
                <div class="warn-note confirm-inline" role="status" data-testid="trace-planned-banner">
                    <span>{format!("{} {id} : {}", tr("Trac\u{e9} du c\u{e2}ble"), tr("cliquez les points sur le plan, puis Terminer."))}</span>
                    <button type="button" class="btn" data-testid="trace-planned-cancel"
                        on:click=move |_| ctl.on_cancel_trace.run(())>{tr("Annuler le trac\u{e9}")}</button>
                </div>
            }
        })
    };
    view! {
        <section aria-label=tr("\u{c9}tat du projet") class="ws-notices" data-testid="ws-notices-bar">
            {tracing}
            {editing}
            {editing_run}
            <SharedRunsBar ctl=ctl />
            {drawing}
            {notices}
            {parked}
            {unrestored}
            {move || ctl.error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="ws-error">{e}</p> })}
        </section>
    }
}

// --- Cable notes and delete (route details) ----------------------------

/// Editable note of a cable, saved on blur or Enter; disabled (with the
/// reason) while no project is open.
#[component]
pub fn NotesField(route_id: String, notes: String, ctl: ProjectCtl) -> impl IntoView {
    if !ctl.open.get_untracked() {
        return view! {
            <label class="rd-notes">
                <span class="rd-label">{tr("Notes")}</span>
                <input class="field" type="text" disabled=true aria-label=tr("Notes") data-testid="rd-notes"
                    value=notes />
                <span class="muted small">{tr("Ouvrez un projet pour enregistrer les notes.")}</span>
            </label>
        }
        .into_any();
    }
    let original = notes.clone();
    let save = move |ev: leptos::ev::FocusEvent| {
        let typed = event_target_value(&ev);
        let typed = typed.trim();
        if typed != original.trim() {
            ctl.on_set_notes.run((route_id.clone(), typed.to_string()));
        }
    };
    let enter = move |ev: leptos::ev::KeyboardEvent| {
        if ev.key() == "Enter" {
            ev.prevent_default();
            // The blur handler does the save, once.
            let _ = event_target::<leptos::web_sys::HtmlInputElement>(&ev).blur();
        }
    };
    view! {
        <label class="rd-notes">
            <span class="rd-label">{tr("Notes")}</span>
            <input class="field" type="text" aria-label=tr("Notes") data-testid="rd-notes"
                placeholder=tr("Note sur ce c\u{e2}ble (Entr\u{e9}e pour enregistrer)")
                value=notes on:blur=save on:keydown=enter />
        </label>
    }
    .into_any()
}

/// "Modifier le tracé": load the route's picks in the Route tool to move,
/// insert or delete points. The route keeps its id, type and notes.
#[component]
pub fn EditRoute(route_id: String, ctl: ProjectCtl) -> impl IntoView {
    if !ctl.open.get_untracked() {
        return ().into_any();
    }
    view! {
        <div class="rd-row">
            <button type="button" class="btn" data-testid="edit-route"
                disabled=move || ctl.busy.get() || !ctl.export_ready.get()
                title=tr("D\u{e9}placer, ins\u{e9}rer ou supprimer des points du parcours ; le c\u{e2}ble garde son num\u{e9}ro, son type et ses notes")
                on:click=move |_| ctl.on_edit_route.run(route_id.clone())>
                {icons::route()}{tr("Modifier le trac\u{e9}")}
            </button>
        </div>
    }
    .into_any()
}

/// The project's shared runs: each once, with its own length and the
/// cables on it. Edit re-measures every cable; Supprimer keeps the cables'
/// points (inline confirmation).
#[component]
pub fn SharedRunsBar(ctl: ProjectCtl) -> impl IntoView {
    let confirming: RwSignal<Option<String>> = RwSignal::new(None);
    move || {
        let runs = ctl.runs.get();
        if runs.is_empty() {
            return None;
        }
        let units = ctl.units.get();
        let rows = runs
            .into_iter()
            .map(|r| {
                let id = r.run_id.clone();
                let id_edit = id.clone();
                let id_del = id.clone();
                let id_yes = id.clone();
                let length = match r.measured_um {
                    Some(um) => crate::format::format_length(um, units),
                    None => tr("NON R\u{c9}SOLU").to_string(),
                };
                let cables = if r.used_by.is_empty() {
                    tr("aucun c\u{e2}ble").to_string()
                } else {
                    format!("{} {} : {}", r.used_by.len(), tr("c\u{e2}ble(s)"), r.used_by.join(", "))
                };
                let asking = confirming.get().as_deref() == Some(id.as_str());
                view! {
                    <li class="run-row" data-testid="shared-run" data-run=id.clone()>
                        <span class="chip mini mono">{id.clone()}</span>
                        <span class="grow">{r.name.clone()}</span>
                        <span class="mono" data-testid="run-length">{length}</span>
                        <span class="muted small">{cables}</span>
                        {if asking {
                            view! {
                                <span class="confirm-inline" role="alertdialog" aria-label=tr("Confirmer")>
                                    <span class="small">{tr("Les c\u{e2}bles gardent ses points.")}</span>
                                    <button type="button" class="btn danger" data-testid="run-remove-yes"
                                        disabled=move || ctl.busy.get()
                                        on:click=move |_| { confirming.set(None); ctl.on_remove_run.run(id_yes.clone()); }>{tr("Supprimer")}</button>
                                    <button type="button" class="btn" on:click=move |_| confirming.set(None)>{tr("Annuler")}</button>
                                </span>
                            }.into_any()
                        } else {
                            view! {
                                <button type="button" class="btn" data-testid="run-edit" disabled=move || ctl.busy.get()
                                    title=tr("D\u{e9}placer, ins\u{e9}rer ou supprimer des points du parcours commun ; chaque c\u{e2}ble est remesur\u{e9}")
                                    on:click=move |_| ctl.on_edit_run.run(id_edit.clone())>{tr("Modifier")}</button>
                                <button type="button" class="btn danger" data-testid="run-remove" disabled=move || ctl.busy.get()
                                    on:click=move |_| confirming.set(Some(id_del.clone()))>{tr("Supprimer")}</button>
                            }.into_any()
                        }}
                    </li>
                }
            })
            .collect_view();
        Some(view! {
            <div class="shared-runs-bar" data-testid="shared-runs" role="group" aria-label=tr("Parcours communs")>
                <span class="eyebrow">{tr("Parcours communs")}</span>
                <ul>{rows}</ul>
                {move || ctl.run_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
        })
    }
}

/// "Partager le début du tracé": the route's picks up to a chosen point
/// become a shared run other cables can use. Shown for a traced route that
/// does not use a run yet.
#[component]
pub fn ShareRouteStart(route_id: String, ctl: ProjectCtl) -> impl IntoView {
    if !ctl.open.get_untracked() {
        return ().into_any();
    }
    let rid = route_id.clone();
    let picks = move || {
        ctl.traced.with(|t| {
            t.iter()
                .find(|p| p.route_id == rid)
                .map(|p| p.picks.clone())
                .unwrap_or_default()
        })
    };
    let open = RwSignal::new(false);
    let upto = RwSignal::new(0_usize);
    let name = RwSignal::new(String::new());
    let rid2 = route_id.clone();
    let uses = route_id.clone();
    let used_run = move || {
        ctl.runs.with(|r| {
            r.iter()
                .filter(|x| x.used_by.contains(&uses))
                .map(|x| format!("{} \u{b7} {}", x.run_id, x.name))
                .collect::<Vec<_>>()
        })
    };
    view! {
        {move || {
            let used = used_run();
            (!used.is_empty()).then(|| view! {
                <div class="rd-row" data-testid="rd-shared-run">
                    <span class="rd-label">{tr("Parcours commun")}</span>
                    <span class="mono">{used.join(", ")}</span>
                </div>
            })
        }}
        {move || {
            let p = picks();
            let has_run = p.iter().any(|x| x.starts_with(cablepath_app_dto::picks::RUN_PREFIX));
            if p.len() < 2 || has_run {
                return None;
            }
            let n = p.len();
            if upto.get_untracked() == 0 || upto.get_untracked() >= n {
                upto.set(n - 1);
            }
            let rid3 = rid2.clone();
            Some(if open.get() {
                let opts = (1..n)
                    .map(|i| view! { <option value=i.to_string() selected=move || upto.get() == i>{format!("{} {}", tr("jusqu'au point"), i + 1)}</option> })
                    .collect_view();
                view! {
                    <div class="rd-row share-run" data-testid="share-run-form">
                        <select class="field compact" data-testid="share-run-upto" aria-label=tr("Fin du parcours commun")
                            on:change=move |ev| upto.set(event_target_value(&ev).parse().unwrap_or(n - 1))>{opts}</select>
                        <input class="field compact" type="text" data-testid="share-run-name" aria-label=tr("Nom du parcours commun")
                            placeholder=tr("Nom (ex. FOH \u{2192} sc\u{e8}ne)") prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev)) />
                        <button type="button" class="btn primary" data-testid="share-run-create" disabled=move || ctl.busy.get()
                            on:click=move |_| { open.set(false); ctl.on_create_run.run((rid3.clone(), upto.get_untracked(), name.get_untracked())); }>{tr("Cr\u{e9}er")}</button>
                        <button type="button" class="btn" on:click=move |_| open.set(false)>{tr("Annuler")}</button>
                    </div>
                }.into_any()
            } else {
                view! {
                    <div class="rd-row">
                        <button type="button" class="btn" data-testid="share-run"
                            disabled=move || ctl.busy.get()
                            title=tr("Enregistrer le d\u{e9}but de ce trac\u{e9} comme parcours commun, r\u{e9}utilisable par d'autres c\u{e2}bles")
                            on:click=move |_| open.set(true)>{tr("Partager le d\u{e9}but du trac\u{e9}\u{2026}")}</button>
                    </div>
                }.into_any()
            })
        }}
    }
    .into_any()
}

/// "Supprimer le câble" with an inline confirmation (no browser dialog).
#[component]
pub fn DeleteRoute(route_id: String, ctl: ProjectCtl) -> impl IntoView {
    if !ctl.open.get_untracked() {
        return ().into_any();
    }
    let confirming = RwSignal::new(false);
    let id = route_id.clone();
    let ask = move || {
        if confirming.get() {
            let id = id.clone();
            view! {
                <div class="confirm-inline" role="alertdialog" aria-label=tr("Confirmer la suppression") data-testid="delete-confirm">
                    <span>{format!("{} {route_id} {}", tr("Supprimer le c\u{e2}ble"), tr("du projet ?"))}</span>
                    <button type="button" class="btn danger" data-testid="delete-yes" disabled=move || ctl.busy.get()
                        on:click=move |_| { confirming.set(false); ctl.on_remove_route.run(id.clone()); }>{tr("Confirmer")}</button>
                    <button type="button" class="btn" data-testid="delete-no"
                        on:click=move |_| confirming.set(false)>{tr("Annuler")}</button>
                </div>
            }
            .into_any()
        } else {
            view! {
                <button type="button" class="btn danger" data-testid="delete-route" disabled=move || ctl.busy.get()
                    on:click=move |_| confirming.set(true)>{tr("Supprimer le c\u{e2}ble")}</button>
            }
            .into_any()
        }
    };
    view! { <div class="rd-row">{ask}</div> }.into_any()
}

// --- Slack policies ----------------------------------------------------

fn valid_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let num = |r: std::ops::Range<usize>| s[r].parse::<u32>().ok();
    let digits = s
        .char_indices()
        .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit());
    digits
        && num(5..7).is_some_and(|m| (1..=12).contains(&m))
        && num(8..10).is_some_and(|d| (1..=31).contains(&d))
}

/// Builds the policy to send from the typed form fields, or a French error
/// naming the field. Pure: the conversion to micrometres is exact
/// (`parse_feet_inches`) and the approval is all-or-nothing.
pub fn build_slack_input(
    family: &str,
    percent: &str,
    min: &str,
    max: &str,
    approver: &str,
    date: &str,
) -> Result<SlackPolicyInputDto, String> {
    let percent_bp =
        parse_percent_bp(percent).map_err(|e| format!("{} : {e}", tr("Pourcentage")))?;
    let min_um = parse_feet_inches(min).map_err(|e| format!("{} : {e}", tr("Minimum")))?;
    let max_um = parse_feet_inches(max).map_err(|e| format!("{} : {e}", tr("Maximum")))?;
    if min_um > max_um {
        return Err(tr("Le minimum d\u{e9}passe le maximum.").to_string());
    }
    let (approver, date) = (approver.trim(), date.trim());
    let (approved_by, approved_date) = match (approver.is_empty(), date.is_empty()) {
        (true, true) => (None, None),
        (false, false) if valid_iso_date(date) => {
            (Some(approver.to_string()), Some(date.to_string()))
        }
        (false, false) => {
            return Err(
                tr("Date d'approbation : utilisez AAAA-MM-JJ (ex. 2026-11-20).").to_string(),
            );
        }
        _ => {
            return Err(
                tr("Approbation incompl\u{e8}te : indiquez le nom ET la date, ou laissez les deux vides (en attente d'approbation).")
                    .to_string(),
            );
        }
    };
    let family = family.trim();
    Ok(SlackPolicyInputDto {
        family: (!family.is_empty()).then(|| family.to_string()),
        percent_bp,
        min_um,
        max_um,
        approved_by,
        approved_date,
    })
}

/// A policy is pending until it has an approver and a date.
pub fn slack_pending(p: &SlackPolicyDto) -> bool {
    p.approved_by.is_none() || p.approved_date.is_none()
}

/// Text that parses back to the same micrometres, when one exists
/// (a multiple of 1/16 in); otherwise the rounded-up text, which the form
/// flags as not exact.
fn feet_inches_field(um: i64) -> (String, bool) {
    (format_feet_inches(um), feet_inches_exact(um))
}

/// Settings card "Mou de tirage": the default policy and one per cable
/// family, editable with feet-inches bounds and an approval.
#[component]
pub fn SlackCard(
    ctl: ProjectCtl,
    /// Families of the applied inventory (offered next to "Défaut").
    families: Signal<Vec<String>>,
    units: Signal<UnitMode>,
) -> impl IntoView {
    let family = RwSignal::new(String::new());
    let pct = RwSignal::new(String::new());
    let min = RwSignal::new(String::new());
    let max = RwSignal::new(String::new());
    let approver = RwSignal::new(String::new());
    let date = RwSignal::new(crate::api::today_iso());
    let form_error: RwSignal<Option<String>> = RwSignal::new(None);
    let policy_family_label =
        |f: &Option<String>| f.clone().unwrap_or_else(|| "D\u{e9}faut".into());
    let rows = move || {
        let list = ctl.slack.get();
        if list.is_empty() {
            return view! { <p class="muted small" data-testid="slack-empty">{tr("Aucune r\u{e8}gle de mou : aucun mou n'est ajout\u{e9} aux c\u{e2}bles trac\u{e9}s.")}</p> }.into_any();
        }
        let mode = units.get().compact();
        let body = list
            .into_iter()
            .map(|p| {
                let label = policy_family_label(&p.family);
                let row_key = label.clone();
                let status = if slack_pending(&p) {
                    view! { <span class="chip warn" data-testid="slack-pending" title=tr("Exclue du calcul tant qu'elle n'est pas approuv\u{e9}e")>{tr("en attente d'approbation")}</span> }.into_any()
                } else {
                    let who = format!(
                        "{} \u{b7} {}",
                        p.approved_by.clone().unwrap_or_default(),
                        p.approved_date.clone().unwrap_or_default()
                    );
                    view! { <span class="chip ok" data-testid="slack-approved">{who}</span> }.into_any()
                };
                let edit = p.clone();
                let family_key = p.family.clone();
                let edit_label = format!("{} {label}", tr("Modifier la r\u{e8}gle"));
                let del_label = format!("{} {label}", tr("Supprimer la r\u{e8}gle"));
                view! {
                    <tr data-slack=row_key>
                        <td>{label}</td>
                        <td class="mono num">{format_percent_bp(p.percent_bp)}</td>
                        <td class="mono num">{format_length(p.min_um, mode)}</td>
                        <td class="mono num">{format_length(p.max_um, mode)}</td>
                        <td>{status}</td>
                        <td class="mono num" data-col="revision">{p.revision}</td>
                        <td class="row-actions">
                            <button type="button" class="btn" aria-label=edit_label
                                on:click=move |_| {
                                    family.set(edit.family.clone().unwrap_or_default());
                                    pct.set(format_percent_bp(edit.percent_bp).trim_end_matches(" %").to_string());
                                    let (min_text, min_exact) = feet_inches_field(edit.min_um);
                                    let (max_text, max_exact) = feet_inches_field(edit.max_um);
                                    min.set(min_text);
                                    max.set(max_text);
                                    approver.set(edit.approved_by.clone().unwrap_or_default());
                                    date.set(edit.approved_date.clone().unwrap_or_else(crate::api::today_iso));
                                    form_error.set((!(min_exact && max_exact)).then(|| {
                                        tr("Le minimum ou le maximum enregistr\u{e9} n'est pas un multiple de 1/16 po : le champ montre la valeur arrondie au-dessus. V\u{e9}rifiez avant d'enregistrer.").to_string()
                                    }));
                                }>{tr("Modifier")}</button>
                            <button type="button" class="btn danger" aria-label=del_label
                                disabled=move || ctl.busy.get()
                                on:click=move |_| ctl.on_remove_slack.run(family_key.clone())>{tr("Supprimer")}</button>
                        </td>
                    </tr>
                }
            })
            .collect_view();
        view! {
            <div class="table-page">
                <table class="table" data-testid="slack-table">
                    <thead><tr>
                        <th>{tr("Famille")}</th><th class="num">{tr("Mou")}</th><th class="num">{tr("Minimum")}</th>
                        <th class="num">{tr("Maximum")}</th><th>{tr("Approbation")}</th><th class="num">{tr("R\u{e9}v.")}</th><th></th>
                    </tr></thead>
                    <tbody>{body}</tbody>
                </table>
            </div>
        }
        .into_any()
    };
    let revision = move || {
        ctl.slack
            .with(|l| l.iter().map(|p| p.revision).max())
            .map(|r| format!("{} : {r}", tr("R\u{e9}vision des r\u{e8}gles")))
    };
    let options = move || {
        let mut names = families.get();
        let current = family.get();
        if !current.is_empty() && !names.contains(&current) {
            names.push(current);
        }
        let mut out = vec![view! { <option value="">{tr("D\u{e9}faut")}</option> }.into_any()];
        out.extend(names.into_iter().map(|n| {
            let v = n.clone();
            view! { <option value=v>{n}</option> }.into_any()
        }));
        out
    };
    let um_hint = move |s: RwSignal<String>| {
        move || match s.with(|t| t.trim().is_empty()) {
            true => String::new(),
            false => match parse_feet_inches(&s.get()) {
                Ok(um) => format!("= {}", format_um(um)),
                Err(_) => String::new(),
            },
        }
    };
    let save = move |_| match build_slack_input(
        &family.get_untracked(),
        &pct.get_untracked(),
        &min.get_untracked(),
        &max.get_untracked(),
        &approver.get_untracked(),
        &date.get_untracked(),
    ) {
        Ok(input) => {
            form_error.set(None);
            ctl.slack_error.set(None);
            ctl.on_set_slack.run(input);
        }
        Err(e) => form_error.set(Some(e)),
    };
    let form = move || {
        if !ctl.open.get() {
            return view! { <p class="muted small" data-testid="slack-no-project">{tr("Ouvrez un projet pour r\u{e9}gler le mou : les r\u{e8}gles sont enregistr\u{e9}es dans le projet.")}</p> }.into_any();
        }
        view! {
            <form class="slack-form" aria-label=tr("R\u{e8}gle de mou") data-testid="slack-form"
                on:submit=move |ev| { ev.prevent_default(); save(()); }>
                <label>
                    <span class="rd-label">{tr("Famille")}</span>
                    <select data-testid="slack-family" prop:value=move || family.get()
                        on:change=move |ev| family.set(event_target_value(&ev))>{options}</select>
                </label>
                <label>
                    <span class="rd-label">{tr("Mou (%)")}</span>
                    <input class="field mono" type="text" inputmode="decimal" data-testid="slack-pct"
                        placeholder=tr("10 ou 10,5") prop:value=move || pct.get()
                        on:input=move |ev| pct.set(event_target_value(&ev)) />
                </label>
                <label>
                    <span class="rd-label">{tr("Minimum (pieds-pouces)")}</span>
                    <input class="field mono" type="text" data-testid="slack-min"
                        placeholder="3' 6\"" prop:value=move || min.get()
                        on:input=move |ev| min.set(event_target_value(&ev)) />
                    <span class="muted small mono" data-testid="slack-min-um">{um_hint(min)}</span>
                </label>
                <label>
                    <span class="rd-label">{tr("Maximum (pieds-pouces)")}</span>
                    <input class="field mono" type="text" data-testid="slack-max"
                        placeholder="10'" prop:value=move || max.get()
                        on:input=move |ev| max.set(event_target_value(&ev)) />
                    <span class="muted small mono" data-testid="slack-max-um">{um_hint(max)}</span>
                </label>
                <label>
                    <span class="rd-label">{tr("Approuv\u{e9} par")}</span>
                    <input class="field" type="text" data-testid="slack-approver"
                        placeholder=tr("Nom (vide : en attente)") prop:value=move || approver.get()
                        on:input=move |ev| approver.set(event_target_value(&ev)) />
                </label>
                <label>
                    <span class="rd-label">{tr("Date d'approbation")}</span>
                    <input class="field mono" type="text" data-testid="slack-date" placeholder=tr("AAAA-MM-JJ")
                        prop:value=move || date.get()
                        on:input=move |ev| date.set(event_target_value(&ev)) />
                </label>
                <div class="slack-actions">
                    <button type="submit" class="btn" data-testid="slack-save" disabled=move || ctl.busy.get()>{tr("Enregistrer la r\u{e8}gle")}</button>
                </div>
            </form>
        }
        .into_any()
    };
    view! {
        <section class="card" aria-label=tr("Mou de tirage") data-testid="slack-card">
            <h3>{tr("Mou de tirage")}</h3>
            <p class="muted small">{tr("Mou en % du parcours mesur\u{e9}, arrondi au-dessus, born\u{e9} entre un minimum et un maximum. Une r\u{e8}gle par famille de c\u{e2}ble, plus la r\u{e8}gle par d\u{e9}faut. Une r\u{e8}gle sans approbation est exclue du calcul.")}</p>
            {move || revision().map(|r| view! { <p class="small mono" data-testid="slack-revision">{r}</p> })}
            {rows}
            {form}
            {move || form_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="slack-form-error">{e}</p> })}
            {move || ctl.slack_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="slack-error">{e}</p> })}
        </section>
    }
}

// --- Export ------------------------------------------------------------

/// `12 345 octets` with thin-space groups (display only).
pub fn format_size(bytes: u64) -> String {
    let digits = bytes.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('\u{2009}');
        }
        out.push(c);
    }
    format!("{out} octets")
}

/// "N câbles, M non résolus".
pub fn export_counts(r: &ExportResultDto) -> String {
    let plural = |n: u32, one: &str, many: &str| {
        if n == 1 {
            one.to_string()
        } else {
            many.to_string()
        }
    };
    format!(
        "{} {}, {} {}",
        r.route_count,
        plural(r.route_count, tr("c\u{e2}ble"), tr("c\u{e2}bles")),
        r.unresolved_count,
        plural(
            r.unresolved_count,
            tr("non r\u{e9}solu"),
            tr("non r\u{e9}solus")
        ),
    )
}

/// Three buttons (CSV, Excel, PDF) and the last written file. Disabled, with
/// the reason, when no project or no drawing is open.
#[component]
pub fn ExportBody(ctl: ProjectCtl) -> impl IntoView {
    // Before exporting (spec §12, §14): the project's validation. Warnings
    // never block; errors need an explicit go-ahead, and the file stays a
    // draft.
    let errors = move || ctl.validation.with(|v| crate::validation_ui::counts(v).0);
    let warnings = move || {
        ctl.validation
            .with(|v| crate::validation_ui::open_counts(v).1)
    };
    let warnings_text = move || {
        ctl.validation
            .with(|v| crate::validation_ui::warnings_text(v))
    };
    let accepted = RwSignal::new(false);
    let disabled =
        move || !ctl.export_ready.get() || ctl.busy.get() || (errors() > 0 && !accepted.get());
    let button = move |format: &'static str, text: &'static str, id: &'static str| {
        view! {
            <button type="button" class="btn" data-testid=id disabled=disabled
                on:click=move |_| ctl.on_export.run(format)>{text}</button>
        }
    };
    let why = move || {
        if ctl.export_ready.get() {
            None
        } else if ctl.open.get() {
            Some(tr(
                "Importez un dessin dans le projet pour exporter le takeoff.",
            ))
        } else {
            Some(tr(
                "Ouvrez un projet et importez un dessin pour exporter le takeoff.",
            ))
        }
    };
    let result = move || {
        ctl.export_result.get().map(|r| match r {
            Ok(r) => {
                let warn = (r.unresolved_count > 0).then(|| {
                    view! {
                        <p class="warn-note" role="status" data-testid="export-unresolved-warning">
                            {tr("Attention : les c\u{e2}bles non r\u{e9}solus sont export\u{e9}s avec des longueurs vides.")}
                        </p>
                    }
                });
                view! {
                    <div class="export-result" data-testid="export-result">
                        <p class="chip ok">{tr("Export \u{e9}crit")}</p>
                        <p class="mono small" data-testid="export-path">{r.path.clone()}</p>
                        <p class="small" data-testid="export-size">{format_size(r.size_bytes)}</p>
                        <p class="small" data-testid="export-counts">{export_counts(&r)}</p>
                        {warn}
                    </div>
                }
                .into_any()
            }
            Err(e) => view! { <p role="alert" class="blockers" data-testid="export-error">{e}</p> }.into_any(),
        })
    };
    view! {
        <div class="export-body" data-testid="export-body">
            <div class="plan-bar">
                {button("csv", "CSV", "export-csv")}
                {button("xlsx", "Excel", "export-xlsx")}
                {button("pdf", "PDF", "export-pdf")}
                {button("json", "JSON", "export-json")}
                {button("svg", tr("Plan (SVG)"), "export-svg")}
                {button("png", tr("Plan (PNG)"), "export-png")}
            </div>
            {move || why().map(|w| view! { <p class="muted small" data-testid="export-why">{w}</p> })}
            {move || ctl.export_ready.get().then(|| {
                let (e, w) = (errors(), warnings());
                let line = format!("{} : {e} {} \u{b7} {}", tr("Validation avant export"), tr("erreur(s)"), warnings_text());
                if e == 0 {
                    let note = if w == 0 { "" } else { tr(" Les avertissements ne bloquent pas l'export.") };
                    return view! {
                        <p class=if w == 0 { "chip ok" } else { "chip warn" } data-testid="export-validation">{format!("{line}.{note}")}</p>
                    }.into_any();
                }
                let first: Vec<String> = ctl.validation.with(|v| {
                    v.iter()
                        .filter(|i| i.severity == cablepath_app_dto::SeverityDto::Error)
                        .take(5)
                        .map(|i| i.message.clone())
                        .collect()
                });
                view! {
                    <div class="blockers" role="alert" data-testid="export-validation">
                        <p><strong>{line}</strong></p>
                        <ul>{first.into_iter().map(|m| view! { <li>{m}</li> }).collect_view()}</ul>
                        <label class="small">
                            <input type="checkbox" data-testid="export-accept-errors"
                                prop:checked=move || accepted.get()
                                on:change=move |ev| accepted.set(event_target_checked(&ev)) />
                            {format!(" {} {e} {} : {}", tr("Exporter malgr\u{e9}"), tr("erreur(s)"), tr("le fichier reste un brouillon, les c\u{e2}bles en erreur gardent une longueur vide."))}
                        </label>
                    </div>
                }.into_any()
            })}
            {result}
        </div>
    }
}

/// Report card (Rapports section).
#[component]
pub fn ExportCard(ctl: ProjectCtl) -> impl IntoView {
    view! {
        <section class="card" aria-label=tr("Exporter le takeoff") data-testid="export-card">
            <h3>{tr("Exporter le takeoff")}</h3>
            <Help text=tr("Le fichier est \u{e9}crit dans le dossier du projet, hors ligne. Les longueurs viennent du moteur : un c\u{e2}ble non r\u{e9}solu garde une longueur vide.") />
            <ExportBody ctl=ctl />
        </section>
        <section class="card" aria-label=tr("\u{c9}tiquettes de c\u{e2}ble (PDF)")>
            <h3>{tr("\u{c9}tiquettes de c\u{e2}ble (PDF)")}</h3>
            <Help text=tr("Une \u{e9}tiquette par c\u{e2}ble : c\u{e2}ble, de \u{2192} \u{e0}, longueur et type. Un c\u{e2}ble non r\u{e9}solu porte un ? au lieu d'une longueur.") />
            <p class="muted small">{tr("Les dimensions de la planche ne sont pas encore v\u{e9}rifi\u{e9}es sur papier : imprimez une page d'essai.")}</p>
            <crate::label_ui::LabelSheetForm opts=ctl.label_opts count=ctl.label_count />
            <div class="plan-bar">
                <button type="button" class="btn" data-testid="export-labels"
                    disabled=move || ctl.busy.get() || !ctl.export_ready.get()
                    on:click=move |_| ctl.on_export_labels.run(())>{tr("Exporter les \u{e9}tiquettes (PDF)")}</button>
            </div>
            {move || ctl.labels_export.get().map(|r| match r {
                Ok(r) => view! {
                    <div class="export-result" data-testid="labels-export-result">
                        <p class="chip ok">{format!("{} : {} {}", tr("\u{c9}tiquettes \u{e9}crites"), r.route_count, tr("c\u{e2}ble(s)"))}</p>
                        <p class="mono small">{r.path}</p>
                    </div>
                }.into_any(),
                Err(e) => view! { <p class="chip err" data-testid="labels-export-error">{e}</p> }.into_any(),
            })}
        </section>
        <crate::label_template_ui::LabelTemplateCard shared_busy=ctl.busy />
        <section class="card" aria-label=tr("Plan annot\u{e9} (DXF)")>
            <h3>{tr("Plan annot\u{e9} (DXF)")}</h3>
            <Help text=tr("Une copie du dessin import\u{e9} avec chaque c\u{e2}ble trac\u{e9} sur le calque STAGEBAY-ROUTES (parcours, num\u{e9}ro, type, longueur). L'original n'est jamais modifi\u{e9}.") />
            <div class="plan-bar">
                <button type="button" class="btn" data-testid="export-dxf"
                    disabled=move || ctl.busy.get() || !ctl.export_ready.get()
                    on:click=move |_| ctl.on_export_annot.run(())>{tr("Exporter le plan annot\u{e9} (DXF)")}</button>
            </div>
            {move || ctl.annot_export.get().map(|r| match r {
                Ok(r) => view! {
                    <div class="export-result" data-testid="annot-export-result">
                        <p class="chip ok">{format!("{} : {} {}", tr("Plan annot\u{e9} \u{e9}crit"), r.route_count, tr("c\u{e2}ble(s)"))}</p>
                        <p class="mono small">{r.path}</p>
                    </div>
                }.into_any(),
                Err(e) => view! { <p role="alert" class="blockers" data-testid="annot-export-error">{e}</p> }.into_any(),
            })}
        </section>
    }
}

/// Compact export block under the takeoff table (replaces the concept card
/// of the build without a project backend).
#[component]
pub fn ExportAside(ctl: ProjectCtl) -> impl IntoView {
    view! {
        <aside class="export-card" aria-label=tr("Exporter") data-testid="export-aside">
            <div class="ex-inner">
                <h2>{icons::download()}{tr("Exporter")}</h2>
                <ExportBody ctl=ctl />
            </div>
        </aside>
    }
}

// --- Pull sheet (staged import) ---------------------------------------

/// "Tracer ce câble" for a pull sheet line that is not traced yet.
#[component]
pub fn TracePlanned(route_id: String, ctl: ProjectCtl) -> impl IntoView {
    let id = route_id.clone();
    view! {
        <div class="warn-note" data-testid="rd-untraced">
            <p class="warn-title">{icons::alert_triangle()}{tr("Non trac\u{e9} : aucune longueur")}</p>
            <p class="small">{tr("Ce c\u{e2}ble vient de la feuille de tirage. Il n'a pas de parcours : tracez-le sur le plan pour obtenir une longueur.")}</p>
            <button type="button" class="btn primary" data-testid="trace-planned"
                disabled=move || ctl.busy.get() || !ctl.export_ready.get()
                title=move || if ctl.export_ready.get() { tr("Tracer ce c\u{e2}ble sur le plan") } else { tr("Importez d'abord un dessin") }
                on:click=move |_| ctl.on_trace_planned.run(id.clone())>
                {icons::route()}{format!("{} ({route_id})", tr("Tracer ce c\u{e2}ble"))}
            </button>
        </div>
    }
}

fn id_chips(ids: Vec<String>, class: &'static str) -> impl IntoView {
    ids.into_iter()
        .map(|i| view! { <span class=format!("chip mini mono {class}")>{i}</span> })
        .collect_view()
}

/// Column letters of a 0-based column, as in the spreadsheet (A, B... AA).
fn column_letters(mut c: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push((b'A' + (c % 26) as u8) as char);
        if c < 26 {
            break;
        }
        c = c / 26 - 1;
    }
    out.iter().rev().collect()
}

/// Fields of a pull sheet mapping, in display order (required first).
const SHEET_FIELDS: [&str; 11] = [
    fr!("C\u{e2}ble"),
    fr!("De"),
    fr!("\u{c0}"),
    fr!("Type de c\u{e2}ble"),
    fr!("Longueur (preuve)"),
    fr!("Notes"),
    fr!("Description"),
    fr!("Quantit\u{e9}"),
    fr!("\u{c9}v\u{e9}nement"),
    fr!("Salle"),
    fr!("Syst\u{e8}me"),
];

fn mapping_cols(m: &ColumnMappingDto) -> [Option<u32>; 11] {
    [
        Some(m.cable_id),
        Some(m.from),
        Some(m.to),
        m.cable_type,
        m.length,
        m.notes,
        m.description,
        m.quantity,
        m.event,
        m.room,
        m.system,
    ]
}

/// The mapping the selects give, when the three required fields are set.
fn cols_mapping(c: &[Option<u32>; 11]) -> Option<ColumnMappingDto> {
    Some(ColumnMappingDto {
        cable_id: c[0]?,
        from: c[1]?,
        to: c[2]?,
        cable_type: c[3],
        length: c[4],
        notes: c[5],
        description: c[6],
        quantity: c[7],
        event: c[8],
        room: c[9],
        system: c[10],
    })
}

/// The staged pull sheet: source, header line, column mapping (editable:
/// one select per field, with a sample value), issues, added / changed /
/// removed ids and the traced cables kept although they are not on the
/// sheet. Nothing is guessed silently: columns the names do not give are
/// mapped by hand, and an automatic match with another candidate column is
/// confirmed before "Appliquer".
#[component]
pub fn PullSheetReview(
    preview: PullSheetPreviewDto,
    busy: Signal<bool>,
    on_apply: Callback<()>,
    on_cancel: Callback<()>,
    /// Read the same file again: another worksheet, header line or mapping.
    #[prop(optional)]
    on_read: Option<Callback<SheetReadDto>>,
) -> impl IntoView {
    let missing = !preview.missing.is_empty();
    let rows_word = if missing {
        tr("colonnes \u{e0} choisir").to_string()
    } else {
        format!("{} {}", preview.row_count, tr("ligne(s)"))
    };
    let source = match &preview.sheet {
        Some(s) => format!(
            " \u{b7} {} \u{b7} {} \u{ab} {s} \u{bb} \u{b7} {rows_word}",
            preview.encoding,
            tr("feuille")
        ),
        // A PDF has no delimiter: its format alone ("PDF (texte)").
        None if preview.delimiter.is_empty() => {
            format!(" \u{b7} {} \u{b7} {rows_word}", preview.encoding)
        }
        None => format!(
            " \u{b7} {} {} \u{b7} {} {} \u{b7} {rows_word}",
            tr("encodage"),
            preview.encoding,
            tr("s\u{e9}parateur"),
            preview.delimiter
        ),
    };
    let read = move |r: SheetReadDto| {
        if let Some(cb) = on_read {
            cb.run(r);
        }
    };
    let worksheets = (preview.sheets.len() > 1).then(|| {
        let current = preview.sheet.clone().unwrap_or_default();
        let options = preview
            .sheets
            .iter()
            .map(|s| view! { <option value=s.clone() selected=*s == current>{s.clone()}</option> })
            .collect_view();
        view! {
            <label class="plan-bar small" data-testid="sheet-worksheets">
                <span>{tr("Feuille de calcul")}</span>
                <select class="field" data-testid="sheet-worksheet" aria-label=tr("Feuille de calcul \u{e0} lire")
                    disabled=move || busy.get()
                    on:change=move |ev| read(SheetReadDto {
                        sheet: Some(event_target_value(&ev)),
                        ..Default::default()
                    })>
                    {options}
                </select>
            </label>
        }
        .into_any()
    });
    // Header line: any of the first lines; the columns are then found again
    // from that line's names.
    let header_line = preview.header_line;
    let sheet_name = preview.sheet.clone();
    let above = preview.head.iter().filter(|l| l.line < header_line).count();
    let header_pick = (!preview.head.is_empty()).then(|| {
        let options = preview
            .head
            .iter()
            .map(|l| {
                let cells: Vec<&str> = l
                    .cells
                    .iter()
                    .map(String::as_str)
                    .filter(|c| !c.is_empty())
                    .take(4)
                    .collect();
                let label = format!("{} {} \u{b7} {}", tr("ligne"), l.line, cells.join(" | "));
                view! { <option value=l.line.to_string() selected=l.line == header_line>{label}</option> }
            })
            .collect_view();
        let sheet = sheet_name.clone();
        let skipped = (above > 0).then(|| {
            view! { <span class="muted" data-testid="sheet-skipped">{format!("{above} {}", tr("ligne(s) au-dessus ignor\u{e9}e(s)"))}</span> }
        });
        view! {
            <label class="plan-bar small" data-testid="sheet-header">
                <span>{tr("Ligne d'en-t\u{ea}te")}</span>
                <select class="field sheet-pick" data-testid="sheet-header-line" aria-label=tr("Ligne d'en-t\u{ea}te")
                    disabled=move || busy.get()
                    on:change=move |ev| {
                        if let Ok(n) = event_target_value(&ev).parse::<u32>() {
                            read(SheetReadDto {
                                sheet: sheet.clone(),
                                header_line: Some(n),
                                ..Default::default()
                            });
                        }
                    }>
                    {options}
                </select>
                {skipped}
            </label>
        }
        .into_any()
    });
    // Editable mapping: local until "Relire avec ces colonnes".
    let initial = if missing {
        [None; 11]
    } else {
        mapping_cols(&preview.mapping)
    };
    let cols = RwSignal::new(initial);
    let dirty = Signal::derive(move || cols.with(|c| *c != initial));
    let sample_line = preview
        .head
        .iter()
        .find(|l| l.line > header_line)
        .map(|l| l.cells.clone())
        .unwrap_or_default();
    let headers = preview.headers.clone();
    let rows = SHEET_FIELDS
        .iter()
        .enumerate()
        .map(|(k, name)| {
            let required = k < 3;
            let options = headers
                .iter()
                .enumerate()
                .map(|(i, h)| {
                    let h = if h.is_empty() { tr("(sans en-t\u{ea}te)") } else { h.as_str() };
                    let label = format!("{} {} ({}) \u{b7} {h}", tr("colonne"), i + 1, column_letters(i));
                    view! { <option value=i.to_string() selected=initial[k] == Some(i as u32)>{label}</option> }
                })
                .collect_view();
            let none = if required { tr("\u{2014} \u{e0} choisir \u{2014}") } else { tr("\u{2014} non mapp\u{e9} \u{2014}") };
            let sample = sample_line.clone();
            let value = move || {
                cols.with(|c| c[k])
                    .and_then(|i| sample.get(i as usize).cloned())
                    .filter(|v| !v.is_empty())
                    .unwrap_or_else(|| "\u{2014}".into())
            };
            let unset = move || required && cols.with(|c| c[k].is_none());
            view! {
                <tr class:sheet-unset=unset>
                    <td>{tr(name)}{required.then_some(" *")}</td>
                    <td>
                        <select class="field sheet-pick" data-testid="sheet-col" data-field=k.to_string()
                            aria-label=format!("{} {}", tr("Colonne pour"), tr(name))
                            disabled=move || busy.get()
                            on:change=move |ev| {
                                let v = event_target_value(&ev).parse::<u32>().ok();
                                cols.update(|c| c[k] = v);
                            }>
                            <option value="" selected=initial[k].is_none()>{none}</option>
                            {options}
                        </select>
                    </td>
                    <td class="mono muted">{value}</td>
                </tr>
            }
        })
        .collect_view();
    let needs_confirm = preview.auto_mapped && !preview.ambiguous.is_empty();
    let sheet = preview.sheet.clone();
    let remap = move |_| {
        if let Some(m) = cols.with_untracked(cols_mapping) {
            read(SheetReadDto {
                sheet: sheet.clone(),
                header_line: (header_line > 0).then_some(header_line),
                mapping: Some(m),
                ..Default::default()
            });
        }
    };
    let can_remap = move || {
        !busy.get()
            && cols.with(|c| cols_mapping(c).is_some())
            && (dirty.get() || missing || needs_confirm)
    };
    let remap_label = if needs_confirm && !missing {
        tr("Confirmer ces colonnes")
    } else {
        tr("Relire avec ces colonnes")
    };
    let auto = if missing {
        view! { <span class="chip warn mini" data-testid="sheet-auto">{tr("colonnes non reconnues : choisissez-les ci-dessous")}</span> }.into_any()
    } else if needs_confirm {
        view! { <span class="chip warn mini" data-testid="sheet-auto">{tr("colonnes reconnues automatiquement, \u{e0} confirmer")}</span> }.into_any()
    } else if preview.reused {
        view! { <span class="chip ok mini" data-testid="sheet-auto">{tr("colonnes de la feuille appliqu\u{e9}e")}</span> }.into_any()
    } else if preview.auto_mapped {
        view! { <span class="chip ok mini" data-testid="sheet-auto">{tr("colonnes reconnues automatiquement")}</span> }.into_any()
    } else {
        view! { <span class="chip ok mini" data-testid="sheet-auto">{tr("colonnes choisies \u{e0} la main")}</span> }.into_any()
    };
    // The last applied sheet's reading: reused (same header names) or not.
    let redetect_sheet = preview.sheet.clone();
    let reading = preview.reading_note.clone().map(|n| {
        let reused = preview.reused;
        let class = if reused {
            "chip ok mini"
        } else {
            "chip warn mini"
        };
        let again = reused.then(|| {
            let sheet = redetect_sheet.clone();
            view! {
                <button type="button" class="btn small" data-testid="sheet-redetect"
                    disabled=move || busy.get()
                    on:click=move |_| read(SheetReadDto {
                        sheet: sheet.clone(),
                        ignore_saved: true,
                        ..Default::default()
                    })>{tr("D\u{e9}tecter \u{e0} nouveau")}</button>
            }
        });
        view! {
            <div class="plan-bar small" data-testid="sheet-reading">
                <span class=class>{n}</span>
                {again}
            </div>
        }
    });
    let note = |title: String, items: Vec<String>, id: &'static str| {
        (!items.is_empty()).then(|| {
            let items = items
                .into_iter()
                .map(|m| view! { <li>{m}</li> })
                .collect_view();
            view! {
                <div class="warn-note" role="status" data-testid=id>
                    <p class="warn-title">{icons::alert_triangle()}{title}</p>
                    <ul>{items}</ul>
                </div>
            }
        })
    };
    let missing_note = note(
        format!(
            "{} {header_line} : {}",
            tr("En-t\u{ea}te ligne"),
            tr("colonnes introuvables")
        ),
        preview.missing.clone(),
        "sheet-missing",
    );
    let ambiguous_note = note(
        tr("Plusieurs colonnes possibles : v\u{e9}rifiez puis confirmez").to_string(),
        preview.ambiguous.clone(),
        "sheet-ambiguous",
    );
    let edits_note = note(
        tr("Modifications \u{e0} la main conserv\u{e9}es, la feuille change sous elles")
            .to_string(),
        preview.edits_affected.clone(),
        "sheet-edits-affected",
    );
    let issues = (!preview.issues.is_empty()).then(|| {
        let n = preview.issues.len();
        let items = preview
            .issues
            .iter()
            .map(|i| view! { <li><span class="mono">{format!("{} {}", tr("ligne"), i.row)}</span>" : "{i.message.clone()}</li> })
            .collect_view();
        view! {
            <div class="warn-note" role="status" data-testid="sheet-issues">
                <p class="warn-title">{icons::alert_triangle()}{format!("{n} {}", tr("probl\u{e8}me(s) dans la feuille"))}</p>
                <ul>{items}</ul>
            </div>
        }
    });
    let list = |label: &'static str, ids: Vec<String>, class: &'static str, id: &'static str| {
        (!ids.is_empty()).then(|| {
            view! {
                <div data-testid=id>
                    <p class="small">{format!("{label} ({})", ids.len())}</p>
                    <p class="inv-lengths">{id_chips(ids, class)}</p>
                </div>
            }
        })
    };
    let added = list(
        tr("Ajout\u{e9}s"),
        preview.added.clone(),
        "ok",
        "sheet-added",
    );
    let changed = list(
        tr("Modifi\u{e9}s"),
        preview.changed.clone(),
        "warn",
        "sheet-changed",
    );
    let removed = list(
        tr("Retir\u{e9}s de la feuille"),
        preview.removed.clone(),
        "bad",
        "sheet-removed",
    );
    let kept = list(
        tr("Trac\u{e9}s absents de la feuille : conserv\u{e9}s"),
        preview.traced_not_in_sheet.clone(),
        "ok",
        "sheet-kept",
    );
    let traced_changed = list(
        tr(
            "D\u{e9}j\u{e0} trac\u{e9}s : parcours, type et notes conserv\u{e9}s, seules les valeurs de la feuille changent",
        ),
        preview.traced_changed.clone(),
        "warn",
        "sheet-traced-changed",
    );
    let unchanged = (preview.unchanged && !missing).then(|| {
        view! { <p class="chip ok" data-testid="sheet-unchanged">{tr("Identique \u{e0} la feuille appliqu\u{e9}e : aucun changement")}</p> }
    });
    let blocked = move || busy.get() || missing || needs_confirm || dirty.get();
    let why_blocked = move || {
        if missing {
            Some(tr(
                "Choisissez les colonnes requises (*), puis relisez la feuille.",
            ))
        } else if dirty.get() {
            Some(tr(
                "Colonnes modifi\u{e9}es : relisez la feuille avant d'appliquer.",
            ))
        } else if needs_confirm {
            Some(tr("Confirmez les colonnes avant d'appliquer."))
        } else {
            None
        }
    };
    view! {
        <div class="inv-review" data-testid="sheet-review">
            <p class="small">
                <span class="mono" data-testid="sheet-revision">{preview.revision.clone()}</span>
                {source}
            </p>
            {worksheets}
            {header_pick}
            {reading}
            {auto}
            {unchanged}
            {missing_note}
            {ambiguous_note}
            <div class="table-page">
                <table class="table" data-testid="sheet-mapping">
                    <thead><tr><th>{tr("Champ")}</th><th>{tr("Colonne")}</th><th>{tr("Valeur (1re ligne)")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            <div class="plan-bar">
                <button type="button" class="btn" data-testid="sheet-remap"
                    disabled=move || !can_remap() on:click=remap>{remap_label}</button>
            </div>
            {issues}
            {added}{changed}{removed}{traced_changed}{kept}
            {edits_note}
            <p class="muted small" data-testid="sheet-blocked">{why_blocked}</p>
            <div class="plan-bar">
                <button type="button" class="btn primary" data-testid="sheet-apply"
                    disabled=blocked on:click=move |_| on_apply.run(())>{tr("Appliquer")}</button>
                <button type="button" class="btn" data-testid="sheet-cancel"
                    on:click=move |_| on_cancel.run(())>{tr("Annuler")}</button>
            </div>
        </div>
    }
}

/// Settings card "Feuille de tirage": path, preview, then apply or cancel.
/// Lines of the sheet enter the cable list untraced, without a length.
#[component]
pub fn PullSheetCard(ctl: ProjectCtl) -> impl IntoView {
    let status = move || {
        if ctl.sheet_applied.get() {
            view! {
                <span class="chip ok" data-testid="sheet-applied">
                    {format!("{} \u{b7} {} {} \u{b7} {} {}", tr("Feuille appliqu\u{e9}e"), ctl.planned_count.get(), tr("c\u{e2}ble(s) pr\u{e9}vus"), ctl.untraced_count.get(), tr("non trac\u{e9}(s)"))}
                </span>
            }
            .into_any()
        } else {
            view! { <span class="chip concept" data-testid="sheet-none">{tr("Aucune feuille de tirage appliqu\u{e9}e")}</span> }.into_any()
        }
    };
    let body = move || {
        if !ctl.open.get() {
            return view! { <p class="muted small" data-testid="sheet-no-project">{tr("Ouvrez un projet pour importer une feuille de tirage.")}</p> }.into_any();
        }
        view! {
            <div class="plan-bar">
                <input class="field inv-path" type="text" data-testid="sheet-path"
                    placeholder=tr("Chemin absolu du fichier .csv, .xlsx, .xls, .ods ou .pdf") aria-label=tr("Chemin de la feuille de tirage")
                    prop:value=move || ctl.sheet_path.get()
                    on:input=move |ev| ctl.sheet_path.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="sheet-preview"
                    disabled=move || ctl.busy.get() || ctl.sheet_path.with(|p| p.trim().is_empty())
                    on:click=move |_| ctl.on_sheet_preview.run(ctl.sheet_path.get_untracked())>{tr("Pr\u{e9}visualiser")}</button>
            </div>
        }
        .into_any()
    };
    let review = move || {
        ctl.sheet_preview.get().map(|p| {
            view! { <PullSheetReview preview=p busy=Signal::from(ctl.busy) on_apply=ctl.on_sheet_apply on_cancel=ctl.on_sheet_cancel on_read=ctl.on_sheet_read /> }
        })
    };
    view! {
        <section class="card" aria-label=tr("Feuille de tirage") data-testid="pullsheet-card">
            <h3>{tr("Feuille de tirage")}</h3>
            <p class="muted small">{tr("Le fichier est lu en local, hors ligne ; pr\u{e9}visualiser ne le copie pas. Chaque ligne appliqu\u{e9}e devient un c\u{e2}ble non trac\u{e9}, sans longueur : la longueur de la feuille n'est qu'une preuve affich\u{e9}e, jamais utilis\u{e9}e dans un calcul. Les c\u{e2}bles d\u{e9}j\u{e0} trac\u{e9}s sont conserv\u{e9}s.")}</p>
            <div class="plan-bar">{status}</div>
            {body}
            {move || ctl.sheet_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="sheet-error">{e}</p> })}
            {review}
        </section>
    }
}

// --- Measurement settings (ADR-0004) -------------------------------------

/// Unit codes offered for a drawing unit or a bare number, with labels.
pub const UNIT_CHOICES: [(&str, &str); 8] = [
    ("in", fr!("pouce (in)")),
    ("ft", fr!("pied (ft)")),
    ("yd", fr!("verge (yd)")),
    ("mm", fr!("millim\u{e8}tre (mm)")),
    ("cm", fr!("centim\u{e8}tre (cm)")),
    ("dm", fr!("d\u{e9}cim\u{e8}tre (dm)")),
    ("m", fr!("m\u{e8}tre (m)")),
    ("km", fr!("kilom\u{e8}tre (km)")),
];

const IMPERIAL_STYLES: [(&str, &str); 6] = [
    (
        "ft_in_fraction",
        fr!("pieds + pouces fractionnaires (80' 8 1/2\")"),
    ),
    (
        "ft_in_decimal",
        fr!("pieds + pouces d\u{e9}cimaux (80' 8.5\")"),
    ),
    ("ft_decimal", fr!("pieds d\u{e9}cimaux (80.71')")),
    ("in_decimal", fr!("pouces d\u{e9}cimaux (968.50\")")),
    ("in_fraction", fr!("pouces fractionnaires (968 1/2\")")),
    ("yd", fr!("verges (26.90 yd)")),
];

const METRIC_STYLES: [(&str, &str); 4] = [
    ("m", fr!("m\u{e8}tres (24.600 m)")),
    ("mm", fr!("millim\u{e8}tres (24600 mm)")),
    ("cm", fr!("centim\u{e8}tres (2460.0 cm)")),
    ("km", fr!("kilom\u{e8}tres (0.025 km)")),
];

const ROUNDINGS: [(&str, &str); 3] = [
    ("up", fr!("sup\u{e9}rieur (jamais plus court)")),
    ("nearest", fr!("au plus proche")),
    ("down", fr!("inf\u{e9}rieur")),
];

/// The same length in the draft settings, through the shared formatter
/// (spec 7A example: 24.6 m). Display only.
pub fn measurement_preview(d: &MeasurementSettingsDto) -> Result<String, String> {
    use cablepath_app_dto::units::measure::MeasurementSettings;
    let s = MeasurementSettings::try_from(d)?;
    let f = s.format(24_600_000);
    Ok(format!("24.6 m \u{2192} {}", f.marked()))
}

fn options(
    choices: &'static [(&'static str, &'static str)],
    selected: String,
) -> impl IntoView + use<> {
    choices
        .iter()
        .map(|(code, label)| {
            let sel = *code == selected;
            view! { <option value=*code selected=sel>{*label}</option> }
        })
        .collect_view()
}

/// Project measurement settings: system, display format per system,
/// precision, rounding, and the unit of a bare number. Saved with the
/// project; never changes a stored length.
#[component]
pub fn MeasurementCard(ctl: ProjectCtl) -> impl IntoView {
    // Unsaved edits; `None` shows the saved settings (so a reopened or
    // reloaded project is always reflected without an effect).
    let edits: RwSignal<Option<MeasurementSettingsDto>> = RwSignal::new(None);
    let current = move || edits.get().unwrap_or_else(|| ctl.measurement.get());
    let edit = move |f: fn(&mut MeasurementSettingsDto, String)| {
        move |ev: leptos::ev::Event| {
            let v = event_target_value(&ev);
            let mut d = edits
                .get_untracked()
                .unwrap_or_else(|| ctl.measurement.get_untracked());
            f(&mut d, v);
            edits.set(Some(d));
        }
    };
    let preview = move || measurement_preview(&current());
    let dirty = move || edits.get().is_some_and(|d| d != ctl.measurement.get());
    let fractions: [(&str, &str); 6] = [
        ("2", "1/2"),
        ("4", "1/4"),
        ("8", "1/8"),
        ("16", "1/16"),
        ("32", "1/32"),
        ("64", "1/64"),
    ];
    let decimals: [(&str, &str); 7] = [
        ("0", "0"),
        ("1", "1"),
        ("2", "2"),
        ("3", "3"),
        ("4", "4"),
        ("5", "5"),
        ("6", "6"),
    ];
    view! {
        <section class="card" aria-label=tr("Mesures du projet") data-testid="measurement-card">
            <h3>{tr("Mesures du projet")}</h3>
            <p class="muted small">{tr("Enregistr\u{e9} dans le projet. Affichage et saisie seulement : les longueurs restent des entiers exacts (\u{b5}m) et ne changent jamais quand on passe du m\u{e9}trique \u{e0} l'imp\u{e9}rial.")}</p>
            {move || {
                let d = current();
                let fractions = fractions.to_vec();
                let decimals = decimals.to_vec();
                let opt = |list: Vec<(&'static str, &'static str)>, sel: String| {
                    list.into_iter()
                        .map(|(c, l)| {
                            let s = c == sel;
                            view! { <option value=c selected=s>{tr(l)}</option> }
                        })
                        .collect_view()
                };
                view! {
                    <div class="form-grid">
                        <label>{tr("Syst\u{e8}me")}
                            <select data-testid="ms-system" on:change=edit(|d, v| {
                                d.system = v.clone();
                                d.input_unit = if v == "metric" { "m".into() } else { "ft".into() };
                                d.cable_length_unit = d.input_unit.clone();
                            })>
                                <option value="imperial" selected=d.system == "imperial">{tr("Imp\u{e9}rial (pieds, pouces)")}</option>
                                <option value="metric" selected=d.system == "metric">{tr("M\u{e9}trique (m\u{e8}tres)")}</option>
                            </select>
                        </label>
                        <label>{tr("Format imp\u{e9}rial")}
                            <select data-testid="ms-imperial-style" on:change=edit(|d, v| d.imperial.style = v)>
                                {options(&IMPERIAL_STYLES, d.imperial.style.clone())}
                            </select>
                        </label>
                        <label>{tr("Fraction de pouce")}
                            <select data-testid="ms-fraction" on:change=edit(|d, v| d.imperial.fraction_den = v.parse().unwrap_or(16))>
                                {opt(fractions.clone(), d.imperial.fraction_den.to_string())}
                            </select>
                        </label>
                        <label>{tr("D\u{e9}cimales (imp\u{e9}rial)")}
                            <select on:change=edit(|d, v| d.imperial.decimals = v.parse().unwrap_or(2))>
                                {opt(decimals.clone(), d.imperial.decimals.to_string())}
                            </select>
                        </label>
                        <label>{tr("Arrondi (imp\u{e9}rial)")}
                            <select on:change=edit(|d, v| d.imperial.rounding = v)>
                                {options(&ROUNDINGS, d.imperial.rounding.clone())}
                            </select>
                        </label>
                        <label>{tr("Notation")}
                            <select on:change=edit(|d, v| d.imperial.notation = v)>
                                <option value="primes" selected=d.imperial.notation == "primes">"80' 8\""</option>
                                <option value="words" selected=d.imperial.notation == "words">{tr("80 ft 8 in")}</option>
                            </select>
                        </label>
                        <label>{tr("Format m\u{e9}trique")}
                            <select data-testid="ms-metric-style" on:change=edit(|d, v| {
                                // A sensible precision for the new unit: whole mm, 0.1 cm, mm in m/km.
                                d.metric.decimals = match v.as_str() { "mm" => 0, "cm" => 1, _ => 3 };
                                d.metric.style = v;
                            })>
                                {options(&METRIC_STYLES, d.metric.style.clone())}
                            </select>
                        </label>
                        <label>{tr("D\u{e9}cimales (m\u{e9}trique)")}
                            <select on:change=edit(|d, v| d.metric.decimals = v.parse().unwrap_or(3))>
                                {opt(decimals, d.metric.decimals.to_string())}
                            </select>
                        </label>
                        <label>{tr("Arrondi (m\u{e9}trique)")}
                            <select on:change=edit(|d, v| d.metric.rounding = v)>
                                {options(&ROUNDINGS, d.metric.rounding.clone())}
                            </select>
                        </label>
                        <label>{tr("Nombre sans unit\u{e9} =")}
                            <select data-testid="ms-input-unit" on:change=edit(|d, v| d.input_unit = v)>
                                {options(&UNIT_CHOICES, d.input_unit.clone())}
                            </select>
                        </label>
                    </div>
                }
            }}
            <p class="mono small" data-testid="ms-preview">
                {move || match preview() {
                    Ok(t) => view! { <span>{t}</span> }.into_any(),
                    Err(e) => view! { <span class="bad-text">{e}</span> }.into_any(),
                }}
            </p>
            {move || ctl.measurement_error.get().map(|e| view! { <p class="alert" role="alert">{e}</p> })}
            <div class="row-actions">
                <button type="button" class="btn primary" data-testid="ms-save"
                    disabled=move || !dirty() || ctl.busy.get() || preview().is_err()
                    on:click=move |_| {
                        if let Some(d) = edits.get_untracked() {
                            ctl.on_set_measurement.run(d);
                        }
                    }>
                    {tr("Enregistrer les mesures")}
                </button>
                <button type="button" class="btn" disabled=move || !dirty()
                    on:click=move |_| edits.set(None)>
                    {tr("Annuler")}
                </button>
            </div>
        </section>
    }
}

/// What to send for the ceiling height form, or a French error naming the
/// field. The height is the operator's feet-inches text, converted exactly.
pub fn build_ceiling_input(
    height: &str,
    approver: &str,
    date: &str,
) -> Result<(Option<i64>, Option<String>, Option<String>), String> {
    let h = parse_feet_inches(height).map_err(|e| format!("{} : {e}", tr("Hauteur")))?;
    if h <= 0 {
        return Err(tr("La hauteur doit \u{ea}tre positive.").to_string());
    }
    let (approver, date) = (approver.trim(), date.trim());
    match (approver.is_empty(), date.is_empty()) {
        (true, true) => Ok((Some(h), None, None)),
        (false, false) if valid_iso_date(date) => {
            Ok((Some(h), Some(approver.to_string()), Some(date.to_string())))
        }
        (false, false) => Err(
            tr("Date d'approbation : utilisez AAAA-MM-JJ (ex. 2026-11-20).").to_string(),
        ),
        _ => Err(tr("Approbation incompl\u{e8}te : indiquez le nom ET la date, ou laissez les deux vides (en attente d'approbation).").to_string()),
    }
}

/// "Hauteur sous plafond": the plan is 2D, so one height is added twice to
/// every traced cable (up and down), as a line of its own in its breakdown.
/// Nothing is added until it is approved (name and date).
#[component]
pub fn CeilingCard(ws: crate::workspace_state::Workspace, ctl: ProjectCtl) -> impl IntoView {
    let saved = ws.ceiling.get_untracked();
    let height = RwSignal::new(
        saved
            .as_ref()
            .map(|c| feet_inches_field(c.height_um).0)
            .unwrap_or_default(),
    );
    let approver = RwSignal::new(
        saved
            .as_ref()
            .and_then(|c| c.approved_by.clone())
            .unwrap_or_default(),
    );
    let date = RwSignal::new(
        saved
            .as_ref()
            .and_then(|c| c.approved_date.clone())
            .unwrap_or_else(crate::api::today_iso),
    );
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let save = move || match build_ceiling_input(
        &height.get_untracked(),
        &approver.get_untracked(),
        &date.get_untracked(),
    ) {
        Ok(v) => {
            error.set(None);
            ctl.on_set_ceiling.run(v);
        }
        Err(e) => error.set(Some(e)),
    };
    let status = move || {
        ws.ceiling.get().map(|c| {
            let pending = c.approved_by.is_none() || c.approved_date.is_none();
            let text = format!(
                "{} {} \u{d7} 2 = {}",
                tr("Compt\u{e9} :"),
                format_length(c.height_um, ws.units.get()),
                format_length(c.height_um * 2, ws.units.get())
            );
            view! {
                <p class="muted small" data-testid="ceiling-status">
                    {text}" "
                    {pending.then(|| view! { <span class="chip warn">{tr("en attente d'approbation : rien n'est ajout\u{e9}")}</span> })}
                </p>
            }
        })
    };
    view! {
        <section class="pane-section" data-testid="plan-ceiling">
            <h2 class="pane-title" title=tr("Le plan est en 2D : cette hauteur est ajout\u{e9}e deux fois \u{e0} chaque c\u{e2}ble trac\u{e9} (mont\u{e9}e et descente), sur une ligne \u{e0} part dans son calcul.")>
                {tr("Hauteur sous plafond")}
            </h2>
            <p class="small muted" data-testid="ceiling-help">
                {tr("Le plan est plat : entrez la hauteur de la salle, puis votre nom. Cette hauteur est ajout\u{e9}e deux fois \u{e0} chaque c\u{e2}ble (monter et redescendre).")}
            </p>
            <form class="slack-form" data-testid="ceiling-form"
                on:submit=move |ev| { ev.prevent_default(); save(); }>
                <label>
                    <span class="rd-label">{tr("Hauteur")}</span>
                    <input type="text" class="field compact" data-testid="ceiling-height"
                        placeholder="12' 6\""
                        prop:value=move || height.get()
                        on:input=move |ev| height.set(event_target_value(&ev)) />
                </label>
                <label>
                    <span class="rd-label">{tr("Approuv\u{e9} par")}</span>
                    <input type="text" class="field compact" data-testid="ceiling-approver"
                        prop:value=move || approver.get()
                        on:input=move |ev| approver.set(event_target_value(&ev)) />
                </label>
                <label>
                    <span class="rd-label">{tr("Date")}</span>
                    <input type="text" class="field compact" data-testid="ceiling-date"
                        prop:value=move || date.get()
                        on:input=move |ev| date.set(event_target_value(&ev)) />
                </label>
                <div class="rd-row">
                    <button type="submit" class="btn primary compact" data-testid="ceiling-save"
                        disabled=move || ctl.busy.get()>{tr("Appliquer")}</button>
                    {move || ws.ceiling.get().map(|_| view! {
                        <button type="button" class="btn compact" data-testid="ceiling-remove"
                            disabled=move || ctl.busy.get()
                            on:click=move |_| { height.set(String::new()); ctl.on_set_ceiling.run((None, None, None)) }>{tr("Retirer")}</button>
                    })}
                </div>
            </form>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="ceiling-error">{e}</p> })}
            {status}
        </section>
    }
}
