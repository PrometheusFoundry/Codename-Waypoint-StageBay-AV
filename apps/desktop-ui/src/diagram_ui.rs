//! Patch diagram (slice L3): one tab per sub-diagram (VIDEO, NETWORK, SYNCHRO...), drawn from
//! the wires of the gear document. Geometry comes from `cablepath_library::layout`; this view only
//! paints it with the shared colours. Devices can be dragged (or moved with the arrow keys); the
//! place is saved in the gear document. Wiring is edited in the patch panel.

use crate::i18n::tr;
use cablepath_gear::Gear;
use cablepath_library::Diagram;
use cablepath_library::diagram::{SubDiagram, with_master, with_pinned};
use cablepath_library::gear_link;
use cablepath_library::layout::{NODE_H, NODE_W, frames, layout_with};
use cablepath_library::power;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;
use std::collections::BTreeMap;

fn stroke(d: Diagram) -> &'static str {
    match d {
        Diagram::Master => "var(--text-2)",
        Diagram::Video => "var(--accent-2)",
        Diagram::Network => "var(--ok)",
        Diagram::Sync => "var(--warn)",
        Diagram::Audio => "var(--violet)",
        Diagram::Usb => "var(--text-2)",
        Diagram::Power => "var(--err-text)",
    }
}

const STEP: i32 = 10;
/// Smallest drawing area, so there is always a grid to drop a palette device on.
const MIN_W: i32 = 960;
const MIN_H: i32 = 520;
/// Prefix of the text a palette row puts in a drag, followed by the entry id.
pub const DRAG_PREFIX: &str = "stagebay-entry:";

/// A device being dragged: where the pointer started and where the device started.
#[derive(Clone, PartialEq)]
struct Drag {
    diagram: Diagram,
    item: String,
    pointer: (f64, f64),
    from: (i32, i32),
    now: (i32, i32),
}

fn snap(v: f64) -> i32 {
    ((v / f64::from(STEP)).round() as i32 * STEP).max(0)
}

fn draw(
    sub: &SubDiagram,
    names: &BTreeMap<String, String>,
    pins: &BTreeMap<String, (i32, i32)>,
    groups: &BTreeMap<String, String>,
    drag: RwSignal<Option<Drag>>,
    on_move: Callback<(String, String, i32, i32)>,
) -> AnyView {
    let l = layout_with(sub, names, pins);
    let diagram = sub.diagram;
    let frames = frames(&l.nodes, groups)
        .into_iter()
        .map(|f| {
            view! {
                <g data-testid=format!("diagram-frame-{}", f.label) pointer-events="none">
                    <rect x=f.x y=f.y width=f.w height=f.h rx="4" fill="none" stroke="var(--line)" stroke-dasharray="6 4" />
                    <text x=f.x + 6 y=f.y + 13 font-size="11" fill="var(--text-2)">{f.label.clone()}</text>
                </g>
            }
        })
        .collect_view();
    let edges = l
        .edges
        .iter()
        .map(|e| {
            let label = format!("{} \u{b7} {}", e.family.label(), e.wires.join(", "));
            view! {
                <path d=e.path.clone() fill="none" stroke=stroke(e.family.diagram()) stroke-width="1.5" />
                <text x=e.label_at.0 y=e.label_at.1 text-anchor="middle" font-size="11" fill="var(--text-2)">{label}</text>
            }
        })
        .collect_view();
    let nodes = l
        .nodes
        .iter()
        .map(|n| {
            let (id, at) = (n.id.clone(), (n.x, n.y));
            let (id_key, id_down) = (id.clone(), id.clone());
            view! {
                <g data-testid=format!("diagram-node-{}", n.id) tabindex="0" style:cursor="grab"
                    on:pointerdown=move |ev| {
                        ev.prevent_default();
                        drag.set(Some(Drag {
                            diagram,
                            item: id_down.clone(),
                            pointer: (f64::from(ev.client_x()), f64::from(ev.client_y())),
                            from: at,
                            now: at,
                        }));
                    }
                    on:keydown=move |ev| {
                        let (dx, dy) = match ev.key().as_str() {
                            "ArrowLeft" => (-STEP, 0),
                            "ArrowRight" => (STEP, 0),
                            "ArrowUp" => (0, -STEP),
                            "ArrowDown" => (0, STEP),
                            _ => return,
                        };
                        ev.prevent_default();
                        on_move.run((diagram.label().into(), id_key.clone(), (at.0 + dx).max(0), (at.1 + dy).max(0)));
                    }>
                    <rect x=n.x y=n.y width=NODE_W height=NODE_H rx="2" fill="var(--bg-2)" stroke="var(--line)" />
                    <text x=n.x + NODE_W / 2 y=n.y + NODE_H / 2 + 4 text-anchor="middle" font-size="13" fill="var(--text)">{n.label.clone()}</text>
                </g>
            }
        })
        .collect_view();
    let (w, h) = (l.width.max(MIN_W), l.height.max(MIN_H));
    view! {
        <svg viewBox=format!("0 0 {w} {h}") width=w height=h class="dg-svg"
            role="img" aria-label=sub.diagram.label() data-testid="diagram-svg">
            <defs>
                <pattern id="dg-grid" width="20" height="20" patternUnits="userSpaceOnUse">
                    <path d="M20 0H0V20" fill="none" stroke="var(--line)" stroke-width="0.5" opacity="0.5" />
                </pattern>
            </defs>
            <rect width=w height=h fill="url(#dg-grid)" data-testid="diagram-grid" />
            {frames}{edges}{nodes}
        </svg>
    }
    .into_any()
}

