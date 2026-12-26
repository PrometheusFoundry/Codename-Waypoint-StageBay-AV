//! "Besoins en câbles" (ADR-0015): the cable list per department and per
//! category, computed by the core from the diagram, the pull sheet and the
//! traces. This page only shows it: every count and total comes from the
//! core, measured and provisional lengths are never added together.

use cablepath_app_dto::needs::{
    CableNeedsDto, NeedsCategoryDto, NeedsDepartmentDto, NeedsTotalsDto, NeedsTypeDto,
};
use leptos::prelude::*;

use crate::format::{UnitMode, format_length};
use crate::i18n::{Lang, current, tr};
use crate::workspace_state::Workspace;

/// What the page needs from the app: the last answer, a way to ask again
/// and a way to write the CSV (`"summary"` or `"cables"`).
#[derive(Clone, Copy)]
pub struct NeedsCtl {
    pub data: RwSignal<Option<Result<CableNeedsDto, String>>>,
    pub loading: RwSignal<bool>,
    pub on_refresh: Callback<()>,
    pub on_export: Callback<&'static str>,
    /// Where the last CSV went (path), or why not.
    pub export_note: RwSignal<Option<Result<String, String>>>,
    /// Folder of the project the answer is for.
    pub project: RwSignal<String>,
}

impl NeedsCtl {
    /// The open project, on every state from the core: another one starts
    /// without the last answer.
    pub fn project_seen(&self, path: &str) {
        if self.project.with_untracked(|p| p == path) {
            return;
        }
        self.project.set(path.to_string());
        self.data.set(None);
        self.export_note.set(None);
    }
}

fn len(um: Option<i64>, units: UnitMode) -> String {
    um.map_or_else(|| "\u{2014}".to_string(), |v| format_length(v, units))
}

/// The counts of one level. Measured and provisional stay two numbers.
fn totals_line(t: &NeedsTotalsDto, units: UnitMode) -> impl IntoView + use<> {
    let mut parts = vec![format!("{} {}", t.cables, tr("c\u{e2}bles"))];
    parts.push(format!("{} {}", tr("mesur\u{e9}s\u{a0}:"), len(t.measured_um, units)));
    if t.sheet + t.estimated > 0 {
        parts.push(format!(
            "{} {}",
            tr("provisoire (feuille, estimation)\u{a0}:"),
            len(t.provisional_um, units)
        ));
    }
    if t.no_length > 0 {
        parts.push(format!("{} {}", t.no_length, tr("sans longueur")));
    }
    if t.in_rack > 0 {
        parts.push(format!("{} {}", t.in_rack, tr("dans une baie")));
    }
    view! { <span class="muted small mono">{parts.join(" \u{b7} ")}</span> }
}

fn type_rows(ty: &NeedsTypeDto, units: UnitMode) -> impl IntoView + use<> {
    let name = ty
        .cable_type
        .clone()
        .unwrap_or_else(|| tr("Sans type").to_string());
    let stock = ty
        .stock
        .iter()
        .map(|s| {
            let prov = if s.provisional > 0 {
                format!(" + {} {}", s.provisional, tr("provisoire(s)"))
            } else {
                String::new()
            };
            format!("{} \u{d7} {}{}", s.measured, format_length(s.length_um, units), prov)
        })
        .collect::<Vec<_>>()
        .join(" \u{b7} ");
    let t = &ty.totals;
    view! {
        <tr data-testid="needs-type">
            <td>{name}</td>
            <td class="mono">{t.cables}</td>
            <td class="mono">{len(t.measured_um, units)}</td>
            <td class="mono">{len(t.provisional_um, units)}</td>
            <td class="mono">{stock}</td>
        </tr>
    }
}

