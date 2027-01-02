//! Drawing workspace pieces around the canvas: the tool bar, the context
//! panel for a selected drawing object and the drawing information panel.
//! Display and selection only: nothing here measures anything.

use crate::canvas;
use crate::i18n::tr;
use crate::icons;
use crate::keymap::Action;
use crate::palette::CommandId;
use crate::workspace_state::{Section, Selection, Tool, Workspace};
use cablepath_app_dto::PlanDto;
use leptos::prelude::*;

/// Switch tool. Leaving the Route tool drops the clicks picked so far;
/// entering it starts a fresh pick list.
pub fn set_tool(ws: Workspace, picks: RwSignal<Vec<String>>, tool: Tool) {
    if ws.tool.get_untracked() != tool {
        picks.set(Vec::new());
        ws.calib.set(Vec::new());
        ws.pick_cursor.set(None);
        // Starting a cable path: say first which department it is for.
        if tool == Tool::Route
            && !ws.scope_chosen.get_untracked()
            && !ws.departments.with_untracked(Vec::is_empty)
        {
            ws.dept_prompt_start.set(true);
            ws.dept_prompt.set(true);
        }
    }
    ws.tool.set(tool);
}

/// Backspace / "Retirer": drop the pick before the insertion cursor.
fn remove_before_cursor(ws: Workspace, picks: RwSignal<Vec<String>>) {
    let cursor = ws.pick_cursor.get_untracked();
    picks.update(|p| {
        ws.pick_cursor
            .set(crate::pick_edit::remove_before(p, cursor))
    });
}

/// Handles for the Calibrate tool, present only with a saved project.
#[derive(Clone, Copy)]
pub struct CalibrateCtl {
    /// (point A, point B, typed distance) sent to `ws_calibrate_drawing`.
    pub on_apply: Callback<([f64; 2], [f64; 2], String)>,
    pub measurement: RwSignal<cablepath_app_dto::MeasurementSettingsDto>,
    pub error: RwSignal<Option<String>>,
    pub busy: RwSignal<bool>,
}

/// What a calibration would give, before it is applied: the drawing
/// distance between the picks and the resulting scale, through the shared
/// measurement service (the core recomputes it on apply). A bare number
/// uses the project's input unit.
pub fn calibration_preview(
    a: [f64; 2],
    b: [f64; 2],
    typed: &str,
    settings: &cablepath_app_dto::MeasurementSettingsDto,
) -> Result<String, String> {
    use cablepath_app_dto::units::measure::{
        Calibration, LengthFormat, LengthStyle, MeasurementSettings, Rounding,
    };
    let s = MeasurementSettings::try_from(settings)?;
    let known = s.parse(typed).map_err(|e| e.to_string())?;
    let c =
        Calibration::from_points((a[0], a[1]), (b[0], b[1]), &known).map_err(|e| e.to_string())?;
    let per = c.um_per_drawing_unit();
    let mm = per / 1_000.0;
    let inch = per / 25_400.0;
    let shown = s.format(known.length.um());
    let exact = cablepath_app_dto::units::measure::format_length(
        known.length.um(),
        &LengthFormat::METRES_MM
            .with_style(LengthStyle::Millimetres)
            .with_decimals(3)
            .with_rounding(Rounding::Nearest),
    );
    Ok(format!(
        "{:.3} {} = {} ({}) \u{b7} 1 {} = {mm:.4} mm = {inch:.5} in",
        c.drawing_distance,
        tr("unit\u{e9}s"),
        shown.marked(),
        exact.text,
        tr("unit\u{e9}")
    ))
}

/// Layer rows with a visibility box and the layer's colour: every layer of
/// the drawing once the viewer has read it, else the traceable layers only.
fn layer_items(ws: Workspace, fallback: Vec<String>) -> impl Fn() -> leptos::prelude::AnyView {
    move || {
        let rows: Vec<(String, Option<String>, u32)> = match ws.view.get() {
            Some(v) => v
                .layers
                .iter()
                .filter(|l| l.strokes > 0)
                .map(|l| (l.name.clone(), Some(l.color.clone()), l.strokes))
                .collect(),
            None => fallback.iter().map(|l| (l.clone(), None, 0)).collect(),
        };
        let needle = ws.layer_filter.get().trim().to_lowercase();
        rows.into_iter()
            .filter(|(l, _, _)| needle.is_empty() || l.to_lowercase().contains(&needle))
            .map(|(l, color, n)| {
                let (l1, l2, name) = (l.clone(), l.clone(), l.clone());
                view! {
                    <li><label>
                        <input type="checkbox" data-layer=l
                            prop:checked=move || ws.hidden_layers.with(|h| !h.contains(&l1))
                            on:change=move |_| toggle_layer(ws, &l2) />
                        {color.map(|c| view! { <i class="layer-sw" style:background=c></i> })}
                        <span class="mono small">{name}</span>
                        {(n > 0).then(|| view! { <span class="muted small">{n}</span> })}
                    </label></li>
                }
            })
            .collect_view()
            .into_any()
    }
}

