//! "Détails du parcours": the right-hand panel for a selected cable. Core
//! values only, in folding sections (length, cable, sheet, trace, formula).
//! Nothing here adds or estimates a length.

use crate::components::*;
use crate::format::{UnitMode, format_length, joint_label};
use crate::i18n::tr;
use crate::icons;
use crate::inspector::InspectorTab;
use cablepath_app_dto::{CalculationResultDto, ContributionSourceDto, RuleKindDto, SeverityDto};
use leptos::prelude::*;

/// "Type de câble" and "Connecteur" of a route. The select offers the
/// project's active library types first, then the applied inventory's
/// families that no library type shadows. With neither there is nothing to
/// choose from, and the panel says where a type comes from. Choosing a type only picks which catalog the core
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
            <option value="" selected=current.is_none()>{tr("\u{2014} catalogue par d\u{e9}faut")}</option>
        }
        .into_any()];
        let mut known = current.is_none();
        for t in library.iter().filter(|t| !t.archived) {
            let sel = is_current(&t.name);
            known |= sel;
            let (value, label) = (
                t.name.clone(),
                format!("{} \u{b7} {}", t.name, tr("biblioth\u{e8}que")),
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
                format!("{c} ({})", tr("archiv\u{e9}"))
            } else {
                format!("{c} ({})", tr("absent de l'inventaire"))
            };
            options
                .push(view! { <option value=c.clone() selected=true>{label}</option> }.into_any());
        }
        let (chip, chip_title) = match from_library {
            Some(t) if !t.connector.is_empty() => (
                tr("biblioth\u{e8}que"),
                tr("Le connecteur vient du type de la biblioth\u{e8}que"),
            ),
            _ => (
                tr("famille"),
                tr("Le connecteur vient de la famille de l'inventaire"),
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
                    <span class="rd-label">{tr("Type de c\u{e2}ble")}</span>
                    <select aria-label=tr("Type de c\u{e2}ble") data-testid="rd-cable-type"
                        disabled=move || ctl.busy.get() on:change=on_change>{options}</select>
                </label>
                {missing.then(|| view! { <span class="chip warn" data-testid="rd-choose-type">{tr("Choisissez le type de c\u{e2}ble")}</span> })}
            </div>
            <div class="rd-row" data-testid="rd-connector-row">
                <span class="rd-label">{tr("Connecteur")}</span>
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
        {missing.then(|| view! { <p class="chip warn" role="note" data-testid="rd-choose-type">{tr("Choisissez le type de c\u{e2}ble : cr\u{e9}ez un type (Biblioth\u{e8}que) ou appliquez un inventaire (R\u{e9}glages).")}</p> })}
    }
}

