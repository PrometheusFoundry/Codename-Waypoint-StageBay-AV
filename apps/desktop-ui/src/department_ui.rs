//! Cable path departments (ADR-0012): the Plan pane's compact department
//! list. Colour and visibility are display only; lengths never depend on them.

use cablepath_app_dto::CableDepartmentDto;
use leptos::prelude::*;

use crate::format::format_length;
use crate::i18n::{Lang, current, tr};
use crate::project_ui::ProjectCtl;
use crate::workspace_state::Workspace;

/// The department's name in the current language.
pub fn dept_name(d: &CableDepartmentDto) -> String {
    match current() {
        Lang::En => d.name_en.clone(),
        Lang::Fr => d.name_fr.clone(),
    }
}

/// Name for a department key (the key itself if unknown).
pub fn name_of(ws: Workspace, key: &str) -> String {
    ws.departments.with(|v| {
        v.iter()
            .find(|d| d.key == key)
            .map_or_else(|| key.to_string(), dept_name)
    })
}

/// Colour for a department key.
pub fn color_of(ws: Workspace, key: &str) -> Option<String> {
    ws.departments
        .with(|v| v.iter().find(|d| d.key == key).map(|d| d.color.clone()))
}

/// Departments panel: show/hide, colour, "draw with", cable count and total.
#[component]
pub fn DepartmentsPanel(ws: Workspace, ctl: ProjectCtl) -> impl IntoView {
    let new_name = RwSignal::new(String::new());
    let new_color = RwSignal::new(String::from("#3fb950"));
    let units = ws.units;
    let rows = move || {
        ws.departments
            .get()
            .into_iter()
            .map(|d| {
                let key = d.key.clone();
                let (k_vis, k_col, k_act, k_tot) =
                    (key.clone(), key.clone(), key.clone(), key.clone());
                let color = d.color.clone();
                let shown = d.visible;
                let name = dept_name(&d);
                let total = move || {
                    ws.dept_totals.with(|t| {
                        t.iter().find(|(k, _, _)| *k == k_tot).map(|(_, n, um)| {
                            let len = um.map_or_else(
                                || "\u{2014}".to_string(),
                                |v| format_length(v, units.get()),
                            );
                            format!("{n} \u{b7} {len}")
                        })
                    })
                };
                view! {
                    <li class="dept-row" data-dept=key.clone()>
                        <input type="checkbox" prop:checked=shown
                            aria-label=format!("{} {}", tr("Afficher"), name.clone())
                            on:change=move |ev| ctl.on_department_style.run((k_vis.clone(), None, Some(event_target_checked(&ev)))) />
                        <input type="color" class="dept-color" prop:value=color.clone()
                            aria-label=format!("{} {}", tr("Couleur"), name.clone())
                            on:change=move |ev| ctl.on_department_style.run((k_col.clone(), Some(event_target_value(&ev)), None)) />
                        <label class="dept-name">
                            <input type="radio" name="draw-dept"
                                prop:checked=move || ws.active_department.get().as_deref() == Some(k_act.as_str())
                                on:change={
                                    let k = key.clone();
                                    move |_| ws.active_department.set(Some(k.clone()))
                                } />
                            <span style:color=color.clone()>{name.clone()}</span>
                        </label>
                        <span class="muted small mono dept-total">{total}</span>
                    </li>
                }
            })
            .collect_view()
    };
    let add = move |_| {
        let n = new_name.get_untracked();
        if n.trim().is_empty() {
            return;
        }
        ctl.on_department_add.run((n, new_color.get_untracked()));
        new_name.set(String::new());
    };
    view! {
        <section class="pane-section" data-testid="plan-departments">
            <h2 class="pane-title" title=tr("Trac\u{e9} par d\u{e9}partement : la couleur et la visibilit\u{e9} n'ont aucun effet sur les longueurs")>
                {tr("D\u{e9}partements (parcours)")}
            </h2>
            <ul class="inv-list dept-list">{rows}</ul>
            <div class="dept-add">
                <input type="color" prop:value=move || new_color.get()
                    aria-label=tr("Couleur du nouveau d\u{e9}partement")
                    on:input=move |ev| new_color.set(event_target_value(&ev)) />
                <input type="text" data-testid="dept-new-name" placeholder=tr("Nouveau d\u{e9}partement")
                    prop:value=move || new_name.get()
                    on:input=move |ev| new_name.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="dept-add"
                    disabled=move || new_name.with(|n| n.trim().is_empty())
                    on:click=add>{tr("Ajouter")}</button>
            </div>
        </section>
    }
}