/// Filter box and show/hide-all buttons above a layer list (a big DWG has
/// hundreds of layers). "All" acts on the layers the filter lets through.
#[component]
pub fn LayerTools(ws: Workspace) -> impl IntoView {
    let matching = move || -> Vec<String> {
        let needle = ws.layer_filter.get_untracked().trim().to_lowercase();
        ws.view.with_untracked(|v| {
            v.as_ref()
                .map(|v| {
                    v.layers
                        .iter()
                        .filter(|l| l.strokes > 0)
                        .filter(|l| needle.is_empty() || l.name.to_lowercase().contains(&needle))
                        .map(|l| l.name.clone())
                        .collect()
                })
                .unwrap_or_default()
        })
    };
    view! {
        <p class="row layer-tools">
            <input type="search" class="mono small" data-testid="layer-filter"
                placeholder=tr("Filtrer les calques\u{2026}") aria-label=tr("Filtrer les calques")
                prop:value=move || ws.layer_filter.get()
                on:input=move |ev| ws.layer_filter.set(event_target_value(&ev)) />
            <button type="button" class="link small" data-testid="layers-show-shown"
                on:click=move |_| {
                    let m = matching();
                    ws.hidden_layers.update(|h| h.retain(|l| !m.contains(l)));
                }>{tr("Tout afficher")}</button>
            <button type="button" class="link small" data-testid="layers-hide-shown"
                on:click=move |_| {
                    let m = matching();
                    ws.hidden_layers.update(|h| {
                        for l in m {
                            if !h.contains(&l) {
                                h.push(l);
                            }
                        }
                    });
                }>{tr("Tout masquer")}</button>
        </p>
    }
}

/// Show or hide a layer on the canvas (display only; tracing is unaffected).
pub fn toggle_layer(ws: Workspace, layer: &str) {
    ws.hidden_layers.update(|h| {
        if let Some(i) = h.iter().position(|l| l == layer) {
            h.remove(i);
        } else {
            h.push(layer.to_string());
        }
    });
}

/// True while the key event comes from a field that takes text (checkboxes,
/// radios and buttons do not count, so shortcuts keep working after a click).
#[cfg(target_arch = "wasm32")]
pub(crate) fn typing_in_field(ev: &leptos::web_sys::KeyboardEvent) -> bool {
    use leptos::wasm_bindgen::JsCast;
    use leptos::web_sys::{HtmlElement, HtmlInputElement};
    let Some(target) = ev.target() else {
        return false;
    };
    if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
        return !matches!(
            input.type_().as_str(),
            "checkbox" | "radio" | "button" | "submit" | "reset" | "range" | "color"
        );
    }
    target.dyn_ref::<HtmlElement>().is_some_and(|el| {
        matches!(el.tag_name().as_str(), "TEXTAREA" | "SELECT") || el.is_content_editable()
    })
}

/// Tooltip with the action's current key (`Sélection (V)`), from the keymap.
pub(crate) fn keyed_title(
    ws: Workspace,
    label: &'static str,
    action: Action,
) -> impl Fn() -> String {
    move || match ws.keymap.with(|km| km.labels(action)) {
        k if k.is_empty() => label.to_string(),
        k => format!("{label} ({k})"),
    }
}

/// `aria-keyshortcuts` value for the action's first key.
pub(crate) fn aria_keys(ws: Workspace, action: Action) -> impl Fn() -> String {
    move || {
        ws.keymap
            .with(|km| km.chords(action).first().map(|c| c.to_text()))
            .unwrap_or_default()
    }
}

