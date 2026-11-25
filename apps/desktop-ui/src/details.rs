//! "Détails du parcours": the right-hand panel for a selected cable. Core
//! values only; fields the core does not provide yet are disabled controls
//! with an "à venir" chip. Nothing here adds or estimates a length.

use crate::components::*;
use crate::format::{UnitMode, format_length, joint_label};
use crate::icons;
use crate::inspector::InspectorTab;
use cablepath_app_dto::{ContributionSourceDto, SeverityDto};
use leptos::prelude::*;

/// A disabled select with an "à venir" chip naming the milestone.
fn concept_select(label: &'static str, milestone: &'static str) -> impl IntoView {
    view! {
        <div class="rd-row" data-testid="rd-concept">
            <label class="rd-field">
                <span class="rd-label">{label}</span>
                <select disabled=true aria-label=label><option>"\u{2014}"</option></select>
            </label>
            <span class="chip concept mini" title=format!("{label} : {milestone}")>"\u{e0} venir"</span>
        </div>
    }
}

/// "Type de câble" and "Connecteur" of a route. The select offers the
/// project's active library types first, then the applied inventory's
/// families that no library type shadows. With neither, both stay disabled
/// "à venir" controls. Choosing a type only picks which catalog the core
/// uses; the connector is read-only (from the library type or the family).
fn cable_rows(entry: &RouteEntry, inventory: Option<InventoryCtl>) -> impl IntoView + use<> {
    let route_id = entry.route_id.clone();
    let current = entry.cable_type.clone();
    let connector = entry.connector.clone();
    // A real drawing has no built-in catalog: the line stays unresolved until
    // a cable type is chosen.
    let missing = entry
        .result
        .findings
        .iter()
        .any(|f| f.code == "STOCK_CATALOG_MISSING");
    move || {
        let Some(ctl) = inventory else {
            return no_type_rows(missing).into_any();
        };
        let library = ctl.library.get();
        let families: Vec<String> = ctl
            .status
            .with(|s| {
                s.as_ref()
                    .map(|s| s.families.iter().map(|f| f.name.clone()).collect())
            })
            .unwrap_or_default();
        if library.is_empty() && families.is_empty() && ctl.status.with(Option::is_none) {
            return no_type_rows(missing).into_any();
        }
        let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
        let is_current = |n: &str| current.as_deref().is_some_and(|c| same(c, n));
        let mut options = vec![view! {
            <option value="" selected=current.is_none()>"\u{2014} catalogue par d\u{e9}faut"</option>
        }
        .into_any()];
        let mut known = current.is_none();
        for t in library.iter().filter(|t| !t.archived) {
            let sel = is_current(&t.name);
            known |= sel;
            let (value, label) = (
                t.name.clone(),
                format!("{} \u{b7} biblioth\u{e8}que", t.name),
            );
            options.push(view! { <option value=value selected=sel>{label}</option> }.into_any());
        }
        for f in families
            .iter()
            .filter(|f| !library.iter().any(|t| same(&t.name, f)))
        {
            let sel = is_current(f);
            known |= sel;
            let (value, label) = (f.clone(), f.clone());
            options.push(view! { <option value=value selected=sel>{label}</option> }.into_any());
        }
        let from_library = current
            .as_deref()
            .and_then(|c| library.iter().find(|t| same(&t.name, c)));
        if let (false, Some(c)) = (known, current.clone()) {
            let label = if from_library.is_some_and(|t| t.archived) {
                format!("{c} (archiv\u{e9})")
            } else {
                format!("{c} (absent de l'inventaire)")
            };
            options
                .push(view! { <option value=c.clone() selected=true>{label}</option> }.into_any());
        }
        let (chip, chip_title) = match from_library {
            Some(t) if !t.connector.is_empty() => (
                "biblioth\u{e8}que",
                "Le connecteur vient du type de la biblioth\u{e8}que",
            ),
            _ => (
                "famille",
                "Le connecteur vient de la famille de l'inventaire",
            ),
        };
        let rid = route_id.clone();
        let on_change = move |ev| {
            let v = event_target_value(&ev);
            ctl.on_set_type
                .run((rid.clone(), (!v.is_empty()).then_some(v)));
        };
        view! {
            <div class="rd-row" data-testid="rd-cable-row">
                <label class="rd-field">
                    <span class="rd-label">"Type de c\u{e2}ble"</span>
                    <select aria-label="Type de c\u{e2}ble" data-testid="rd-cable-type"
                        disabled=move || ctl.busy.get() on:change=on_change>{options}</select>
                </label>
                {missing.then(|| view! { <span class="chip warn" data-testid="rd-choose-type">"Choisissez le type de c\u{e2}ble"</span> })}
            </div>
            <div class="rd-row" data-testid="rd-connector-row">
                <span class="rd-label">"Connecteur"</span>
                <strong class="mono" data-testid="rd-connector">{connector.clone().unwrap_or_else(|| "\u{2014}".to_string())}</strong>
                <span class="chip mini" data-testid="rd-connector-source" title=chip_title>{chip}</span>
            </div>
        }
        .into_any()
    }
}