/// The diagram shown when `tab` is not set (or no longer exists): the first of `subs`.
pub fn shown_diagram(subs: &[SubDiagram], tab: Option<Diagram>) -> Diagram {
    tab.filter(|c| subs.iter().any(|s| s.diagram == *c))
        .unwrap_or(subs[0].diagram)
}

/// The sub-diagrams drawn for `g`: the wired ones, plus the devices dropped on them by hand.
pub fn subs_of(g: &Gear) -> Vec<SubDiagram> {
    with_pinned(with_master(&gear_link::wires(g)), &g.diagram_pos)
}

/// Where a device dropped at pointer offset (`px`, `py`) from the top-left of the drawing lands:
/// centred on the pointer, on the grid, never negative.
pub fn drop_spot(px: f64, py: f64) -> (i32, i32) {
    (
        snap(px - f64::from(NODE_W) / 2.0),
        snap(py - f64::from(NODE_H) / 2.0),
    )
}

/// The first free cell of a 4-column grid below the devices already pinned in a diagram.
pub fn next_free_spot(pins: Option<&BTreeMap<String, (i32, i32)>>) -> (i32, i32) {
    let taken = |p: (i32, i32)| pins.is_some_and(|m| m.values().any(|v| *v == p));
    (0..)
        .map(|i| {
            (
                2 * STEP + (i % 4) * (NODE_W + 4 * STEP),
                2 * STEP + (i / 4) * (NODE_H + 4 * STEP),
            )
        })
        .find(|p| !taken(*p))
        .expect("a free cell exists")
}

