//! Shared state of the drawing workspace: the active tool, the selection and
//! the view. Canvas, context panel, takeoff dock and status bar all read and
//! write these same signals, so a click anywhere selects everywhere.
//! View values (zoom, cursor) are display geometry in drawing units, never
//! cable lengths.

use leptos::prelude::*;
use std::cell::Cell;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Pan,
    Route,
    /// Two-point drawing calibration (ADR-0004): pick two snap points, type
    /// the real distance in any unit.
    Calibrate,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    /// A traced or stored route, by route id.
    Route(String),
    /// A drawing object (equipment block or vertex), by snap id.
    Object(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    Projects,
    #[default]
    Drawings,
    Takeoff,
    /// Cable library (spec §8).
    Library,
    /// Equipment library and staged GDTF import (ADR-0013).
    Equipment,
    /// Stock catalogue: the whole product export and its staged import.
    Stock,
    Reports,
    /// Project validation (spec §12).
    Validation,
    /// Show Control cues: cue list, lighting patch, GO (ADR-0009).
    Cues,
    /// Lighting: the patch as universes, with clashes.
    Lighting,
    /// Live Mode: clock and cue countdown for the show.
    Live,
    /// Live Operations overview and pre-show checks (ADR-0018).
    LiveOps,
    /// NDI sources announced on the network (ADR-0019).
    Sources,
    /// Art-Net and sACN heard on the network (ADR-0019).
    DmxMonitor,
    Settings,
    /// The signal-flow editor.
    SystemDesign,
    /// Equipment, modules and patch lists (System Designer).
    Gear,
    /// Projector throw, lens shift, camera cones and hoist loads (slice R).
    Rigging,
    /// Rack planner (AV OFFICE parity, slice D).
    Racks,
    /// IP list by network (slice D).
    IpList,
    /// Merged gear list: cases, bundles, spares (slice D).
    GearList,
    VideoLed,
    MediaServer,
    Audio,
    /// Unified show file: Master dashboard, departments, change inbox (ADR-0010).
    Production,
    /// Equipment checks: compatibility findings and dependencies (read-only).
    Checks,
}

/// The ten workspaces of the bottom bar (master UI prompt, section 4). Each
/// groups the pages that belong to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Space {
    Project,
    SystemDesign,
    CablePath,
    VideoLed,
    MediaServer,
    Audio,
    ShowControl,
    Network,
    Documentation,
    Deliver,
}

impl Space {
    pub const ALL: [Space; 10] = [
        Space::Project,
        Space::SystemDesign,
        Space::CablePath,
        Space::VideoLed,
        Space::MediaServer,
        Space::Audio,
        Space::ShowControl,
        Space::Network,
        Space::Documentation,
        Space::Deliver,
    ];

    /// Pages of the workspace, first one shown when it is chosen.
    pub fn sections(self) -> &'static [Section] {
        match self {
            Space::Project => &[
                Section::Projects,
                Section::Validation,
                Section::Production,
                Section::Equipment,
                Section::Stock,
            ],
            Space::SystemDesign => &[Section::SystemDesign, Section::Gear, Section::Checks],
            Space::CablePath => &[Section::Drawings, Section::Takeoff, Section::Library],
            Space::VideoLed => &[Section::VideoLed, Section::Rigging],
            Space::MediaServer => &[Section::MediaServer],
            Space::Audio => &[Section::Audio],
            Space::ShowControl => &[
                Section::LiveOps,
                Section::Lighting,
                Section::Cues,
                Section::Live,
            ],
            Space::Network => &[Section::IpList, Section::Sources, Section::DmxMonitor],
            Space::Documentation => &[Section::Racks, Section::GearList],
            Space::Deliver => &[Section::Reports],
        }
    }

    /// Stable code used in saved files (never translated).
    pub fn code(self) -> &'static str {
        match self {
            Space::Project => "project",
            Space::SystemDesign => "system",
            Space::CablePath => "cablepath",
            Space::VideoLed => "videoled",
            Space::MediaServer => "media",
            Space::Audio => "audio",
            Space::ShowControl => "show",
            Space::Network => "network",
            Space::Documentation => "docs",
            Space::Deliver => "deliver",
        }
    }

    pub fn from_code(code: &str) -> Option<Space> {
        Space::ALL.into_iter().find(|s| s.code() == code)
    }

    /// The workspace a page belongs to. Settings belongs to none (gear button).
    pub fn of(section: Section) -> Option<Space> {
        Space::ALL
            .into_iter()
            .find(|s| s.sections().contains(&section))
    }
}

