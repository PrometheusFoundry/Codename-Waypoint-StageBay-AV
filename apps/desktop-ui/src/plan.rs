//! Plan view: the DXF drawing as SVG, with a tracing mode where the operator
//! clicks snap points (equipment and tray vertices) to draw a cable path.
//! Coordinates are drawing units, used for drawing only. The length of a
//! traced path is computed by the core (`cablepath-cad` + the engine).

use crate::canvas;
use crate::components::{RouteBadge, unresolved as unresolved_text};
use crate::format::format_length;
use crate::i18n::tr;
use crate::icons;
use crate::workspace_state::{Selection, Tool, Workspace};
use cablepath_app_dto::{PlanDto, TracedPathDto};
use leptos::prelude::*;

/// `getBoundingClientRect` without enabling the `DomRect` web-sys feature
/// (no new dependency): a minimal binding through leptos' re-exports.
#[cfg(target_arch = "wasm32")]
mod dom {
    use leptos::wasm_bindgen::JsCast;
    use leptos::wasm_bindgen::prelude::wasm_bindgen;

    #[wasm_bindgen(wasm_bindgen = leptos::wasm_bindgen)]
    extern "C" {
        type Rect;
        type Elem;
        type Observer;
        #[wasm_bindgen(constructor, js_class = "ResizeObserver")]
        fn new_observer(cb: &leptos::wasm_bindgen::JsValue) -> Observer;
        #[wasm_bindgen(method, js_name = observe)]
        fn observe_el(this: &Observer, el: &leptos::web_sys::Element);
        #[wasm_bindgen(method, js_name = disconnect)]
        fn disconnect_observer(this: &Observer);
        #[wasm_bindgen(method, getter)]
        fn left(this: &Rect) -> f64;
        #[wasm_bindgen(method, getter)]
        fn top(this: &Rect) -> f64;
        #[wasm_bindgen(method, getter)]
        fn width(this: &Rect) -> f64;
        #[wasm_bindgen(method, getter)]
        fn height(this: &Rect) -> f64;
        #[wasm_bindgen(method, js_name = getBoundingClientRect)]
        fn bounding_rect(this: &Elem) -> Rect;
    }

    /// `[left, top, width, height]` of an element in client pixels.
    pub fn client_rect(el: &leptos::web_sys::Element) -> [f64; 4] {
        let r = el.unchecked_ref::<Elem>().bounding_rect();
        [r.left(), r.top(), r.width(), r.height()]
    }

    /// A `ResizeObserver` on one element (the canvas follows layout changes
    /// such as a collapsing sidebar, not only window resizes).
    pub struct Watch {
        observer: Observer,
        _callback: leptos::wasm_bindgen::closure::Closure<dyn FnMut()>,
    }

    impl Watch {
        pub fn new(el: &leptos::web_sys::Element, f: impl FnMut() + 'static) -> Watch {
            let callback = leptos::wasm_bindgen::closure::Closure::<dyn FnMut()>::new(f);
            let observer = Observer::new_observer(callback.as_ref());
            observer.observe_el(el);
            Watch {
                observer,
                _callback: callback,
            }
        }

        pub fn stop(&self) {
            self.observer.disconnect_observer();
        }
    }

    /// Space pans only when focus is on the page itself or on the drawing.
    /// On a button, checkbox, link or field, Space keeps its normal action
    /// (activation needs the keyup, which must not be prevented).
    pub fn space_pans(ev: &leptos::web_sys::KeyboardEvent) -> bool {
        let Some(el) = ev
            .target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
        else {
            return true;
        };
        let tag = el.tag_name().to_ascii_lowercase();
        tag == "body"
            || tag == "html"
            || el.namespace_uri().as_deref() == Some("http://www.w3.org/2000/svg")
    }
}

fn layer_class(layer: &str) -> String {
    let slug: String = layer
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    format!("layer-{slug}")
}