/// One line of the calculation trace: `Some(true)` check, `Some(false)` cross,
/// `None` neutral (nothing to verify).
fn trace_line(state: Option<bool>, text: String) -> impl IntoView {
    let (class, icon, word) = match state {
        Some(true) => ("tr ok", icons::check_circle().into_any(), tr("oui")),
        Some(false) => ("tr bad", icons::x_circle().into_any(), tr("non")),
        None => ("tr na", icons::minus_circle().into_any(), tr("sans objet")),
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
    /// Stock inventory handles (absent: the cable type cannot be chosen).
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
            view! { <strong class="mono val" data-testid=id>{format_length(v, units)}</strong> }
                .into_any()
        }
        _ => view! { <strong class="unresolved" data-testid=id>{unresolved()}</strong> }.into_any(),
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
                <li class="rd-row">
                    <span class="rd-label">{c.label.clone()}</span>
                    <span class="mono val">{format_length(c.length_um, units)}</span>
                </li>
            }
        })
        .collect_view();
    let rules_block = if rule_count == 0 {
        view! {
            <div class="rd-row">
                <span class="muted" data-testid="rd-no-rules">{tr("aucune r\u{e8}gle appliqu\u{e9}e")}</span>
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
                    "{} {} : {shown} ({catalog_revision}, {})",
                    pieces.len(),
                    tr("tourets joints"),
                    joint_label(pieces.len() - 1)
                )
            } else {
                format!("{} {shown} ({catalog_revision})", tr("Touret"))
            };
            view! { <span class="mono" data-testid="rd-stock">{text}</span> }.into_any()
        }
        _ => view! { <strong class="unresolved" data-testid="rd-stock">{unresolved()}</strong> }
            .into_any(),
    };
    // A result flagged resolved that fails `shows_resolved` is inconsistent:
    // no green check may contradict the NON RÉSOLU header.
    let consistent = ok || !r.resolved;
    let path_ok = consistent && r.measured_path_um.is_some() && r.unresolved_segments.is_empty();
    let stock_selected = ok && !pieces.is_empty();
    let joint_line = (ok && pieces.len() > 1).then(|| {
        format!(
            "{} : {}",
            tr("C\u{e2}bles joints"),
            joint_label(pieces.len() - 1)
        )
    });
    let trace = [
        trace_line(Some(path_ok), tr("Parcours calcul\u{e9}").into()).into_any(),
        trace_line(
            (rule_count > 0).then_some(true),
            format!("{} ({rule_count})", tr("R\u{e8}gles appliqu\u{e9}es")),
        )
        .into_any(),
        trace_line(
            Some(stock_selected),
            tr("Longueur standard v\u{e9}rifi\u{e9}e").into(),
        )
        .into_any(),
        joint_line
            .map(|t| trace_line(Some(true), t).into_any())
            .unwrap_or_else(|| ().into_any()),
        trace_line(
            Some(!r.findings.iter().any(|f| f.severity == SeverityDto::Error)),
            tr("Aucun constat bloquant").into(),
        )
        .into_any(),
    ];
    let status = if ok {
        view! { <span class="chip ok">{tr("R\u{e9}solu")}</span> }.into_any()
    } else {
        crate::components::unresolved_badge_for(&entry.result).into_any()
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
                <span class="rd-label">{tr("Notes")}</span>
                <input class="field" type="text" disabled=true aria-label=tr("Notes") data-testid="rd-notes"
                    value=entry.notes.clone() />
                <span class="muted small">{tr("Ouvrez un projet pour enregistrer les notes.")}</span>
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
            view! { <p class="warn-note" data-testid="rd-untraced">{format!("{} {} : {}", tr("C\u{e2}ble"), state_label(state), tr("aucune longueur."))}</p> }
                .into_any(),
        ),
        _ => None,
    };
    let sheet_length = entry.sheet_length.clone().map(|t| {
        view! {
            <div class="rd-row" data-testid="rd-sheet-length">
                <span class="rd-label">{tr("Longueur feuille")}</span>
                <span class="mono" title=tr("Preuve seulement : jamais utilis\u{e9}e dans un calcul")>{t}</span>
            </div>
        }
    });
    // The sheet's own values for this cable, as written (spec §9): every
    // line linked to the route, or the line itself when it is not traced.
    let placeholder = untraced_state(&entry) == Some("non trac\u{e9}");
    let sheet: Vec<cablepath_app_dto::SheetLineDto> = project
        .map(|ctl| {
            let links = ctl.sheet_links.get_untracked();
            ctl.sheet_lines.with_untracked(|l| {
                l.iter()
                    .filter(|s| {
                        if placeholder {
                            s.cable_id == entry.route_id
                        } else {
                            links
                                .iter()
                                .any(|k| k.route_id == entry.route_id && k.cable_id == s.cable_id)
                        }
                    })
                    .cloned()
                    .collect()
            })
        })
        .unwrap_or_default();
    let several = sheet.len() > 1;
    let has_sheet = !sheet.is_empty()
        || project.is_some_and(|c| !placeholder && !c.sheet_lines.with_untracked(Vec::is_empty));
    let sheet_block = sheet
        .into_iter()
        .map(|s| view! { <SheetValues line=s several=several ctl=project /> })
        .collect_view();
    let links = project
        .filter(|ctl| !placeholder && !ctl.sheet_lines.with_untracked(Vec::is_empty))
        .map(|ctl| view! { <SheetLinks route_id=entry.route_id.clone() ctl=ctl /> });
    // The path of a cable on a closed drawing is edited there.
    let elsewhere = project.zip(entry.drawing.clone().filter(|d| !d.open)).map(|(ctl, d)| {
        view! {
            <div class="rd-row" data-testid="rd-other-drawing">
                <button type="button" class="btn" data-testid="open-its-drawing" disabled=move || ctl.busy.get()
                    on:click=move |_| ctl.on_activate_drawing.run(d.source_id.clone())>
                    {format!("{} {}", tr("Ouvrir le plan"), d.name)}
                </button>
            </div>
        }
    });
    let edit = project
        .filter(|_| untraced_state(&entry).is_none() && on_open_drawing(&entry))
        .map(|ctl| {
            view! {
                <EditRoute route_id=entry.route_id.clone() ctl=ctl />
                <ShareRouteStart route_id=entry.route_id.clone() ctl=ctl />
            }
        });
    let delete =
        project.map(|ctl| view! { <DeleteRoute route_id=entry.route_id.clone() ctl=ctl /> });
    view! {
        <section class="route-details" aria-label=tr("D\u{e9}tails du parcours") data-testid="route-details">
            <div class="rd-id">
                <h3>{entry.route_id.clone()}</h3>
                {status}
                <p class="muted" title=entry.label.clone()>{entry.label.clone()}</p>
            </div>
            {elsewhere}
            <details class="ins" open=true>
                <summary>{tr("Longueur")}</summary>
                <div class="ins-body">
                    <div class="rd-row">
                        <span class="rd-label">{tr("Parcours mesur\u{e9}")}</span>
                        {match measured_shown(&r) {
                            Some(v) => view! { <strong class="mono val" data-testid="rd-measured">{format_length(v, units)}</strong> }.into_any(),
                            None => view! { <strong class="unresolved" data-testid="rd-measured">{unresolved()}</strong> }.into_any(),
                        }}
                    </div>
                    {rules_block}
                    <div class="rd-row total">
                        <span class="rd-label">{tr("Longueur totale")}</span>
                        {len(r.required_length_um, "rd-total")}
                    </div>
                    <div class="rd-row std">
                        <span class="rd-label">{tr("Longueur standard")}</span>
                        {stock}
                    </div>
                    {joined}
                    {sheet_length}
                    {untraced}
                </div>
            </details>
            <FiveLengths result=r.clone() units=units />
            <details class="ins" open=true>
                <summary>{tr("C\u{e2}ble")}</summary>
                <div class="ins-body">
                    {cable_rows(&entry, inventory)}
                    {notes_field}
                    {edit}
                    {delete}
                </div>
            </details>
            {has_sheet.then(|| view! {
                <details class="ins" open=true>
                    <summary>{tr("Feuille de tirage")}</summary>
                    <div class="ins-body">{links}{sheet_block}</div>
                </details>
            })}
            <details class="ins" open=true data-testid="rd-trace">
                <summary>{tr("Trace de calcul")}</summary>
                <ul class="rd-trace">{trace}</ul>
            </details>
            <details class="ins" data-testid="rd-formula">
                <summary>{tr("Formule d\u{e9}taill\u{e9}e (\u{b5}m)")}</summary>
                <div class="ins-body">
                    <RouteStrip result=result />
                    <Inspector entry=entry units=units margin_um=margin_um tab=tab />
                </div>
            </details>
        </section>
    }
}

