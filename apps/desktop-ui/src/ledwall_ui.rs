//! Video & LED workspace: the LED wall planner on the project's own data. Walls, processors and
//! panel types are edited here and saved in the project file; every number shown (resolution,
//! ports, circuits, cable lengths, parts) comes from the planner crate, never from this file.
//! Findings and parts are worded by `cablepath_ledwall::text` in the interface language.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_ledwall::Edge;
use cablepath_ledwall::StartCorner;
use cablepath_ledwall::WiringKind;
use cablepath_ledwall::analysis::{Level, Report, analyze};
use cablepath_ledwall::attach_edit;
use cablepath_ledwall::canvas;
use cablepath_ledwall::catalog;
use cablepath_ledwall::comp;
use cablepath_ledwall::comp_edit;
use cablepath_ledwall::label_svg;
use cablepath_ledwall::labels::{self, Lang as TextLang};
use cablepath_ledwall::map_svg::{self, Layer};
use cablepath_ledwall::schedule;
use cablepath_ledwall::screen::{self, Screen};
use cablepath_ledwall::split_edit::{self, Axis, SplitError};
use cablepath_ledwall::text;
use cablepath_ledwall::view3d;
use cablepath_ledwall::wiring_edit;
use cablepath_ledwall::{Cell, CompPlacement, LedProject, PatternPreset, Processor, RigItem, Wall};
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

/// The tables under the drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Procs,
    Data,
    Power,
    Cables,
    Slices,
    Records,
    Parts,
}

/// A typed size in the project's units (feet or metres) as a length; `None` unless a positive number.
fn typed_length(text: &str, imperial: bool) -> Option<cablepath_domain::Length> {
    let v: f64 = text.trim().replace(',', ".").parse().ok()?;
    if !v.is_finite() || v <= 0.0 {
        return None;
    }
    let um = (v * if imperial { 304_800.0 } else { 1_000_000.0 }).round();
    (um <= screen::MAX_SIDE_UM as f64).then(|| cablepath_domain::Length::from_um(um as i64))
}

/// A length as the bare number the form field takes.
fn shown_number(l: cablepath_domain::Length, imperial: bool) -> String {
    format!(
        "{:.2}",
        l.um() as f64 / if imperial { 304_800.0 } else { 1_000_000.0 }
    )
}

/// A length for display in the project's units.
fn shown_length(l: cablepath_domain::Length, imperial: bool) -> String {
    if imperial {
        format!("{:.2} ft", l.um() as f64 / 304_800.0)
    } else {
        format!("{:.2} m", l.um() as f64 / 1_000_000.0)
    }
}

/// The template picked on the Labels tab, built-ins first.
fn chosen_template(p: &LedProject, i: usize) -> labels::LabelTemplate {
    let mut all = labels::built_ins();
    all.extend(p.label_templates.iter().cloned());
    all.into_iter().nth(i).unwrap_or_else(labels::cable_flag)
}

/// Close the `<details>` menu a click happened in.
fn close_menu(e: &web_sys::MouseEvent) {
    if let Some(t) = e
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        && let Ok(Some(d)) = t.closest("details")
    {
        let _ = d.remove_attribute("open");
    }
}

/// A window being dragged on a processor's input canvas.
#[derive(Clone)]
struct CanvasDrag {
    el: web_sys::Element,
    /// A custom screen, not a wall (Comp & Mask only).
    screen: bool,
    wall: usize,
    feed: usize,
    x: i64,
    y: i64,
    pw: u32,
    ph: u32,
    mx: f64,
    my: f64,
    scale: f64,
    to: (i64, i64),
}

/// What the middle of the page draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Wall,
    Scene,
    Comp,
    Canvas,
    Labels,
    Resources,
}

pub(crate) fn text_lang() -> TextLang {
    match crate::i18n::current() {
        crate::i18n::Lang::Fr => TextLang::Fr,
        crate::i18n::Lang::En => TextLang::En,
    }
}

/// A small editable starting point: one 16 \u{d7} 8 wall on one processor. Nothing in it is a
/// length or a total; those come from the planner once it is saved.
fn starter() -> LedProject {
    let panel = catalog::panel_named("Unilumin UPAD IV 2.6")
        .or_else(|| catalog::panels().into_iter().next())
        .expect("the panel catalog is not empty");
    let mut wall = Wall::new(tr("Mur principal"), 0, 16, 8);
    wall.processor = Some(1);
    LedProject {
        name: tr("Mur LED").into(),
        panel_types: vec![panel],
        walls: vec![wall],
        processors: vec![new_processor(1, "Tessera SX40")],
        ..Default::default()
    }
}

fn new_processor(id: u32, model: &str) -> Processor {
    let spec = catalog::processor_named(model).unwrap_or_else(catalog::custom_processor);
    Processor {
        id,
        name: format!("{model} {id}"),
        number: id.to_string(),
        spec,
        input_w: 3840,
        input_h: 2160,
        distros: 2,
        auto_distros: true,
        backup: false,
        port_pixels_override: 0,
        receiving_card: String::new(),
        use_fiber: false,
        fiber_backup: false,
        source: None,
        source_output: 0,
    }
}

/// Edit the saved project and save it back. Does nothing when the saved text does not parse.
pub(crate) fn edit(
    ctl: ProjectCtl,
    parsed: Memo<Option<Result<LedProject, String>>>,
    f: impl FnOnce(&mut LedProject),
) {
    if let Some(Ok(mut p)) = parsed.get_untracked() {
        f(&mut p);
        match serde_json::to_string(&p) {
            Ok(j) => ctl.on_set_led_project.run(Some(j)),
            Err(e) => ctl.led_error.set(Some(e.to_string())),
        }
    }
}