/// No library type and no inventory: nothing to choose from yet.
fn no_type_rows(missing: bool) -> impl IntoView {
    view! {
        {missing.then(|| view! { <p class="chip warn" role="note" data-testid="rd-choose-type">"Choisissez le type de c\u{e2}ble : cr\u{e9}ez un type (Biblioth\u{e8}que) ou appliquez un inventaire (R\u{e9}glages)."</p> })}
        {concept_select("Type de c\u{e2}ble", "biblioth\u{e8}que ou inventaire des c\u{e2}bles")}
        {concept_select("Connecteur", "biblioth\u{e8}que ou inventaire des c\u{e2}bles")}
    }
}

/// One line of the calculation trace: `Some(true)` check, `Some(false)` cross,
/// `None` neutral (nothing to verify).
fn trace_line(state: Option<bool>, text: String) -> impl IntoView {
    let (class, icon, word) = match state {
        Some(true) => ("tr ok", icons::check_circle().into_any(), "oui"),
        Some(false) => ("tr bad", icons::x_circle().into_any(), "non"),
        None => ("tr na", icons::minus_circle().into_any(), "sans objet"),
    };
    view! {
        <li class=class>{icon}<span>{text}</span><span class="sr-only">{format!(" : {word}")}</span></li>
    }
}