/// The five lengths of one cable, read from its calculation result only
/// (nothing is calculated or filled here): measured path, allowances other
/// than slack, slack, required length and the chosen stock total. `None`
/// where the cable is unresolved or the value does not exist.
pub fn five_lengths(r: &CalculationResultDto) -> [Option<i64>; 5] {
    if !shows_resolved(r) {
        return [None; 5];
    }
    let rules = |slack: bool| {
        r.contributions
            .iter()
            .filter_map(|c| match &c.source {
                ContributionSourceDto::Rule { kind, .. }
                    if (*kind == RuleKindDto::Slack) == slack =>
                {
                    Some(c.length_um)
                }
                _ => None,
            })
            .try_fold(0i64, |a, l| a.checked_add(l))
    };
    let pieces = r.stock.pieces_um();
    let stock = if pieces.is_empty() {
        None
    } else {
        pieces.iter().try_fold(0i64, |a, l| a.checked_add(*l))
    };
    [
        r.measured_path_um,
        rules(false),
        rules(true),
        r.required_length_um,
        stock,
    ]
}

/// The fold showing the five lengths of a cable (closed by default).
#[component]
pub fn FiveLengths(result: CalculationResultDto, units: UnitMode) -> impl IntoView {
    let values = five_lengths(&result);
    let names = [
        tr("Parcours mesur\u{e9}"),
        tr("Majoration de parcours"),
        tr("Mou"),
        tr("Longueur requise"),
        tr("Stock standard"),
    ];
    let rows = names
        .into_iter()
        .zip(values)
        .enumerate()
        .map(|(i, (name, v))| {
            let cell = match v {
                Some(um) => view! { <strong class="mono val" data-testid=format!("rd-five-{i}")>{format_length(um, units)}</strong> }.into_any(),
                None => view! { <strong class="unresolved" data-testid=format!("rd-five-{i}")>{unresolved()}</strong> }.into_any(),
            };
            view! { <div class="rd-row"><span class="rd-label">{name}</span>{cell}</div> }
        })
        .collect_view();
    view! {
        <details class="ins" data-testid="rd-five">
            <summary>{tr("Cinq longueurs")}</summary>
            <div class="ins-body">{rows}</div>
        </details>
    }
}