fn fmt_in(um: i64) -> String {
    let v = um as f64 / 25_400.0;
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn fmt_deg(mdeg: i32) -> String {
    let t = format!("{:.3}", mdeg as f64 / 1000.0);
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn preset_label(p: PatternPreset) -> &'static str {
    match p {
        PatternPreset::Recommend => tr("Recommand\u{e9}"),
        PatternPreset::SnakeV => "Snake V",
        PatternPreset::SnakeH => "Snake H",
        PatternPreset::RasterV => "Raster V",
        PatternPreset::RasterH => "Raster H",
        PatternPreset::UV => "U V",
        PatternPreset::CH => "C H",
        PatternPreset::CenterV => "Center V",
        PatternPreset::CenterH => "Center H",
    }
}

/// (core field name, test id) of the custom panel form's inputs after maker and name.
const CP_FIELDS: [(&str, &str); 8] = [
    ("px_w", "led-cp-pxw"),
    ("px_h", "led-cp-pxh"),
    ("width_mm", "led-cp-wmm"),
    ("height_mm", "led-cp-hmm"),
    ("depth_mm", "led-cp-dmm"),
    ("grams", "led-cp-g"),
    ("w_max", "led-cp-wmax"),
    ("w_avg", "led-cp-wavg"),
];

fn cp_label(field: &str) -> String {
    match field {
        "px_w" => tr("Pixels de large"),
        "px_h" => tr("Pixels de haut"),
        "width_mm" => tr("Largeur (mm)"),
        "height_mm" => tr("Hauteur (mm)"),
        "depth_mm" => tr("Profondeur (mm)"),
        "grams" => tr("Poids (g)"),
        "w_max" => tr("Puissance max (W)"),
        "w_avg" => tr("Puissance typique (W)"),
        _ => tr("Nom du panneau"),
    }
    .to_string()
}

/// A count with a thin space every three digits.
fn grouped(n: u64) -> String {
    let d = n.to_string();
    let mut out = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

#[component]
pub fn VideoLedWorkspace(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-videoled">
                <div class="page-head"><h2>{tr("Vid\u{e9}o et LED")}</h2></div>
                <p class="muted" data-testid="led-no-project">{tr("Ouvrez un projet pour planifier ses murs LED.")}</p>
            </div>
        }
        .into_any();
    };
    let parsed: Memo<Option<Result<LedProject, String>>> = Memo::new(move |_| {
        ctl.led_project
            .get()
            .map(|j| serde_json::from_str::<LedProject>(&j).map_err(|e| e.to_string()))
    });
    let report: Memo<Option<Report>> = Memo::new(move |_| match parsed.get() {
        Some(Ok(p)) => Some(analyze(&p)),
        _ => None,
    });
    let sel = RwSignal::new(0usize);
    let tab = RwSignal::new(Tab::Data);
    let view = RwSignal::new(View::Wall);
    let open_proc = RwSignal::new(None::<u32>);
    let label_tpl = RwSignal::new(0usize);
    let proc_view = RwSignal::new(0u32);
    let size_note = RwSignal::new(None::<String>);
    let rig_note = RwSignal::new(None::<String>);
    let label_rec = RwSignal::new(0usize);
    let label_el = RwSignal::new(0usize);
    let map_layer = RwSignal::new(Layer::Data);
    let map_run = RwSignal::new(None::<usize>);
    // Painting panels onto a processor in the Processors layer: who to paint with ("main" = the wall's
    // own processor), the panels touched in the current drag, and whether a drag is under way.
    let paint_with = RwSignal::new("main".to_string());
    let paint_cells = RwSignal::new(std::collections::BTreeSet::<Cell>::new());
    let painting = RwSignal::new(false);
    // Hand-wiring: the panels dragged over, in order, whether Alt (remove) was held, and a flag that
    // swallows the click that follows a drag.
    let wire_cells = RwSignal::new(Vec::<Cell>::new());
    let wire_remove = RwSignal::new(false);
    let suppress_click = RwSignal::new(false);
    let map_zoom = RwSignal::new(1.0f64);
    let canvas_zoom = RwSignal::new(1.0f64);
    let canvas_snap = RwSignal::new(true);
    let canvas_drag = RwSignal::new_local(None::<CanvasDrag>);
    let comp_zoom = RwSignal::new(1.0f64);
    let comp_snap = RwSignal::new(true);
    let comp_labels = RwSignal::new(true);
    let comp_drag = RwSignal::new_local(None::<CanvasDrag>);
    let cam = RwSignal::new(view3d::Camera::default());
    let layers = RwSignal::new(view3d::Layers::default());
    let nw_name = RwSignal::new(String::new());
    let nw_cols = RwSignal::new("8".to_string());
    let nw_rows = RwSignal::new("4".to_string());
    let nw_panel = RwSignal::new("0".to_string());
    let np_model = RwSignal::new("Tessera SX40".to_string());
    let form_error: RwSignal<Option<String>> = RwSignal::new(None);
    let split_error: RwSignal<Option<String>> = RwSignal::new(None);
    // Custom panel form: maker, name, then eight numbers (see `CP_FIELDS`).
    let cp: RwSignal<Vec<String>> = RwSignal::new(
        [
            "", "", "192", "192", "500", "500", "70", "6300", "120", "40",
        ]
        .iter()
        .map(|x| (*x).to_string())
        .collect(),
    );
    let cp_error: RwSignal<Option<String>> = RwSignal::new(None);
    let scr = RwSignal::new(vec![
        tr("\u{c9}cran").to_string(),
        String::new(),
        String::new(),
        "1920".to_string(),
        "1080".to_string(),
    ]);
    let scr_error: RwSignal<Option<String>> = RwSignal::new(None);
    // Index of the screen being edited in the form, if any.
    let scr_edit: RwSignal<Option<usize>> = RwSignal::new(None);
    let add_screen = move |_| {
        scr_error.set(None);
        let v = scr.get_untracked();
        let imperial = parsed
            .get_untracked()
            .and_then(Result::ok)
            .is_none_or(|p| p.settings.units == cablepath_ledwall::UnitSystem::Imperial);
        let (Some(w), Some(h)) = (typed_length(&v[1], imperial), typed_length(&v[2], imperial))
        else {
            scr_error.set(Some(
                tr("Largeur et hauteur : des nombres sup\u{e9}rieurs \u{e0} z\u{e9}ro.")
                    .to_string(),
            ));
            return;
        };
        match Screen::new(
            &v[0],
            w,
            h,
            v[3].trim().parse().unwrap_or(0),
            v[4].trim().parse().unwrap_or(0),
        ) {
            Ok(mut sc) => {
                let at = scr_edit.get_untracked();
                edit(ctl, parsed, |p| match at.filter(|i| *i < p.screens.len()) {
                    Some(i) => {
                        sc.comp = p.screens[i].comp;
                        p.screens[i] = sc;
                    }
                    None => p.screens.push(sc),
                });
                scr_edit.set(None);
            }
            Err(screen::ScreenError::Name) => scr_error.set(Some(
                tr("Nom requis (80 caract\u{e8}res au plus).").to_string(),
            )),
            Err(screen::ScreenError::Size) => scr_error.set(Some(
                tr("Taille physique : au plus 100 m de c\u{f4}t\u{e9}.").to_string(),
            )),
            Err(screen::ScreenError::Pixels) => scr_error.set(Some(
                tr("Pixels : de 1 \u{e0} 65536 de c\u{f4}t\u{e9}.").to_string(),
            )),
        }
    };
    let add_panel = move |_| {
        cp_error.set(None);
        let v = cp.get_untracked();
        let n = |i: usize| v[i].trim().parse::<u32>().unwrap_or(0);
        match catalog::custom_panel(&v[0], &v[1], n(2), n(3), n(4), n(5), n(6), n(7), n(8), n(9)) {
            Ok(spec) => {
                let new_index = parsed
                    .get_untracked()
                    .and_then(Result::ok)
                    .map_or(0, |p| p.panel_types.len());
                edit(ctl, parsed, |p| p.panel_types.push(spec));
                nw_panel.set(new_index.to_string());
            }
            Err(field) => {
                cp_error.set(Some(format!(
                    "{} : {}",
                    tr("Valeur refus\u{e9}e"),
                    cp_label(&field)
                )));
            }
        }
    };

    let create = move |_| edit_or_create(ctl, parsed);
    let add_wall = move |_| {
        form_error.set(None);
        let (name, cols, rows, panel) = (
            nw_name.get_untracked().trim().to_string(),
            nw_cols.get_untracked().trim().parse::<u32>(),
            nw_rows.get_untracked().trim().parse::<u32>(),
            nw_panel.get_untracked().parse::<usize>().unwrap_or(0),
        );
        let (Ok(cols), Ok(rows)) = (cols, rows) else {
            form_error.set(Some(
                tr("Colonnes et rang\u{e9}es : des nombres entiers.").into(),
            ));
            return;
        };
        if name.is_empty() || cols == 0 || rows == 0 || cols > 512 || rows > 512 {
            form_error.set(Some(
                tr("Nom requis ; 1 \u{e0} 512 colonnes et rang\u{e9}es.").into(),
            ));
            return;
        }
        let at = parsed
            .get_untracked()
            .and_then(Result::ok)
            .map_or(0, |p| p.walls.len());
        edit(ctl, parsed, |p| {
            p.walls.push(Wall::new(&name, panel, cols, rows))
        });
        nw_name.set(String::new());
        sel.set(at);
    };
    let add_attached = move |edge: Edge| {
        let from = sel.get_untracked();
        let at = parsed
            .get_untracked()
            .and_then(Result::ok)
            .map_or(0, |p| p.walls.len());
        edit(ctl, parsed, |p| {
            attach_edit::add_attached(p, from, edge);
        });
        sel.set(at);
    };
    let add_processor = move |_| {
        let model = np_model.get_untracked();
        edit(ctl, parsed, |p| {
            let id = p.processors.iter().map(|x| x.id).max().unwrap_or(0) + 1;
            p.processors.push(new_processor(id, &model));
        });
    };
    let remove_wall = move |_| {
        let at = sel.get_untracked();
        edit(ctl, parsed, |p| {
            if at < p.walls.len() {
                p.walls.remove(at);
            }
        });
        sel.set(at.saturating_sub(1));
    };

    let left = move || {
        crate::keep_focus::keep_focus();
        let Some(Ok(p)) = parsed.get() else {
            return ().into_any();
        };
        let walls = p
            .walls
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let size = format!("{}\u{d7}{}", w.cols, w.rows);
                let worst = report.get().and_then(|r| r.worst_level_wall(i));
                let mark = match worst {
                    Some(Level::Error) => Some("chip bad mini"),
                    Some(Level::Warning) => Some("chip warn mini"),
                    _ => None,
                };
                view! {
                    <li>
                        <button type="button" class="nav-row" data-testid=format!("led-wall-{i}")
                            aria-current=move || (sel.get() == i).then_some("true")
                            on:click=move |_| {
                                sel.set(i);
                                // These two views have their own panel in place of the wall's.
                                if matches!(view.get_untracked(), View::Comp | View::Labels) {
                                    view.set(View::Wall);
                                }
                            }>
                            <span class="grow">{w.name.clone()}</span>
                            {mark.map(|c| view! { <span class=c></span> })}
                            <span class="muted mono">{size}</span>
                        </button>
                    </li>
                }
            })
            .collect_view();
        let procs = p
            .processors
            .iter()
            .map(|x| {
                let id = x.id;
                let num = move |what: &'static str, v: u32, set: fn(&mut Processor, u32)| {
                    view! {
                        <input class="field" inputmode="numeric" data-testid=format!("led-p{id}-{what}") aria-label=what
                            prop:value=v.to_string()
                            on:change=move |e| {
                                if let Ok(n) = event_target_value(&e).trim().parse::<u32>() {
                                    edit(ctl, parsed, |p| {
                                        if let Some(x) = p.processors.iter_mut().find(|x| x.id == id) { set(x, n); }
                                    });
                                }
                            } />
                    }
                };
                let (backup, fiber, optical) = (x.backup, x.use_fiber, x.spec.has_optical());
                view! {
                    <li>
                        <details class="led-proc" open=open_proc.get_untracked() == Some(id)
                            on:toggle=move |e| {
                                let on = event_target::<leptos::web_sys::HtmlDetailsElement>(&e).open();
                                if on {
                                    open_proc.set(Some(id));
                                } else if open_proc.get_untracked() == Some(id) {
                                    open_proc.set(None);
                                }
                            }>
                            <summary><span class="grow">{x.name.clone()}</span><span class="muted mono">{format!("{}\u{d7}{}", x.input_w, x.input_h)}</span></summary>
                            <div class="concept-row"><span class="grow">{tr("Signal (px)")}</span>
                                {num("W", x.input_w, |x, n| x.input_w = n)}
                                {num("H", x.input_h, |x, n| x.input_h = n)}</div>
                            <div class="concept-row"><span class="grow">{tr("Distributeurs")}</span>
                                {num("Distros", x.distros, |x, n| x.distros = n)}</div>
                            <label class="concept-row"><span class="grow">{tr("Secours")}</span><input type="checkbox" data-testid=format!("led-p{id}-backup") prop:checked=backup
                                on:change=move |e| { let on = event_target_checked(&e); edit(ctl, parsed, |p| { if let Some(x) = p.processors.iter_mut().find(|x| x.id == id) { x.backup = on; } }); } /></label>
                            {optical.then(|| view! {
                                <label class="concept-row"><span class="grow">{tr("Fibre")}</span><input type="checkbox" data-testid=format!("led-p{id}-fiber") prop:checked=fiber
                                    on:change=move |e| { let on = event_target_checked(&e); edit(ctl, parsed, |p| { if let Some(x) = p.processors.iter_mut().find(|x| x.id == id) { x.use_fiber = on; } }); } /></label>
                            })}
                        </details>
                    </li>
                }
            })
            .collect_view();
        let panel_opts = p
            .panel_types
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let chosen = nw_panel.get_untracked() == i.to_string();
                view! { <option value=i.to_string() selected=chosen>{format!("{} {}", s.mfr, s.name)}</option> }
            })
            .collect_view();
        let models: Vec<_> = catalog::processors()
            .into_iter()
            .map(|(n, sp)| (n, format!("{} {}", sp.vendor, sp.name)))
            .collect();
        let model_opts = models
            .into_iter()
            .map(|(n, label)| view! { <option value=n>{label}</option> })
            .collect_view();
        view! {
            <div class="pane-head" data-testid="led-disclaimer"><h2>{tr("Murs LED")}</h2>
                <crate::components::Help text=tr("Outil de planification : v\u{e9}rifiez toujours avec les fiches des fabricants.") /></div>
            <ul class="cw-list" data-testid="led-walls">{walls}</ul>
            <div class="concept-row" data-testid="led-attach">
                <button type="button" class="btn" data-testid="led-add-header" on:click=move |_| add_attached(Edge::Top)>{tr("Ajouter un bandeau")}</button>
                <button type="button" class="btn" data-testid="led-add-lwing" on:click=move |_| add_attached(Edge::Left)>{tr("Aile gauche")}</button>
                <button type="button" class="btn" data-testid="led-add-rwing" on:click=move |_| add_attached(Edge::Right)>{tr("Aile droite")}</button>
            </div>
            <div class="concept-rows">
                <input class="field" data-testid="led-nw-name" placeholder=tr("Nom du mur") aria-label=tr("Nom du mur")
                    prop:value=move || nw_name.get() on:input=move |e| nw_name.set(event_target_value(&e)) />
                <div class="concept-row">
                    <input class="field" inputmode="numeric" data-testid="led-nw-cols" aria-label=tr("Colonnes")
                        prop:value=move || nw_cols.get() on:input=move |e| nw_cols.set(event_target_value(&e)) />
                    <span>{"\u{d7}"}</span>
                    <input class="field" inputmode="numeric" data-testid="led-nw-rows" aria-label=tr("Rang\u{e9}es")
                        prop:value=move || nw_rows.get() on:input=move |e| nw_rows.set(event_target_value(&e)) />
                </div>
                <select class="field" aria-label=tr("Type de panneau") data-testid="led-nw-panel"
                    on:change=move |e| nw_panel.set(event_target_value(&e))>{panel_opts}</select>
                <button type="button" class="btn" data-testid="led-add-wall" on:click=add_wall>{tr("Ajouter le mur")}</button>
                {move || form_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <details class="concept-rows" data-testid="led-custom-panel">
                <summary>{tr("Panneau personnalis\u{e9}")}</summary>
                <input class="field" data-testid="led-cp-mfr" placeholder=tr("Fabricant") aria-label=tr("Fabricant")
                    prop:value=move || cp.get()[0].clone()
                    on:input=move |e| cp.update(|v| v[0] = event_target_value(&e)) />
                <input class="field" data-testid="led-cp-name" placeholder=tr("Nom du panneau") aria-label=tr("Nom du panneau")
                    prop:value=move || cp.get()[1].clone()
                    on:input=move |e| cp.update(|v| v[1] = event_target_value(&e)) />
                {CP_FIELDS.iter().enumerate().map(|(i, (field, id))| {
                    let label = cp_label(field);
                    let idx = i + 2;
                    view! {
                        <label class="concept-row"><span class="grow">{label}</span>
                            <input class="field" inputmode="numeric" data-testid=*id
                                prop:value=move || cp.get()[idx].clone()
                                on:input=move |e| cp.update(|v| v[idx] = event_target_value(&e)) /></label>
                    }
                }).collect_view()}
                <button type="button" class="btn" data-testid="led-cp-add" on:click=add_panel>{tr("Ajouter le panneau")}</button>
                {move || cp_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="led-cp-error">{e}</p> })}
            </details>
            <div class="pane-head"><h2>{tr("\u{c9}crans personnalis\u{e9}s")}</h2></div>
            {move || {
                let Some(Ok(p)) = parsed.get() else { return ().into_any() };
                let imperial = p.settings.units == cablepath_ledwall::UnitSystem::Imperial;
                let rows = p.screens.iter().enumerate().map(|(i, sc)| {
                    let (ax, ay) = sc.aspect();
                    let line = format!("{}\u{d7}{} px \u{b7} {ax}:{ay} \u{b7} {} \u{d7} {}", sc.px_w, sc.px_h, shown_length(sc.width, imperial), shown_length(sc.height, imperial));
                    let name = sc.name.clone();
                    let load = [sc.name.clone(), shown_number(sc.width, imperial), shown_number(sc.height, imperial), sc.px_w.to_string(), sc.px_h.to_string()];
                    view! { <li class="cw-row led-screen-item" data-testid=format!("led-screen-{i}")><span class="grow led-screen-name">{name}</span><span class="muted small led-screen-info">{line}</span>
                        <button type="button" class="btn" data-testid=format!("led-screen-edit-{i}") aria-label=tr("Modifier l\u{2019}\u{e9}cran")
                            on:click=move |_| { scr.set(load.to_vec()); scr_edit.set(Some(i)); scr_error.set(None); }>"\u{270e}"</button>
                        <button type="button" class="btn" data-testid=format!("led-screen-del-{i}") aria-label=tr("Supprimer l\u{2019}\u{e9}cran")
                            on:click=move |_| edit(ctl, parsed, |p| { if i < p.screens.len() { p.screens.remove(i); } })>"\u{d7}"</button></li> }
                }).collect_view();
                view! { <ul class="cw-list" data-testid="led-screens">{rows}</ul> }.into_any()
            }}
            <details class="concept-rows" data-testid="led-custom-screen" open=move || scr_edit.get().is_some()>
                <summary>{tr("Ajouter un \u{e9}cran")}</summary>
                <input class="field" data-testid="led-scr-name" placeholder=tr("Nom") aria-label=tr("Nom")
                    prop:value=move || scr.get()[0].clone() on:input=move |e| scr.update(|v| v[0] = event_target_value(&e)) />
                <label class="concept-row led-scr-row"><span class="grow">{move || {
                    let imperial = parsed.get().and_then(Result::ok).is_none_or(|p| p.settings.units == cablepath_ledwall::UnitSystem::Imperial);
                    format!("{} ({})", tr("Taille physique l \u{d7} h"), if imperial { "ft" } else { "m" })
                }}</span>
                    <input class="field" inputmode="decimal" data-testid="led-scr-w" aria-label=tr("Largeur")
                        prop:value=move || scr.get()[1].clone() on:input=move |e| scr.update(|v| v[1] = event_target_value(&e)) />
                    <input class="field" inputmode="decimal" data-testid="led-scr-h" aria-label=tr("Hauteur")
                        prop:value=move || scr.get()[2].clone() on:input=move |e| scr.update(|v| v[2] = event_target_value(&e)) /></label>
                <label class="concept-row led-scr-row"><span class="grow">{tr("R\u{e9}solution (px) l \u{d7} h")}</span>
                    <input class="field" inputmode="numeric" data-testid="led-scr-pw" aria-label=tr("Largeur")
                        prop:value=move || scr.get()[3].clone() on:input=move |e| scr.update(|v| v[3] = event_target_value(&e)) />
                    <input class="field" inputmode="numeric" data-testid="led-scr-ph" aria-label=tr("Hauteur")
                        prop:value=move || scr.get()[4].clone() on:input=move |e| scr.update(|v| v[4] = event_target_value(&e)) /></label>
                <label class="concept-row led-scr-row"><span class="grow">{tr("Format d\u{2019}image")}</span>
                    <select class="field" data-testid="led-scr-aspect" aria-label=tr("Format d\u{2019}image")
                        on:change=move |e| {
                            let Some((_, aw, ah)) = screen::ASPECTS.get(event_target_value(&e).parse::<usize>().unwrap_or(usize::MAX)).copied() else { return };
                            scr.update(|v| {
                                if let Ok(w) = v[3].trim().parse::<u32>() { v[4] = screen::height_for_aspect(w, (aw, ah)).to_string(); }
                                if let Ok(w) = v[1].trim().replace(',', ".").parse::<f64>() { v[2] = format!("{:.2}", w * f64::from(ah) / f64::from(aw)); }
                            });
                        }>
                        <option value="">"\u{2014}"</option>
                        {screen::ASPECTS.iter().enumerate().map(|(i, (l, _, _))| view! { <option value=i.to_string()>{*l}</option> }).collect_view()}
                    </select></label>
                <button type="button" class="btn" data-testid="led-scr-add" on:click=add_screen>{move || if scr_edit.get().is_some() { tr("Enregistrer l\u{2019}\u{e9}cran") } else { tr("Ajouter l\u{2019}\u{e9}cran") }}</button>
                {move || scr_edit.get().map(|_| view! { <button type="button" class="btn" data-testid="led-scr-cancel" on:click=move |_| { scr_edit.set(None); scr_error.set(None); }>{tr("Annuler")}</button> })}
                {move || scr_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="led-scr-error">{e}</p> })}
            </details>
            <div class="pane-head"><h2>{tr("Processeurs")}</h2></div>
            <ul class="cw-list" data-testid="led-processors">{procs}</ul>
            <div class="concept-row">
                <select class="field grow" aria-label=tr("Mod\u{e8}le de processeur") data-testid="led-np-model"
                    on:change=move |e| np_model.set(event_target_value(&e))>{model_opts}</select>
                <button type="button" class="btn" data-testid="led-add-proc" on:click=add_processor>{tr("Ajouter")}</button>
            </div>
            <LedImport ctl=ctl has_project=true />
        }
        .into_any()
    };

    // Hover text for the drawing on show, and the measures of the wall it belongs to.
    let wall_facts = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let at = sel.get().min(p.walls.len().saturating_sub(1));
        let (Some(w), Some(wr)) = (p.walls.get(at), rep.walls.get(&at)) else {
            return ().into_any();
        };
        let res = format!("{}\u{d7}{} px", wr.res_w, wr.res_h);
        let size = format!(
            "{} \u{d7} {}",
            labels::length_text(wr.width.um(), p.settings.units),
            labels::length_text(wr.height.um(), p.settings.units)
        );
        view! { <b>{w.name.clone()}</b><span class="mono">{res}</span><span class="mono">{size}</span> }
            .into_any()
    };

    // One pill per run of the layer on show: label, panels, load. Click one to pick that run.
    let map_legend = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let at = sel.get().min(p.walls.len().saturating_sub(1));
        let Some(wr) = rep.walls.get(&at) else {
            return ().into_any();
        };
        let layer = map_layer.get();
        let pills: Vec<(usize, String, String)> = match layer {
            Layer::Data => wr
                .data_runs
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    (
                        i,
                        map_svg::run_hue(i, false),
                        format!(
                            "{} \u{b7} {} \u{b7} {}",
                            d.label,
                            d.cells.len(),
                            crate::i18n::decimal(format!("{:.0} %", d.load_permille as f64 / 10.0))
                        ),
                    )
                })
                .collect(),
            Layer::Power => wr
                .power_runs
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let phase = r
                        .phase
                        .clone()
                        .map(|f| format!(" \u{b7} {f}"))
                        .unwrap_or_default();
                    (
                        i,
                        map_svg::run_hue(i, true),
                        format!(
                            "{} \u{b7} {} \u{b7} {}{}",
                            r.label,
                            r.cells.len(),
                            crate::i18n::decimal(format!("{:.1} A", r.milliamps as f64 / 1000.0)),
                            phase
                        ),
                    )
                })
                .collect(),
            _ => Vec::new(),
        };
        if pills.is_empty() {
            return ().into_any();
        }
        let items = pills
            .into_iter()
            .map(|(i, col, text)| {
                view! { <button type="button" class="led-pill" data-testid=format!("led-run-{i}")
                    aria-pressed=move || if map_run.get() == Some(i) { "true" } else { "false" }
                    on:click=move |_| map_run.set(if map_run.get_untracked() == Some(i) { None } else { Some(i) })>
                    <span class="led-dot" style:background=col></span>{text}</button> }
            })
            .collect_view();
        view! { <div class="led-legend" data-testid="led-legend">{items}</div> }.into_any()
    };

    let layer_buttons = move || {
        [
            (Layer::Data, "led-layer-data", tr("Donn\u{e9}es")),
            (Layer::Power, "led-layer-power", tr("Alimentation")),
            (Layer::Processors, "led-layer-procs", tr("Processeurs")),
            (Layer::Structure, "led-layer-structure", tr("Structure")),
        ]
        .into_iter()
        .map(|(l, id, label)| {
            view! { <button type="button" class="cw-tab" data-testid=id
            aria-pressed=move || if map_layer.get() == l { "true" } else { "false" }
            on:click=move |_| { map_layer.set(l); map_run.set(None); }>{label}</button> }
        })
        .collect_view()
    };

    let wall_map = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let at = sel.get().min(p.walls.len().saturating_sub(1));
        let layer = map_layer.get();
        let Some(svg) = map_svg::map_svg(&p, &rep, at, layer, map_run.get()) else {
            return view! { <div class="led-draw"><p class="muted">{tr("Aucun mur : ajoutez-en un.")}</p></div> }.into_any();
        };
        let hint = match layer {
            Layer::Data | Layer::Power => {
                if p.walls.get(at).is_some_and(|w| {
                    if layer == Layer::Data {
                        w.data.custom
                    } else {
                        w.power.custom
                    }
                }) {
                    tr(
                        "Glissez sur les panneaux pour les ajouter \u{e0} la ligne choisie (Alt : retirer).",
                    )
                } else {
                    tr("Cliquez sur un panneau pour choisir son circuit.")
                }
            }
            Layer::Structure => {
                tr("Cliquez sur un panneau pour le d\u{e9}sactiver ou le r\u{e9}activer.")
            }
            Layer::Processors => tr(
                "Glissez sur les panneaux pour les donner au processeur choisi. Les zones sont en pointill\u{e9}s.",
            ),
        };
        let wire_bar = matches!(layer, Layer::Data | Layer::Power).then(|| {
            let kind = if layer == Layer::Data { WiringKind::Data } else { WiringKind::Power };
            let w = p.walls.get(at);
            let custom = w.is_some_and(|w| if kind == WiringKind::Data { w.data.custom } else { w.power.custom });
            let run = map_run.get();
            let port_now = w.and_then(|w| run.and_then(|i| w.data.runs.get(i)).and_then(|r| r.port)).map_or(String::new(), |n| (n + 1).to_string());
            let toggle = view! {
                <label class="check"><input type="checkbox" data-testid="led-wire-custom" prop:checked=custom
                    on:change=move |e| {
                        let on = event_target_checked(&e);
                        map_run.set(None);
                        edit(ctl, parsed, |p| {
                            let r = analyze(p);
                            if let (Some(w), Some(wr)) = (p.walls.get_mut(at), r.walls.get(&at)) {
                                if on { wiring_edit::begin_custom(w, kind, wr); } else { wiring_edit::end_custom(w, kind); }
                            }
                        });
                    } />{tr("C\u{e2}blage personnalis\u{e9}")}</label>
            };
            let tools = custom.then(|| view! {
                <button type="button" class="btn" data-testid="led-wire-new" on:click=move |_| edit(ctl, parsed, |p| { if let Some(w) = p.walls.get_mut(at) { let n = wiring_edit::new_run(w, kind); map_run.set(n); } })>{tr("Nouvelle ligne")}</button>
                <button type="button" class="btn" data-testid="led-wire-reverse" disabled=run.is_none() on:click=move |_| { if let Some(i) = map_run.get_untracked() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { wiring_edit::reverse_run(w, kind, i); }); } }>{tr("Inverser")}</button>
                <button type="button" class="btn" data-testid="led-wire-clear" disabled=run.is_none() on:click=move |_| { if let Some(i) = map_run.get_untracked() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { wiring_edit::clear_run(w, kind, i); }); } }>{tr("Vider")}</button>
                <button type="button" class="btn" data-testid="led-wire-delete" disabled=run.is_none() on:click=move |_| { if let Some(i) = map_run.get_untracked() { map_run.set(None); edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { wiring_edit::delete_run(w, kind, i); }); } }>{tr("Supprimer la ligne")}</button>
                {(kind == WiringKind::Data).then(|| view! {
                    <label class="check">{tr("Port")}
                        <input class="field narrow" inputmode="numeric" placeholder=tr("Auto") data-testid="led-wire-port" aria-label=tr("Port") disabled=run.is_none()
                            prop:value=port_now
                            on:change=move |e| {
                                let t = event_target_value(&e);
                                let port = t.trim().parse::<u32>().ok().filter(|n| *n >= 1).map(|n| n - 1);
                                if let Some(i) = map_run.get_untracked() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { wiring_edit::set_port(w, i, port); }); }
                            } /></label>
                })}
            });
            // Move the selected data run to another processor: its panels join that processor's zone.
            let mover = (kind == WiringKind::Data).then(|| {
                let main = w.and_then(|w| w.processor);
                let cells: std::collections::BTreeSet<Cell> = run
                    .and_then(|i| rep.walls.get(&at).and_then(|wr| wr.data_runs.get(i)))
                    .map(|d| d.cells.iter().copied().collect())
                    .unwrap_or_default();
                let opts = p
                    .processors
                    .iter()
                    .filter(|x| Some(x.id) != main)
                    .map(|x| view! { <option value=x.id.to_string()>{x.name.clone()}</option> })
                    .collect_view();
                view! {
                    <label class="check">{tr("D\u{e9}placer la ligne vers")}
                        <select class="field" data-testid="led-move-run" aria-label=tr("D\u{e9}placer la ligne vers") disabled=run.is_none()
                            on:change=move |e| {
                                let v = event_target_value(&e);
                                if let Ok(id) = v.parse::<u32>() {
                                    edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.assign(&cells, Some(id)); });
                                }
                            }>
                            <option value="">{tr("Processeur\u{2026}")}</option>
                            {opts}
                        </select></label>
                }
            });
            // Where auto-wiring starts and the most panels per run (0 = limited by the port or circuit).
            let pattern = w.map(|w| if kind == WiringKind::Data { w.data.pattern.clone() } else { w.power.pattern.clone() });
            let auto_opts = (!custom).then(|| {
                let start_now = pattern.as_ref().map_or(StartCorner::Auto, |x| x.start);
                let max_now = pattern.as_ref().map_or(0, |x| x.max_per_run);
                let starts = [
                    (StartCorner::Auto, tr("Auto")),
                    (StartCorner::BottomLeft, tr("Bas gauche")),
                    (StartCorner::BottomRight, tr("Bas droite")),
                    (StartCorner::TopLeft, tr("Haut gauche")),
                    (StartCorner::TopRight, tr("Haut droite")),
                ];
                let opts = starts
                    .iter()
                    .enumerate()
                    .map(|(i, (sc, label))| view! { <option value=i.to_string() selected=*sc == start_now>{*label}</option> })
                    .collect_view();
                view! {
                    <label class="check">{tr("D\u{e9}part")}
                        <select class="field" data-testid="led-wire-start" aria-label=tr("D\u{e9}part")
                            on:change=move |e| {
                                let Some((sc, _)) = event_target_value(&e).parse::<usize>().ok().and_then(|i| starts.get(i).copied()) else { return };
                                edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) {
                                    if kind == WiringKind::Data { w.data.pattern.start = sc; } else { w.power.pattern.start = sc; }
                                });
                            }>{opts}</select></label>
                    <label class="check">{tr("Max par ligne")}
                        <input class="field narrow" inputmode="numeric" data-testid="led-wire-max" aria-label=tr("Max par ligne")
                            prop:value=max_now.to_string()
                            on:change=move |e| {
                                let n = event_target_value(&e).trim().parse::<u32>().unwrap_or(0).min(512);
                                edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) {
                                    if kind == WiringKind::Data { w.data.pattern.max_per_run = n; } else { w.power.pattern.max_per_run = n; }
                                });
                            } /></label>
                }
            });
            view! { {toggle}{auto_opts}{tools}{mover} }
        });
        let paint_opts = (layer == Layer::Processors).then(|| {
            let main = p.walls.get(at).and_then(|w| w.processor);
            let main_name = p.processor(main).map_or_else(|| tr("aucun").to_string(), |x| x.name.clone());
            let others = p
                .processors
                .iter()
                .filter(|x| Some(x.id) != main)
                .map(|x| {
                    let (id, name) = (x.id.to_string(), x.name.clone());
                    let sel_id = id.clone();
                    view! { <option value=id selected=move || paint_with.get() == sel_id>{name}</option> }
                })
                .collect_view();
            view! {
                <label class="check">{tr("Peindre avec")}
                    <select class="field" data-testid="led-paint-with" aria-label=tr("Peindre avec")
                        on:change=move |e| paint_with.set(event_target_value(&e))>
                        <option value="main" selected=move || paint_with.get() == "main">{format!("{main_name} ({})", tr("processeur du mur"))}</option>
                        {others}
                    </select></label>
            }
        });
        let cell_at = move |e: &web_sys::MouseEvent| -> Option<(web_sys::Element, Cell)> {
            let t = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())?;
            let g = t.closest("[data-c]").ok().flatten()?;
            let num = |k: &str| g.get_attribute(k).and_then(|v| v.parse::<u32>().ok());
            Some((g.clone(), Cell::new(num("data-c")?, num("data-r")?)))
        };
        let paint_down = move |e: web_sys::MouseEvent| {
            let layer_now = map_layer.get_untracked();
            if e.button() != 0 {
                return;
            }
            let wiring = matches!(layer_now, Layer::Data | Layer::Power)
                && parsed
                    .get_untracked()
                    .and_then(Result::ok)
                    .and_then(|p| {
                        p.walls.get(at).map(|w| {
                            if layer_now == Layer::Data {
                                w.data.custom
                            } else {
                                w.power.custom
                            }
                        })
                    })
                    .unwrap_or(false);
            if layer_now != Layer::Processors && !wiring {
                return;
            }
            if let Some((g, cell)) = cell_at(&e) {
                e.prevent_default();
                painting.set(true);
                if wiring {
                    wire_cells.set(vec![cell]);
                    wire_remove.set(e.alt_key());
                } else {
                    paint_cells.set(std::iter::once(cell).collect());
                }
                let _ = g.set_attribute("data-painted", "1");
            }
        };
        let paint_move = move |e: web_sys::MouseEvent| {
            if !painting.get_untracked() {
                return;
            }
            if let Some((g, cell)) = cell_at(&e) {
                let _ = g.set_attribute("data-painted", "1");
                if matches!(map_layer.get_untracked(), Layer::Data | Layer::Power) {
                    if !wire_cells.with_untracked(|c| c.contains(&cell)) {
                        wire_cells.update(|c| c.push(cell));
                    }
                } else if !paint_cells.with_untracked(|c| c.contains(&cell)) {
                    paint_cells.update(|c| {
                        c.insert(cell);
                    });
                }
            }
        };
        let paint_up = move |_: web_sys::MouseEvent| {
            if !painting.get_untracked() {
                return;
            }
            painting.set(false);
            let layer_now = map_layer.get_untracked();
            if matches!(layer_now, Layer::Data | Layer::Power) {
                let cells = wire_cells.get_untracked();
                wire_cells.set(Vec::new());
                if cells.len() < 2 {
                    return; // a plain click: the click handler picks the run
                }
                suppress_click.set(true);
                let kind = if layer_now == Layer::Data {
                    WiringKind::Data
                } else {
                    WiringKind::Power
                };
                let remove = wire_remove.get_untracked();
                let run = map_run.get_untracked();
                edit(ctl, parsed, |p| {
                    let Some(w) = p.walls.get_mut(at) else { return };
                    if remove {
                        wiring_edit::remove_cells(w, kind, &cells, run);
                    } else {
                        let idx = run.or_else(|| wiring_edit::new_run(w, kind));
                        if let Some(i) = idx {
                            wiring_edit::add_cells(w, kind, i, &cells);
                            map_run.set(Some(i));
                        }
                    }
                });
                return;
            }
            let cells = paint_cells.get_untracked();
            paint_cells.set(Default::default());
            let who = paint_with.get_untracked();
            edit(ctl, parsed, |p| {
                if let Some(w) = p.walls.get_mut(at) {
                    let target = if who == "main" {
                        w.processor
                    } else {
                        who.parse::<u32>().ok()
                    };
                    w.assign(&cells, target);
                }
            });
        };
        // Click on a panel: Structure cuts it out or brings it back; Data and Power pick its run.
        let on_click = move |e: web_sys::MouseEvent| {
            let Some(t) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            let Ok(Some(g)) = t.closest("[data-c]") else {
                return;
            };
            let num = |k: &str| g.get_attribute(k).and_then(|v| v.parse::<u32>().ok());
            let (Some(c), Some(r)) = (num("data-c"), num("data-r")) else {
                return;
            };
            let cell = Cell::new(c, r);
            if suppress_click.get_untracked() {
                suppress_click.set(false);
                return;
            }
            let layer_now = map_layer.get_untracked();
            if (e.shift_key() || e.alt_key()) && matches!(layer_now, Layer::Data | Layer::Power) {
                let kind = if layer_now == Layer::Data {
                    WiringKind::Data
                } else {
                    WiringKind::Power
                };
                let remove = e.alt_key();
                let run = map_run.get_untracked();
                edit(ctl, parsed, |p| {
                    let Some(w) = p.walls.get_mut(at) else { return };
                    let custom = if kind == WiringKind::Data {
                        w.data.custom
                    } else {
                        w.power.custom
                    };
                    if !custom {
                        return;
                    }
                    if remove {
                        wiring_edit::remove_cells(w, kind, &[cell], run);
                    } else {
                        let idx = run.or_else(|| wiring_edit::new_run(w, kind));
                        if let Some(i) = idx {
                            wiring_edit::add_cells(w, kind, i, &[cell]);
                            map_run.set(Some(i));
                        }
                    }
                });
                return;
            }
            match layer_now {
                Layer::Structure => edit(ctl, parsed, |p| {
                    if let Some(w) = p.walls.get_mut(at)
                        && !w.disabled.remove(&cell)
                    {
                        w.disabled.insert(cell);
                    }
                }),
                Layer::Data | Layer::Power => {
                    let Some(Ok(p)) = parsed.get_untracked() else {
                        return;
                    };
                    let Some(wr) = report
                        .get_untracked()
                        .and_then(|r| r.walls.get(&at).cloned())
                    else {
                        return;
                    };
                    let _ = &p;
                    let run = if map_layer.get_untracked() == Layer::Data {
                        wr.data_runs.iter().position(|d| d.cells.contains(&cell))
                    } else {
                        wr.power_runs.iter().position(|d| d.cells.contains(&cell))
                    };
                    map_run.set(if run == map_run.get_untracked() {
                        None
                    } else {
                        run
                    });
                }
                Layer::Processors => {}
            }
        };
        let zoom = map_zoom.get();
        view! {
            <div class="led-map-bar">
                <div class="cw-tabs" role="group" aria-label=tr("Couche")>{layer_buttons()}</div>
                {paint_opts}
                {wire_bar}
                <span class="grow"></span>
                <span class="muted small">{hint}</span>
                <button type="button" class="btn" data-testid="led-zoom-out" aria-label=tr("Zoom arri\u{e8}re")
                    on:click=move |_| map_zoom.update(|z| *z = (*z / 1.25).max(0.4))>"\u{2212}"</button>
                <button type="button" class="btn" data-testid="led-zoom-fit" on:click=move |_| map_zoom.set(1.0)>{tr("Ajuster")}</button>
                <button type="button" class="btn" data-testid="led-zoom-in" aria-label=tr("Zoom avant")
                    on:click=move |_| map_zoom.update(|z| *z = (*z * 1.25).min(8.0))>"+"</button>
            </div>
            <div class="led-draw led-map-scroll" data-testid="led-map" on:click=on_click on:mousedown=paint_down on:mousemove=paint_move on:mouseup=paint_up on:mouseleave=paint_up>
                <div class="led-map" style:width=format!("{}%", zoom * 100.0) inner_html=svg></div>
            </div>
            {map_legend()}
        }
        .into_any()
    };

    let resources = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        view! { <div class="led-draw led-res-scroll">{crate::ledwall_resources::resources_view(&p, &rep)}</div> }.into_any()
    };

    let canvas_view = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let shown = if p.processors.iter().any(|x| x.id == proc_view.get()) {
            proc_view.get()
        } else {
            p.processors.first().map_or(0, |x| x.id)
        };
        let Some(pr) = p.processors.iter().find(|x| x.id == shown) else {
            return view! { <div class="led-draw"><p class="muted">{tr("Aucun processeur : ajoutez-en un.")}</p></div> }.into_any();
        };
        let svg = canvas::canvas_map_svg(&p, &rep, shown).unwrap_or_default();
        let mosaic = pr
            .source
            .and_then(|id| canvas::mosaic_svg(&p, &rep, id).map(|m| (id, m)))
            .map(|(id, m)| {
                let name = p.servers.iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
                let size = rep.servers.get(&id).map(|r| format!("{}\u{d7}{}", r.canvas_w, r.canvas_h)).unwrap_or_default();
                view! { <p class="muted small led-map-title">{format!("{name} \u{b7} {} {size}", tr("bureau en mosa\u{ef}que"))}</p>
                    <div class="led-mosaic" data-testid="led-mosaic" inner_html=m></div> }
            });
        let opts = p
            .processors
            .iter()
            .map(|x| {
                let (id, name) = (
                    x.id,
                    format!("{} \u{2014} {}\u{d7}{}", x.name, x.input_w, x.input_h),
                );
                view! { <option value=id.to_string() selected=move || id == shown>{name}</option> }
            })
            .collect_view();
        let title = format!(
            "{} \u{b7} {} {}\u{d7}{}",
            pr.name,
            tr("toile d\u{2019}entr\u{e9}e"),
            pr.input_w,
            pr.input_h
        );
        let zoom = canvas_zoom.get();

        // Drag a window: the outline follows the pointer, the move is saved on release.
        let down = move |e: web_sys::MouseEvent| {
            let Some(t) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            if !t.class_list().contains("slot") {
                return;
            }
            let num = |k: &str| t.get_attribute(k).and_then(|v| v.parse::<i64>().ok());
            let (Some(wall), Some(feed), Some(x), Some(y), Some(pw), Some(ph)) = (
                num("data-wall"),
                num("data-feed"),
                num("data-x"),
                num("data-y"),
                num("data-pw"),
                num("data-ph"),
            ) else {
                return;
            };
            let Ok(Some(svg)) = t.closest("svg") else {
                return;
            };
            let width = svg.get_bounding_client_rect().width().max(1.0);
            let units = svg
                .get_attribute("data-w")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.0);
            e.prevent_default();
            canvas_drag.set(Some(CanvasDrag {
                el: t,
                screen: false,
                wall: wall as usize,
                feed: feed as usize,
                x,
                y,
                pw: pw as u32,
                ph: ph as u32,
                mx: f64::from(e.client_x()),
                my: f64::from(e.client_y()),
                scale: width / units,
                to: (x, y),
            }));
        };
        let moved = move |e: web_sys::MouseEvent| {
            let Some(mut d) = canvas_drag.get_untracked() else {
                return;
            };
            let nx = d.x + ((f64::from(e.client_x()) - d.mx) / d.scale).round() as i64;
            let ny = d.y + ((f64::from(e.client_y()) - d.my) / d.scale).round() as i64;
            let (nx, ny) = if canvas_snap.get_untracked() {
                canvas::snap(nx, ny, d.pw, d.ph)
            } else {
                (nx.max(0), ny.max(0))
            };
            let _ = d.el.set_attribute("x", &nx.to_string());
            let _ = d.el.set_attribute("y", &ny.to_string());
            d.to = (nx, ny);
            canvas_drag.set(Some(d));
        };
        let up = move |_: web_sys::MouseEvent| {
            if let Some(d) = canvas_drag.get_untracked() {
                canvas_drag.set(None);
                if d.to != (d.x, d.y) {
                    edit(ctl, parsed, |p| {
                        if let Some(w) = p.walls.get_mut(d.wall) {
                            w.set_canvas(d.feed, d.to.0, d.to.1);
                        }
                    });
                }
                sel.set(d.wall);
            }
        };
        let pack = move |_| {
            let Some(Ok(p)) = parsed.get_untracked() else {
                return;
            };
            let Some(rep) = report.get_untracked() else {
                return;
            };
            let id = proc_view.get_untracked();
            let id = if p.processors.iter().any(|x| x.id == id) {
                id
            } else {
                p.processors.first().map_or(0, |x| x.id)
            };
            edit(ctl, parsed, |p| canvas::apply_auto_pack(p, &rep, id));
        };
        view! {
            <div class="led-map-bar">
                <select class="field" data-testid="led-proc-view" aria-label=tr("Processeur")
                    on:change=move |e| proc_view.set(event_target_value(&e).parse().unwrap_or(0))>{opts}</select>
                <label class="check"><input type="checkbox" data-testid="led-canvas-snap" prop:checked=move || canvas_snap.get()
                    on:change=move |e| canvas_snap.set(event_target_checked(&e))/>{tr("Aimanter \u{e0} la grille des panneaux")}</label>
                <button type="button" class="btn" data-testid="led-autopack" on:click=pack>{tr("Auto-placement")}</button>
                <span class="grow"></span>
                <span class="muted small">{tr("Glissez les murs pour les placer sur la toile d\u{2019}entr\u{e9}e du processeur.")}</span>
                <button type="button" class="btn" aria-label=tr("Zoom arri\u{e8}re") on:click=move |_| canvas_zoom.update(|z| *z = (*z / 1.25).max(0.4))>"\u{2212}"</button>
                <button type="button" class="btn" on:click=move |_| canvas_zoom.set(1.0)>{tr("Ajuster")}</button>
                <button type="button" class="btn" aria-label=tr("Zoom avant") on:click=move |_| canvas_zoom.update(|z| *z = (*z * 1.25).min(8.0))>"+"</button>
            </div>
            <div class="led-draw led-map-scroll" on:mousedown=down on:mousemove=moved on:mouseup=up on:mouseleave=up>
                <p class="muted small led-map-title">{title}</p>
                <div class="led-map led-canvas-map" data-testid="led-canvas" style:width=format!("{}%", zoom * 100.0) inner_html=svg></div>
                {mosaic}
            </div>
        }
        .into_any()
    };

    let scene_view = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let c = cam.get();
        let l = layers.get();
        let svg = view3d::scene_svg(&p, &rep, c, l);
        let range = |key: &'static str,
                     name: String,
                     min: i32,
                     max: i32,
                     v: i32,
                     set: fn(&mut view3d::Camera, i32)| {
            view! { <label>{name}
            <input type="range" min=min max=max data-testid=format!("led-3d-{key}") prop:value=v.to_string()
                on:input=move |e| { if let Ok(n) = event_target_value(&e).parse::<i32>() { cam.update(|c| set(c, n)); } } /></label> }
        };
        view! {
            <div class="led-draw led-orbit" data-testid="led-3d-svg" inner_html=svg
                title=tr("Glisser dans la vue pour orbiter. Vue de planification : les longueurs de c\u{e2}ble viennent de l\u{2019}onglet C\u{e2}bles.")
                on:pointermove=move |e| { if e.buttons() == 1 { cam.update(|c| {
                    c.azimuth_mdeg = (c.azimuth_mdeg - e.movement_x() * 500).rem_euclid(360_000);
                    c.elevation_mdeg = (c.elevation_mdeg + e.movement_y() * 500).clamp(-89_000, 89_000);
                }); } }></div>
            <div class="led-strip" data-testid="led-3d">
                {range("az", tr("Azimut (\u{b0})").to_string(), 0, 359, c.azimuth_mdeg / 1000, |c, n| c.azimuth_mdeg = n * 1000)}
                {range("el", tr("\u{c9}l\u{e9}vation (\u{b0})").to_string(), -89, 89, c.elevation_mdeg / 1000, |c, n| c.elevation_mdeg = n * 1000)}
                {range("zoom", tr("Zoom (%)").to_string(), 25, 400, (c.zoom_permille / 10) as i32, |c, n| c.zoom_permille = (n.max(1) as u32) * 10)}
                <label><input type="checkbox" data-testid="led-3d-gear" prop:checked=l.gear on:change=move |e| { let on = event_target_checked(&e); layers.update(|l| l.gear = on); } />{tr("\u{c9}quipement")}</label>
                <label><input type="checkbox" data-testid="led-3d-data" prop:checked=l.data on:change=move |e| { let on = event_target_checked(&e); layers.update(|l| l.data = on); } />{tr("Circuits de donn\u{e9}es")}</label>
                <label><input type="checkbox" data-testid="led-3d-power" prop:checked=l.power on:change=move |e| { let on = event_target_checked(&e); layers.update(|l| l.power = on); } />{tr("Circuits d\u{2019}alimentation")}</label>
                {[("led-3d-front", tr("Face"), 0, 0), ("led-3d-rear", tr("Arri\u{e8}re"), 180_000, 0), ("led-3d-top", tr("Dessus"), 0, 89_000), ("led-3d-side", tr("C\u{f4}t\u{e9}"), 90_000, 0)]
                    .into_iter()
                    .map(|(id, label, az, el)| view! { <button type="button" class="btn" data-testid=id on:click=move |_| cam.update(|c| { c.azimuth_mdeg = az; c.elevation_mdeg = el; })>{label}</button> })
                    .collect_view()}
                <button type="button" class="btn" data-testid="led-3d-fit" on:click=move |_| cam.update(|c| c.zoom_permille = 1000)>{tr("Ajuster")}</button>
                <button type="button" class="btn" data-testid="led-3d-reset" on:click=move |_| cam.set(view3d::Camera::default())>{tr("R\u{e9}initialiser la vue")}</button>
            </div>
        }
        .into_any()
    };

    let comp_view = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let rs = comp::rects(&p, &rep);
        let out = comp_edit::outside(&p, &rs).len()
            + comp_edit::screens_outside(&p, &comp_edit::screen_rects(&p, &rep)).len();
        let svg = comp_edit::scene_svg(
            &p,
            &rep,
            comp_edit::SceneOpts {
                labels: comp_labels.get(),
                panel_ids: comp_labels.get(),
                selected: Some(sel.get()),
                selected_screen: None,
                interactive: true,
            },
        )
        .unwrap_or_default();
        let (cw, ch) = (p.comp.width, p.comp.height);
        let step = p
            .walls
            .first()
            .and_then(|_| rep.walls.get(&0))
            .map_or((192u32, 192u32), |w| {
                (w.spec.px_w.max(1), w.spec.px_h.max(1))
            });
        let grow = move |wide: bool, sign: i64| {
            edit(ctl, parsed, |p| {
                let d = (if wide { step.0 } else { step.1 }) as i64 * sign;
                let v = &mut if wide { p.comp.width } else { p.comp.height };
                *v = ((i64::from(*v) + d).clamp(1, 65_536)) as u32;
            });
        };
        let size_opts = comp_edit::PRESETS
            .iter()
            .map(|(w, h)| view! { <button type="button" class="btn menu-item" on:click=move |e| { close_menu(&e); edit(ctl, parsed, |p| { p.comp.width = *w; p.comp.height = *h; }); }>{format!("{w} \u{d7} {h}")}</button> })
            .collect_view();
        let screen_items = p
            .screens
            .iter()
            .enumerate()
            .map(|(i, sc)| {
                let shown = !sc.comp.is_some_and(|c| c.hidden);
                let name = sc.name.clone();
                view! { <label class="check menu-item"><input type="checkbox" prop:checked=shown data-testid=format!("led-comp-show-screen-{i}")
                    on:change=move |e| { let on = event_target_checked(&e); edit(ctl, parsed, |p| { let r = analyze(p); comp_edit::set_screen_visible(p, &r, i, on); }); } />{name}</label> }
            })
            .collect_view();
        let wall_items = p
            .walls
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let shown = !w.comp.is_some_and(|c| c.hidden);
                let name = w.name.clone();
                view! { <label class="check menu-item"><input type="checkbox" prop:checked=shown data-testid=format!("led-comp-show-{i}")
                    on:change=move |e| { let on = event_target_checked(&e); edit(ctl, parsed, |p| { let r = analyze(p); comp_edit::set_visible(p, &r, i, on); }); } />{name}</label> }
            })
            .collect_view();

        let down = move |e: web_sys::MouseEvent| {
            let Some(t) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            if !t.class_list().contains("slot") {
                return;
            }
            let num = |k: &str| t.get_attribute(k).and_then(|v| v.parse::<i64>().ok());
            let is_screen = t.has_attribute("data-screen");
            let Some(wall) = num(if is_screen {
                "data-screen"
            } else {
                "data-wall"
            }) else {
                return;
            };
            let (Some(x), Some(y), Some(pw), Some(ph)) =
                (num("data-x"), num("data-y"), num("data-pw"), num("data-ph"))
            else {
                return;
            };
            let Ok(Some(svg)) = t.closest("svg") else {
                return;
            };
            let width = svg.get_bounding_client_rect().width().max(1.0);
            let units = svg
                .get_attribute("data-vw")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(1.0);
            e.prevent_default();
            comp_drag.set(Some(CanvasDrag {
                el: t,
                screen: is_screen,
                wall: wall as usize,
                feed: 0,
                x,
                y,
                pw: pw as u32,
                ph: ph as u32,
                mx: f64::from(e.client_x()),
                my: f64::from(e.client_y()),
                scale: width / units,
                to: (x, y),
            }));
        };
        let moved = move |e: web_sys::MouseEvent| {
            let Some(mut d) = comp_drag.get_untracked() else {
                return;
            };
            let nx = d.x + ((f64::from(e.client_x()) - d.mx) / d.scale).round() as i64;
            let ny = d.y + ((f64::from(e.client_y()) - d.my) / d.scale).round() as i64;
            let (nx, ny) = if comp_snap.get_untracked() {
                (
                    comp_edit::snap_to(nx, i64::from(d.pw)),
                    comp_edit::snap_to(ny, i64::from(d.ph)),
                )
            } else {
                (nx, ny)
            };
            let _ = d.el.set_attribute("x", &nx.to_string());
            let _ = d.el.set_attribute("y", &ny.to_string());
            d.to = (nx, ny);
            comp_drag.set(Some(d));
        };
        let up = move |_: web_sys::MouseEvent| {
            if let Some(d) = comp_drag.get_untracked() {
                comp_drag.set(None);
                if d.to != (d.x, d.y) {
                    edit(ctl, parsed, |p| {
                        let r = analyze(p);
                        if d.screen {
                            comp_edit::move_screen(p, &r, d.wall, d.to.0, d.to.1);
                        } else {
                            comp_edit::move_wall(p, &r, d.wall, d.to.0, d.to.1, false);
                        }
                    });
                }
                if !d.screen {
                    sel.set(d.wall);
                }
            }
        };
        let zoom = comp_zoom.get();
        view! {
            <div class="led-map-bar" data-testid="led-comp-bar">
                <span class="muted small">{tr("Comp")}</span>
                <input class="field narrow" inputmode="numeric" data-testid="led-comp-bar-w" aria-label=tr("Largeur") prop:value=cw.to_string()
                    on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| p.comp.width = n.clamp(1, 65_536)); } } />
                <button type="button" class="btn" aria-label=tr("Largeur moins un panneau") on:click=move |_| grow(true, -1)>"\u{2212}"</button>
                <button type="button" class="btn" aria-label=tr("Largeur plus un panneau") on:click=move |_| grow(true, 1)>"+"</button>
                <span class="muted">"\u{d7}"</span>
                <input class="field narrow" inputmode="numeric" data-testid="led-comp-bar-h" aria-label=tr("Hauteur") prop:value=ch.to_string()
                    on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| p.comp.height = n.clamp(1, 65_536)); } } />
                <button type="button" class="btn" aria-label=tr("Hauteur moins un panneau") on:click=move |_| grow(false, -1)>"\u{2212}"</button>
                <button type="button" class="btn" aria-label=tr("Hauteur plus un panneau") on:click=move |_| grow(false, 1)>"+"</button>
                <details class="led-menu" data-testid="led-comp-size"><summary class="btn">{tr("Taille")}</summary>
                    <div class="led-menu-pop">
                        <button type="button" class="btn menu-item" data-testid="led-comp-fit" on:click=move |e| { close_menu(&e); edit(ctl, parsed, |p| { let r = analyze(p); let (w, h) = comp_edit::fit_all(p, &r); p.comp.width = w.clamp(1, 65_536) as u32; p.comp.height = h.clamp(1, 65_536) as u32; }); }>{tr("Ajuster aux murs")}</button>
                        {size_opts}
                    </div></details>
                <details class="led-menu" data-testid="led-comp-arrange"><summary class="btn">{tr("Disposition")}</summary>
                    <div class="led-menu-pop">
                        <button type="button" class="btn menu-item" data-testid="led-comp-stage" on:click=move |e| { close_menu(&e); edit(ctl, parsed, |p| { let r = analyze(p); comp_edit::arrange_stage(p, &r); }); }>{tr("Disposition sc\u{e8}ne (d\u{e9}pli\u{e9}e)")}</button>
                        <button type="button" class="btn menu-item" data-testid="led-comp-match" on:click=move |e| { close_menu(&e); edit(ctl, parsed, |p| { let r = analyze(p); comp_edit::arrange_match_input(p, &r); }); }>{tr("Selon la disposition des entr\u{e9}es")}</button>
                    </div></details>
                <details class="led-menu" data-testid="led-comp-walls"><summary class="btn">{tr("Murs")}</summary><div class="led-menu-pop">{wall_items}{screen_items}</div></details>
                <label class="check"><input type="checkbox" data-testid="led-comp-snap" prop:checked=move || comp_snap.get() on:change=move |e| comp_snap.set(event_target_checked(&e))/>{tr("Aimanter aux panneaux")}</label>
                <label class="check"><input type="checkbox" data-testid="led-comp-labels" prop:checked=move || comp_labels.get() on:change=move |e| comp_labels.set(event_target_checked(&e))/>{tr("\u{c9}tiquettes")}</label>
                <details class="led-menu" data-testid="led-comp-export"><summary class="btn">{tr("Exporter")}</summary>
                    <div class="led-menu-pop">
                        <button type="button" class="btn menu-item" data-testid="led-export-comp-mask" disabled=move || ctl.busy.get() on:click=move |e| { close_menu(&e); ctl.on_export_led.run("comp-mask".into()); }>{tr("Masque PNG")}</button>
                        <button type="button" class="btn menu-item" data-testid="led-export-comp-template" disabled=move || ctl.busy.get() on:click=move |e| { close_menu(&e); ctl.on_export_led.run("comp-template".into()); }>{tr("Gabarit (SVG)")}</button>
                        <button type="button" class="btn menu-item" data-testid="led-export-comp-slices" disabled=move || ctl.busy.get() on:click=move |e| { close_menu(&e); ctl.on_export_led.run("comp-slices".into()); }>{tr("Tranches CSV")}</button>
                    </div></details>
                {(out > 0).then(|| view! { <span class="led-warn" role="alert" data-testid="led-comp-outside">{format!("{out} {}", tr("mur(s) hors de la composition"))}</span> })}
                <span class="grow"></span>
                <button type="button" class="btn" aria-label=tr("Zoom arri\u{e8}re") on:click=move |_| comp_zoom.update(|z| *z = (*z / 1.25).max(0.4))>"\u{2212}"</button>
                <button type="button" class="btn" on:click=move |_| comp_zoom.set(1.0)>{tr("Ajuster")}</button>
                <button type="button" class="btn" aria-label=tr("Zoom avant") on:click=move |_| comp_zoom.update(|z| *z = (*z * 1.25).min(8.0))>"+"</button>
            </div>
            <div class="led-draw led-map-scroll" on:mousedown=down on:mousemove=moved on:mouseup=up on:mouseleave=up>
                <p class="muted small led-map-title">{format!("{} {cw}\u{d7}{ch} ({}) \u{b7} {}", tr("Comp"), tr("contour bleu"), tr("glissez les murs pour placer leur contenu \u{b7} masque : murs transparents, le reste noir"))}</p>
                <div class="led-map led-comp-map" data-testid="led-comp-svg" style:width=format!("{}%", zoom * 100.0) inner_html=svg></div>
            </div>
        }
        .into_any()
    };

    let comp_panel = move || {
        crate::keep_focus::keep_focus();
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let rects = comp::rects(&p, &rep);
        let (cw, ch) = (p.comp.width, p.comp.height);
        let (fw, fh) = comp::fit(&rects);
        let over = fw > i64::from(cw) || fh > i64::from(ch);
        let rows = p
            .walls
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let r = rects.iter().find(|r| r.wall == i).cloned();
                let (x, y) = r.as_ref().map_or((0, 0), |r| (r.x, r.y));
                let (hidden, placed) = (w.comp.is_some_and(|c| c.hidden), w.comp.is_some());
                let name = w.name.clone();
                let set = move |f: Box<dyn Fn(&mut CompPlacement)>| {
                    edit(ctl, parsed, |p| {
                        let auto = analyze(p);
                        let pos = comp::rects(p, &auto).iter().find(|r| r.wall == i).map_or((0, 0), |r| (r.x, r.y));
                        if let Some(w) = p.walls.get_mut(i) {
                            let mut c = w.comp.unwrap_or(CompPlacement { x: pos.0, y: pos.1, hidden: false });
                            f(&mut c);
                            w.comp = Some(c);
                        }
                    });
                };
                view! { <tr data-testid=format!("led-comp-row-{i}")>
                    <td>{name}</td>
                    <td><input class="field" inputmode="numeric" data-testid=format!("led-comp-{i}-x") prop:value=x.to_string() disabled=hidden
                        on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<i64>() { set(Box::new(move |c| c.x = n)); } } /></td>
                    <td><input class="field" inputmode="numeric" data-testid=format!("led-comp-{i}-y") prop:value=y.to_string() disabled=hidden
                        on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<i64>() { set(Box::new(move |c| c.y = n)); } } /></td>
                    <td><input type="checkbox" data-testid=format!("led-comp-{i}-hidden") prop:checked=hidden
                        on:change=move |e| { let on = event_target_checked(&e); set(Box::new(move |c| c.hidden = on)); } /></td>
                    <td><button type="button" class="btn" data-testid=format!("led-comp-{i}-auto") disabled=!placed
                        on:click=move |_| edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(i) { w.comp = None; })>{tr("Auto")}</button></td>
                </tr> }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Composition")}</h2></div>
            <div class="concept-rows" data-testid="led-comp">
                <div class="concept-row"><span class="grow">{tr("Taille de la composition (px)")}</span>
                        <input class="field" inputmode="numeric" data-testid="led-comp-w" aria-label=tr("Largeur") prop:value=cw.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| p.comp.width = n.clamp(1, 65_536)); } } />
                        <input class="field" inputmode="numeric" data-testid="led-comp-h" aria-label=tr("Hauteur") prop:value=ch.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| p.comp.height = n.clamp(1, 65_536)); } } /></div>
                    {over.then(|| view! { <p role="alert" class="blockers" data-testid="led-comp-over">{format!("{} {fw}\u{d7}{fh} px.", tr("Des murs d\u{e9}passent la composition :"))}</p> })}
                    <table class="table"><thead><tr><th>{tr("Mur")}</th><th>"X"</th><th>"Y"</th><th>{tr("Masqu\u{e9}")}</th><th></th></tr></thead><tbody>{rows}</tbody></table>
            </div>
        }
        .into_any()
    };

    let label_view = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let lang = text_lang();
        let t = chosen_template(&p, label_tpl.get());
        let recs = labels::records(&p, &rep, &labels::Filter::for_template(&t), lang);
        let shown = recs
            .get(label_rec.get())
            .cloned()
            .unwrap_or_else(|| labels::sample(&p));
        let svg = label_svg::label_svg(&t, &shown);
        view! { <div class="led-draw led-label-draw" data-testid="led-label-preview" inner_html=svg></div> }.into_any()
    };

    let label_panel = move || {
        let Some(Ok(p)) = parsed.get() else {
            return ().into_any();
        };
        let mut templates = labels::built_ins();
        templates.extend(p.label_templates.iter().cloned());
        let opts = templates
            .iter()
            .enumerate()
            .map(|(i, x)| {
                let name = x.name.clone();
                view! { <option value=i.to_string() selected=move || label_tpl.get() == i>{name}</option> }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("\u{c9}tiquettes")}</h2></div>
            <div class="concept-rows">
                <select class="field" aria-label=tr("Mod\u{e8}le d'\u{e9}tiquette") data-testid="led-label-template"
                    on:change=move |e| label_tpl.set(event_target_value(&e).parse().unwrap_or(0))>{opts}</select>
            </div>
            <crate::ledwall_label_editor::LabelEditor ctl=ctl parsed=parsed tpl=label_tpl el=label_el />
        }
        .into_any()
    };
    let right = move || {
        crate::keep_focus::keep_focus();
        let Some(Ok(p)) = parsed.get() else {
            return ().into_any();
        };
        let at = sel.get().min(p.walls.len().saturating_sub(1));
        let inspector = p.walls.get(at).map(|w| {
            let proc_opts = std::iter::once(view! { <option value="" selected=w.processor.is_none()>{tr("Aucun")}</option> }.into_any())
                .chain(p.processors.iter().map(|x| {
                    let id = x.id;
                    let chosen = w.processor == Some(id);
                    view! { <option value=id.to_string() selected=chosen>{x.name.clone()}</option> }.into_any()
                }))
                .collect_view();
            let preset_opts = |cur: PatternPreset| {
                PatternPreset::ALL
                    .iter()
                    .enumerate()
                    .map(|(i, pr)| {
                        let chosen = *pr == cur;
                        view! { <option value=i.to_string() selected=chosen>{preset_label(*pr)}</option> }
                    })
                    .collect_view()
            };
            let (dp, pp) = (w.data.pattern.preset, w.power.pattern.preset);
            let (cx, cy, flown) = (w.canvas_x, w.canvas_y, w.flown);
            let (pos, ang) = (w.position, [w.yaw_mdeg, w.pitch_mdeg, w.roll_mdeg]);
            let hinge = w.col_angles.first().copied().unwrap_or(0);
            let rig = w.rig.clone();
            let wall_for_rig = w.clone();
            let (col_ang, row_ang) = (w.col_angles.clone(), w.row_angles.clone());
            let hinge_mixed = w.col_angles.iter().any(|a| *a != hinge);
            let (wc, wr, ptype, xg, hex) = (w.cols, w.rows, w.panel_type, w.extra_grams_per_panel, w.color_hex.clone());
            let ptype_opts = p
                .panel_types
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let chosen = i == ptype;
                    view! { <option value=i.to_string() selected=chosen>{format!("{} {}", s.mfr, s.name)}</option> }
                })
                .collect_view();
            let name = w.name.clone();
            view! {
                <div class="pane-head"><h2>{tr("Mur")}</h2>
                    <button type="button" class="btn" data-testid="led-del-wall" on:click=remove_wall>{tr("Supprimer le mur")}</button></div>
                <div class="concept-rows" data-testid="led-inspector">
                    <label class="concept-row"><span class="grow">{tr("Nom du mur")}</span>
                        <input class="field" data-testid="led-i-name" prop:value=name
                            on:change=move |e| { let v = event_target_value(&e); if !v.trim().is_empty() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.name = v.trim().to_string(); }); } } /></label>
                    <div class="concept-row"><span class="grow">{tr("Taille (panneaux)")}</span>
                        <input class="field" inputmode="numeric" data-testid="led-i-cols" aria-label=tr("Colonnes") prop:value=wc.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() {
                                let mut cleared = false;
                                edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { let r = w.rows; cleared = w.resize(n, r); });
                                size_note.set(cleared.then(|| tr("Les circuits dessin\u{e9}s \u{e0} la main ont \u{e9}t\u{e9} remis au sch\u{e9}ma choisi.").to_string()));
                            } } />
                        <input class="field" inputmode="numeric" data-testid="led-i-rows" aria-label=tr("Rang\u{e9}es") prop:value=wr.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() {
                                let mut cleared = false;
                                edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { let c = w.cols; cleared = w.resize(c, n); });
                                size_note.set(cleared.then(|| tr("Les circuits dessin\u{e9}s \u{e0} la main ont \u{e9}t\u{e9} remis au sch\u{e9}ma choisi.").to_string()));
                            } } /></div>
                    {move || size_note.get().map(|n| view! { <p class="muted small" data-testid="led-size-note">{n}</p> })}
                    <label class="concept-row"><span class="grow">{tr("Type de panneau")}</span>
                        <select class="field" data-testid="led-i-ptype"
                            on:change=move |e| { if let Ok(i) = event_target_value(&e).parse::<usize>() { edit(ctl, parsed, |p| if i < p.panel_types.len() && let Some(w) = p.walls.get_mut(at) { w.panel_type = i; }); } }>{ptype_opts}</select></label>
                    <label class="concept-row"><span class="grow">{tr("Quincaillerie (g par panneau)")}</span>
                        <input class="field" inputmode="numeric" data-testid="led-i-xg" prop:value=xg.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.extra_grams_per_panel = n; }); } } /></label>
                    <label class="concept-row"><span class="grow">{tr("Couleur du mur (hex)")}</span>
                        <span class="led-swatch" style:background=format!("#{hex}")></span><input class="field mono" data-testid="led-i-color" maxlength="6" prop:value=hex.clone()
                            on:change=move |e| { let v = event_target_value(&e).trim().trim_start_matches('#').to_string(); if v.len() == 6 && v.chars().all(|c| c.is_ascii_hexdigit()) { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.color_hex = v.to_uppercase(); }); } } /></label>
                    <label class="concept-row"><span class="grow">{tr("Mur suspendu")}</span>
                        <input type="checkbox" data-testid="led-i-flown" prop:checked=flown
                            on:change=move |e| { let on = event_target_checked(&e); edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.flown = on; }); } /></label>
                </div>
                <div class="pane-head"><h2>{tr("C\u{e2}blage")}</h2></div>
                <div class="concept-rows">
                    <label class="concept-row"><span class="grow">{tr("Processeur")}</span>
                        <select class="field" data-testid="led-i-proc"
                            on:change=move |e| { let v = event_target_value(&e).parse::<u32>().ok(); edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.processor = v; }); }>{proc_opts}</select></label>
                    <label class="concept-row"><span class="grow">{tr("Diviser le mur")}</span>
                        <select class="field" data-testid="led-i-split" aria-label=tr("Diviser le mur")
                            on:change=move |e| {
                                let v = event_target_value(&e);
                                let Some((axis, n)) = (match v.as_str() {
                                    "c1" => Some((Axis::Columns, 1)),
                                    "c2" => Some((Axis::Columns, 2)),
                                    "c3" => Some((Axis::Columns, 3)),
                                    "c4" => Some((Axis::Columns, 4)),
                                    "r2" => Some((Axis::Rows, 2)),
                                    "r3" => Some((Axis::Rows, 3)),
                                    _ => None,
                                }) else { return };
                                split_error.set(None);
                                edit(ctl, parsed, |p| match split_edit::split_wall(p, at, n, axis) {
                                    Ok(()) => {
                                        let rep = analyze(p);
                                        canvas::place_wall(p, &rep, at);
                                    }
                                    Err(SplitError::NeedProcessors(m)) => split_error.set(Some(format!("{} {m}", tr("Processeurs \u{e0} ajouter :")))),
                                    Err(SplitError::TooSmall) => split_error.set(Some(tr("Mur trop petit pour cette division.").to_string())),
                                    Err(_) => {}
                                });
                            }>
                            <option value="">"\u{2014}"</option>
                            <option value="c2">{tr("2 processeurs, gauche / droite")}</option>
                            <option value="c3">{tr("3 processeurs, gauche / droite")}</option>
                            <option value="c4">{tr("4 processeurs, gauche / droite")}</option>
                            <option value="r2">{tr("2 processeurs, haut / bas")}</option>
                            <option value="r3">{tr("3 processeurs, haut / bas")}</option>
                            <option value="c1">{tr("Tout au processeur principal")}</option>
                        </select></label>
                    {move || split_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="led-split-error">{e}</p> })}
                    <label class="concept-row"><span class="grow">{tr("Circuit de donn\u{e9}es")}</span>
                        <select class="field" data-testid="led-i-datapat"
                            on:change=move |e| { if let Some(pr) = event_target_value(&e).parse::<usize>().ok().and_then(|i| PatternPreset::ALL.get(i).copied()) { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.data.pattern.preset = pr; }); } }>{preset_opts(dp)}</select></label>
                    <label class="concept-row"><span class="grow">{tr("Circuit d\u{2019}alimentation")}</span>
                        <select class="field" data-testid="led-i-powpat"
                            on:change=move |e| { if let Some(pr) = event_target_value(&e).parse::<usize>().ok().and_then(|i| PatternPreset::ALL.get(i).copied()) { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.power.pattern.preset = pr; }); } }>{preset_opts(pp)}</select></label>
                </div>
                <div class="pane-head"><h2>{tr("Position")}</h2></div>
                <div class="concept-rows">
                    <div class="concept-row"><span class="grow">{tr("Position sur la toile")}</span>
                        <input class="field" inputmode="numeric" data-testid="led-i-cx" aria-label="X" prop:value=cx.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<i64>() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.canvas_x = n; }); } } />
                        <input class="field" inputmode="numeric" data-testid="led-i-cy" aria-label="Y" prop:value=cy.to_string()
                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<i64>() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.canvas_y = n; }); } } /></div>
                    <div class="concept-row tall"><span class="grow">{tr("Position dans l\u{2019}espace (po)")}</span>
                        {[("x", 0usize), ("y", 1), ("z", 2)].into_iter().map(|(k, i)| view! {
                            <input class="field" inputmode="decimal" data-testid=format!("led-i-pos-{k}") aria-label=k.to_uppercase()
                                prop:value=fmt_in(pos[i])
                                on:change=move |e| { if let Ok(v) = event_target_value(&e).trim().parse::<f64>() { edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.position[i] = (v * 25_400.0).round() as i64; }); } } />
                        }).collect_view()}</div>
                    <div class="concept-row tall"><span class="grow">{tr("Rotation (\u{b0}) : lacet, tangage, roulis")}</span>
                        {[("yaw", 0usize), ("pitch", 1), ("roll", 2)].into_iter().map(|(k, i)| view! {
                            <input class="field" inputmode="decimal" data-testid=format!("led-i-{k}") aria-label=k
                                prop:value=fmt_deg(ang[i])
                                on:change=move |e| { if let Ok(v) = event_target_value(&e).trim().parse::<f64>() { let m = (v.clamp(-360.0, 360.0) * 1000.0).round() as i32; edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { match i { 0 => w.yaw_mdeg = m, 1 => w.pitch_mdeg = m, _ => w.roll_mdeg = m } }); } } />
                        }).collect_view()}</div>
                    <label class="concept-row"><span class="grow">{if hinge_mixed { tr("Courbe : angle entre colonnes (\u{b0}, valeurs mixtes)") } else { tr("Courbe : angle entre colonnes (\u{b0})") }}</span>
                        <input class="field" inputmode="decimal" data-testid="led-i-hinge" prop:value=fmt_deg(hinge)
                            on:change=move |e| { if let Ok(v) = event_target_value(&e).trim().parse::<f64>() { let m = (v.clamp(-45.0, 45.0) * 1000.0).round() as i32; edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.col_angles = if m == 0 { Vec::new() } else { vec![m; w.cols.saturating_sub(1) as usize] }; }); } } /></label>
                    <details data-testid="led-hinges">
                        <summary>{tr("Angles par charni\u{e8}re")}</summary>
                        <p class="muted small">{tr("Angle apr\u{e8}s chaque colonne et apr\u{e8}s chaque rang\u{e9}e, en degr\u{e9}s (positif : concave, vers le public).")}</p>
                        {(0..wc.saturating_sub(1) as usize).map(|i| { let a = col_ang.get(i).copied().unwrap_or(0); view! {
                            <label class="concept-row"><span class="grow">{format!("{} {}\u{2013}{}", tr("Colonnes"), i + 1, i + 2)}</span>
                                <input class="field" inputmode="decimal" data-testid=format!("led-i-colhinge-{i}") prop:value=fmt_deg(a)
                                    on:change=move |e| { if let Ok(v) = event_target_value(&e).trim().parse::<f64>() { let m = (v.clamp(-90.0, 90.0) * 1000.0).round() as i32; edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.set_col_angle(i, m); }); } } /></label>
                        } }).collect_view()}
                        {(0..wr.saturating_sub(1) as usize).map(|i| { let a = row_ang.get(i).copied().unwrap_or(0); view! {
                            <label class="concept-row"><span class="grow">{format!("{} {}\u{2013}{}", tr("Rang\u{e9}es"), i + 1, i + 2)}</span>
                                <input class="field" inputmode="decimal" data-testid=format!("led-i-rowhinge-{i}") prop:value=fmt_deg(a)
                                    on:change=move |e| { if let Ok(v) = event_target_value(&e).trim().parse::<f64>() { let m = (v.clamp(-90.0, 90.0) * 1000.0).round() as i32; edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.set_row_angle(i, m); }); } } /></label>
                        } }).collect_view()}
                    </details>
                    <details data-testid="led-rig">
                        <summary>{format!("{} ({})", tr("Gr\u{e9}ement"), rig.len())}</summary>
                        <p class="muted small">{tr("Quincaillerie de la structure : un point d\u{2019}attache tous les N colonnes (ou colonnes choisies), avec poids ajout\u{e9} au mur et \u{e0} la liste de mat\u{e9}riel.")}</p>
                        {rig.iter().cloned().enumerate().map(|(i, it)| {
                            let qty = it.quantity(&wall_for_rig);
                            let cols_text = it.columns_text();
                            view! {
                                <div class="concept-rows" data-testid=format!("led-rig-{i}")>
                                    <label class="concept-row"><span class="grow">{tr("Nom")}</span>
                                        <input class="field" data-testid=format!("led-rig-{i}-name") prop:value=it.name.clone()
                                            on:change=move |e| { let v = event_target_value(&e); edit(ctl, parsed, |p| if let Some(r) = p.walls.get_mut(at).and_then(|w| w.rig.get_mut(i)) { r.name = v.trim().to_string(); }); } /></label>
                                    <label class="concept-row"><span class="grow">{tr("Un point tous les N colonnes")}</span>
                                        <input class="field" inputmode="numeric" data-testid=format!("led-rig-{i}-every") prop:value=it.every.to_string()
                                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| if let Some(r) = p.walls.get_mut(at).and_then(|w| w.rig.get_mut(i)) { r.every = n.max(1); }); } } /></label>
                                    <label class="concept-row"><span class="grow">{tr("Pi\u{e8}ces par point")}</span>
                                        <input class="field" inputmode="numeric" data-testid=format!("led-rig-{i}-per") prop:value=it.per_point.to_string()
                                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| if let Some(r) = p.walls.get_mut(at).and_then(|w| w.rig.get_mut(i)) { r.per_point = n.max(1); }); } } /></label>
                                    <label class="concept-row"><span class="grow">{tr("Poids unitaire (g)")}</span>
                                        <input class="field" inputmode="numeric" data-testid=format!("led-rig-{i}-grams") prop:value=it.grams.to_string()
                                            on:change=move |e| { if let Ok(n) = event_target_value(&e).trim().parse::<u32>() { edit(ctl, parsed, |p| if let Some(r) = p.walls.get_mut(at).and_then(|w| w.rig.get_mut(i)) { r.grams = n; }); } } /></label>
                                    <label class="concept-row"><span class="grow">{tr("Colonnes choisies (vide = automatique)")}</span>
                                        <input class="field mono" data-testid=format!("led-rig-{i}-cols") prop:value=cols_text
                                            on:change=move |e| { let t = event_target_value(&e); let cols = wc;
                                                match RigItem::parse_columns(&t, cols) {
                                                    Ok(c) => { rig_note.set(None); edit(ctl, parsed, |p| if let Some(r) = p.walls.get_mut(at).and_then(|w| w.rig.get_mut(i)) { r.columns = c; }); }
                                                    Err(_) => rig_note.set(Some(tr("Num\u{e9}ros de colonne invalides : utilisez des nombres entre 1 et le nombre de colonnes.").to_string())),
                                                } } /></label>
                                    <div class="concept-row"><span class="grow mono" data-testid=format!("led-rig-{i}-qty")>{format!("{} \u{d7}", qty)}</span>
                                        <button class="btn" data-testid=format!("led-rig-{i}-del")
                                            on:click=move |_| edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) && i < w.rig.len() { w.rig.remove(i); })>{tr("Retirer")}</button></div>
                                </div>
                            }
                        }).collect_view()}
                        {move || rig_note.get().map(|n| view! { <p class="muted small" data-testid="led-rig-note">{n}</p> })}
                        <button class="btn" data-testid="led-rig-add"
                            on:click=move |_| edit(ctl, parsed, |p| if let Some(w) = p.walls.get_mut(at) { w.rig.push(RigItem::new(&format!("{} {}", tr("Barre de suspension"), w.rig.len() + 1))); })>{tr("Ajouter une pi\u{e8}ce de gr\u{e9}ement")}</button>
                    </details>
                </div>
            }
        });
        view! {
            {inspector}
            <crate::ledwall_revisions::Revisions ctl=ctl parsed=parsed />
        }
        .into_any()
    };

    // Problems come first in the right panel, whatever the drawing on show.
    let checks = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let lang = text_lang();
        if rep.findings.is_empty() {
            return ().into_any();
        }
        let items = rep
            .findings
            .iter()
            .map(|f| {
                let cls = match f.level {
                    Level::Error => "chip bad mini",
                    Level::Warning => "chip warn mini",
                    Level::Info => "chip mini",
                };
                let msg = text::finding_text(f, &p, lang);
                view! { <li><span class=cls>{text::level_name(f.level, lang)}</span><span class="grow">{msg}</span></li> }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("V\u{e9}rifications")}</h2></div>
            <ul class="cw-list led-findings" data-testid="led-findings">{items}</ul>
        }
        .into_any()
    };

    let totals = move || {
        let (Some(Ok(_)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let t = &rep.totals;
        view! {
            <dl class="led-totals" data-testid="led-totals" aria-label=tr("Totaux")>
                <div><dt>{tr("Panneaux")}</dt><dd>{t.panels}</dd></div>
                <div><dt>{tr("Pixels")}</dt><dd>{grouped(t.pixels)}</dd></div>
                <div><dt>{tr("Poids")}</dt><dd>{crate::i18n::decimal(format!("{:.1} kg", t.grams as f64 / 1000.0))}</dd></div>
                <div><dt>{tr("Puissance max")}</dt><dd>{crate::i18n::decimal(format!("{:.2} kW", t.w_max as f64 / 1000.0))}</dd></div>
                <div><dt>{tr("Circuits")}</dt><dd>{t.circuits}</dd></div>
                <div><dt>{tr("Circuits de donn\u{e9}es")}</dt><dd>{t.data_runs}</dd></div>
                {rep.findings.is_empty().then(|| view! { <span class="chip ok" data-testid="led-no-findings">{tr("Aucun probl\u{e8}me d\u{e9}tect\u{e9}.")}</span> })}
            </dl>
        }
        .into_any()
    };

    let bottom = move || {
        let (Some(Ok(p)), Some(rep)) = (parsed.get(), report.get()) else {
            return ().into_any();
        };
        let lang = text_lang();
        let all: Vec<usize> = (0..p.walls.len()).collect();
        match tab.get() {
            Tab::Procs => {
                let rows = p
                    .processors
                    .iter()
                    .filter_map(|pr| rep.processors.get(&pr.id).map(|r| (pr, r)))
                    .flat_map(|(pr, r)| {
                        let name = pr.name.clone();
                        let cap = r.port_capacity;
                        let slots = r.slots.len();
                        r.ports.iter().map(move |(port, l)| {
                            let load = (l.pixels * 1000).checked_div(cap).unwrap_or(0);
                            view! { <tr><td>{name.clone()}</td><td class="mono">{*port + 1}</td><td class="mono">{l.panels}</td><td class="mono">{l.pixels}</td><td class="mono">{cap}</td><td class="mono">{crate::i18n::decimal(format!("{:.1} %", load as f64 / 10.0))}</td><td class="mono">{slots}</td></tr> }
                        })
                    })
                    .collect_view();
                view! {
                    <table class="table" data-testid="led-procs"><thead><tr><th>{tr("Processeur")}</th><th>{tr("Port")}</th><th>{tr("Panneaux")}</th><th>{tr("Pixels")}</th><th>{tr("Capacit\u{e9}")}</th><th>{tr("Charge")}</th><th>{tr("Fen\u{ea}tres canevas")}</th></tr></thead><tbody>{rows}</tbody></table>
                }.into_any()
            }
            Tab::Data => {
                let rows = all
                    .iter()
                    .filter_map(|i| rep.walls.get(i).map(|w| (*i, w)))
                    .flat_map(|(i, w)| {
                        let name = p.walls.get(i).map(|w| w.name.clone()).unwrap_or_default();
                        w.data_runs.iter().map(move |d| {
                            view! { <tr><td>{name.clone()}</td><td class="mono">{d.label.clone()}</td><td class="mono">{d.cells.len()}</td><td class="mono">{d.pixels}</td><td class="mono">{crate::i18n::decimal(format!("{:.1} %", d.load_permille as f64 / 10.0))}</td></tr> }
                        })
                    })
                    .collect_view();
                view! { <table class="table" data-testid="led-data"><thead><tr><th>{tr("Mur")}</th><th>{tr("Port")}</th><th>{tr("Panneaux")}</th><th>{tr("Pixels")}</th><th>{tr("Charge")}</th></tr></thead><tbody>{rows}</tbody></table> }.into_any()
            }
            Tab::Power => {
                let rows = all
                    .iter()
                    .filter_map(|i| rep.walls.get(i).map(|w| (*i, w)))
                    .flat_map(|(i, w)| {
                        let name = p.walls.get(i).map(|w| w.name.clone()).unwrap_or_default();
                        w.power_runs.iter().map(move |r| {
                            view! { <tr><td>{name.clone()}</td><td class="mono">{r.label.clone()}</td><td class="mono">{r.phase.clone().unwrap_or_default()}</td><td class="mono">{r.cells.len()}</td><td class="mono">{crate::i18n::decimal(format!("{:.1} A", r.milliamps as f64 / 1000.0))}</td></tr> }
                        })
                    })
                    .collect_view();
                view! { <table class="table" data-testid="led-power"><thead><tr><th>{tr("Mur")}</th><th>{tr("Circuit")}</th><th>{tr("Phase")}</th><th>{tr("Panneaux")}</th><th>{tr("Courant")}</th></tr></thead><tbody>{rows}</tbody></table> }.into_any()
            }
            Tab::Cables => {
                let units = p.settings.units;
                let rows = schedule::cables(&p, &rep, &all)
                    .into_iter()
                    .map(|c| {
                        let len = c.length.map_or("\u{2014}".to_string(), |l| {
                            let s = labels::length_text(l.um(), units);
                            if c.length_estimated { format!("{s} \u{2191}") } else { s }
                        });
                        let note = labels::note_text(&c.note, lang);
                        view! { <tr><td>{c.wall.clone()}</td><td class="mono">{c.run.clone()}</td><td>{labels::medium_name(c.medium, lang)}</td><td class="mono">{c.from.clone()}</td><td class="mono">{c.to.clone()}</td><td class="mono">{len}</td><td>{note}</td></tr> }
                    })
                    .collect_view();
                view! { <table class="table" data-testid="led-cables"><thead><tr><th>{tr("Mur")}</th><th>{tr("Circuit")}</th><th>{tr("Type")}</th><th>{tr("De")}</th><th>{tr("\u{c0}")}</th><th>{tr("Longueur")}</th><th>{tr("Note")}</th></tr></thead><tbody>{rows}</tbody></table> }.into_any()
            }
            Tab::Slices => {
                let slice_rows = comp::slices(&p, &rep)
                    .into_iter()
                    .map(|s| view! { <tr><td>{p.walls.get(s.wall).map(|w| w.name.clone()).unwrap_or_default()}</td><td class="mono">{s.tag.clone()}</td><td class="mono">{format!("{},{}", s.comp_x, s.comp_y)}</td><td class="mono">{format!("{}\u{d7}{}", s.w, s.h)}</td><td>{s.processor.and_then(|id| p.processor(Some(id))).map_or_else(|| "\u{2014}".to_string(), |x| x.name.clone())}</td><td class="mono">{match s.output { Some(o) => format!("{} \u{b7} {}", s.server.and_then(|id| p.servers.iter().find(|x| x.id == id)).map_or(String::new(), |x| x.name.clone()), o), None => "\u{2014}".into() }}</td><td class="mono">{match (s.desktop_x, s.desktop_y) { (Some(x), Some(y)) => format!("{x},{y}"), _ => "\u{2014}".into() }}</td></tr> })
                    .collect_view();
                view! { <table class="table" data-testid="led-comp-slices"><thead><tr><th>{tr("Mur")}</th><th>{tr("Tranche")}</th><th>{tr("Position")}</th><th>{tr("Taille")}</th><th>{tr("Processeur")}</th><th>{tr("Serveur \u{b7} sortie")}</th><th>{tr("Bureau")}</th></tr></thead><tbody>{slice_rows}</tbody></table> }.into_any()
            }
            Tab::Records => {
                let filter = labels::Filter::for_template(&chosen_template(&p, label_tpl.get()));
                let recs = labels::records(&p, &rep, &filter, lang);
                let n = recs.len();
                let rows = recs
                    .iter()
                    .take(60)
                    .enumerate()
                    .map(|(i, r)| {
                        let c = &r.line;
                        view! { <tr class="clickable" class:sel=move || label_rec.get() == i on:click=move |_| label_rec.set(i)><td>{c.wall.clone()}</td><td class="mono">{c.run.clone()}</td><td class="mono">{c.from.clone()}</td><td class="mono">{c.to.clone()}</td><td class="mono">{r.copy}</td></tr> }
                    })
                    .collect_view();
                view! {
                    <table class="table" data-testid="led-labels"><thead><tr><th>{tr("Mur")}</th><th>{tr("Circuit")}</th><th>{tr("De")}</th><th>{tr("\u{c0}")}</th><th>{tr("Copie")}</th></tr></thead><tbody>{rows}</tbody></table>
                    {(n > 60).then(|| view! { <p class="muted small" data-testid="led-labels-count">{format!("{} {}", n, tr("\u{e9}tiquettes (aper\u{e7}u des 60 premi\u{e8}res)"))}</p> })}
                }.into_any()
            }
            Tab::Parts => {
                let rows = schedule::bom(&p, &rep, &all, 5)
                    .into_iter()
                    .map(|b| {
                        let cat = text::category_name(b.category, lang);
                        view! { <tr><td>{cat}</td><td>{text::bom_text(&b.item, lang)}</td><td class="mono">{b.qty}</td><td class="mono">{b.spares}</td><td class="mono">{b.total()}</td></tr> }
                    })
                    .collect_view();
                view! { <table class="table" data-testid="led-parts"><thead><tr><th>{tr("Cat\u{e9}gorie")}</th><th>{tr("Article")}</th><th>{tr("Qt\u{e9}")}</th><th>{tr("Pi\u{e8}ces de rechange")}</th><th>{tr("Total")}</th></tr></thead><tbody>{rows}</tbody></table> }.into_any()
            }
        }
    };
    let views = [
        (View::Wall, "led-tab-wall", tr("Carte 2D")),
        (View::Scene, "led-tab-view3d", tr("3D")),
        (View::Comp, "led-tab-comp", tr("Comp et masque")),
        (View::Canvas, "led-tab-canvas", tr("Carte processeur")),
        (View::Resources, "led-tab-resources", tr("Ressources")),
        (View::Labels, "led-tab-labels", tr("\u{c9}tiquettes")),
    ]
    .into_iter()
    .map(|(v, id, l)| {
        view! { <button type="button" class="cw-tab" data-testid=id
        aria-pressed=move || if view.get() == v { "true" } else { "false" }
        on:click=move |_| {
            view.set(v);
            // The table that goes with the drawing.
            match v {
                View::Comp => tab.set(Tab::Slices),
                View::Canvas => tab.set(Tab::Procs),
                View::Labels => tab.set(Tab::Records),
                View::Wall | View::Scene | View::Resources => {}
            }
        }>{l}</button> }
    })
    .collect_view();
    let tabs = [
        (Tab::Data, "led-tab-data", tr("Donn\u{e9}es")),
        (Tab::Power, "led-tab-power", tr("Alimentation")),
        (Tab::Procs, "led-tab-procs", tr("Processeurs")),
        (Tab::Cables, "led-tab-cables", tr("C\u{e2}bles")),
        (Tab::Records, "led-tab-records", tr("Liste d\u{2019}\u{e9}tiquettes")),
        (Tab::Slices, "led-tab-slices", tr("Tranches")),
        (Tab::Parts, "led-tab-parts", tr("Nomenclature")),
    ]
    .into_iter()
    .map(|(t, id, l)| {
        view! { <button type="button" class="cw-tab" data-testid=id
            aria-pressed=move || if tab.get() == t { "true" } else { "false" } on:click=move |_| tab.set(t)>{l}</button> }
    })
    .collect_view();

    view! {
        <div class="concept-ws led-ws" data-testid="section-videoled">
            {move || match parsed.get() {
                None => view! {
                    <section class="cw-pane cw-centre led-span">
                        <div class="led-start">
                            <div class="start-name">
                                <h2>{tr("Vid\u{e9}o et LED")}</h2>
                                <p class="muted">{tr("Ce projet n\u{2019}a pas encore de mur LED.")}</p>
                            </div>
                            <button type="button" class="btn primary" data-testid="led-create" disabled=move || ctl.busy.get() on:click=create>{tr("Nouveau mur LED")}</button>
                            <LedImport ctl=ctl has_project=false />
                        </div>
                    </section>
                }.into_any(),
                Some(Err(e)) => view! {
                    <section class="cw-pane cw-centre led-span">
                        <div class="cw-canvas"><p role="alert" class="blockers" data-testid="led-bad">{format!("{} {e}", tr("Projet LED illisible :"))}</p></div>
                    </section>
                }.into_any(),
                Some(Ok(_)) => view! {
                    <section class="cw-pane cw-left" aria-label=tr("Murs et processeurs")>{left}</section>
                    <section class="cw-pane cw-centre">
                        <div class="pane-head"><div class="cw-tabs">{views.clone()}</div><div class="led-wall-facts">{wall_facts}</div></div>
                        {move || match view.get() {
                            View::Wall => wall_map().into_any(),
                            View::Scene => scene_view().into_any(),
                            View::Comp => comp_view().into_any(),
                            View::Canvas => canvas_view().into_any(),
                            View::Labels => label_view().into_any(),
                            View::Resources => resources().into_any(),
                        }}
                        {totals}
                    </section>
                    <section class="cw-pane cw-right" aria-label=tr("Inspecteur")>
                        {checks}
                        {move || match view.get() {
                            View::Comp => comp_panel().into_any(),
                            View::Labels => label_panel().into_any(),
                            _ => right().into_any(),
                        }}
                    </section>
                    <div class="cw-bottom led-bottom">
                        <div class="cw-tabs" role="tablist">{tabs.clone()}
                            {move || {
                                let kind = match tab.get() {
                                    Tab::Cables => Some("cables"),
                                    Tab::Records => Some("labels"),
                                    Tab::Parts => Some("parts"),
                                    _ => None,
                                };
                                // Label exports carry the template chosen on the Labels tab.
                                let kind_for = move |k: &str| {
                                    match parsed.get_untracked() {
                                        Some(Ok(p)) if k.starts_with("labels") => format!("{k}:{}", chosen_template(&p, label_tpl.get_untracked()).id),
                                        _ => k.to_string(),
                                    }
                                };
                                let sheet_pdf = (tab.get() == Tab::Records).then(|| view! {
                                    <button type="button" class="btn" data-testid="led-export-labels-pdf"
                                        disabled=move || ctl.busy.get() on:click=move |_| ctl.on_export_led.run(kind_for("labels-pdf"))>{tr("\u{c9}tiquettes (PDF)")}</button>
                                });
                                let pix = view! {
                                    <button type="button" class="btn" data-testid="led-export-pixelmap"
                                        disabled=move || ctl.busy.get() on:click=move |_| ctl.on_export_led.run("pixelmap".into())>{tr("Carte de pixels (SVG)")}</button>
                                };
                                let csv = kind.map(|k| view! {
                                    <button type="button" class="btn" data-testid=format!("led-export-{k}")
                                        disabled=move || ctl.busy.get() on:click=move |_| ctl.on_export_led.run(kind_for(k))>{tr("Exporter en CSV")}</button>
                                });
                                let pdf = view! {
                                    <button type="button" class="btn" data-testid="led-export-drawings"
                                        disabled=move || ctl.busy.get() on:click=move |_| ctl.on_export_led.run("drawings".into())>{tr("Jeu de dessins (PDF)")}</button>
                                };
                                view! { <span class="led-exports">{csv}{sheet_pdf}{pix}{pdf}</span> }
                            }}
                            {move || ctl.led_export.get().map(|r| match r {
                                Ok(x) => view! { <span class="muted small mono" data-testid="led-export-done">{format!("{} {}", tr("Export\u{e9} :"), x.path)}</span> }.into_any(),
                                Err(e) => view! { <span role="alert" class="blockers" data-testid="led-export-error">{e}</span> }.into_any(),
                            })}
                        </div>
                        <div class="led-table">{bottom}</div>
                    </div>
                }.into_any(),
            }}
            {move || ctl.led_error.get().map(|e| view! { <p role="alert" class="blockers app-error">{e}</p> })}
        </div>
    }
    .into_any()
}

fn edit_or_create(ctl: ProjectCtl, parsed: Memo<Option<Result<LedProject, String>>>) {
    if parsed.get_untracked().is_none()
        && let Ok(j) = serde_json::to_string(&starter())
    {
        ctl.on_set_led_project.run(Some(j));
    }
}

/// Open a ledwalltool `.ledwall` file: its path, an explicit replace tick when LED data exists, and
/// the list of what the planner did not carry over.
#[component]
fn LedImport(ctl: ProjectCtl, has_project: bool) -> impl IntoView {
    let path = RwSignal::new(String::new());
    let replace = RwSignal::new(false);
    let go = move |_| {
        let p = path.get_untracked().trim().to_string();
        if !p.is_empty() {
            ctl.on_import_ledwall.run((p, replace.get_untracked()));
        }
    };
    // Sample projects ship with the planner; they go through the same import as a user's file.
    let sample_buttons = cablepath_ledwall::examples::SAMPLES
        .iter()
        .map(|(name, text)| {
            let text: &'static str = text;
            let walls = cablepath_ledwall::import::import_ledwall(text)
                .map(|r| {
                    let sizes: Vec<String> = r
                        .project
                        .walls
                        .iter()
                        .map(|w| format!("{} {}\u{d7}{}", w.name, w.cols, w.rows))
                        .collect();
                    sizes.join(", ")
                })
                .unwrap_or_default();
            let name: &'static str = name;
            view! {
                <li><button type="button" class="nav-row" data-testid="led-sample"
                    disabled=move || ctl.busy.get() || (has_project && !replace.get())
                    on:click=move |_| {
                        if let Ok(rep) = cablepath_ledwall::import::import_ledwall(text)
                            && let Ok(j) = serde_json::to_string(&rep.project)
                        {
                            ctl.on_set_led_project.run(Some(j));
                        }
                    }><span>{name}</span><span class="muted">{walls}</span></button></li>
            }
        })
        .collect_view();
    // The system file window exists only in the desktop build.
    let browse = move |_| {
        #[cfg(feature = "tauri")]
        leptos::task::spawn_local(async move {
            if let Ok(Some(p)) = crate::api::pick_path("ledwall").await {
                path.set(p.clone());
                ctl.on_import_ledwall.run((p, replace.get_untracked()));
            }
        });
    };
    let form = view! {
        <div class="led-import" data-testid="led-import">
            {has_project.then(|| view! {
                <label><input type="checkbox" data-testid="led-import-replace" prop:checked=move || replace.get()
                    on:change=move |e| replace.set(event_target_checked(&e)) />{tr("Remplacer les murs LED existants")}</label>
            })}
            <button type="button" class="btn" data-testid="led-import-browse" disabled=move || ctl.busy.get() on:click=browse
                title=tr("Importer un fichier .ledwall (LED Wall Tool). L\u{2019}original est conserv\u{e9} dans le projet.")>{tr("Ouvrir un fichier .ledwall")}</button>
            <details class="by-path">
                <summary>{tr("Saisir l'emplacement du fichier")}</summary>
                <input class="field mono" data-testid="led-import-path" placeholder=tr("Chemin du fichier .ledwall") aria-label=tr("Chemin du fichier .ledwall")
                    prop:value=move || path.get() on:input=move |e| path.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="led-import-go" disabled=move || ctl.busy.get() on:click=go>{tr("Importer")}</button>
            </details>
            <div class="recent">
                <h3>{tr("Exemples de LED Wall Tool")}</h3>
                <ul data-testid="led-samples">{sample_buttons}</ul>
            </div>
            {move || {
                let n = ctl.led_import_notes.get();
                (!n.is_empty()).then(|| view! {
                    <div data-testid="led-import-notes">
                        <p class="muted small">{tr("Non repris par le planificateur :")}</p>
                        <ul class="cw-list">{n.into_iter().map(|x| view! { <li>{x}</li> }).collect_view()}</ul>
                    </div>
                })
            }}
        </div>
    };
    if has_project {
        view! { <details class="led-import-more"><summary>{tr("Importer")}</summary>{form}</details> }.into_any()
    } else {
        form.into_any()
    }
}
