//! Patch diagram (slice L3): one tab per sub-diagram (VIDEO, NETWORK, SYNCHRO...), drawn from
//! the wires of the gear document. Geometry comes from `cablepath_library::layout`; this view only
//! paints it with the shared colours. Devices can be dragged (or moved with the arrow keys); the
//! place is saved in the gear document. Wiring is edited in the patch panel.

use crate::i18n::tr;
use cablepath_gear::{Dir, Gear};
use cablepath_library::{Diagram, Family};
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
const MIN_W: i32 = 1600;
const MIN_H: i32 = 900;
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

/// What is selected in the diagram, for Delete and the delete button.
#[derive(Clone, PartialEq)]
pub enum Sel {
    /// A device block of a diagram.
    Node(Diagram, String),
    /// The link of one family between two devices.
    Link(String, String, Family),
}

/// A patch being drawn from a port: where it started and the pointer, in drawing units.
#[derive(Clone, PartialEq)]
struct WireDrag {
    from: (String, String),
    start: (f64, f64),
    origin: (f64, f64),
    now: (f64, f64),
}

/// One port of a block: id, label, direction and whether a patch uses it.
type PortDot = (String, String, Dir, bool);

/// Keep devices where they are drawn now when a change adds or removes patches: every diagram
/// the user already laid out by hand keeps the spot of each device that still belongs to it.
pub fn freeze_layout(before: &Gear, after: &mut Gear) {
    let names: BTreeMap<String, String> = before.items.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
    let now = subs_of(after);
    for sub in subs_of(before) {
        let label = sub.diagram.label();
        let Some(pins) = before.diagram_pos.get(label) else { continue };
        let Some(kept) = now.iter().find(|s| s.diagram == sub.diagram) else { continue };
        for n in layout_with(&sub, &names, pins).nodes {
            if kept.devices.contains(&n.id) && after.item(&n.id).is_some() {
                after.diagram_pos.entry(label.into()).or_default().entry(n.id).or_insert((n.x.max(0), n.y.max(0)));
            }
        }
    }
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
    ports: &BTreeMap<String, Vec<PortDot>>,
    sel: RwSignal<Option<Sel>>,
    wire: RwSignal<Option<WireDrag>>,
    on_connect: Callback<(String, String, String, String)>,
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
            let me = Sel::Link(e.from.clone(), e.to.clone(), e.family);
            let (me_click, me_look) = (me.clone(), me);
            view! {
                <path d=e.path.clone() fill="none" stroke=stroke(e.family.diagram())
                    stroke-width=move || if sel.get().as_ref() == Some(&me_look) { "3.5" } else { "1.5" } />
                <path d=e.path.clone() fill="none" stroke="transparent" stroke-width="12" style:cursor="pointer"
                    data-testid=format!("diagram-link-{}-{}", e.from, e.to)
                    on:pointerdown=move |ev| { ev.stop_propagation(); sel.set(Some(me_click.clone())); } />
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
            let me = Sel::Node(diagram, id.clone());
            let (me_look, me_width) = (me.clone(), me.clone());
            let dots = port_dots(&n.id, n.x, n.y, ports.get(&n.id).map(Vec::as_slice).unwrap_or(&[]), wire, on_connect);
            view! {
                <g data-testid=format!("diagram-node-{}", n.id) tabindex="0" style:cursor="grab"
                    on:pointerdown=move |ev| {
                        ev.prevent_default();
                        sel.set(Some(me.clone()));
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
                    <rect x=n.x y=n.y width=NODE_W height=NODE_H rx="2" fill="var(--bg-2)"
                        stroke=move || if sel.get().as_ref() == Some(&me_look) { "var(--accent-2)" } else { "var(--line)" }
                        stroke-width=move || if sel.get().as_ref() == Some(&me_width) { "2.5" } else { "1" } />
                    <text x=n.x + NODE_W / 2 y=n.y + NODE_H / 2 + 4 text-anchor="middle" font-size="13" fill="var(--text)" pointer-events="none">{n.label.clone()}</text>
                    {dots}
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
            <rect width=w height=h fill="url(#dg-grid)" data-testid="diagram-grid"
                on:pointerdown=move |_| sel.set(None) />
            {frames}{edges}{nodes}
            {move || wire.get().map(|w| view! {
                <line x1=w.start.0 y1=w.start.1 x2=w.now.0 y2=w.now.1 stroke="var(--accent-2)"
                    stroke-width="2" stroke-dasharray="4 3" pointer-events="none" data-testid="diagram-wire-drag" />
            })}
        </svg>
    }
    .into_any()
}

/// The ports of a block as small dots: inputs along its top edge, outputs (and two-way ports)
/// along its bottom edge. A filled dot is patched. Dragging from a dot to another dot patches them.
fn port_dots(
    item: &str,
    x: i32,
    y: i32,
    ports: &[PortDot],
    wire: RwSignal<Option<WireDrag>>,
    on_connect: Callback<(String, String, String, String)>,
) -> AnyView {
    let place = |list: Vec<&PortDot>, at_y: i32| -> Vec<(f64, f64, PortDot)> {
        let n = list.len() as f64;
        let pitch = (f64::from(NODE_W - 20) / n.max(1.0)).min(16.0);
        list.into_iter()
            .enumerate()
            .map(|(i, p)| {
                let cx = f64::from(x) + f64::from(NODE_W) / 2.0 + (i as f64 - (n - 1.0) / 2.0) * pitch;
                (cx, f64::from(at_y), p.clone())
            })
            .collect()
    };
    let top = place(ports.iter().filter(|p| p.2 == Dir::In).collect(), y);
    let bottom = place(ports.iter().filter(|p| p.2 != Dir::In).collect(), y + NODE_H);
    top.into_iter()
        .chain(bottom)
        .map(|(cx, cy, (pid, label, _, patched))| {
            let (down_item, down_port) = (item.to_string(), pid.clone());
            let (up_item, up_port) = (item.to_string(), pid.clone());
            view! {
                <circle cx=cx cy=cy r="4.5" fill=if patched { "var(--accent-2)" } else { "var(--bg-0)" }
                    stroke="var(--accent-2)" stroke-width="1.5" style:cursor="crosshair"
                    data-testid=format!("port-{item}-{pid}")
                    on:pointerdown=move |ev| {
                        ev.stop_propagation();
                        ev.prevent_default();
                        let origin = ev.target()
                            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                            .and_then(|el| el.closest("svg").ok().flatten())
                            .map(|svg| { let r = svg.get_bounding_client_rect(); (r.left(), r.top()) })
                            .unwrap_or((0.0, 0.0));
                        wire.set(Some(WireDrag {
                            from: (down_item.clone(), down_port.clone()),
                            start: (cx, cy),
                            origin,
                            now: (cx, cy),
                        }));
                    }
                    on:pointerup=move |ev| {
                        ev.stop_propagation();
                        if let Some(w) = wire.get_untracked() {
                            wire.set(None);
                            if w.from != (up_item.clone(), up_port.clone()) {
                                on_connect.run((w.from.0, w.from.1, up_item.clone(), up_port.clone()));
                            }
                        }
                    }>
                    <title>{label}</title>
                </circle>
            }
        })
        .collect_view()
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
    on_connect: Callback<(String, String, String, String)>,
    on_delete: Callback<Sel>,
    on_undo: Callback<()>,
) -> impl IntoView {
    let chosen = tab;
    let drag: RwSignal<Option<Drag>> = RwSignal::new(None);
    let wire: RwSignal<Option<WireDrag>> = RwSignal::new(None);
    let sel: RwSignal<Option<Sel>> = RwSignal::new(None);
    // Stay on the diagram being worked on when a patch adds or removes other diagrams.
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if chosen.get().is_none() {
            chosen.set(Some(shown_diagram(&subs_of(&gear.get()), None)));
        }
    });
    #[cfg(not(target_arch = "wasm32"))]
    let _ = on_undo;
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
        let wmv = window_event_listener(leptos::ev::pointermove, move |ev| {
            wire.update(|w| {
                if let Some(w) = w {
                    w.now = (f64::from(ev.client_x()) - w.origin.0, f64::from(ev.client_y()) - w.origin.1);
                }
            });
        });
        let key = window_event_listener(leptos::ev::keydown, move |ev| {
            let in_field = ev
                .target()
                .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
                .is_some_and(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"));
            if in_field {
                return;
            }
            if (ev.ctrl_key() || ev.meta_key()) && ev.key().eq_ignore_ascii_case("z") {
                ev.prevent_default();
                on_undo.run(());
            } else if matches!(ev.key().as_str(), "Delete" | "Backspace") {
                if let Some(s) = sel.get_untracked() {
                    ev.prevent_default();
                    sel.set(None);
                    on_delete.run(s);
                }
            }
        });
        let up = window_event_listener(leptos::ev::pointerup, move |_| {
            wire.set(None);
            if let Some(d) = drag.get_untracked() {
                drag.set(None);
                if d.now != d.from {
                    on_move.run((d.diagram.label().into(), d.item, d.now.0, d.now.1));
                }
            }
        });
        on_cleanup(move || {
            mv.remove();
            wmv.remove();
            key.remove();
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
                let ports: BTreeMap<String, Vec<PortDot>> = g.items.iter().map(|i| {
                    let dots = i.ports().map(|(_, p)| {
                        let here = |e: &cablepath_gear::End| e.item == i.id && e.port == p.id;
                        (p.id.clone(), p.label.clone(), p.dir, g.patches.iter().any(|x| here(&x.from) || here(&x.to)))
                    }).collect();
                    (i.id.clone(), dots)
                }).collect();
                if let Some(d) = drag.get().filter(|d| d.diagram == cur) {
                    pins.insert(d.item, d.now);
                }
                view! {
                    <div class="tabs" role="tablist">{tabs}
                        <button type="button" class="btn ghost" data-testid="diagram-delete"
                            disabled=move || sel.with(Option::is_none)
                            on:click=move |_| if let Some(s) = sel.get_untracked() { sel.set(None); on_delete.run(s); }>{tr("Supprimer la s\u{e9}lection")}</button>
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
                        }>{draw(sub, &names, &pins, &groups, drag, on_move, &ports, sel, wire, on_connect)}</div>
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