/// Tool rail button: an icon; the name and the key are in the tooltip.
#[allow(clippy::too_many_arguments)]
fn tool_button(
    ws: Workspace,
    picks: RwSignal<Vec<String>>,
    tool: Tool,
    label: &'static str,
    short: &'static str,
    action: Action,
    testid: &'static str,
    icon: AnyView,
) -> impl IntoView {
    view! {
        <button type="button" class="tool" data-testid=testid aria-label=label
            title=keyed_title(ws, label, action) aria-keyshortcuts=aria_keys(ws, action)
            aria-pressed=move || (ws.tool.get() == tool).to_string()
            on:click=move |_| set_tool(ws, picks, tool)>
            {icon}
            <span class="tl">{short}</span>
        </button>
    }
}

/// Tool bar for the `tools` slot of the workspace toolbar row.
///
/// `vb` is the canvas view box shared with the plan view (`None` = fit).
/// `section` (when given) limits the keyboard shortcuts to the Drawings
/// section; shortcuts are always ignored while typing in a field.
#[component]
pub fn WorkspaceTools(
    ws: Workspace,
    picks: RwSignal<Vec<String>>,
    vb: RwSignal<Option<canvas::ViewBox>>,
    /// Drawing extents `[min_x, min_y, max_x, max_y]`, for zoom and fit.
    extents: [f64; 4],
    /// Layer names for the visibility popover.
    layers: Vec<String>,
    on_finish: Callback<()>,
    #[prop(optional)] section: Option<RwSignal<Section>>,
    /// Calibrate tool handles (saved project only; otherwise the button is
    /// shown disabled with the reason).
    #[prop(default = None)]
    calibrate: Option<CalibrateCtl>,
    /// Snap points of the drawing (orientation of an inserted shared run).
    #[prop(optional)]
    snaps: Vec<cablepath_app_dto::SnapDto>,
) -> impl IntoView {
    let snaps = StoredValue::new(snaps);
    // Insert a shared run at the cursor, walked from the end nearest the
    // point before it.
    let insert_run = move |run_id: String| {
        let Some(run) = ws
            .runs
            .with_untracked(|r| r.iter().find(|x| x.run_id == run_id).cloned())
        else {
            return;
        };
        let cursor = ws.pick_cursor.get_untracked();
        let prev = picks.with_untracked(|p| {
            let i = crate::pick_edit::insertion_index(p.len(), cursor);
            i.checked_sub(1).and_then(|j| p.get(j)).and_then(|id| {
                snaps.with_value(|s| {
                    ws.runs
                        .with_untracked(|r| crate::pick_edit::locate(id, s, r))
                })
            })
        });
        let reversed = crate::pick_edit::reversed_for(prev, &run.points);
        let id = cablepath_app_dto::picks::run_pick_id(&run.run_id, reversed);
        picks.update(|p| ws.pick_cursor.set(crate::pick_edit::insert(p, cursor, id)));
    };
    #[cfg(not(target_arch = "wasm32"))]
    let _ = (section, extents, vb);
    // The frame "100 %" refers to: the same one the plan draws (the viewer's
    // dense core once the whole drawing is read, else the traceable lines).
    // Using the line extents here made the zoom buttons jump out to a frame the
    // plan was not showing.
    #[cfg(target_arch = "wasm32")]
    let fit = move || {
        canvas::fit_view_box(
            ws.view
                .with_untracked(|v| v.as_ref().map_or(extents, |v| v.core)),
        )
    };
    #[cfg(target_arch = "wasm32")]
    let zoom_by = move |f: f64| {
        let fit = fit();
        let cur = vb.get_untracked().unwrap_or(fit);
        vb.set(Some(canvas::zoom_about(fit, cur, canvas::centre(cur), f)));
    };
    #[cfg(target_arch = "wasm32")]
    let reset_view = move || vb.set(None);
    // "Ajuster au dessin" from the command palette.
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if ws.fit_request.get() {
            vb.set(None);
            ws.fit_request.set(false);
        }
    });
    // Zoom buttons of the viewer bar.
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if let Some(f) = ws.zoom_request.get() {
            zoom_by(f);
            ws.zoom_request.set(None);
        }
    });
    let routing = move || ws.tool.get() == Tool::Route;
    let count = move || picks.with(Vec::len);
    let layers_open = RwSignal::new(false);
    let layer_rows = layer_items(ws, layers);
    let finish = move || {
        if count() >= 2 {
            on_finish.run(());
        }
    };

    #[cfg(target_arch = "wasm32")]
    {
        use leptos::wasm_bindgen::JsCast;
        use leptos::web_sys::{Element, HtmlElement};
        let key_handle = window_event_listener(leptos::ev::keydown, move |ev| {
            use crate::keymap::{Chord, Scope, dispatch};
            if ws.key_capture.get_untracked()
                || ws.palette_open.get_untracked()
                || ws.help_open.get_untracked()
            {
                return;
            }
            // Escape below reads `default_prevented` itself; any other key
            // already used elsewhere (a shortcut being recorded) is skipped.
            if ev.default_prevented() && ev.key() != "Escape" {
                return;
            }
            if section.is_some_and(|s| s.get_untracked() != Section::Drawings) {
                return;
            }
            let typing = typing_in_field(&ev);
            let ctrl = ev.ctrl_key() || ev.meta_key();
            let plain = !ctrl && !ev.alt_key();
            let on_button = ev
                .target()
                .and_then(|t| t.dyn_into::<HtmlElement>().ok())
                .is_some_and(|el| el.tag_name() == "BUTTON");
            let routing_now = ws.tool.get_untracked() == Tool::Route;
            // Fixed keys: never rebindable (see `keymap`).
            if plain && !typing {
                let handled = match ev.key().as_str() {
                    "Backspace" if routing_now => {
                        remove_before_cursor(ws, picks);
                        true
                    }
                    "Enter" if routing_now && !on_button => {
                        finish();
                        true
                    }
                    "Escape" => {
                        if ev.default_prevented() || ws.view_open.get_untracked() {
                            // Escape closes the "Vue" menu only.
                            ws.view_open.set(false);
                        } else if layers_open.get_untracked() {
                            layers_open.set(false);
                        } else if routing_now || ws.tool.get_untracked() == Tool::Calibrate {
                            set_tool(ws, picks, Tool::Select);
                        } else {
                            ws.selection.set(Selection::None);
                        }
                        true
                    }
                    _ => false,
                };
                if handled {
                    ev.prevent_default();
                    return;
                }
            }
            // Rebindable plan keys, from the keymap.
            let Some(chord) =
                Chord::from_key_event(&ev.key(), &ev.code(), ctrl, ev.alt_key(), ev.shift_key())
            else {
                return;
            };
            let Some(action) = ws
                .keymap
                .with_untracked(|km| dispatch(km, &chord, typing, true, false))
                .filter(|a| a.scope() == Scope::Plan)
            else {
                return;
            };
            match action {
                Action::Select => set_tool(ws, picks, Tool::Select),
                Action::Pan => set_tool(ws, picks, Tool::Pan),
                Action::ZoomIn => zoom_by(canvas::ZOOM_STEP),
                Action::ZoomOut => zoom_by(1.0 / canvas::ZOOM_STEP),
                Action::Command(CommandId::NewRoute) => set_tool(ws, picks, Tool::Route),
                Action::Command(CommandId::Calibrate) if calibrate.is_some() => {
                    set_tool(ws, picks, Tool::Calibrate)
                }
                Action::Command(CommandId::FitDrawing) => reset_view(),
                Action::Command(CommandId::UndoRoute) => {
                    // Same as Edition, "Retirer le dernier câble tracé".
                    match ws.edit_undo.get_untracked() {
                        Some((undo, can)) if can.get_untracked() => undo.run(()),
                        _ => return,
                    }
                }
                _ => return,
            }
            ev.prevent_default();
        });
        // Click outside the layers popover closes it.
        let click_handle = window_event_listener(leptos::ev::click, move |ev| {
            let inside = ev
                .target()
                .and_then(|t| t.dyn_into::<Element>().ok())
                .is_some_and(|el| el.closest(".pop-wrap").ok().flatten().is_some());
            if !inside {
                layers_open.set(false);
            }
        });
        on_cleanup(move || {
            key_handle.remove();
            click_handle.remove();
        });
    }

    let status = move || match (count(), ws.pick_cursor.get()) {
        (n, Some(c)) if c < n => {
            format!(
                "{n} {} \u{b7} {} {c} \u{b7} {}",
                tr("points"),
                tr("insertion apr\u{e8}s le point"),
                tr("Entr\u{e9}e pour terminer")
            )
        }
        (0, _) => tr("Cliquez l'\u{e9}quipement de d\u{e9}part").to_string(),
        (1, _) => {
            tr("Cliquez l'\u{e9}quipement d'arriv\u{e9}e (ou un point de passage)").to_string()
        }
        (n, _) => format!(
            "{n} {} \u{b7} {}",
            tr("points"),
            tr("Entr\u{e9}e pour terminer")
        ),
    };
    view! {
        <div class="tools" role="group" aria-label=tr("Outils")>
            {tool_button(ws, picks, Tool::Select, tr("S\u{e9}lection"), tr("S\u{e9}lection"), Action::Select, "tool-select", icons::select().into_any())}
            {tool_button(ws, picks, Tool::Pan, tr("Panoramique"), tr("Pan"), Action::Pan, "tool-pan", icons::pan().into_any())}
            <button type="button" class="tool" data-testid="start-trace" aria-label=tr("Tracer un parcours")
                title=keyed_title(ws, tr("Tracer un parcours"), Action::Command(CommandId::NewRoute))
                aria-keyshortcuts=aria_keys(ws, Action::Command(CommandId::NewRoute))
                aria-pressed=move || routing().to_string()
                on:click=move |_| set_tool(ws, picks, Tool::Route)>
                {icons::route()}
                <span class="tl">{tr("Parcours")}</span>
            </button>
            {match calibrate {
                Some(_) => tool_button(ws, picks, Tool::Calibrate, tr("\u{c9}talonner le dessin"), tr("\u{c9}talonner"), Action::Command(CommandId::Calibrate), "tool-calibrate", icons::ruler().into_any()).into_any(),
                None => view! {
                    <button type="button" class="tool" data-testid="tool-calibrate" disabled
                        aria-label=tr("\u{c9}talonner le dessin")
                        title=tr("\u{c9}talonner : ouvrez ou cr\u{e9}ez un projet enregistr\u{e9}")>
                        {icons::ruler()}<span class="tl">{tr("\u{c9}talonner")}</span>
                    </button>
                }.into_any(),
            }}
            <span class="tool-sep" aria-hidden="true"></span>
            <div class="pop-wrap">
                <button type="button" class="tool" data-testid="layers-toggle" aria-label=tr("Calques")
                    title=tr("Calques") aria-haspopup="true"
                    aria-expanded=move || layers_open.get().to_string()
                    aria-pressed=move || layers_open.get().to_string()
                    on:click=move |_| layers_open.update(|o| *o = !*o)>
                    {icons::layers()}
                    <span class="tl">{tr("Calques")}</span>
                </button>
                <div class="popover" data-testid="layers-popover" role="group" aria-label=tr("Visibilit\u{e9} des calques")
                    class:hidden=move || !layers_open.get()>
                    <p class="eyebrow">{tr("Calques affich\u{e9}s")}</p>
                    <LayerTools ws=ws />
                    <ul class="layer-scroll">{layer_rows}</ul>
                </div>
            </div>
        </div>
        // Controls of the tool in use take the viewer's bar while it runs.
        {move || (ws.tool.get() == Tool::Calibrate).then(|| calibrate.map(|ctl| view! {
            <div class="tool-context" role="group" aria-label=tr("\u{c9}talonner le dessin")>
                <CalibrateBar ws=ws picks=picks ctl=ctl />
            </div>
        }))}
        {move || routing().then(|| view! {
            <div class="tool-context" role="group" aria-label=tr("Tracer un parcours")>
                <button type="button" class="tool" aria-label=tr("Retirer le point") data-testid="remove-pick"
                    title=tr("Retirer le point avant le curseur, le dernier par d\u{e9}faut (Retour arri\u{e8}re)") disabled=move || count() == 0
                    on:click=move |_| remove_before_cursor(ws, picks)>{icons::undo()}<span class="tl">{tr("Retirer")}</span></button>
                <button type="button" class="tool" aria-label=tr("Annuler le trac\u{e9}") title=tr("Annuler (\u{c9}chap)")
                    on:click=move |_| set_tool(ws, picks, Tool::Select)>{icons::close()}<span class="tl">{tr("Annuler")}</span></button>
                {move || {
                    let runs = ws.runs.get();
                    (!runs.is_empty() && ws.editing_run.get().is_none()).then(|| {
                        let opts = runs
                            .into_iter()
                            .map(|r| {
                                let label = format!("{} \u{b7} {}", r.run_id, r.name);
                                view! { <option value=r.run_id.clone()>{label}</option> }
                            })
                            .collect_view();
                        view! {
                            <select class="field compact" data-testid="insert-run" aria-label=tr("Ins\u{e9}rer un parcours commun")
                                title=tr("Ins\u{e9}rer un parcours commun au curseur (pris dans le sens du point pr\u{e9}c\u{e9}dent)")
                                prop:value=""
                                on:change=move |ev| {
                                    let v = event_target_value(&ev);
                                    if !v.is_empty() {
                                        insert_run(v);
                                    }
                                    if let Some(el) = ev
                                        .target()
                                        .and_then(|t| leptos::wasm_bindgen::JsCast::dyn_into::<leptos::web_sys::HtmlSelectElement>(t).ok())
                                    {
                                        el.set_value("");
                                    }
                                }>
                                <option value="">{tr("Parcours commun\u{2026}")}</option>
                                {opts}
                            </select>
                        }
                    })
                }}
                <button type="button" class="btn primary compact" data-testid="finish-trace"
                    title=tr("Terminer le parcours (Entr\u{e9}e)") disabled=move || count() < 2
                    on:click=move |_| finish()>{icons::check()}{tr("Terminer")}</button>
                <span class="route-status" role="status"
                    title=tr("Le trac\u{e9} suit le r\u{e9}seau de chemins de c\u{e2}bles au plus court ; deux points non reli\u{e9}s sont joints en ligne directe. Un clic hors d'un point d'accroche pose un point libre (Maj : horizontal ou vertical). L'aper\u{e7}u en pointill\u{e9} relie seulement les clics. Points du trac\u{e9} : glisser pour d\u{e9}placer, clic pour ins\u{e9}rer apr\u{e8}s, Alt+clic pour supprimer.")>
                    {status}
                </span>
            </div>
        })}
    }
}