/// The pull sheet lines a route serves, with link and unlink (spec §9: one
/// line may have several routes, one route may serve several lines). The
/// line whose id the route carries cannot be unlinked.
#[component]
pub fn SheetLinks(route_id: String, ctl: crate::project_ui::ProjectCtl) -> impl IntoView {
    let rid = StoredValue::new(route_id);
    let split = Memo::new(move |_| {
        let r = rid.get_value();
        let links = ctl.sheet_links.get();
        ctl.sheet_lines.with(|lines| {
            lines
                .iter()
                .map(|s| s.cable_id.clone())
                .partition::<Vec<_>, _>(|c| {
                    links.iter().any(|l| l.route_id == r && &l.cable_id == c)
                })
        })
    });
    let choice = RwSignal::new(String::new());
    let chips = move || {
        let (linked, _) = split.get();
        if linked.is_empty() {
            return view! { <span class="muted small" data-testid="rd-links-none">{tr("Aucune : ce parcours ne sert aucune ligne.")}</span> }.into_any();
        }
        linked
            .into_iter()
            .map(|c| {
                let own = c == rid.get_value();
                let pair = (c.clone(), rid.get_value());
                let unlink = (!own).then(|| view! {
                    <button type="button" class="chip-x" data-testid="rd-unlink"
                        title=format!("{} {c}", tr("D\u{e9}lier de la ligne"))
                        aria-label=format!("{} {c}", tr("D\u{e9}lier de la ligne"))
                        disabled=move || ctl.busy.get()
                        on:click=move |_| ctl.on_unlink.run(pair.clone())>"\u{d7}"</button>
                });
                view! {
                    <span class="chip mini mono link-chip" data-testid="rd-link-chip" data-cable=c.clone()
                        title=if own { tr("Trac\u{e9} depuis cette ligne : retirez le parcours pour d\u{e9}faire") } else { "" }>
                        {c.clone()}{unlink}
                    </span>
                }
            })
            .collect_view()
            .into_any()
    };
    let options = move || {
        split
            .get()
            .1
            .into_iter()
            .map(|c| view! { <option value=c.clone()>{c.clone()}</option> })
            .collect_view()
    };
    view! {
        <div class="rd-links" data-testid="rd-links">
            <span class="rd-label">{tr("Lignes de la feuille")}</span>
            <div class="rd-link-chips">{chips}</div>
            <div class="rd-link-add">
                <select class="field" aria-label=tr("Ligne de la feuille \u{e0} lier") data-testid="rd-link-select"
                    prop:value=move || choice.get()
                    on:change=move |ev| choice.set(event_target_value(&ev))>
                    <option value="">{tr("Lier \u{e0} une ligne\u{2026}")}</option>
                    {options}
                </select>
                <button type="button" class="btn compact" data-testid="rd-link"
                    disabled=move || ctl.busy.get() || choice.with(String::is_empty)
                    on:click=move |_| {
                        let c = choice.get_untracked();
                        choice.set(String::new());
                        ctl.on_link.run((c, rid.get_value()));
                    }>{tr("Lier")}</button>
            </div>
        </div>
    }
}

/// Sheet fields shown and editable in route details: (field, label).
fn sheet_value_fields() -> [(&'static str, &'static str); 9] {
    [
        ("description", tr("Description")),
        ("quantity", tr("Quantit\u{e9}")),
        ("from", tr("De")),
        ("to", tr("\u{c0}")),
        ("cable_type", tr("Type")),
        ("event", tr("\u{c9}v\u{e9}nement")),
        ("room", tr("Salle")),
        ("system", tr("Syst\u{e8}me")),
        ("notes", tr("Notes")),
    ]
}

fn sheet_value(s: &cablepath_app_dto::SheetLineDto, field: &str) -> String {
    match field {
        "description" => &s.description,
        "quantity" => &s.quantity,
        "from" => &s.from,
        "to" => &s.to,
        "cable_type" => &s.cable_type,
        "event" => &s.event,
        "room" => &s.room,
        "system" => &s.system,
        "notes" => &s.notes,
        _ => "",
    }
    .to_string()
}