/// Row filter of the takeoff panel (display only).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TakeoffFilter {
    #[default]
    All,
    Resolved,
    Unresolved,
}

impl TakeoffFilter {
    pub fn matches(self, resolved: bool) -> bool {
        match self {
            TakeoffFilter::All => true,
            TakeoffFilter::Resolved => resolved,
            TakeoffFilter::Unresolved => !resolved,
        }
    }
}

/// What the "Fichier" menu can do with drawings and the open project. Each
/// close command comes with whether there is something to close. `Copy`.
#[derive(Clone, Copy)]
pub struct FileMenu {
    pub open_drawing: Callback<()>,
    /// Put a new version in place of the open drawing (`None`: nothing open).
    pub replace_drawing: Signal<Option<Callback<()>>>,
    pub close_drawing: (Callback<()>, Signal<bool>),
    pub close_project: (Callback<()>, Signal<bool>),
    /// Save the work done without a project as a named project.
    pub save_scratch: (Callback<()>, Signal<bool>),
    pub busy: Signal<bool>,
}

/// Signals shared across the workspace. `Copy`, so it is passed by value.
#[derive(Clone, Copy)]
pub struct Workspace {
    pub tool: RwSignal<Tool>,
    pub selection: RwSignal<Selection>,
    /// Cursor position on the plan, in drawing units (`None` off canvas).
    pub cursor: RwSignal<Option<[f64; 2]>>,
    /// Zoom factor relative to "fit drawing" (1.0 = fit).
    pub zoom: RwSignal<f64>,
    /// Layers hidden by the operator (display only; tracing is unaffected).
    pub hidden_layers: RwSignal<Vec<String>>,
    /// Text typed in the layer filter box (matches layer names, any case).
    pub layer_filter: RwSignal<String>,
    /// The project's cable path departments (ADR-0012), from each saved state.
    pub departments: RwSignal<Vec<cablepath_app_dto::CableDepartmentDto>>,
    /// Department key of each cable that has one, by cable id.
    pub route_depts: RwSignal<std::collections::HashMap<String, String>>,
    /// The project's ceiling height rule (ADR-0017), `None` until set.
    pub ceiling: RwSignal<Option<cablepath_app_dto::CeilingDto>>,
    /// Every traced cable for the regroup list: (id, from, to, department key).
    pub dept_cables: RwSignal<Vec<DeptCable>>,
    /// Per department key: cables and the core's total of their resolved
    /// required lengths (µm).
    pub dept_totals: RwSignal<Vec<(String, u32, Option<i64>)>>,
    /// Department a newly traced cable goes in.
    pub active_department: RwSignal<Option<String>>,
    /// The sections of the departments (migration 54).
    pub sections: RwSignal<Vec<cablepath_app_dto::CableSectionDto>>,
    /// Section a newly traced cable goes in (of `active_department`).
    pub active_section: RwSignal<Option<String>>,
    /// The operator has said which department (and section) the cables of
    /// this visit are for: the pop-up is not shown again until "Change".
    pub scope_chosen: RwSignal<bool>,
    /// Project the scope above was chosen in.
    pub scope_project: RwSignal<String>,
    /// The pop-up is open to choose the department before tracing (not to
    /// finish a cable).
    pub dept_prompt_start: RwSignal<bool>,
    /// The "which department?" pop-up is open for the cable being finished.
    pub dept_prompt: RwSignal<bool>,
    /// Route type picked in the new-cable pop-up (`""` = not set): applied
    /// to the cable right after it is traced (ADR-0022).
    pub trace_route_type: RwSignal<String>,
    /// The whole drawing read for the viewer (layers with their colours),
    /// once the backend has built it; `None` shows only the traceable lines.
    pub view: RwSignal<Option<crate::plan_view::ViewInfo>>,
    /// Which drawing `view` belongs to, so a rebuilt screen does not read it
    /// again.
    pub view_key: RwSignal<String>,
    /// `loading`, `failed: <why>` or empty.
    pub view_state: RwSignal<String>,
    /// Operator view preferences. They live here, not in the screen, so they
    /// survive the screen rebuild after each trace or undo.
    pub units: RwSignal<crate::format::UnitMode>,
    pub tab: RwSignal<crate::inspector::InspectorTab>,
    pub drawer: RwSignal<bool>,
    pub dock_height: RwSignal<f64>,
    /// Table shown in the bottom panel of the drawing workspace.
    pub bottom_tab: RwSignal<crate::schedule_tabs::BottomTab>,
    /// Undo of the last traced cable (the one undo that exists): the action and
    /// whether there is something to undo. Set by the app root; absent in tests.
    pub edit_undo: RwSignal<Option<(Callback<()>, Signal<bool>)>>,
    /// Drawing and project commands of the "Fichier" menu. Set by the app
    /// root; absent in tests.
    pub file_menu: RwSignal<Option<FileMenu>>,
    /// Zoom factor asked by the viewer bar (cleared by the plan once done).
    pub zoom_request: RwSignal<Option<f64>>,
    /// Sidebar and details widths in px (drag handles; display only).
    pub sidebar_width: RwSignal<f64>,
    pub context_width: RwSignal<f64>,
    pub search: RwSignal<String>,
    /// Named layouts saved per workspace (display only, saved by `layout_prefs`).
    pub layouts: RwSignal<Vec<crate::layout_prefs::NamedLayout>>,
    /// Sidebar hidden.
    pub sidebar_collapsed: RwSignal<bool>,
    /// Inspector shown (toolbar button, "Affichage" menu).
    pub context_open: RwSignal<bool>,
    /// The "Vue" menu is open (Escape closes it before anything else).
    pub view_open: RwSignal<bool>,
    /// Takeoff panel row filter.
    pub filter: RwSignal<TakeoffFilter>,
    /// Show the equipment tags on the plan (display only).
    pub show_tags: RwSignal<bool>,
    /// Points picked with the Calibrate tool, in drawing units (0 to 2).
    pub calib: RwSignal<Vec<[f64; 2]>>,
    /// Route tool: index where the next pick goes (`None` = at the end).
    /// Set by a click on a pick handle (see `pick_edit`).
    pub pick_cursor: RwSignal<Option<usize>>,
    /// Shared runs of the open project (drawn on the plan, insertable
    /// while tracing).
    pub runs: RwSignal<Vec<cablepath_app_dto::SharedRunDto>>,
    /// Shared run whose picks are being edited in the Route tool.
    pub editing_run: RwSignal<Option<String>>,
    /// Cables ticked in the takeoff (spec §10), kept across screen rebuilds.
    pub takeoff_selection: RwSignal<Vec<String>>,
    /// Route the plan should frame next (set from a takeoff row, cleared by
    /// the plan once done).
    pub focus_route: RwSignal<Option<String>>,
    /// Takeoff page grouping and its collapsed groups (spec §10).
    pub takeoff_group: RwSignal<crate::takeoff::GroupBy>,
    pub takeoff_collapsed: RwSignal<Vec<String>>,
    /// Command palette (spec §11): open, its recent commands (this
    /// session), and a request for the plan to fit the drawing (cleared by
    /// the plan once done).
    pub palette_open: RwSignal<bool>,
    pub palette_recent: RwSignal<Vec<crate::palette::CommandId>>,
    pub fit_request: RwSignal<bool>,
    /// Configurable shortcuts (stage 11b): the single keymap every key
    /// handler, palette chip and the Réglages card read.
    pub keymap: RwSignal<crate::keymap::Keymap>,
    /// The Réglages card is waiting for a key: every other handler stays
    /// quiet until it is pressed or cancelled.
    pub key_capture: RwSignal<bool>,
    /// The keyboard shortcut list (Shift+?, F1) is open.
    pub help_open: RwSignal<bool>,
    /// Group shown on the settings page.
    pub settings_tab: RwSignal<usize>,
    /// Problems reading or saving the shortcuts file, shown in Réglages.
    pub keymap_notes: RwSignal<Vec<String>>,
}