/// Panel body for `Selection::Route`.
#[component]
pub fn RouteDetails(
    entry: RouteEntry,
    units: UnitMode,
    margin_um: Option<i64>,
    tab: RwSignal<InspectorTab>,
    /// Stock inventory handles (absent: the cable controls stay "à venir").
    #[prop(default = None)]
    inventory: Option<InventoryCtl>,
    /// Saved-project handles (absent: notes stay read-only, no delete).
    #[prop(default = None)]
    project: Option<ProjectCtl>,
) -> impl IntoView {
    let r = entry.result.clone();
    let ok = shows_resolved(&r);
    let len = move |um: Option<i64>, id: &'static str| match (ok, um) {
        (true, Some(v)) => {
            view! { <strong class="mono" data-testid=id>{format_length(v, units)}</strong> }
                .into_any()
        }
        _ => view! { <strong class="unresolved" data-testid=id>{UNRESOLVED}</strong> }.into_any(),
    };
    let rules: Vec<_> = r
        .contributions
        .iter()
        .filter(|c| matches!(c.source, ContributionSourceDto::Rule { .. }))
        .collect();
    let rule_count = rules.len();
    let rule_rows = rules
        .iter()
        .map(|c| {
            view! {
                <li class="rd-rule">
                    <span>{c.label.clone()}</span>
                    <span class="mono">{format_length(c.length_um, units)}</span>
                </li>
            }
        })
        .collect_view();
    let rules_block = if rule_count == 0 {
        view! {
            <div class="rd-row">
                <span class="muted" data-testid="rd-no-rules">"aucune r\u{e8}gle appliqu\u{e9}e"</span>
            </div>
        }
        .into_any()
    } else {
        view! { <ul class="rd-rules" data-testid="rd-rules">{rule_rows}</ul> }.into_any()
    };
    let pieces = r.stock.pieces_um();
    let stock = match (r.stock.catalog_revision(), ok) {
        (Some(catalog_revision), true) => {
            let shown = pieces
                .iter()
                .map(|p| format_length(*p, units.compact()))
                .collect::<Vec<_>>()
                .join(" + ");
            let text = if pieces.len() > 1 {
                format!(
                    "{} tourets joints : {shown} ({catalog_revision}, {})",
                    pieces.len(),
                    joint_label(pieces.len() - 1)
                )
            } else {
                format!("Touret {shown} ({catalog_revision})")
            };
            view! { <span class="mono" data-testid="rd-stock">{text}</span> }.into_any()
        }
        _ => view! { <strong class="unresolved" data-testid="rd-stock">{UNRESOLVED}</strong> }
            .into_any(),
    };
    // A result flagged resolved that fails `shows_resolved` is inconsistent:
    // no green check may contradict the NON RÉSOLU header.
    let consistent = ok || !r.resolved;
    let path_ok = consistent && r.measured_path_um.is_some() && r.unresolved_segments.is_empty();
    let stock_selected = ok && !pieces.is_empty();
    let joint_line = (ok && pieces.len() > 1)
        .then(|| format!("C\u{e2}bles joints : {}", joint_label(pieces.len() - 1)));
    let trace = [
        trace_line(Some(path_ok), "Parcours calcul\u{e9}".into()).into_any(),
        trace_line(
            (rule_count > 0).then_some(true),
            format!("R\u{e8}gles appliqu\u{e9}es ({rule_count})"),
        )
        .into_any(),
        trace_line(
            Some(stock_selected),
            "Longueur standard v\u{e9}rifi\u{e9}e".into(),
        )
        .into_any(),
        joint_line
            .map(|t| trace_line(Some(true), t).into_any())
            .unwrap_or_else(|| ().into_any()),
        trace_line(
            Some(!r.findings.iter().any(|f| f.severity == SeverityDto::Error)),
            "Aucun constat bloquant".into(),
        )
        .into_any(),
    ];
    let status = if ok {
        view! { <span class="chip ok">"R\u{e9}solu"</span> }.into_any()
    } else {
        unresolved_badge().into_any()
    };
    let result = entry.result.clone();
    // A join (ADR-0003) is shown as a warning with the core's own message.
    let joined: Vec<_> = r
        .findings
        .iter()
        .filter(|f| f.code == "STOCK_JOINED")
        .map(|f| {
            view! {
                <p class="warn-note" role="note" data-testid="rd-joined-warning">
                    {icons::alert_triangle()}<span class="mono">" STOCK_JOINED"</span>" : "{f.message.clone()}
                </p>
            }
        })
        .collect();
    let notes_field = match project {
        Some(ctl) => view! {
            <NotesField route_id=entry.route_id.clone() notes=entry.notes.clone() ctl=ctl />
        }
        .into_any(),
        None => view! {
            <label class="rd-notes">
                <span class="rd-label">"Notes"</span>
                <input class="field" type="text" disabled=true aria-label="Notes" data-testid="rd-notes"
                    value=entry.notes.clone() />
                <span class="muted small">"Ouvrez un projet pour enregistrer les notes."</span>
            </label>
        }
        .into_any(),
    };
    // A sheet line without a route: its only action is to trace it.
    let untraced = match (untraced_state(&entry), project) {
        (Some("non trac\u{e9}"), Some(ctl)) => {
            Some(view! { <TracePlanned route_id=entry.route_id.clone() ctl=ctl /> }.into_any())
        }
        (Some(state), _) => Some(
            view! { <p class="warn-note" data-testid="rd-untraced">{format!("C\u{e2}ble {state} : aucune longueur.")}</p> }
                .into_any(),
        ),
        _ => None,
    };
    let sheet_length = entry.sheet_length.clone().map(|t| {
        view! {
            <div class="rd-row" data-testid="rd-sheet-length">
                <span class="rd-label">"Longueur feuille"</span>
                <span class="mono" title="Preuve seulement : jamais utilis\u{e9}e dans un calcul">{t}</span>
            </div>
        }
    });
    // The sheet's own values for this cable, as written (spec §9).
    let sheet = project.and_then(|ctl| {
        ctl.sheet_lines
            .with_untracked(|l| l.iter().find(|s| s.cable_id == entry.route_id).cloned())
    });
    let sheet_block = sheet.map(|s| {
        let rows = [
            ("Description", s.description.clone()),
            ("Quantit\u{e9}", s.quantity.clone()),
            ("De", s.from.clone()),
            ("\u{c0}", s.to.clone()),
            ("Type", s.cable_type.clone()),
            ("\u{c9}v\u{e9}nement", s.event.clone()),
            ("Salle", s.room.clone()),
            ("Syst\u{e8}me", s.system.clone()),
        ]
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, v)| view! { <dt>{k}</dt><dd>{v}</dd> })
        .collect_view();
        view! {
            <details class="rd-fold" data-testid="rd-sheet">
                <summary>{format!("Feuille de tirage \u{b7} ligne {} (valeurs d'origine)", s.sheet_row)}</summary>
                <dl class="rd-sheet">{rows}</dl>
            </details>
        }
    });
    let edit = project
        .filter(|_| untraced_state(&entry).is_none())
        .map(|ctl| {
            view! {
                <EditRoute route_id=entry.route_id.clone() ctl=ctl />
                <ShareRouteStart route_id=entry.route_id.clone() ctl=ctl />
            }
        });
    let delete =
        project.map(|ctl| view! { <DeleteRoute route_id=entry.route_id.clone() ctl=ctl /> });
    view! {
        <section class="route-details" aria-label="D\u{e9}tails du parcours" data-testid="route-details">
            <div class="rd-id">
                <h3 class="mono">{entry.route_id.clone()}</h3>
                {status}
                <p class="muted small" title=entry.label.clone()>{entry.label.clone()}</p>
            </div>
            <dl class="rd-totals">
                <dt>"Parcours mesur\u{e9}"</dt>
                <dd>{match measured_shown(&r) {
                    Some(v) => view! { <strong class="mono" data-testid="rd-measured">{format_length(v, units)}</strong> }.into_any(),
                    None => view! { <strong class="unresolved" data-testid="rd-measured">{UNRESOLVED}</strong> }.into_any(),
                }}</dd>
            </dl>
            <div class="rd-group">
                <p class="rd-label">"Mou / r\u{e8}gles"</p>
                {rules_block}
            </div>
            <dl class="rd-totals total">
                <dt>"Longueur totale"</dt>
                <dd>{len(r.required_length_um, "rd-total")}</dd>
            </dl>
            {cable_rows(&entry, inventory)}
            {concept_select("Cheminement", "mappage des calques, M2.5")}
            <div class="rd-row std">
                <label>
                    <input type="checkbox" disabled=true prop:checked=stock_selected
                        data-testid="rd-std-check" aria-readonly="true" />
                    <span class="rd-label">"Longueur standard"</span>
                </label>
                {stock}
            </div>
            {joined}
            {untraced}
            {sheet_length}
            {sheet_block}
            {notes_field}
            {edit}
            {delete}
            <details class="rd-fold" open=true data-testid="rd-trace">
                <summary>"Trace de calcul"</summary>
                <ul class="rd-trace">{trace}</ul>
            </details>
            <details class="rd-fold" data-testid="rd-formula">
                <summary>"Formule d\u{e9}taill\u{e9}e (\u{b5}m)"</summary>
                <RouteStrip result=result />
                <Inspector entry=entry units=units margin_um=margin_um tab=tab />
            </details>
        </section>
    }
}