/// One sheet line's values (spec §9): the sheet's value as written and,
/// beside it, the operator's edit, marked "modifié" with "rétablir". An
/// edit never replaces the sheet's value; the form saves one field.
#[component]
pub fn SheetValues(
    line: cablepath_app_dto::SheetLineDto,
    several: bool,
    ctl: Option<ProjectCtl>,
) -> impl IntoView {
    let cable_id = line.cable_id.clone();
    let edit_of = |f: &str| line.edits.iter().find(|e| e.field == f).cloned();
    let rows = sheet_value_fields()
        .iter()
        .filter_map(|(field, label)| {
            let sheet = sheet_value(&line, field);
            let edit = edit_of(field);
            if sheet.trim().is_empty() && edit.is_none() {
                return None;
            }
            let shown = match edit {
                None => view! { <dd>{sheet}</dd> }.into_any(),
                Some(e) => {
                    let then = (e.original != sheet).then(|| {
                        format!(" (\u{ab} {} \u{bb} {})", e.original, tr("lors de la modification"))
                    });
                    let was = if sheet.is_empty() { "\u{2014}".to_string() } else { sheet.clone() };
                    let revert = ctl.map(|ctl| {
                        let (id, f) = (cable_id.clone(), field.to_string());
                        view! {
                            <button type="button" class="chip-x" data-testid="rd-sheet-revert" data-field=*field
                                title=tr("R\u{e9}tablir la valeur de la feuille")
                                aria-label=format!("{} {label} {}", tr("R\u{e9}tablir"), tr("de la feuille"))
                                disabled=move || ctl.busy.get()
                                on:click=move |_| ctl.on_sheet_edit.run((id.clone(), f.clone(), None))>"\u{d7}"</button>
                        }
                    });
                    view! {
                        <dd class="rd-edited" data-testid="rd-sheet-edited" data-field=*field>
                            <span class="mono">{e.value.clone()}</span>
                            " "<span class="chip warn mini">{tr("modifi\u{e9}")}</span>
                            <span class="muted small">{format!(" {} : {was}", tr("feuille"))}{then}</span>
                            {revert}
                        </dd>
                    }
                    .into_any()
                }
            };
            Some(view! { <dt>{*label}</dt>{shown} })
        })
        .collect_view();
    let n = line.edits.len();
    let title = {
        let base = if several {
            format!(
                "{} \u{b7} {} \u{b7} {} {}",
                tr("Feuille de tirage"),
                line.cable_id,
                tr("ligne"),
                line.sheet_row
            )
        } else {
            format!(
                "{} \u{b7} {} {}",
                tr("Feuille de tirage"),
                tr("ligne"),
                line.sheet_row
            )
        };
        if n == 0 {
            format!("{base} ({})", tr("valeurs d'origine"))
        } else {
            format!(
                "{base} ({} \u{b7} {n} {})",
                tr("valeurs d'origine"),
                tr("modification(s)")
            )
        }
    };
    // Edit form: a field, its current value, save.
    let form = ctl.map(|ctl| {
        let current = {
            let line = line.clone();
            move |f: &str| {
                line.edits
                    .iter()
                    .find(|e| e.field == f)
                    .map(|e| e.value.clone())
                    .unwrap_or_else(|| sheet_value(&line, f))
            }
        };
        let field = RwSignal::new("description".to_string());
        let value = RwSignal::new(current("description"));
        let options = sheet_value_fields()
            .iter()
            .map(|(f, l)| view! { <option value=*f>{*l}</option> })
            .collect_view();
        let id = cable_id.clone();
        view! {
            <div class="plan-bar small rd-sheet-edit" data-testid="rd-sheet-edit">
                <select class="field" data-testid="rd-sheet-field" aria-label=tr("Champ \u{e0} modifier")
                    on:change=move |ev| {
                        let f = event_target_value(&ev);
                        value.set(current(&f));
                        field.set(f);
                    }>
                    {options}
                </select>
                <input class="field rd-sheet-input" data-testid="rd-sheet-value" aria-label=tr("Nouvelle valeur")
                    prop:value=move || value.get()
                    on:input=move |ev| value.set(event_target_value(&ev)) />
                <button type="button" class="btn small" data-testid="rd-sheet-save"
                    disabled=move || ctl.busy.get()
                    on:click=move |_| ctl.on_sheet_edit.run((id.clone(), field.get_untracked(), Some(value.get_untracked())))>{tr("Modifier")}</button>
            </div>
        }
    });
    let open = n > 0;
    view! {
        <details class="rd-fold" data-testid="rd-sheet" open=open>
            <summary>{title}</summary>
            <dl class="rd-sheet">{rows}</dl>
            {form}
            <p class="muted small">{tr("La valeur de la feuille est conserv\u{e9}e ; une modification s'affiche \u{e0} c\u{f4}t\u{e9} et une mise \u{e0} jour de la feuille ne l'\u{e9}crase pas.")}</p>
        </details>
    }
}