/// CAD handle from a snap id (`b:<handle>` or `v:<handle>:<index>`).
fn cad_handle(snap_id: &str) -> String {
    let rest = snap_id.split_once(':').map_or(snap_id, |(_, r)| r);
    rest.split(':').next().unwrap_or(rest).to_string()
}

/// Context panel for a selected drawing object (`Selection::Object`).
#[component]
pub fn ObjectPanel(
    plan: PlanDto,
    snap_id: String,
    ws: Workspace,
    picks: RwSignal<Vec<String>>,
) -> impl IntoView {
    let Some(snap) = plan.snaps.iter().find(|s| s.id == snap_id).cloned() else {
        return view! {
            <section class="inspector obj-panel" data-testid="object-panel">
                <p class="muted">{tr("Objet introuvable dans ce dessin.")}</p>
            </section>
        }
        .into_any();
    };
    let block = plan
        .equipment
        .iter()
        .find(|b| b.snap_id == snap_id)
        .cloned();
    let tag = snap
        .tag
        .clone()
        .or_else(|| block.as_ref().and_then(|b| b.tag.clone()));
    let title = tag.clone().unwrap_or_else(|| {
        if block.is_some() {
            tr("(sans TAG)").to_string()
        } else {
            tr("Sommet de chemin").to_string()
        }
    });
    let [x, y] = snap.at;
    let units = plan.units_label.clone();
    let is_equipment = block.is_some();
    let start_id = snap_id.clone();
    view! {
        <section class="inspector obj-panel" data-testid="object-panel">
            <h3 class="obj-title mono" data-testid="object-tag">{title}</h3>
            <dl class="facts">
                <dt>"TAG"</dt>
                <dd class="mono">{tag.unwrap_or_else(|| "\u{2014}".into())}</dd>
                <dt>{tr("Bloc")}</dt>
                <dd class="mono">{block.map_or_else(|| "\u{2014}".to_string(), |b| b.block)}</dd>
                <dt>{tr("Calque")}</dt>
                <dd class="mono">{snap.layer}</dd>
                <dt>{tr("Position")}</dt>
                <dd class="mono" data-testid="object-position">{format!("X {x:.1} \u{b7} Y {y:.1}")}<br /><span class="muted">{format!("{} : {units}", tr("unit\u{e9}s du dessin"))}</span></dd>
                <dt>{tr("Poign\u{e9}e CAO")}</dt>
                <dd class="mono">{cad_handle(&snap_id)}</dd>
            </dl>
            {is_equipment.then(|| view! {
                <button type="button" class="btn primary" data-testid="trace-from-object"
                    on:click=move |_| {
                        ws.tool.set(Tool::Route);
                        picks.set(vec![start_id.clone()]);
                        ws.selection.set(Selection::None);
                    }>
                    {icons::route()}{tr("Tracer depuis cet \u{e9}quipement")}
                </button>
            })}
        </section>
    }
    .into_any()
}

