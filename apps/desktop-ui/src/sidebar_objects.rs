//! "Objets du projet" in the left sidebar: the drawing and the cables as
//! grouped lists with counts, like the object lists of LED Wall Tool's sidebar
//! (layout idea only). Counts and ids come from the core's results; nothing is
//! computed here.

use crate::i18n::tr;
use crate::workspace_state::Section;
use leptos::prelude::*;

/// Drawing and cable lists. `cables` is `(route id, resolved)` in list order.
/// A click on a cable opens it on the plan, framed (`focus`).
pub fn project_objects(
    section: RwSignal<Section>,
    drawing: Option<String>,
    project: Option<crate::project_ui::ProjectCtl>,
    cables: Vec<(String, bool)>,
    groups: Vec<crate::schedule_tabs::TypeGroup>,
    selected: Signal<Option<String>>,
    focus: Callback<String>,
) -> impl IntoView {
    let resolved = cables.iter().filter(|(_, ok)| *ok).count();
    let total = cables.len();
    let several = project
        .map(|c| c.drawings.get_untracked())
        .filter(|d| d.len() > 1)
        .unwrap_or_default();
    let drawing_count = several.len().max(usize::from(drawing.is_some()));
    let drawing_row = match drawing {
        _ if !several.is_empty() => several
            .into_iter()
            .map(|d| {
                let (id, active, title) = (d.source_id, d.active, d.name.clone());
                view! {
                    <button type="button" class="obj-row" data-testid="obj-drawing" title=title
                        aria-current=active.then_some("true")
                        on:click=move |_| {
                            section.set(Section::Drawings);
                            if let Some(c) = project.filter(|_| !active) {
                                c.on_activate_drawing.run(id.clone());
                            }
                        }>
                        <span class="mono obj-name">{d.name}</span>
                    </button>
                }
            })
            .collect_view()
            .into_any(),
        Some(name) => {
            let title = name.clone();
            view! {
                <button type="button" class="obj-row" data-testid="obj-drawing" title=title
                    on:click=move |_| section.set(Section::Drawings)>
                    <span class="mono obj-name">{name}</span>
                </button>
            }
            .into_any()
        }
        None => {
            view! { <p class="muted small obj-empty" data-testid="obj-no-drawing">{tr("Aucun plan")}</p> }
                .into_any()
        }
    };
    let rows = cables
        .into_iter()
        .map(|(id, ok)| cable_row(id, ok, selected, focus))
        .collect_view();
    let group_views = groups
        .into_iter()
        .map(|g| {
            let n_cables = g.cables.len();
            let rows = g
                .cables
                .into_iter()
                .map(|(id, ok)| cable_row(id, ok, selected, focus))
                .collect_view();
            view! {
                <details class="tree-node" data-testid="obj-group">
                    <summary><span class="obj-name">{crate::schedule_tabs::group_label(&g.name)}</span><span class="mono obj-count">{n_cables}</span></summary>
                    <ul class="obj-list">{rows}</ul>
                </details>
            }
        })
        .collect_view();
    view! {
        <section class="objects" aria-label=tr("Objets du projet") data-testid="sb-objects">
            <details class="tree-node" open=true>
                <summary><span class="obj-name">{tr("Plans")}</span><span class="mono obj-count">{drawing_count}</span></summary>
                {drawing_row}
            </details>
            <details class="tree-node" open=true>
                <summary><span class="obj-name">{tr("Groupes de c\u{e2}bles")}</span>
                    <span class="mono obj-count" data-testid="obj-cable-count">{format!("{resolved}/{total}")}</span></summary>
                {if total == 0 {
                    view! { <p class="muted small obj-empty">{tr("Aucun c\u{e2}ble")}</p> }.into_any()
                } else {
                    group_views.into_any()
                }}
            </details>
            <details class="tree-node">
                <summary><span class="obj-name">{tr("Tous les c\u{e2}bles")}</span><span class="mono obj-count">{total}</span></summary>
                <ul class="obj-list">{rows}</ul>
            </details>
        </section>
    }
}

fn cable_row(
    id: String,
    ok: bool,
    selected: Signal<Option<String>>,
    focus: Callback<String>,
) -> impl IntoView {
    let (id_cur, id_click, id_ctx) = (id.clone(), id.clone(), id.clone());
    view! {
        <li>
            <button type="button" class="obj-row" data-testid="obj-cable" data-cable=id_ctx
                aria-current=move || (selected.get().as_deref() == Some(id_cur.as_str())).then_some("true")
                on:click=move |_| focus.run(id_click.clone())>
                <span class=if ok { "dot ok" } else { "dot err" }
                    title=if ok { tr("R\u{e9}solu") } else { tr("Non r\u{e9}solu") } aria-hidden="true"></span>
                <span class="mono obj-name">{id}</span>
            </button>
        </li>
    }
}
