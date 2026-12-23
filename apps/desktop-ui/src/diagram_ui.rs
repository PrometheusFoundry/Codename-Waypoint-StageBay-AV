//! Patch diagram (slice L3): one tab per sub-diagram (VIDEO, NETWORK, SYNCHRO...), drawn from
//! the wires of the gear document. Geometry comes from `cablepath_library::layout`; this view only
//! paints it with the shared colours. Read-only: wiring is edited in the patch panel.

use crate::i18n::tr;
use cablepath_gear::Gear;
use cablepath_library::Diagram;
use cablepath_library::diagram::{SubDiagram, all_sub_diagrams};
use cablepath_library::gear_link;
use cablepath_library::layout::{NODE_H, NODE_W, layout};
use leptos::prelude::*;
use std::collections::BTreeMap;

fn stroke(d: Diagram) -> &'static str {
    match d {
        Diagram::Video => "var(--accent-2)",
        Diagram::Network => "var(--ok)",
        Diagram::Sync => "var(--warn)",
        Diagram::Audio => "var(--violet)",
        Diagram::Usb => "var(--text-2)",
        Diagram::Power => "var(--err-text)",
    }
}

fn draw(sub: &SubDiagram, names: &BTreeMap<String, String>) -> AnyView {
    let l = layout(sub, names);
    let colour = stroke(sub.diagram);
    let edges = l
        .edges
        .iter()
        .map(|e| {
            let label = format!("{} \u{b7} {}", e.family.label(), e.wires.join(", "));
            view! {
                <path d=e.path.clone() fill="none" stroke=colour stroke-width="1.5" />
                <text x=e.label_at.0 y=e.label_at.1 text-anchor="middle" font-size="11" fill="var(--text-2)">{label}</text>
            }
        })
        .collect_view();
    let nodes = l
        .nodes
        .iter()
        .map(|n| {
            view! {
                <g data-testid=format!("diagram-node-{}", n.id)>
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

/// The diagram block: tabs over the non-empty sub-diagrams of `gear`.
#[component]
pub fn PatchDiagram(gear: Signal<Gear>) -> impl IntoView {
    let chosen = RwSignal::new(None::<Diagram>);
    view! {
        <div data-testid="patch-diagram">
            {move || {
                let g = gear.get();
                let subs = all_sub_diagrams(&gear_link::wires(&g));
                if subs.is_empty() {
                    return view! { <p class="muted" data-testid="diagram-empty">{tr("Aucun patch entre ports de la biblioth\u{e8}que : le sch\u{e9}ma se dessine d\u{e8}s qu\u{2019}un patch existe.")}</p> }.into_any();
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
                view! {
                    <div class="tabs" role="tablist">{tabs}</div>
                    <div style="overflow:auto">{draw(sub, &names)}</div>
                }.into_any()
            }}
        </div>
    }
}