/// Context panel view for "nothing selected": the open drawing's file,
/// units, layers (with visibility toggles) and equipment (click to select).
#[component]
pub fn DrawingInfo(
    plan: PlanDto,
    ws: Workspace,
    /// Layers followed as cable trays.
    #[prop(optional)]
    route_layers: Vec<String>,
    /// Saved-project handles: unit confirmation is offered only with one.
    #[prop(default = None)]
    project: Option<crate::project_ui::ProjectCtl>,
) -> impl IntoView {
    let layers = layer_items(ws, plan.layers.clone());
    let blocks = plan
        .equipment
        .iter()
        .map(|b| {
            let id = b.snap_id.clone();
            let id2 = b.snap_id.clone();
            view! {
                <li>
                    <button type="button" class="inv-row"
                        aria-current=move || matches!(ws.selection.get(), Selection::Object(ref s) if *s == id).then_some("true")
                        on:click=move |_| ws.selection.set(Selection::Object(id2.clone()))>
                        <span class="mono"><strong>{b.tag.clone().unwrap_or_else(|| tr("(sans TAG)").into())}</strong></span>
                        <span class="muted small mono">{b.block.clone()}</span>
                    </button>
                </li>
            }
        })
        .collect_view();
    let unknown_units = !plan.units_known;
    view! {
        <section class="pane-section" data-testid="plan-info">
            <h2 class="pane-title">{tr("Dessin")}</h2>
            <dl class="facts">
                <dt>{tr("Fichier")}</dt>
                <dd class="mono" data-testid="plan-file">{plan.file_name.clone()}</dd>
                <dt>{tr("Version DXF")}</dt>
                <dd class="mono">{plan.dxf_version.clone()}</dd>
                <dt>{tr("Unit\u{e9}s")}</dt>
                <dd class=if unknown_units { "mono bad-text" } else { "mono" } data-testid="plan-units">
                    {format!("{} : {}", tr("Unit\u{e9}s"), plan.units_label)}
                </dd>
                <dt>{tr("Chemins")}</dt>
                <dd class="mono" data-testid="plan-route-layers">{format!("{} : {}", tr("Chemins suivis"), route_layers.join(", "))}</dd>
            </dl>
            {project.map(|ctl| view! { <DrawingScaleForm plan=plan.clone() ctl=ctl /> })}
            {(plan.unsupported_count > 0).then(|| view! {
                <p class="muted small" title=tr("Entit\u{e9}s affich\u{e9}es ou ignor\u{e9}es, jamais mesur\u{e9}es")>
                    {format!("{} {}", plan.unsupported_count, tr("entit\u{e9}(s) non prise(s) en charge"))}
                </p>
            })}
        </section>
        {project.map(|ctl| view! { <crate::department_ui::DepartmentsPanel ws=ws ctl=ctl /> })}
        <section class="pane-section" data-testid="plan-layers">
            <h2 class="pane-title">{tr("Calques CAO (DXF)")}" "<span class="muted">{plan.layers.len()}</span></h2>
            <LayerTools ws=ws />
            <ul class="inv-list layer-list">{layers}</ul>
        </section>
        <section class="pane-section" data-testid="plan-equipment">
            <h2 class="pane-title">{tr("Blocs \u{e9}quipements (INSERT)")}" "<span class="muted">{plan.equipment.len()}</span></h2>
            <ul class="inv-list">{blocks}</ul>
        </section>
    }
}