thread_local! {
    static REOPEN: Cell<Option<Section>> = const { Cell::new(None) };
}

/// The page to show after the app is rebuilt (a language change).
pub fn reopen_at(section: Section) {
    REOPEN.with(|r| r.set(Some(section)));
}

/// The page to open on: the one asked for by `reopen_at`, once, or the default.
pub fn first_section() -> Section {
    REOPEN.with(Cell::take).unwrap_or_default()
}

impl Workspace {
    pub fn new() -> Self {
        Workspace {
            tool: RwSignal::new(Tool::default()),
            selection: RwSignal::new(Selection::default()),
            cursor: RwSignal::new(None),
            zoom: RwSignal::new(1.0),
            hidden_layers: RwSignal::new(Vec::new()),
            layer_filter: RwSignal::new(String::new()),
            departments: RwSignal::new(Vec::new()),
            route_depts: RwSignal::new(Default::default()),
            ceiling: RwSignal::new(None),
            dept_cables: RwSignal::new(Vec::new()),
            dept_totals: RwSignal::new(Vec::new()),
            active_department: RwSignal::new(None),
            sections: RwSignal::new(Vec::new()),
            active_section: RwSignal::new(None),
            scope_chosen: RwSignal::new(false),
            scope_project: RwSignal::new(String::new()),
            dept_prompt_start: RwSignal::new(false),
            dept_prompt: RwSignal::new(false),
            trace_route_type: RwSignal::new(String::new()),
            view: RwSignal::new(None),
            view_key: RwSignal::new(String::new()),
            view_state: RwSignal::new(String::new()),
            units: RwSignal::new(crate::format::UnitMode::default()),
            tab: RwSignal::new(crate::inspector::InspectorTab::Formula),
            drawer: RwSignal::new(true),
            dock_height: RwSignal::new(236.0),
            bottom_tab: RwSignal::new(crate::schedule_tabs::BottomTab::default()),
            edit_undo: RwSignal::new(None),
            file_menu: RwSignal::new(None),
            zoom_request: RwSignal::new(None),
            sidebar_width: RwSignal::new(crate::pane_resize::SIDEBAR_DEFAULT),
            context_width: RwSignal::new(crate::pane_resize::CONTEXT_DEFAULT),
            search: RwSignal::new(String::new()),
            layouts: RwSignal::new(Vec::new()),
            sidebar_collapsed: RwSignal::new(false),
            context_open: RwSignal::new(true),
            view_open: RwSignal::new(false),
            filter: RwSignal::new(TakeoffFilter::default()),
            show_tags: RwSignal::new(true),
            calib: RwSignal::new(Vec::new()),
            pick_cursor: RwSignal::new(None),
            runs: RwSignal::new(Vec::new()),
            editing_run: RwSignal::new(None),
            takeoff_selection: RwSignal::new(Vec::new()),
            focus_route: RwSignal::new(None),
            takeoff_group: RwSignal::new(crate::takeoff::GroupBy::None),
            takeoff_collapsed: RwSignal::new(Vec::new()),
            palette_open: RwSignal::new(false),
            palette_recent: RwSignal::new(Vec::new()),
            fit_request: RwSignal::new(false),
            keymap: RwSignal::new(crate::keymap::Keymap::default_for(
                crate::keymap::detect_mac(),
            )),
            key_capture: RwSignal::new(false),
            help_open: RwSignal::new(false),
            settings_tab: RwSignal::new(0),
            keymap_notes: RwSignal::new(Vec::new()),
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

/// One traced cable in the department regroup list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeptCable {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub department: Option<String>,
}
