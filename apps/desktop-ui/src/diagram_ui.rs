//! Patch diagram (slice L3): one tab per sub-diagram (VIDEO, NETWORK, SYNCHRO...), drawn from
//! the wires of the gear document. Geometry comes from `cablepath_library::layout`; this view only
//! paints it with the shared colours. Devices can be dragged (or moved with the arrow keys); the
//! place is saved in the gear document. Wiring is edited in the patch panel.

use crate::i18n::tr;
use cablepath_gear::Gear;
use cablepath_library::Diagram;
use cablepath_library::diagram::{SubDiagram, with_master};
use cablepath_library::gear_link;
use cablepath_library::layout::{NODE_H, NODE_W, layout_with};
use cablepath_library::power;
use leptos::prelude::*;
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

/// A device being dragged: where the pointer started and where the device started.
#[derive(Clone, PartialEq)]
struct Drag {
    diagram: Diagram,
    item: String,
    pointer: (f64, f64),
    from: (i32, i32),
    now: (i32, i32),
}

#[cfg(target_arch = "wasm32")]
fn snap(v: f64) -> i32 {
    ((v / f64::from(STEP)).round() as i32 * STEP).max(0)
}

fn draw(
    sub: &SubDiagram,
    names: &BTreeMap<String, String>,
    pins: &BTreeMap<String, (i32, i32)>,
    drag: RwSignal<Option<Drag>>,
    on_move: Callback<(String, String, i32, i32)>,
) -> AnyView {
    let l = layout_with(sub, names, pins);
    let diagram = sub.diagram;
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
    view! {
        <svg viewBox=format!("0 0 {} {}", l.width, l.height) width=l.width height=l.height
            role="img" aria-label=sub.diagram.label() data-testid="diagram-svg">
            {edges}{nodes}
        </svg>
    }
    .into_any()
}

/// The diagram block: tabs over the non-empty sub-diagrams of `gear`. `on_move` receives
/// (diagram name, device id, x, y); `on_reset` the diagram name to put back to automatic layout.
#[component]
pub fn PatchDiagram(
    gear: Signal<Gear>,
    on_move: Callback<(String, String, i32, i32)>,
    on_reset: Callback<String>,
) -> impl IntoView {
    let chosen = RwSignal::new(None::<Diagram>);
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
                let subs = with_master(&gear_link::wires(&g));
                if subs.is_empty() {
                    return view! { <p class="muted cw-note" data-testid="diagram-empty">{tr("Aucun patch entre ports de la biblioth\u{e8}que : le sch\u{e9}ma se dessine d\u{e8}s qu\u{2019}un patch existe.")}</p> }.into_any();
                }
                let names: BTreeMap<String, String> = g.items.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
                let cur = chosen.get().filter(|c| subs.iter().any(|s| s.diagram == *c)).unwrap_or(subs[0].diagram);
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
                    <div class="table-page">{draw(sub, &names, &pins, drag, on_move)}</div>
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