/// The drawing's scale: a clear warning while it is unknown (every length
/// stays unresolved), a unit to confirm or correct, and a way back to the
/// file header. Never assumes a unit (ADR-0004).
#[component]
pub fn DrawingScaleForm(plan: PlanDto, ctl: crate::project_ui::ProjectCtl) -> impl IntoView {
    let hint = ctl
        .measurement
        .with_untracked(|m| m.drawing_unit_hint.clone());
    let unit = RwSignal::new(hint);
    let kind = plan.scale_kind.clone();
    let unknown = kind == "unknown" || kind.is_empty();
    let user_set = kind == "user_confirmed" || kind == "calibrated";
    let choices = crate::project_ui::UNIT_CHOICES
        .iter()
        .map(|(code, label)| {
            let c = *code;
            view! { <option value=c selected=move || unit.get() == c>{*label}</option> }
        })
        .collect_view();
    let form = view! {
        <div class="scale-form">
            <label>{tr("1 unit\u{e9} du dessin =")}
                <select data-testid="scale-unit" on:change=move |ev| unit.set(event_target_value(&ev))>
                    {choices}
                </select>
            </label>
            <button type="button" class="btn primary" data-testid="scale-confirm"
                disabled=move || ctl.busy.get()
                on:click=move |_| ctl.on_confirm_units.run(unit.get_untracked())>
                {if unknown { tr("Confirmer l'unit\u{e9}") } else { tr("Corriger l'unit\u{e9}") }}
            </button>
        </div>
    };
    view! {
        <div class="scale-box" data-testid="drawing-scale">
            {unknown.then(|| view! {
                <p class="chip bad" role="alert" data-testid="scale-unknown">
                    {tr("Dessin non \u{e9}talonn\u{e9} : toutes les longueurs restent non r\u{e9}solues. Indiquez l'unit\u{e9} du dessin (jamais devin\u{e9}e).")}
                </p>
            })}
            {if unknown {
                form.into_any()
            } else {
                view! {
                    <details>
                        <summary class="small">{tr("L'unit\u{e9} du fichier est fausse ?")}</summary>
                        {form}
                    </details>
                }
                .into_any()
            }}
            {user_set.then(|| view! {
                <button type="button" class="btn small" data-testid="scale-clear"
                    disabled=move || ctl.busy.get()
                    on:click=move |_| ctl.on_clear_scale.run(())>
                    {tr("Revenir \u{e0} l'en-t\u{ea}te du fichier")}
                </button>
            })}
            {move || ctl.scale_error.get().map(|e| view! { <p class="alert" role="alert">{e}</p> })}
        </div>
    }
}

