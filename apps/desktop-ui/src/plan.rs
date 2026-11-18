//! Plan view: the DXF drawing as SVG, with a tracing mode where the operator
//! clicks snap points (equipment and tray vertices) to draw a cable path.
//! Coordinates are drawing units, used for drawing only. The length of a
//! traced path is computed by the core (`cablepath-cad` + the engine).

use crate::icons;
use cablepath_app_dto::{PlanDto, TracedPathDto};
use leptos::prelude::*;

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

#[component]
pub fn PlanView(
    plan: PlanDto,
    picks: RwSignal<Vec<String>>,
    tracing: RwSignal<bool>,
    traced: Signal<Vec<TracedPathDto>>,
    /// Layers followed as cable trays, shown to the operator.
    route_layers: Vec<String>,
    error: Signal<Option<String>>,
    on_finish: Callback<()>,
) -> impl IntoView {
    let [x0, y0, x1, y1] = plan.extents;
    let span = (x1 - x0).max(y1 - y0).max(1.0);
    let margin = span * 0.04;
    // SVG y grows downwards; the drawing group is flipped with scale(1,-1),
    // so the viewBox covers [-(y1 + m), -(y0 - m)].
    let view_box = format!(
        "{} {} {} {}",
        x0 - margin,
        -(y1 + margin),
        (x1 - x0) + 2.0 * margin,
        (y1 - y0) + 2.0 * margin
    );
    let r_snap = span * 0.006;
    let r_equip = span * 0.012;
    let snaps = StoredValue::new(plan.snaps.clone());

    let paths = plan
        .paths
        .iter()
        .map(|p| {
            let mut pts = p.points.clone();
            if p.closed && pts.len() > 2 {
                pts.push(pts[0]);
            }
            view! {
                <polyline class=format!("plan-path {}", layer_class(&p.layer))
                    points=points_attr(&pts) vector-effect="non-scaling-stroke"></polyline>
            }
        })
        .collect_view();
    let equipment = plan
        .equipment
        .iter()
        .map(|b| {
            let [x, y] = b.at;
            view! {
                <rect class="plan-equip" x=x - r_equip y=y - r_equip width=2.0 * r_equip height=2.0 * r_equip
                    vector-effect="non-scaling-stroke"></rect>
            }
        })
        .collect_view();
    let labels = plan
        .equipment
        .iter()
        .filter_map(|b| b.tag.clone().map(|t| (t, b.at)))
        .map(|(t, [x, y])| {
            view! { <text class="plan-tag" x=x + r_equip * 1.4 y=-(y + r_equip * 1.2) font-size=span * 0.022>{t}</text> }
        })
        .collect_view();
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
    let mut ordered: Vec<_> = plan.snaps.iter().collect();
    ordered.sort_by_key(|s| s.tag.is_some());
    let snap_dots = ordered
        .into_iter()
        .map(|s| {
            let id = s.id.clone();
            let id2 = s.id.clone();
            let [x, y] = s.at;
            let class = if s.tag.is_some() { "snap snap-equip" } else { "snap" };
            let title = s.tag.clone().unwrap_or_else(|| format!("{} ({})", s.id, s.layer));
            view! {
                <circle class=class class:picked=move || picks.with(|p| p.contains(&id2))
                    cx=x cy=y r=r_snap data-snap=s.id.clone()
                    on:click=move |_| if tracing.get_untracked() { picks.update(|p| p.push(id.clone())) }>
                    <title>{title}</title>
                </circle>
            }
        })
        .collect_view();
    let preview = move || {
        let pts: Vec<[f64; 2]> = picks.with(|p| {
            p.iter()
                .filter_map(|id| snaps.with_value(|s| s.iter().find(|q| &q.id == id).map(|q| q.at)))
                .collect()
        });
        (pts.len() >= 2).then(|| {
            view! { <polyline class="trace-preview" points=points_attr(&pts) vector-effect="non-scaling-stroke"></polyline> }
        })
    };
    let routes = move || {
        let lines = traced
            .get()
            .into_iter()
            .map(|t| {
                view! {
                    <polyline class="traced-path" data-route=t.route_id.clone() pathLength="1"
                        points=points_attr(&t.points) vector-effect="non-scaling-stroke"></polyline>
                }
            })
            .collect_view();
        view! { <g class="routes">{lines}</g> }
    };
    let count = move || picks.with(Vec::len);
    view! {
        <div class="plan-view" data-testid="plan-view">
            <div class="plan-bar">
                <span class="pill mono" data-testid="plan-file">{plan.file_name.clone()}</span>
                <span class=if plan.units_known { "pill" } else { "pill bad" } data-testid="plan-units">
                    {format!("Unit\u{e9}s : {}", plan.units_label)}
                </span>
                <span class="pill">{format!("{} calques", plan.layers.len())}</span>
                <span class="pill" data-testid="plan-route-layers">{format!("Chemins suivis : {}", route_layers.join(", "))}</span>
                {(plan.unsupported_count > 0).then(|| view! {
                    <span class="pill" title="Entit\u{e9}s affich\u{e9}es ou ignor\u{e9}es, jamais mesur\u{e9}es">
                        {format!("{} entit\u{e9}(s) non prise(s) en charge", plan.unsupported_count)}
                    </span>
                })}
                <span class="spacer"></span>
                {move || if tracing.get() {
                    view! {
                        <button type="button" class="btn" on:click=move |_| picks.update(|p| { p.pop(); })
                            disabled=move || count() == 0>{icons::undo()}"Retirer le dernier point"</button>
                        <button type="button" class="btn" on:click=move |_| { tracing.set(false); picks.set(Vec::new()); }>{icons::close()}"Annuler"</button>
                        <button type="button" class="btn primary" data-testid="finish-trace"
                            disabled=move || count() < 2 on:click=move |_| on_finish.run(())>
                            {icons::check()}
                            {move || format!("Terminer le parcours ({} points)", count())}
                        </button>
                    }.into_any()
                } else {
                    view! {
                        <button type="button" class="btn primary" data-testid="start-trace"
                            on:click=move |_| { picks.set(Vec::new()); tracing.set(true); }>
                            {icons::pen()}
                            "Tracer un parcours"
                        </button>
                    }.into_any()
                }}
            </div>
            {move || tracing.get().then(|| view! {
                <p class="plan-hint" role="status">
                    "Cliquez l'\u{e9}quipement de d\u{e9}part puis celui d'arriv\u{e9}e (ajoutez des points de passage si besoin). "
                    "Le trac\u{e9} suit le r\u{e9}seau de chemins de c\u{e2}bles au plus court ; deux points non reli\u{e9}s sont joints en ligne directe. L'aper\u{e7}u en pointill\u{e9} relie seulement les clics."
                </p>
            })}
            {move || error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            <svg class="plan-svg" class:tracing=move || tracing.get() viewBox=view_box
                preserveAspectRatio="xMidYMid meet" role="img" aria-label=format!("Plan {}", plan.file_name)>
                <g transform="scale(1,-1)">
                    {paths}
                    {routes}
                    {preview}
                    {equipment}
                    {snap_dots}
                </g>
                {texts}
                {labels}
            </svg>
        </div>
    }
}

/// Left-pane panels for an open drawing: its layers and its equipment.
#[component]
pub fn PlanInventory(plan: PlanDto) -> impl IntoView {
    let layers = plan
        .layers
        .iter()
        .map(|l| view! { <li class="mono small">{l.clone()}</li> })
        .collect_view();
    let blocks = plan
        .equipment
        .iter()
        .map(|b| {
            view! {
                <li class="inv-row">
                    <span class="mono"><strong>{b.tag.clone().unwrap_or_else(|| "(sans TAG)".into())}</strong></span>
                    <span class="muted small mono">{b.block.clone()}</span>
                </li>
            }
        })
        .collect_view();
    view! {
        <section class="pane-section" data-testid="plan-layers">
            <h2 class="pane-title">"Calques CAO (DXF)" <span class="muted">{plan.layers.len()}</span></h2>
            <ul class="inv-list">{layers}</ul>
        </section>
        <section class="pane-section" data-testid="plan-equipment">
            <h2 class="pane-title">"Blocs \u{e9}quipements (INSERT)" <span class="muted">{plan.equipment.len()}</span></h2>
            <ul class="inv-list">{blocks}</ul>
        </section>
    }
}

/// Desktop toolbar for drawings: a DXF path plus Open / Demo drawing, and
/// Undo last cable / Close while a drawing is open. The path is a plain text
/// field; the core checks it (absolute path to a `.dxf`, read only).
#[component]
pub fn PlanToolbar(
    path: RwSignal<String>,
    open: Signal<bool>,
    can_undo: Signal<bool>,
    busy: Signal<bool>,
    /// Shown here only while no drawing is open (the plan view shows it
    /// otherwise).
    error: Signal<Option<String>>,
    on_open_dxf: Callback<String>,
    on_demo: Callback<()>,
    on_undo: Callback<()>,
    on_close: Callback<()>,
) -> impl IntoView {
    view! {
        <section aria-label="Plan" class="project-toolbar plan-toolbar">
            <label>
                <span class="eyebrow">"Plan (.dxf)"</span>
                <input type="text" class="mono" data-testid="dxf-path"
                    placeholder="C:\\Plans\\Salle517.dxf"
                    prop:value=move || path.get()
                    on:input=move |ev| path.set(event_target_value(&ev)) />
            </label>
            <button type="button" data-testid="open-dxf" disabled=move || busy.get()
                on:click=move |_| on_open_dxf.run(path.get_untracked())>{icons::folder()}"Ouvrir le DXF"</button>
            <button type="button" data-testid="open-demo-plan" disabled=move || busy.get()
                on:click=move |_| on_demo.run(())>{icons::map()}"Plan de d\u{e9}mo"</button>
            {move || open.get().then(|| view! {
                <button type="button" data-testid="undo-route" disabled=move || busy.get() || !can_undo.get()
                    on:click=move |_| on_undo.run(())>{icons::undo()}"Retirer le dernier c\u{e2}ble"</button>
                <button type="button" data-testid="close-plan" disabled=move || busy.get()
                    on:click=move |_| on_close.run(())>{icons::close()}"Fermer le plan"</button>
            })}
            {move || (!open.get()).then(|| error.get()).flatten()
                .map(|e| view! { <p role="alert" class="blockers" data-testid="plan-error">{e}</p> })}
        </section>
    }
}
