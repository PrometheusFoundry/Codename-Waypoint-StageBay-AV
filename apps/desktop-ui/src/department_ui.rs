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
            <DepartmentSorter ws=ws ctl=ctl />
        </section>
        <crate::project_ui::CeilingCard ws=ws ctl=ctl />
        <crate::id_rule_ui::IdPatternCard shared_busy=ctl.busy />
    }
}

/// The easy regroup list: one row per cable with one coloured square per
/// department. One click puts the cable in that department. "Tous" and
/// "Non assign\u{e9}s" switch the list; the row of squares above it moves every
/// cable of the shown list at once (one save, all or nothing).
#[component]
pub fn DepartmentSorter(ws: Workspace, ctl: ProjectCtl) -> impl IntoView {
    let only_free = RwSignal::new(true);
    let shown = move || {
        let free = only_free.get();
        ws.dept_cables.with(|v| {
            v.iter()
                .filter(|c| !free || c.department.is_none())
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let squares = move |ids: Vec<String>| {
        ws.departments
            .get()
            .into_iter()
            .map(|d| {
                let (key, ids) = (d.key.clone(), ids.clone());
                let label = dept_name(&d);
                view! {
                    <button type="button" class="dept-sq" data-testid="dept-sq" data-dept=d.key.clone()
                        style:background=d.color.clone()
                        title=label.clone() aria-label=label
                        disabled=move || ctl.busy.get()
                        on:click=move |_| ctl.takeoff.on_assign_department.run((ids.clone(), Some(key.clone())))>
                    </button>
                }
            })
            .collect_view()
    };
    view! {
        <div class="dept-sorter" data-testid="dept-sorter">
            <div class="dept-sorter-head">
                <button type="button" class="btn compact" data-testid="dept-sort-free"
                    class:active=move || only_free.get() on:click=move |_| only_free.set(true)>
                    {tr("Non assign\u{e9}s")}
                </button>
                <button type="button" class="btn compact" data-testid="dept-sort-all"
                    class:active=move || !only_free.get() on:click=move |_| only_free.set(false)>
                    {tr("Tous")}
                </button>
                <span class="muted small mono">{move || shown().len()}</span>
            </div>
            {move || {
                let ids: Vec<String> = shown().into_iter().map(|c| c.id).collect();
                (!ids.is_empty()).then(|| view! {
                    <div class="dept-sorter-all">
                        <span class="muted small">{tr("Tous ceux-ci \u{2192}")}</span>
                        <span class="dept-sqs">{squares(ids)}</span>
                    </div>
                })
            }}
            <ul class="inv-list dept-sort-list">
                {move || shown().into_iter().map(|c| {
                    let color = c.department.as_ref().and_then(|k| color_of(ws, k));
                    let ends = format!(
                        "{} \u{2192} {}",
                        c.from.clone().unwrap_or_else(|| "?".into()),
                        c.to.clone().unwrap_or_else(|| "?".into())
                    );
                    view! {
                        <li class="dept-sort-row" data-testid="dept-sort-row" data-route=c.id.clone()>
                            <span class="dept-swatch" style:background=color.unwrap_or_else(|| "transparent".into())
                                style:border="1px solid var(--line)"></span>
                            <span class="mono">{c.id.clone()}</span>
                            <span class="muted small dept-sort-ends">{ends}</span>
                            <span class="dept-sqs">{squares(vec![c.id.clone()])}</span>
                        </li>
                    }
                }).collect_view()}
            </ul>
            {move || shown().is_empty().then(|| view! {
                <p class="muted small">{if only_free.get() {
                    tr("Tous les c\u{e2}bles ont un d\u{e9}partement.")
                } else {
                    tr("Aucun c\u{e2}ble trac\u{e9}.")
                }}</p>
            })}
        </div>
    }
}

/// What the operator picked in the new-cable pop-up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeptChoice {
    /// A listed department, by key.
    Existing(String),
    /// "Other": the typed name and its colour (`#rrggbb`).
    Named(String, String),
}

/// Pop-up shown when a new cable path is finished: pick its department (one
/// click, or the number key), or type another name under "Other". Escape
/// closes it and the points stay on the plan.
#[component]
pub fn DepartmentPrompt(ws: Workspace, on_choose: Callback<DeptChoice>) -> impl IntoView {
    let other = RwSignal::new(false);
    let name = RwSignal::new(String::new());
    let color = RwSignal::new(String::from("#c084fc"));
    let close = move || {
        ws.dept_prompt.set(false);
        // An abandoned cable keeps no route type for the next one.
        ws.trace_route_type.set(String::new());
        other.set(false);
        name.set(String::new());
    };
    let confirm = move || {
        let n = name.get_untracked();
        if n.trim().is_empty() {
            return;
        }
        let c = color.get_untracked();
        other.set(false);
        name.set(String::new());
        on_choose.run(DeptChoice::Named(n.trim().to_string(), c));
    };
    let buttons = move || {
        ws.departments
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, d)| {
                let key = d.key.clone();
                let label = dept_name(&d);
                let hint = (i < 9).then(|| (i + 1).to_string());
                view! {
                    <button type="button" class="btn dept-choice" data-testid="dept-choice"
                        data-dept=key.clone()
                        on:click=move |_| on_choose.run(DeptChoice::Existing(key.clone()))>
                        <span class="dept-swatch" style:background=d.color.clone()></span>
                        <span class="dept-choice-name">{label}</span>
                        <kbd class="pal-key">{hint}</kbd>
                    </button>
                }
            })
            .collect_view()
    };
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        let typing = other.get_untracked();
        match ev.key().as_str() {
            "Escape" => {
                ev.prevent_default();
                ev.stop_propagation();
                close();
            }
            "Enter" if typing => {
                ev.prevent_default();
                ev.stop_propagation();
                confirm();
            }
            k if !typing && k.len() == 1 => {
                if let Some(i) = k.chars().next().and_then(|c| c.to_digit(10)) {
                    let list = ws.departments.get_untracked();
                    if let Some(d) = (i as usize).checked_sub(1).and_then(|i| list.get(i)) {
                        ev.prevent_default();
                        on_choose.run(DeptChoice::Existing(d.key.clone()));
                    }
                }
            }
            _ => {}
        }
    };
    view! {
        <div class="pal-backdrop" class:hidden=move || !ws.dept_prompt.get()
            data-testid="dept-prompt" on:mousedown=move |_| close()>
            <div class="pal dept-prompt" role="dialog" aria-modal="true"
                aria-label=tr("D\u{e9}partement du c\u{e2}ble")
                on:mousedown=|ev| ev.stop_propagation() on:keydown=on_key>
                <h2 class="pane-title">{tr("\u{c0} quel d\u{e9}partement appartient ce c\u{e2}ble\u{a0}?")}</h2>
                <div class="dept-choices">{buttons}</div>
                <button type="button" class="btn dept-choice" data-testid="dept-other"
                    class:active=move || other.get()
                    on:click=move |_| other.update(|o| *o = !*o)>
                    <span class="dept-swatch dept-swatch-other"></span>
                    <span class="dept-choice-name">{tr("Autre\u{2026}")}</span>
                </button>
                {move || other.get().then(|| view! {
                    <div class="dept-add dept-other-row">
                        <input type="color" prop:value=move || color.get()
                            aria-label=tr("Couleur du nouveau d\u{e9}partement")
                            on:input=move |ev| color.set(event_target_value(&ev)) />
                        <input type="text" data-testid="dept-other-name" maxlength="40"
                            placeholder=tr("Nom du d\u{e9}partement")
                            prop:value=move || name.get()
                            on:input=move |ev| name.set(event_target_value(&ev)) />
                        <button type="button" class="btn primary" data-testid="dept-other-ok"
                            disabled=move || name.with(|n| n.trim().is_empty())
                            on:click=move |_| confirm()>{tr("Tracer")}</button>
                    </div>
                })}
                <label class="bulk-field dept-route-type"
                    on:keydown=|ev: leptos::ev::KeyboardEvent| {
                        // Typing in the route type fields must not fire the
                        // pop-up's number shortcuts (Escape still closes it).
                        if ev.key() != "Escape" {
                            ev.stop_propagation();
                        }
                    }>
                    <span>{tr("Type de parcours (facultatif)")}</span>
                    <crate::route_type_ui::RouteTypePicker choice=ws.trace_route_type
                        disabled=false allow_clear=false testid="trace-route-type" />
                </label>
                <p class="pal-foot muted small">{tr("1 clic ou touche num\u{e9}rique \u{b7} \u{c9}chap : revenir au trac\u{e9}")}</p>
            </div>
        </div>
    }
}