/// The Calibrate tool's strip: pick status, the typed distance, the scale
/// it would give, Apply and Cancel.
#[component]
pub fn CalibrateBar(
    ws: Workspace,
    picks: RwSignal<Vec<String>>,
    ctl: CalibrateCtl,
) -> impl IntoView {
    let typed = RwSignal::new(String::new());
    let preview = move || {
        let pts = ws.calib.get();
        let t = typed.get();
        match pts.as_slice() {
            [a, b] if !t.trim().is_empty() => {
                Some(ctl.measurement.with(|m| calibration_preview(*a, *b, &t, m)))
            }
            _ => None,
        }
    };
    let ready = move || matches!(preview(), Some(Ok(_)));
    let apply = move || {
        if let [a, b] = ws.calib.get_untracked().as_slice()
            && ready()
        {
            ctl.on_apply.run((*a, *b, typed.get_untracked()));
        }
    };
    let status = move || match ws.calib.with(Vec::len) {
        0 => tr("Cliquez le 1er point d'une distance connue"),
        1 => tr("Cliquez le 2e point"),
        _ => tr("Distance r\u{e9}elle :"),
    };
    view! {
        <span class="route-status" class:sr-only={move || ws.calib.with(Vec::len) > 1} role="status" data-testid="calib-status">{status}</span>
        <span class="calib-form">
            <input type="text" class="mono" data-testid="calib-distance" placeholder=tr("ex. 20 ft, 6096 mm")
                aria-label=tr("Distance r\u{e9}elle entre les deux points")
                disabled=move || ws.calib.with(Vec::len) < 2
                prop:value=move || typed.get()
                on:input=move |ev| typed.set(event_target_value(&ev))
                on:keydown=move |ev| if ev.key() == "Enter" { apply() } />
            <button type="button" class="btn primary compact" data-testid="calib-apply"
                disabled=move || !ready() || ctl.busy.get()
                on:click=move |_| apply()>{tr("Appliquer")}</button>
            <button type="button" class="tool" aria-label=tr("Annuler l'\u{e9}talonnage")
                on:click=move |_| set_tool(ws, picks, Tool::Select)>{icons::close()}<span class="tl">{tr("Annuler")}</span></button>
            <span class="mono small" data-testid="calib-preview"
                title=move || match preview() { Some(Ok(t)) | Some(Err(t)) => t, None => String::new() }>
                {move || match preview() {
                    Some(Ok(t)) => view! { <span>{t}</span> }.into_any(),
                    Some(Err(e)) => view! { <span class="bad-text">{e}</span> }.into_any(),
                    None => ().into_any(),
                }}
            </span>
        </span>
                {move || ctl.error.get().map(|e| view! { <span class="bad-text small" role="alert">{e}</span> })}
    }
}