/// The diagram block: tabs over the sub-diagrams of `gear` (an empty grid when there is none).
/// `on_move` receives (diagram name, device id, x, y); `on_reset` the diagram name to put back
/// to automatic layout; `on_drop` (palette entry id, diagram name, x, y) when a palette row is
/// dropped on the grid. `tab` is the shown diagram (shared so the palette can place into it).
#[component]
pub fn PatchDiagram(
    gear: Signal<Gear>,
    on_move: Callback<(String, String, i32, i32)>,
    on_reset: Callback<String>,
    on_drop: Callback<(String, String, i32, i32)>,
    tab: RwSignal<Option<Diagram>>,
) -> impl IntoView {
    let chosen = tab;
    let drag: RwSignal<Option<Drag>> = RwSignal::new(None);
    #[cfg(target_arch = "wasm32")]
    {
        let mv = window_event_listener(leptos::ev::pointermove, move |ev| {
            drag.update(|d| {
                if let Some(d) = d {
                    d.now = (
                        snap(f64::from(d.from.0) + f64::from(ev.client_x()) - d.pointer.0),
                        snap(f64::from(d.from.1) + f64::from(ev.client_y()) - d.pointer.1),
                    );
                }
            });
        });
        let up = window_event_listener(leptos::ev::pointerup, move |_| {
            if let Some(d) = drag.get_untracked() {
                drag.set(None);
                if d.now != d.from {
                    on_move.run((d.diagram.label().into(), d.item, d.now.0, d.now.1));
                }
            }
        });
        on_cleanup(move || {
            mv.remove();
            up.remove();
        });
    }
    view! {
        <div data-testid="patch-diagram">
            {move || {
                let g = gear.get();
                let subs = subs_of(&g);
                let names: BTreeMap<String, String> = g.items.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
                let groups: BTreeMap<String, String> = g.items.iter().map(|i| (i.id.clone(), i.group.clone())).collect();
                let cur = shown_diagram(&subs, chosen.get());
                let tabs = subs.iter().map(|s| {
                    let d = s.diagram;
                    view! {
                        <button type="button" role="tab" aria-selected=(d == cur).to_string()
                            data-testid=format!("diagram-tab-{}", d.label())
                            on:click=move |_| chosen.set(Some(d))>{d.label()}</button>
                    }
                }).collect_view();
                let sub = subs.iter().find(|s| s.diagram == cur).unwrap();
                let mut pins = g.diagram_pos.get(cur.label()).cloned().unwrap_or_default();
                let placed = !pins.is_empty();
                if let Some(d) = drag.get().filter(|d| d.diagram == cur) {
                    pins.insert(d.item, d.now);
                }
                view! {
                    <div class="tabs" role="tablist">{tabs}
                        {placed.then(|| view! {
                            <button type="button" class="btn ghost" data-testid="diagram-reset"
                                on:click=move |_| on_reset.run(cur.label().into())>{tr("Disposition automatique")}</button>
                        })}
                    </div>
                    {sub.devices.is_empty().then(|| view! {
                        <p class="muted cw-note" data-testid="diagram-empty">{tr("Glissez un appareil de la palette sur la grille pour commencer le sch\u{e9}ma. Les patchs relient ensuite ses ports.")}</p>
                    })}
                    <div class="table-page dg-canvas" data-testid="diagram-canvas"
                        on:dragover=|ev| ev.prevent_default()
                        on:drop=move |ev| {
                            ev.prevent_default();
                            let Some(text) = ev.data_transfer().and_then(|dt| dt.get_data("text/plain").ok()) else { return };
                            let Some(id) = text.strip_prefix(DRAG_PREFIX) else { return };
                            let Some(svg) = ev.current_target()
                                .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                                .and_then(|el| el.query_selector("[data-testid=diagram-svg]").ok().flatten()) else { return };
                            let r = svg.get_bounding_client_rect();
                            let (x, y) = drop_spot(f64::from(ev.client_x()) - r.left(), f64::from(ev.client_y()) - r.top());
                            on_drop.run((id.to_string(), cur.label().into(), x, y));
                        }>{draw(sub, &names, &pins, &groups, drag, on_move)}</div>
                }.into_any()
            }}
        </div>
    }
}

/// Electrical load of every source that has a capacity (see `cablepath_library::power`).
#[component]
pub fn PowerLoads(gear: Signal<Gear>) -> impl IntoView {
    view! {
        {move || {
            let g = gear.get();
            let rows = power::loads(&g);
            if rows.is_empty() {
                return ().into_any();
            }
            let body = rows.into_iter().map(|l| {
                let name = g.item(&l.source).map(|i| i.name.clone()).unwrap_or_else(|| l.source.clone());
                let (load, class) = match (l.total_w, l.permille) {
                    (Some(w), Some(pm)) => (
                        format!("{} W / {} W \u{b7} {}.{} %", w, l.capacity_w, pm / 10, pm % 10),
                        if l.over() { "chip bad" } else { "chip ok" },
                    ),
                    _ => (
                        format!("{} : {}", tr("Inconnue"), l.unknown.join(", ")),
                        "chip bad",
                    ),
                };
                view! { <tr data-testid=format!("power-load-{}", l.source)><td>{name}</td><td><span class=class>{load}</span></td></tr> }
            }).collect_view();
            view! {
                <div class="pane-head"><h2>{tr("Charge \u{e9}lectrique")}</h2></div>
                <table class="table" data-testid="power-loads"><tbody>{body}</tbody></table>
                <p class="muted">{tr("Estimation \u{e0} partir des puissances saisies, \u{e0} faire valider par une personne qualifi\u{e9}e. Un appareil sans puissance rend la charge inconnue.")}</p>
            }.into_any()
        }}
    }
}