fn category_view(c: &NeedsCategoryDto, units: UnitMode) -> impl IntoView + use<> {
    let name = match current() {
        Lang::En => c.name_en.clone(),
        Lang::Fr => c.name_fr.clone(),
    };
    let rows = c.types.iter().map(|t| type_rows(t, units)).collect_view();
    view! {
        <div class="needs-cat" data-testid="needs-category" data-category=c.key.clone()>
            <h4 class="needs-cat-title">{name}" "{totals_line(&c.totals, units)}</h4>
            <table class="table">
                <thead><tr>
                    <th>{tr("Type de c\u{e2}ble")}</th><th>{tr("C\u{e2}bles")}</th>
                    <th>{tr("Mesur\u{e9}")}</th><th>{tr("Provisoire")}</th>
                    <th>{tr("Pi\u{e8}ces en stock")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </div>
    }
}

fn department_view(ws: Workspace, d: &NeedsDepartmentDto, units: UnitMode) -> impl IntoView + use<> {
    let (name, color) = match &d.key {
        Some(k) => (
            crate::department_ui::name_of(ws, k),
            crate::department_ui::color_of(ws, k),
        ),
        None => (tr("Sans d\u{e9}partement").to_string(), None),
    };
    let cats = d.categories.iter().map(|c| category_view(c, units)).collect_view();
    view! {
        <section class="needs-dept" data-testid="needs-department"
            data-dept=d.key.clone().unwrap_or_default()>
            <h3 class="needs-dept-title">
                <span class="dept-swatch" style:background=color.unwrap_or_else(|| "transparent".into())
                    style:border="1px solid var(--line)"></span>
                <span>{name}</span>" "{totals_line(&d.totals, units)}
            </h3>
            {cats}
        </section>
    }
}

/// The page body for one answer of the core.
#[component]
pub fn CableNeedsView(ws: Workspace, needs: CableNeedsDto) -> impl IntoView {
    let units = ws.units.get_untracked();
    let findings = (!needs.findings.is_empty()).then(|| {
        let items = needs
            .findings
            .iter()
            .map(|f| {
                let who = f.cable_id.clone().map(|c| format!("{c} \u{2014} ")).unwrap_or_default();
                view! {
                    <li data-testid="needs-finding" data-code=f.code.clone()>
                        <span class="chip warn">{f.code.clone()}</span>" "
                        {who}{crate::i18n_msg::tr_msg(&f.message)}
                    </li>
                }
            })
            .collect_view();
        view! {
            <section class="needs-findings" data-testid="needs-findings">
                <h3>{tr("\u{c0} v\u{e9}rifier")}</h3>
                <ul class="inv-list">{items}</ul>
            </section>
        }
    });
    let depts = needs.departments.iter().map(|d| department_view(ws, d, units)).collect_view();
    view! {
        <div class="needs-body">
            <p class="needs-total" data-testid="needs-total">
                <strong>{tr("Total")}</strong>" "{totals_line(&needs.totals, units)}
            </p>
            {findings}
            {depts}
        </div>
    }
}

/// The tab: refresh and export buttons, then the last answer.
#[component]
pub fn CableNeedsTab(ws: Workspace, ctl: NeedsCtl) -> impl IntoView {
    // Computed on request: the first time the tab opens, then on "Actualiser".
    if ctl.data.get_untracked().is_none() && !ctl.loading.get_untracked() {
        ctl.on_refresh.run(());
    }
    view! {
        <div class="needs-tab" data-testid="tab-needs">
            <div class="needs-bar">
                <button type="button" class="btn" data-testid="needs-refresh"
                    disabled=move || ctl.loading.get()
                    on:click=move |_| ctl.on_refresh.run(())>{tr("Actualiser")}</button>
                <button type="button" class="btn" data-testid="needs-export-summary"
                    disabled=move || ctl.loading.get() || !matches!(ctl.data.get(), Some(Ok(_)))
                    on:click=move |_| ctl.on_export.run("summary")>{tr("Exporter le r\u{e9}sum\u{e9} (CSV)")}</button>
                <button type="button" class="btn" data-testid="needs-export-cables"
                    disabled=move || ctl.loading.get() || !matches!(ctl.data.get(), Some(Ok(_)))
                    on:click=move |_| ctl.on_export.run("cables")>{tr("Exporter les c\u{e2}bles (CSV)")}</button>
                {move || ctl.loading.get().then(|| view! { <span class="muted small" role="status">{tr("Calcul\u{2026}")}</span> })}
            </div>
            {move || ctl.export_note.get().map(|r| match r {
                Ok(p) => view! { <p class="gear-note" data-testid="needs-export-result"><span class="chip ok">{tr("Export \u{e9}crit")}</span>" "<span class="mono">{p}</span></p> }.into_any(),
                Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
            })}
            {move || {
                // A change of unit redraws the lengths.
                ws.units.track();
                match ctl.data.get() {
                None => view! { <p class="muted small">{tr("Ouvrez ou actualisez pour calculer les besoins.")}</p> }.into_any(),
                Some(Err(e)) => view! { <p role="alert" class="blockers" data-testid="needs-error">{e}</p> }.into_any(),
                Some(Ok(n)) if n.departments.is_empty() => view! { <p class="muted small" data-testid="needs-empty">{tr("Aucun c\u{e2}ble \u{e0} lister pour l'instant.")}</p> }.into_any(),
                Some(Ok(n)) => view! { <CableNeedsView ws=ws needs=n /> }.into_any(),
                }
            }}
        </div>
    }
}