fn points_attr(points: &[[f64; 2]]) -> String {
    points
        .iter()
        .map(|[x, y]| format!("{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Route ids whose core result is not shown as resolved: drawn dashed red.
pub fn unresolved_ids(entries: &[crate::components::RouteEntry]) -> Vec<String> {
    entries
        .iter()
        .filter(|e| !crate::components::shows_resolved(&e.result))
        .map(|e| e.route_id.clone())
        .collect()
}

/// The drawing canvas. Pan and zoom change the SVG view box only (display
/// geometry); the length of a traced path always comes from the core.
#[component]
pub fn PlanView(
    plan: PlanDto,
    picks: RwSignal<Vec<String>>,
    ws: Workspace,
    /// View box shared with the tool bar; `None` shows the whole drawing.
    vb: RwSignal<Option<canvas::ViewBox>>,
    traced: Signal<Vec<TracedPathDto>>,
    /// Route ids whose result is not resolved (drawn dashed, in error colour).
    unresolved: Signal<Vec<String>>,
    error: Signal<Option<String>>,
    /// Core values for the selected-route badge and callouts.
    #[prop(optional)]
    badges: Vec<RouteBadge>,
) -> impl IntoView {
    let badges = StoredValue::new(badges);
    let um_per_unit = plan.scale_um_per_unit;
    // "Fit" frames the whole drawing once the viewer has read it (its extents
    // include blocks and curves), else the traceable lines.
    let plan_extents = plan.extents;
    let fit_box = Memo::new(move |_| {
        canvas::fit_view_box(
            ws.view
                .with(|v| v.as_ref().map_or(plan_extents, |v| v.core)),
        )
    });
    let fit = move || fit_box.get();
    let snaps = StoredValue::new(plan.snaps.clone());
    let layer_of: std::collections::HashMap<String, String> = plan
        .snaps
        .iter()
        .map(|s| (s.id.clone(), s.layer.clone()))
        .collect();
    let layer_of = StoredValue::new(layer_of);

    let moved = StoredValue::new(false);
    let drag = StoredValue::new(None::<[f64; 2]>);
    // Where the pan started: `moved` uses the total displacement, so a slow
    // drag still counts as a drag, not a click.
    let down = StoredValue::new([0.0_f64, 0.0]);
    let panning = RwSignal::new(false);
    let space = RwSignal::new(false);
    // Pointer over the canvas: Space then pans even if a toolbar button
    // still has focus (CAD habit); elsewhere Space keeps its normal action.
    let hover = StoredValue::new(false);
    let cur = move || vb.get().unwrap_or_else(fit);
    // Canvas frame in pixels and its page origin, refreshed on pointer
    // events and window resizes (`None` size while hidden).
    let size = RwSignal::new([0.0_f64, 0.0]);
    let origin = StoredValue::new([0.0_f64, 0.0]);
    let svg_ref = NodeRef::<leptos::svg::Svg>::new();
    let measure = move || {
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = svg_ref.get_untracked() {
            let [left, top, w, h] = dom::client_rect(&el);
            origin.set_value([left, top]);
            if size.get_untracked() != [w, h] {
                size.set([w, h]);
            }
        }
    };
    // Pixels per drawing unit; a plain fit-based estimate while unmeasured.
    let scale = move || canvas::px_per_unit(cur(), size.get()).unwrap_or(1000.0 / fit()[2]);
    // Equipment marks and names keep their size on screen at any zoom.
    let r_equip = move || 5.5 / scale();
    let to_user = move |cx: f64, cy: f64| {
        let [ox, oy] = origin.get_value();
        canvas::screen_to_user(cur(), size.get_untracked(), cx - ox, cy - oy)
    };
    #[cfg(target_arch = "wasm32")]
    {
        // Effects need the browser executor (not available in SSR tests).
        Effect::new(move |_| ws.zoom.set(canvas::zoom_factor(fit(), cur())));
        // A takeoff row asked to see its route: frame it, then clear the request.
        Effect::new(move |_| {
            if let Some(id) = ws.focus_route.get() {
                let pts = traced.with_untracked(|t| {
                    t.iter()
                        .find(|p| p.route_id == id)
                        .map(|p| p.points.clone())
                });
                if let Some(v) = pts.and_then(|p| canvas::route_view_box(&p, fit())) {
                    vb.set(Some(v));
                }
                ws.focus_route.set(None);
            }
        });
        let resize = window_event_listener(leptos::ev::resize, move |_| measure());
        let space_on = window_event_listener(leptos::ev::keydown, move |ev| {
            let over_canvas = hover.get_value() && !crate::workspace::typing_in_field(&ev);
            if ev.code() == "Space" && (over_canvas || dom::space_pans(&ev)) {
                ev.prevent_default();
                space.set(true);
            }
        });
        let space_off = window_event_listener(leptos::ev::keyup, move |ev| {
            if ev.code() == "Space" {
                if space.get_untracked() {
                    ev.prevent_default();
                }
                space.set(false);
            }
        });
        // Alt-Tab with Space held never sends the keyup.
        let space_blur = window_event_listener(leptos::ev::blur, move |_| space.set(false));
        on_cleanup(move || {
            resize.remove();
            space_on.remove();
            space_off.remove();
            space_blur.remove();
        });
        let watch = StoredValue::new_local(None::<dom::Watch>);
        Effect::new(move |_| {
            // First measure once the SVG is mounted, then on every resize of
            // the element itself (sidebar and dock changes included).
            svg_ref.track();
            measure();
            if let Some(el) = svg_ref.get_untracked() {
                watch.update_value(|w| {
                    if let Some(old) = w.take() {
                        old.stop();
                    }
                });
                watch.set_value(Some(dom::Watch::new(&el, measure)));
            }
        });
        on_cleanup(move || {
            watch.update_value(|w| {
                if let Some(old) = w.take() {
                    old.stop();
                }
            });
        });
    }

    // Drawing coordinates of a pick: a snap point, a free point `p:x,y`, or
    // the far end of a shared run `s:<id>` (where the route continues).
    let pick_at = move |id: &str| -> Option<[f64; 2]> {
        snaps.with_value(|s| {
            ws.runs
                .with_untracked(|r| crate::pick_edit::locate(id, s, r))
        })
    };
    let hidden = move |layer: &str| ws.hidden_layers.with(|h| h.iter().any(|l| l == layer));
    let snap_hidden = move |id: &str| layer_of.with_value(|m| m.get(id).is_some_and(|l| hidden(l)));
    let routing = move || ws.tool.get() == Tool::Route;

    // Route tool: picks go in at the insertion cursor (the end by default).
    let insert_pick = move |id: String| {
        let cursor = ws.pick_cursor.get_untracked();
        picks.update(|p| ws.pick_cursor.set(crate::pick_edit::insert(p, cursor, id)));
    };
    // The pick before the insertion cursor (Shift ortho reference).
    let pick_before = move |i: usize| {
        picks.with_untracked(|p| {
            i.checked_sub(1)
                .and_then(|j| p.get(j))
                .and_then(|id| pick_at(id))
        })
    };
    // A pick handle being dragged: its index, and where it is now.
    let handle_drag = StoredValue::new(None::<usize>);
    let drag_at: RwSignal<Option<[f64; 2]>> = RwSignal::new(None);

    // A click on a pick target: Route tool adds a pick, Select tool selects.
    let activate = move |id: &str| {
        if moved.get_value() {
            return;
        }
        match ws.tool.get_untracked() {
            Tool::Route => insert_pick(id.to_string()),
            Tool::Select => ws.selection.set(Selection::Object(id.to_string())),
            Tool::Calibrate => {
                if let Some(at) = snaps.with_value(|s| s.iter().find(|q| q.id == id).map(|q| q.at))
                {
                    ws.calib.update(|c| {
                        if c.len() >= 2 {
                            c.clear();
                        }
                        c.push(at);
                    });
                }
            }
            Tool::Pan => {}
        }
    };

    // A big drawing (40 000 lines on a real venue plan) is drawn as one
    // `<path>` per layer: one reactive hide switch per layer, not per line.
    let paths = if plan.paths.len() > canvas::CULL_ABOVE {
        let mut by_layer: std::collections::BTreeMap<&str, String> = Default::default();
        for p in &plan.paths {
            let d = by_layer.entry(p.layer.as_str()).or_default();
            for (i, [x, y]) in p.points.iter().enumerate() {
                d.push_str(if i == 0 { "M" } else { "L" });
                d.push_str(&format!("{x} {y}"));
            }
            if p.closed && p.points.len() > 2 {
                d.push('Z');
            }
        }
        by_layer
            .into_iter()
            .map(|(layer, d)| {
                let name = layer.to_string();
                view! {
                    <path class=format!("plan-path {}", layer_class(layer))
                        class:hidden=move || hidden(&name)
                        d=d vector-effect="non-scaling-stroke"></path>
                }
            })
            .collect_view()
            .into_any()
    } else {
        plan.paths
            .iter()
            .map(|p| {
                let mut pts = p.points.clone();
                if p.closed && pts.len() > 2 {
                    pts.push(pts[0]);
                }
                let layer = p.layer.clone();
                view! {
                    <polyline class=format!("plan-path {}", layer_class(&p.layer))
                        class:hidden=move || hidden(&layer)
                        points=points_attr(&pts) vector-effect="non-scaling-stroke"></polyline>
                }
            })
            .collect_view()
            .into_any()
    };
    // Point objects (equipment, snap dots, tags) are culled to the visible
    // window on a big drawing: 92 000 dots froze the window.
    let culled = plan.snaps.len() + plan.equipment.len() > canvas::CULL_ABOVE;
    let win = Memo::new(move |_| canvas::cull_window(cur()));
    let equip_at: Vec<[f64; 2]> = plan.equipment.iter().map(|b| b.at).collect();
    let equip_all = StoredValue::new(plan.equipment.clone());
    let pick_idx = move |pts: &[[f64; 2]]| -> Vec<usize> {
        if culled {
            canvas::cull_indices(pts, win.get(), canvas::CULL_CAP)
        } else {
            (0..pts.len()).collect()
        }
    };
    let equipment = {
        let equip_at = equip_at.clone();
        move || {
            let idx = pick_idx(&equip_at);
            equip_all.with_value(|all| {
                idx.into_iter()
                    .map(|i| {
                        let b = &all[i];
                        let [x, y] = b.at;
                        let id = b.snap_id.clone();
                        let id2 = b.snap_id.clone();
                        let id3 = b.snap_id.clone();
                        view! {
                            <rect class="plan-equip" data-equip=b.snap_id.clone()
                                class:hidden=move || snap_hidden(&id3)
                                class:selected=move || matches!(ws.selection.get(), Selection::Object(ref s) if *s == id)
                                x=move || x - r_equip() y=move || y - r_equip()
                                width=move || 2.0 * r_equip() height=move || 2.0 * r_equip()
                                vector-effect="non-scaling-stroke"
                                on:click=move |ev| { ev.stop_propagation(); activate(&id2) }></rect>
                        }
                    })
                    .collect_view()
            })
        }
    };
    // The selected route's end tags are carried by its callouts, so the plan
    // labels under them are hidden instead of colliding.
    let is_end = move |tag: &str| match ws.selection.get() {
        Selection::Route(id) => badges.with_value(|b| {
            b.iter().any(|r| {
                r.route_id == id && (r.from.as_deref() == Some(tag) || r.to.as_deref() == Some(tag))
            })
        }),
        _ => false,
    };
    let labels = move || {
        let idx = pick_idx(&equip_at);
        equip_all.with_value(|all| {
            idx.into_iter()
                .filter_map(|i| {
                    let b = &all[i];
                    b.tag.clone().map(|t| (t, b.at, b.snap_id.clone()))
                })
                .map(|(t, [x, y], id)| {
                    let tag = t.clone();
                    let id2 = id.clone();
                    // The name picks its equipment, like the marker beside it.
                    view! {
                        <text class="plan-tag" data-tag=id.clone()
                            on:click=move |ev| { ev.stop_propagation(); activate(&id2) }
                            class:hidden=move || snap_hidden(&id) || !ws.show_tags.get() || is_end(&tag)
                            x=move || x + 9.0 / scale() y=move || -(y + 7.0 / scale()) font-size=move || 12.0 / scale()>{t}</text>
                    }
                })
                .collect_view()
        })
    };
    let texts = plan
        .texts
        .iter()
        .map(|t| {
            let [x, y] = t.at;
            view! { <text class="plan-text" x=x y=-y font-size=t.height>{t.text.clone()}</text> }
        })
        .collect_view();
    // Vertices first, equipment last: equipment is drawn on top, so a click
    // on a rack or speaker picks the equipment, not the tray vertex under it.
    let mut ordered: Vec<_> = plan.snaps.clone();
    ordered.sort_by_key(|s| s.tag.is_some());
    let ordered_at: Vec<[f64; 2]> = ordered.iter().map(|s| s.at).collect();
    let ordered = StoredValue::new(ordered);
    let snap_dots = move || {
        let idx = pick_idx(&ordered_at);
        ordered.with_value(|all| {
            idx.into_iter()
                .map(|i| {
                    let s = &all[i];
                    let id = s.id.clone();
                    let id2 = s.id.clone();
                    let id3 = s.id.clone();
                    let [x, y] = s.at;
                    let (class, r_snap) = if s.tag.is_some() {
                        ("snap snap-equip", 5.5)
                    } else {
                        ("snap", 3.5)
                    };
                    let title = s
                        .tag
                        .clone()
                        .unwrap_or_else(|| format!("{} ({})", s.id, s.layer));
                    view! {
                        <circle class=class class:picked=move || picks.with(|p| p.contains(&id2))
                            class:hidden=move || snap_hidden(&id3)
                            cx=x cy=y r=move || r_snap / scale() data-snap=s.id.clone()
                            on:click=move |ev| { ev.stop_propagation(); activate(&id) }>
                            <title>{title}</title>
                        </circle>
                    }
                })
                .collect_view()
        })
    };
    let preview = move || {
        let dragged = handle_drag.get_value().zip(drag_at.get());
        let pts: Vec<[f64; 2]> = picks.with(|p| {
            ws.runs.with(|runs| {
                p.iter()
                    .enumerate()
                    .flat_map(|(i, id)| match dragged {
                        Some((j, at)) if j == i => vec![at],
                        // A shared run is drawn along its whole path.
                        _ => crate::pick_edit::run_points(id, runs)
                            .or_else(|| pick_at(id).map(|q| vec![q]))
                            .unwrap_or_default(),
                    })
                    .collect()
            })
        });
        // Free points are marked (snap points already show as picked dots).
        let free = picks.with(|p| {
            p.iter()
                .filter_map(|id| cablepath_app_dto::picks::parse_free_pick(id))
                .collect::<Vec<_>>()
        });
        let marks = (routing() && !free.is_empty()).then(|| {
            free.into_iter()
                .map(|q| {
                    let h = move || 4.0 / scale();
                    view! { <rect class="free-pt" data-testid="free-pt" x=move || q[0] - h() y=move || q[1] - h()
                        width=move || 2.0 * h() height=move || 2.0 * h() vector-effect="non-scaling-stroke"></rect> }
                })
                .collect_view()
        });
        view! {
            {(pts.len() >= 2).then(|| view! {
                <polyline class="trace-preview" points=points_attr(&pts) vector-effect="non-scaling-stroke"></polyline>
            })}
            {marks}
        }
    };
    // The calibration segment and its two points (drawing units).
    let calib_marks = move || {
        let pts = ws.calib.get();
        (ws.tool.get() == Tool::Calibrate && !pts.is_empty()).then(|| {
            let line = (pts.len() == 2).then(|| {
                view! { <polyline class="calib-line" data-testid="calib-line" points=points_attr(&pts)
                    vector-effect="non-scaling-stroke"></polyline> }
            });
            let dots = pts
                .iter()
                .map(|p| view! { <circle class="calib-pt" cx=p[0] cy=p[1] r=move || 6.0 / scale()
                    vector-effect="non-scaling-stroke"></circle> })
                .collect_view();
            view! { <g class="calib">{line}{dots}</g> }
        })
    };
    let routes = move || {
        let sel = match ws.selection.get() {
            Selection::Route(id) => Some(id),
            _ => None,
        };
        let bad = unresolved.get();
        let depts = ws.route_depts.get();
        let styles = ws.departments.get();
        let mut items = traced.get();
        // The selected route is drawn last, on top.
        items.sort_by_key(|t| sel.as_deref() == Some(t.route_id.as_str()));
        let lines = items
            .into_iter()
            .map(|t| {
                let id = t.route_id.clone();
                let class = format!(
                    "traced-path{}{}",
                    if bad.contains(&t.route_id) { " unresolved" } else { "" },
                    if sel.as_deref() == Some(t.route_id.as_str()) { " selected" } else { "" },
                );
                let pts = points_attr(&t.points);
                // Display only: a department's colour and visibility never touch a length.
                let dept = depts
                    .get(&t.route_id)
                    .and_then(|k| styles.iter().find(|d| &d.key == k));
                let tint = dept
                    .filter(|_| !bad.contains(&t.route_id))
                    .map(|d| d.color.clone());
                let off = dept.is_some_and(|d| !d.visible)
                    && sel.as_deref() != Some(t.route_id.as_str());
                view! {
                    <g class="route" class:hidden=off on:click=move |ev| {
                        if ws.tool.get_untracked() == Tool::Select && !moved.get_value() {
                            ev.stop_propagation();
                            ws.selection.set(Selection::Route(id.clone()));
                        }
                    }>
                        <polyline class="route-hit" points=pts.clone() vector-effect="non-scaling-stroke"></polyline>
                        <polyline class=class data-route=t.route_id.clone() style:stroke=tint
                            points=pts vector-effect="non-scaling-stroke"></polyline>
                    </g>
                }
            })
            .collect_view();
        view! { <g class="routes">{lines}</g> }
    };
    // Route tool: a handle on every pick. Drag moves it (onto the nearest
    // visible snap point, else a free point; Shift keeps the leg orthogonal),
    // a click puts the insertion cursor after it, Alt+click deletes it.
    let handles = move || {
        if !routing() {
            return None;
        }
        let cursor = ws.pick_cursor.get();
        let dragged = handle_drag.get_value().zip(drag_at.get());
        let items: Vec<(usize, [f64; 2])> = picks.with(|p| {
            p.iter()
                .enumerate()
                .filter_map(|(i, id)| match dragged {
                    Some((j, at)) if j == i => Some((i, at)),
                    _ => pick_at(id).map(|at| (i, at)),
                })
                .collect()
        });
        let run_of = move |i: usize| {
            picks.with_untracked(|p| {
                p.get(i)
                    .and_then(|id| cablepath_app_dto::picks::parse_run_pick(id))
                    .map(|(r, _)| r.to_string())
            })
        };
        let dots = items
            .into_iter()
            .map(|(i, [x, y])| {
                let run = run_of(i);
                let title = match &run {
                    Some(r) => format!(
                        "{} {} : {} {r} {}",
                        tr("Point"),
                        i + 1,
                        tr("parcours commun"),
                        tr("(fin). Clic pour ins\u{e9}rer apr\u{e8}s, Alt+clic pour le retirer du trac\u{e9}")
                    ),
                    None => format!(
                        "{} {} : {}",
                        tr("Point"),
                        i + 1,
                        tr("glisser pour d\u{e9}placer, clic pour ins\u{e9}rer apr\u{e8}s, Alt+clic pour supprimer")
                    ),
                };
                view! {
                    <circle class="pick-handle" class:active=cursor == Some(i + 1) class:run-handle=run.is_some()
                        data-testid="pick-handle" data-index=i.to_string()
                        cx=x cy=y r=move || 6.0 / scale() vector-effect="non-scaling-stroke"
                        on:pointerdown=move |ev: leptos::web_sys::PointerEvent| {
                            if ev.button() != 0 || space.get_untracked() {
                                return;
                            }
                            ev.stop_propagation();
                            moved.set_value(false);
                            down.set_value([f64::from(ev.client_x()), f64::from(ev.client_y())]);
                            handle_drag.set_value(Some(i));
                            measure();
                            if let Some(el) = svg_ref.get_untracked() {
                                let _ = el.set_pointer_capture(ev.pointer_id());
                            }
                        }
                        on:click=move |ev| ev.stop_propagation()>
                        <title>{title}</title>
                    </circle>
                }
            })
            .collect_view();
        Some(view! { <g class="pick-handles">{dots}</g> })
    };
    // Shared runs: drawn once, wide and translucent, under the cables.
    let shared = move || {
        let runs = ws.runs.get();
        let lines = runs
            .into_iter()
            .filter(|r| r.points.len() >= 2)
            .map(|r| {
                let title = format!(
                    "{} {} \u{b7} {} \u{b7} {} {}",
                    tr("Parcours commun"),
                    r.run_id,
                    r.name,
                    r.used_by.len(),
                    tr("c\u{e2}ble(s)")
                );
                view! {
                    <polyline class="shared-run" data-run=r.run_id.clone()
                        class:editing=ws.editing_run.get().as_deref() == Some(r.run_id.as_str())
                        points=points_attr(&r.points) vector-effect="non-scaling-stroke">
                        <title>{title}</title>
                    </polyline>
                }
            })
            .collect_view();
        view! { <g class="shared-runs">{lines}</g> }
    };
    // Source (ring) and destination (filled) of the selected route.
    let ends = move || {
        let Selection::Route(id) = ws.selection.get() else {
            return None;
        };
        let (a, b) = traced.with(|t| {
            let p = t.iter().find(|p| p.route_id == id)?;
            Some((*p.points.first()?, *p.points.last()?))
        })?;
        Some(view! {
            <g class="route-ends">
                <circle class="end-source" data-testid="route-source" cx=a[0] cy=a[1] r=move || 9.0 / scale()
                    vector-effect="non-scaling-stroke"></circle>
                <circle class="end-dest" data-testid="route-destination" cx=b[0] cy=b[1] r=move || 5.0 / scale()
                    vector-effect="non-scaling-stroke"></circle>
            </g>
        })
    };
    let legend = move || {
        let bad = unresolved.get();
        let (n, n_bad) = traced.with(|t| {
            (
                t.len(),
                t.iter().filter(|p| bad.contains(&p.route_id)).count(),
            )
        });
        let selected = matches!(ws.selection.get(), Selection::Route(ref id)
            if traced.with(|t| t.iter().any(|p| &p.route_id == id)));
        let building = routing() && picks.with(Vec::len) >= 2;
        view! {
            <div class="canvas-legend" data-testid="legend" role="group" aria-label=tr("L\u{e9}gende des parcours")>
                {(n > n_bad).then(|| view! { <span class="lg"><i class="sw sw-route"></i>{tr("Parcours existant")}</span> })}
                {selected.then(|| view! { <span class="lg"><i class="sw sw-selected"></i>{tr("S\u{e9}lectionn\u{e9}")}</span> })}
                {(n_bad > 0).then(|| view! { <span class="lg"><i class="sw sw-bad"></i>{tr("Non r\u{e9}solu")}</span> })}
                {building.then(|| view! { <span class="lg"><i class="sw sw-draft"></i>{tr("En cours de trac\u{e9}")}</span> })}
            </div>
        }
    };

    // Overlays over the SVG: selected-route badge and end callouts (screen
    // space) and scale bar. Display geometry only; every
    // length shown is a core value through `format_length`.
    let at_screen = move |p: [f64; 2]| canvas::user_to_screen(cur(), size.get(), [p[0], -p[1]]);
    let selected_route = move || {
        let Selection::Route(id) = ws.selection.get() else {
            return None;
        };
        let pts = traced.with(|t| {
            t.iter()
                .find(|p| p.route_id == id)
                .map(|p| p.points.clone())
        })?;
        let info = badges.with_value(|b| b.iter().find(|b| b.route_id == id).cloned());
        Some((pts, info))
    };
    // Overlay position in px, kept inside the canvas frame (badges and
    // callouts never hang off the edge).
    let place = move |p: Option<[f64; 2]>| {
        let at = p.and_then(at_screen);
        let [w, h] = size.get();
        let clamp = |v: f64, lo: f64, hi: f64| if hi > lo { v.clamp(lo, hi) } else { v };
        (
            at.is_none(),
            format!("{:.1}px", at.map_or(0.0, |a| clamp(a[0], 8.0, w - 8.0))),
            format!("{:.1}px", at.map_or(0.0, |a| clamp(a[1], 16.0, h - 16.0))),
        )
    };
    let badge = move || {
        let (pts, info) = selected_route()?;
        let units = ws.units.get().compact();
        let (off, left, top) = place(canvas::badge_anchor(&pts));
        let (main, extra, resolved) = match &info {
            Some(RouteBadge {
                measured_um: Some(m),
                required_um,
                resolved,
                ..
            }) => (
                format_length(*m, units),
                if *resolved {
                    required_um
                        .filter(|r| r != m)
                        .map(|r| format!("{} {}", tr("requis"), format_length(r, units)))
                } else {
                    // Measured, but the total is not resolved (cable type, stock, rule).
                    Some(format!(
                        "{} \u{b7} {} {}",
                        tr("parcours"),
                        tr("total"),
                        unresolved_text()
                    ))
                },
                *resolved,
            ),
            _ => (unresolved_text().to_string(), None, false),
        };
        let bad = main == unresolved_text();
        let partial = !bad && !resolved;
        Some(view! {
            <div class="route-badge" class:bad=bad class:partial=partial class:hidden=off data-testid="route-badge"
                style:left=left style:top=top>
                <span class="mono rb-main">{main}</span>
                {extra.map(|e| view! { <span class="mono rb-extra" data-testid="route-badge-required">{e}</span> })}
            </div>
        })
    };
    let callouts = move || {
        let (pts, info) = selected_route()?;
        let end = |label: &'static str,
                   class: &'static str,
                   id: &'static str,
                   p: Option<[f64; 2]>,
                   tag: Option<String>| {
            let (off, left, top) = place(p);
            view! {
                <div class=format!("callout {class}") class:hidden=off data-testid=id
                    style:left=left style:top=top>
                    <span class="co-kind">{label}</span>
                    <span class="mono co-tag">{tag.unwrap_or_else(|| "\u{2014}".into())}</span>
                </div>
            }
        };
        let (from, to) = info.map_or((None, None), |i| (i.from, i.to));
        Some(view! {
            {end(tr("Source"), "co-source", "callout-source", pts.first().copied(), from)}
            {end(tr("Destination"), "co-dest", "callout-destination", pts.last().copied(), to)}
        })
    };
    let scale_bar = move || {
        let f = um_per_unit?;
        let ppu = canvas::px_per_unit(cur(), size.get())?;
        let mode = ws.units.get();
        let imperial = mode.is_imperial();
        let step = canvas::scale_bar_step_um(120.0 / ppu * f, imperial);
        let width = step as f64 / f * ppu;
        // No step fits (deep zoom past the smallest step): no bar rather than a wrong one.
        if width > size.get()[0] * 0.5 {
            return None;
        }
        let label = format_length(step, mode.compact());
        Some(view! {
            <div class="scale-bar" data-testid="scale-bar" aria-label=tr("\u{c9}chelle du plan")>
                <div class="sb-line" style:width=format!("{width:.1}px")></div>
                <div class="sb-labels mono"><span>"0"</span><span data-testid="scale-label">{label}</span></div>
            </div>
        })
    };
    // Pointer: pan with the Pan tool, middle mouse or Space+drag; track the
    // cursor in drawing units for the status bar.
    let on_pointerdown = move |ev: leptos::web_sys::PointerEvent| {
        moved.set_value(false);
        let pan = ev.button() == 1
            || (ev.button() == 0 && (ws.tool.get_untracked() == Tool::Pan || space.get()));
        if pan {
            ev.prevent_default();
            let at = [f64::from(ev.client_x()), f64::from(ev.client_y())];
            drag.set_value(Some(at));
            down.set_value(at);
            panning.set(true);
            measure();
            if let Some(el) = svg_ref.get_untracked() {
                let _ = el.set_pointer_capture(ev.pointer_id());
            }
        }
    };
    let on_pointermove = move |ev: leptos::web_sys::PointerEvent| {
        measure();
        let (cx, cy) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
        if handle_drag.get_value().is_some() {
            let [sx, sy] = down.get_value();
            if (cx - sx).abs() + (cy - sy).abs() > 3.0 {
                moved.set_value(true);
            }
            if moved.get_value() {
                drag_at.set(to_user(cx, cy).map(canvas::user_to_drawing));
            }
        }
        if let Some([lx, ly]) = drag.get_value() {
            let (dx, dy) = (cx - lx, cy - ly);
            if dx.abs() + dy.abs() >= 1.0 {
                let [sx, sy] = down.get_value();
                if (cx - sx).abs() + (cy - sy).abs() > 3.0 {
                    moved.set_value(true);
                }
                vb.set(Some(canvas::pan_by(cur(), size.get_untracked(), dx, dy)));
                drag.set_value(Some([cx, cy]));
            }
        }
        ws.cursor.set(to_user(cx, cy).map(canvas::user_to_drawing));
    };
    let end_drag = move |ev: leptos::web_sys::PointerEvent| {
        drag.set_value(None);
        panning.set(false);
        let Some(i) = handle_drag.get_value() else {
            return;
        };
        handle_drag.set_value(None);
        drag_at.set(None);
        if ev.type_() == "pointercancel" {
            moved.set_value(true);
            return;
        }
        let is_run = picks.with_untracked(|p| {
            p.get(i)
                .is_some_and(|id| id.starts_with(cablepath_app_dto::picks::RUN_PREFIX))
        });
        if moved.get_value() && is_run {
            // A shared run is moved by editing the run itself.
        } else if moved.get_value() {
            measure();
            let at = to_user(f64::from(ev.client_x()), f64::from(ev.client_y()))
                .map(canvas::user_to_drawing);
            if let Some(at) = at {
                let tol = 10.0 / scale();
                let snap = snaps.with_value(|s| {
                    crate::pick_edit::nearest(
                        s.iter()
                            .filter(|q| !snap_hidden(&q.id))
                            .map(|q| (q.id.as_str(), q.at)),
                        at,
                        tol,
                    )
                    .map(str::to_string)
                });
                let id = snap.or_else(|| {
                    let [x, y] = if ev.shift_key() {
                        canvas::ortho(pick_before(i), at)
                    } else {
                        at
                    };
                    cablepath_app_dto::picks::free_pick_id(x, y)
                });
                if let Some(id) = id {
                    picks.update(|p| {
                        crate::pick_edit::replace_at(p, i, id);
                    });
                }
            }
        } else if ev.alt_key() {
            let cursor = ws.pick_cursor.get_untracked();
            picks.update(|p| {
                ws.pick_cursor
                    .set(crate::pick_edit::remove_at(p, cursor, i))
            });
        } else {
            let n = picks.with_untracked(Vec::len);
            ws.pick_cursor
                .update(|c| *c = crate::pick_edit::toggle_after(n, *c, i));
        }
        // The click that follows this release is not a new pick.
        moved.set_value(true);
    };
    let on_wheel = move |ev: leptos::web_sys::WheelEvent| {
        ev.prevent_default();
        measure();
        let lines = if ev.delta_mode() == 1 { 16.0 } else { 1.0 };
        let factor = (-ev.delta_y() * lines * 0.0015).exp();
        let at = to_user(f64::from(ev.client_x()), f64::from(ev.client_y()))
            .unwrap_or_else(|| canvas::centre(cur()));
        vb.set(Some(canvas::zoom_about(fit(), cur(), at, factor)));
    };
    // The whole drawing, read by the backend and drawn on a canvas under the
    // SVG (pan, zoom and layers follow the same view box). The SVG keeps the
    // snap points, routes and tools on top; its own lines are hidden while
    // the canvas shows them.
    let bg_ref = NodeRef::<leptos::html::Canvas>::new();
    #[cfg(all(target_arch = "wasm32", feature = "tauri"))]
    {
        let key = format!("{}|{:?}", plan.file_name, plan_extents);
        if ws.view_key.get_untracked() != key {
            ws.view_key.set(key.clone());
            ws.view.set(None);
            ws.view_state.set("loading".to_string());
            leptos::task::spawn_local(async move {
                let got = crate::api::plan_view()
                    .await
                    .and_then(|j| crate::plan_view::parse_info(&j));
                if ws.view_key.get_untracked() != key {
                    return;
                }
                match got {
                    Ok(info) => {
                        ws.hidden_layers.set(info.off_layers());
                        ws.view.set(Some(info));
                        ws.view_state.set(String::new());
                    }
                    Err(e) => ws.view_state.set(format!("failed: {e}")),
                }
            });
        }
        let pass = StoredValue::new(0u32);
        Effect::new(move |_| {
            let v = cur();
            let _ = size.get();
            let hidden = ws.hidden_layers.get();
            if ws.view.with(Option::is_none) {
                return;
            }
            let Some(el) = bg_ref.get() else { return };
            let el: leptos::wasm_bindgen::JsValue = el.into();
            // A quick pass while the view moves; the rest once it rests.
            let done = crate::api::plan_view_draw(&el, v, &hidden, 30.0);
            pass.update_value(|n| *n += 1);
            let mine = pass.get_value();
            if !done {
                set_timeout(
                    move || {
                        if pass.get_value() == mine {
                            crate::api::plan_view_draw(&el, v, &hidden, 8000.0);
                        }
                    },
                    std::time::Duration::from_millis(120),
                );
            }
        });
    }
    let reading_note = move || {
        let st = ws.view_state.get();
        if st.is_empty() {
            return None;
        }
        let text = match st.strip_prefix("failed: ") {
            Some(why) => format!("{} {why}", tr("Plan complet indisponible :")),
            None => tr("Lecture compl\u{e8}te du plan\u{2026} un gros DWG prend une minute.")
                .to_string(),
        };
        Some(
            view! { <p class="view-note small muted" role="status" data-testid="view-note">{text}</p> },
        )
    };
    view! {
        <div class="plan-view" data-testid="plan-view" class:has-view=move || ws.view.with(Option::is_some)>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            {reading_note}
            <canvas class="plan-bg" node_ref=bg_ref aria-hidden="true" data-testid="plan-bg"></canvas>
            <svg class="plan-svg" node_ref=svg_ref
                class:tool-select=move || ws.tool.get() == Tool::Select
                class:tool-pan=move || ws.tool.get() == Tool::Pan
                class:tool-route=routing
                class:tool-calibrate=move || ws.tool.get() == Tool::Calibrate
                class:panning=move || panning.get()
                class:space=move || space.get()
                viewBox=move || canvas::attr(cur())
                preserveAspectRatio="xMidYMid meet" role="img" aria-label=format!("{} {}", tr("Plan"), plan.file_name)
                on:pointerdown=on_pointerdown on:pointermove=on_pointermove
                on:pointerup=end_drag on:pointercancel=end_drag
                on:pointerenter=move |_| hover.set_value(true)
                on:pointerleave=move |_| { hover.set_value(false); ws.cursor.set(None) }
                on:wheel=on_wheel
                on:auxclick=move |ev| ev.prevent_default()
                on:click=move |ev| {
                    if moved.get_value() {
                        return;
                    }
                    match ws.tool.get_untracked() {
                        Tool::Select => ws.selection.set(Selection::None),
                        // Parcours: a click on empty drawing adds a free point
                        // (snap points stop the click first). Shift keeps the
                        // leg horizontal or vertical from the previous point.
                        Tool::Route => {
                            measure();
                            let at = to_user(f64::from(ev.client_x()), f64::from(ev.client_y()))
                                .map(canvas::user_to_drawing);
                            let i = crate::pick_edit::insertion_index(
                                picks.with_untracked(Vec::len),
                                ws.pick_cursor.get_untracked(),
                            );
                            let prev = pick_before(i);
                            // A near miss is the point, not a free point beside
                            // it: that would lose the destination and leave
                            // the tray network.
                            let near = at.and_then(|at| {
                                snaps.with_value(|s| {
                                    crate::pick_edit::near_miss(
                                        s.iter()
                                            .filter(|q| !snap_hidden(&q.id))
                                            .map(|q| (q.id.as_str(), q.at, q.tag.is_some())),
                                        at,
                                        crate::pick_edit::CLICK_SNAP_PX / scale(),
                                    )
                                    .map(str::to_string)
                                })
                            });
                            if let Some(id) = near {
                                activate(&id);
                            } else if let Some(at) = at {
                                let [x, y] = if ev.shift_key() { canvas::ortho(prev, at) } else { at };
                                if let Some(id) = cablepath_app_dto::picks::free_pick_id(x, y) {
                                    insert_pick(id);
                                }
                            }
                        }
                        _ => {}
                    }
                }>
                <g transform="scale(1,-1)">
                    {paths}
                    {shared}
                    {routes}
                    {preview}
                    {calib_marks}
                    {ends}
                    {equipment}
                    {snap_dots}
                    {handles}
                </g>
                {texts}
                {labels}
            </svg>
            {(!plan.units_known).then(|| view! {
                <div class="canvas-warn" role="alert" data-testid="canvas-uncalibrated">
                    {tr("Dessin non \u{e9}talonn\u{e9} : longueurs non r\u{e9}solues. Confirmez l'unit\u{e9} (panneau Dessin) ou \u{e9}talonnez (E).")}
                </div>
            })}
            <div class="overlay">{callouts}{badge}</div>
            <div class="canvas-bl">{scale_bar}{legend}</div>
        </div>
    }
}

/// Mini plan for the sidebar project card: the drawing's paths only. Very
/// large drawings are thinned to their first 1 500 paths (display only). Once
/// the viewer has read the whole drawing, that picture replaces the paths.
#[component]
pub fn PlanThumb(plan: PlanDto, #[prop(optional_no_strip)] ws: Option<Workspace>) -> impl IntoView {
    let name = format!("{} {}", tr("Aper\u{e7}u de"), plan.file_name);
    let whole = Memo::new(move |_| ws.is_some_and(|w| w.view.with(Option::is_some)));
    let picture = NodeRef::<leptos::html::Canvas>::new();
    #[cfg(all(target_arch = "wasm32", feature = "tauri"))]
    if let Some(ws) = ws {
        Effect::new(move |_| {
            let hidden = ws.hidden_layers.get();
            let Some(core) = ws.view.with(|v| v.as_ref().map(|v| v.core)) else {
                return;
            };
            let Some(el) = picture.get() else { return };
            // On the next frame, once the canvas is shown and has a size. The biggest
            // strokes come first, so a short pass is enough here.
            request_animation_frame(move || {
                crate::api::plan_view_draw(&el.into(), canvas::fit_view_box(core), &hidden, 60.0);
            });
        });
    }
    let [vx, vy, vw, vh] = canvas::fit_view_box(plan.extents);
    let lines = plan
        .paths
        .iter()
        .take(1500)
        .map(|p| {
            let mut pts = p.points.clone();
            if p.closed && pts.len() > 2 {
                pts.push(pts[0]);
            }
            view! { <polyline points=points_attr(&pts) vector-effect="non-scaling-stroke"></polyline> }
        })
        .collect_view();
    let label = name.clone();
    view! {
        <canvas class="plan-thumb" class:hidden=move || !whole.get() node_ref=picture role="img" aria-label=label
            data-testid="plan-thumb-whole"></canvas>
        <svg class="plan-thumb" class:hidden=move || whole.get() data-testid="plan-thumb" viewBox=format!("{vx} {vy} {vw} {vh}")
            preserveAspectRatio="xMidYMid meet" role="img" aria-label=name>
            <g transform="scale(1,-1)">{lines}</g>
        </svg>
    }
}

/// The typed-path way to a drawing (network shares, scripts), folded away: the
/// file window is the normal way.
#[component]
pub fn DrawingPathField(path: RwSignal<String>, children: Children) -> impl IntoView {
    view! {
        <details class="by-path">
            <summary>{tr("Saisir l'emplacement du fichier")}</summary>
            <input type="text" class="mono" data-testid="dxf-path" aria-label=tr("Plan (.dxf ou .dwg)")
                placeholder=tr("Chemin absolu du fichier .dxf ou .dwg")
                prop:value=move || path.get()
                on:input=move |ev| path.set(event_target_value(&ev)) />
            {children()}
        </details>
    }
}

/// Shown while a drawing is read: a large DWG takes a while.
#[component]
pub fn ReadingNote() -> impl IntoView {
    view! {
        <span class="small muted" role="status" data-testid="reading-drawing">
            {tr("Lecture du dessin\u{2026} un gros DWG peut prendre une minute et plusieurs Go de m\u{e9}moire.")}
        </span>
    }
}

/// Desktop toolbar for drawings: open a DWG or DXF with the system's file
/// window (or by a typed path), the demo drawing, and Undo last cable / Close
/// while a drawing is open. The core checks the path (read only).
#[component]
pub fn PlanToolbar(
    path: RwSignal<String>,
    open: Signal<bool>,
    can_undo: Signal<bool>,
    busy: Signal<bool>,
    /// Shown here only while no drawing is open (the plan view shows it
    /// otherwise).
    error: Signal<Option<String>>,
    on_pick: Callback<()>,
    reading: Signal<bool>,
    on_open_dxf: Callback<String>,
    on_demo: Callback<()>,
    on_undo: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    view! {
        <section aria-label=tr("Plan") class="project-toolbar plan-toolbar">
            <button type="button" data-testid="pick-drawing" disabled=move || busy.get()
                on:click=move |_| on_pick.run(())>{icons::folder()}{tr("Ouvrir un DWG ou DXF")}</button>
            <DrawingPathField path=path>
                <button type="button" data-testid="open-dxf" disabled=move || busy.get() || path.with(|p| p.trim().is_empty())
                    on:click=move |_| on_open_dxf.run(path.get_untracked())>{tr("Ouvrir")}</button>
            </DrawingPathField>
            <Show when=move || reading.get()><ReadingNote /></Show>
            <button type="button" data-testid="open-demo-plan" disabled=move || busy.get()
                on:click=move |_| on_demo.run(())>{icons::map()}{tr("Plan de d\u{e9}mo")}</button>
            {move || open.get().then(|| view! {
                <button type="button" data-testid="undo-route" disabled=move || busy.get() || !can_undo.get()
                    on:click=move |_| on_undo.run(())>{icons::undo()}{tr("Retirer le dernier c\u{e2}ble")}</button>
                <button type="button" data-testid="close-plan" disabled=move || busy.get()
                    on:click=move |_| on_close.run(())>{icons::close()}{tr("Fermer le plan")}</button>
            })}
            {move || (!open.get()).then(|| error.get()).flatten()
                .map(|e| view! { <p role="alert" class="blockers" data-testid="plan-error">{e}</p> })}
        </section>
    }
}
