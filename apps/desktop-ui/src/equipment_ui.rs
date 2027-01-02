//! Equipment library (ADR-0013): the project's equipment types on the left, and on the right the
//! staged import of a `.gdtf` file. A file is only staged: every row (new, changed or unchanged)
//! is shown with what would change, the operator accepts or skips each one, and "Appliquer" writes
//! the accepted rows in one step. Nothing is ever deleted; a change adds a revision.
//! Weights are whole grams as the core stores them; a missing weight stays "inconnu".

use crate::i18n::tr;
use cablepath_app_dto::equipment::*;
use leptos::prelude::*;

/// "4,2 kg" from whole grams; `None` is "inconnu" (never filled in).
pub fn weight_label(g: Option<i64>) -> String {
    match g {
        Some(g) => crate::i18n::decimal(format!("{:.1} kg", g as f64 / 1000.0)),
        None => tr("inconnu").to_string(),
    }
}

fn modes_label(m: &[(String, u32)]) -> String {
    m.iter()
        .map(|(n, c)| format!("{n} ({c} ch)"))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
}

fn op_label(op: &str) -> &'static str {
    match op {
        "add" => tr("nouveau"),
        "changed" => tr("modifi\u{e9}"),
        _ => tr("identique"),
    }
}

/// Rows that still wait for an accept or a skip.
pub fn undecided(s: &StagedEquipmentImportDto) -> usize {
    s.rows.iter().filter(|r| r.decision == "pending").count()
}

#[component]
pub fn EquipmentView(
    open: Signal<bool>,
    library: RwSignal<Vec<EquipmentTypeDto>>,
    staged: RwSignal<Option<StagedEquipmentImportDto>>,
    error: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
    done: RwSignal<Option<EquipmentApplyDto>>,
    on_pick: Callback<String>,
    /// (position or `None` for all, accept).
    on_decide: Callback<(Option<i64>, bool)>,
    on_apply: Callback<()>,
    on_discard: Callback<()>,
) -> impl IntoView {
    let rows = move || {
        library
            .get()
            .into_iter()
            .map(|t| {
                view! {
                    <tr data-testid="equip-row">
                        <td>{t.manufacturer.clone()}</td>
                        <td>{t.name.clone()}<div class="muted small mono">{t.fixture_type_id.clone()}</div></td>
                        <td class="mono">{weight_label(t.weight_g)}</td>
                        <td class="small">{modes_label(&t.modes)}</td>
                        <td class="mono" title=t.applied_at.clone()>{format!("r{}", t.revision)}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let review = move || {
        staged.get().map(|s| {
            let waiting = undecided(&s);
            let has_waiting = waiting > 0;
            let rows_view = s
                .rows
                .iter()
                .map(|r| {
                    let pos = r.position;
                    let decision = r.decision.clone();
                    let can_decide = r.op != "unchanged";
                    let diffs = r
                        .before_after
                        .iter()
                        .map(|(f, a, b)| {
                            view! { <div class="small mono">{f.clone()}": "{a.clone()}" \u{2192} "{b.clone()}</div> }
                        })
                        .collect_view();
                    view! {
                        <li class="chip" data-testid="equip-staged-row" data-op=r.op.clone() data-decision=decision.clone()>
                            <span class="grow">
                                <strong>{r.manufacturer.clone()}" "{r.name.clone()}</strong>
                                " \u{b7} "{op_label(&r.op)}" \u{b7} "{weight_label(r.weight_g)}
                                <div class="muted small">{modes_label(&r.modes)}</div>
                                {diffs}
                            </span>
                            {can_decide.then(|| view! {
                                <button type="button" class="btn compact" data-testid="equip-accept"
                                    aria-pressed=(decision == "accept").to_string() disabled=move || busy.get()
                                    on:click=move |_| on_decide.run((Some(pos), true))>{tr("Accepter")}</button>
                                <button type="button" class="btn compact" data-testid="equip-skip"
                                    aria-pressed=(decision == "skip").to_string() disabled=move || busy.get()
                                    on:click=move |_| on_decide.run((Some(pos), false))>{tr("Ignorer")}</button>
                            })}
                        </li>
                    }
                })
                .collect_view();
            let notes = s
                .notes
                .iter()
                .map(|n| view! { <li class="muted small">{n.clone()}</li> })
                .collect_view();
            view! {
                <div data-testid="equip-review">
                    <h4>{tr("Import en attente")}</h4>
                    <p class="muted small">
                        <span class="mono">{s.source_name.clone()}</span>" \u{b7} SHA-256 "
                        <span class="mono" title=s.source_sha256.clone()>{s.source_sha256.chars().take(12).collect::<String>()}</span>
                        {tr(" \u{b7} rien n'est \u{e9}crit dans la biblioth\u{e8}que avant \u{ab} Appliquer \u{bb}.")}
                    </p>
                    <ul class="list-plain">{rows_view}</ul>
                    <ul class="list-plain" data-testid="equip-notes">{notes}</ul>
                    <p class="muted small" data-testid="equip-waiting">{waiting}{tr(" ligne(s) \u{e0} d\u{e9}cider")}</p>
                    <div class="row">
                        <button type="button" class="btn compact" data-testid="equip-accept-all" disabled=move || busy.get()
                            on:click=move |_| on_decide.run((None, true))>{tr("Tout accepter")}</button>
                        <button type="button" class="btn primary" data-testid="equip-apply"
                            disabled=move || busy.get() || has_waiting
                            on:click=move |_| on_apply.run(())>{tr("Appliquer")}</button>
                        <button type="button" class="btn compact" data-testid="equip-discard" disabled=move || busy.get()
                            on:click=move |_| on_discard.run(())>{tr("Abandonner")}</button>
                    </div>
                </div>
            }
        })
    };
    view! {
        <div class="page flush" data-testid="section-equipment">
            <div class="page-head"><h2>{tr("Biblioth\u{e8}que d'\u{e9}quipements")}</h2></div>
            <div class="split">
            <section class="split-main" aria-label=tr("Biblioth\u{e8}que d'\u{e9}quipements")>
                {move || (!open.get()).then(|| view! { <p class="muted" data-testid="equip-closed">{tr("Ouvrez un projet enregistr\u{e9} pour g\u{e9}rer ses \u{e9}quipements.")}</p> })}
                {move || (open.get() && library.with(Vec::is_empty)).then(|| view! { <p class="muted gear-note" data-testid="equip-empty">{tr("Aucun \u{e9}quipement pour l'instant. Importez un fichier .gdtf.")}</p> })}
                <table class="table" data-testid="equip-table">
                    <thead><tr><th>{tr("Fabricant")}</th><th>{tr("Mod\u{e8}le")}</th><th>{tr("Poids")}</th><th>{tr("Modes")}</th><th>{tr("R\u{e9}v.")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </section>
            <aside class="split-side">
                <section class="card" aria-label=tr("Importer un fichier GDTF")>
                    <h3>{tr("Importer un fichier GDTF")}</h3>
                    <crate::components::Help text=tr("Le fichier est lu comme des donn\u{e9}es (rien n'est ex\u{e9}cut\u{e9}), copi\u{e9} tel quel dans le projet, puis compar\u{e9} \u{e0} la biblioth\u{e8}que. Un poids absent reste inconnu : il n'est jamais invent\u{e9}. Un inventaire .csv reste dans ce projet, sur cet ordinateur : rien n'en est publi\u{e9}. Le d\u{e9}partement est une estimation d\u{e9}duite du nom.") />
                    {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="equip-error">{e}</p> })}
                    {move || done.get().map(|d| view! {
                        <p class="chip ok" role="status" data-testid="equip-done">
                            {d.added}{tr(" ajout\u{e9}(s), ")}{d.revised}{tr(" r\u{e9}vis\u{e9}(s), ")}{d.skipped}{tr(" ignor\u{e9}(s).")}
                        </p>
                    })}
                    <div class="row">
                        <button type="button" class="btn primary" data-testid="equip-pick"
                            disabled=move || !open.get() || busy.get() || staged.with(Option::is_some)
                            on:click=move |_| on_pick.run("gdtf".to_string())>{tr("Choisir un fichier .gdtf\u{2026}")}</button>
                        <button type="button" class="btn" data-testid="equip-pick-inventory"
                            disabled=move || !open.get() || busy.get() || staged.with(Option::is_some)
                            on:click=move |_| on_pick.run("inventory".to_string())>{tr("Importer un inventaire (.csv)\u{2026}")}</button>
                    </div>
                    {review}
                </section>
            </aside>
            </div>
        </div>
    }
}

/// The stateful page: reads the library when a project opens and runs the import calls
/// (desktop app only; elsewhere nothing happens).
#[component]
pub fn EquipmentSection(open: Signal<bool>) -> impl IntoView {
    let library: RwSignal<Vec<EquipmentTypeDto>> = RwSignal::new(Vec::new());
    let staged: RwSignal<Option<StagedEquipmentImportDto>> = RwSignal::new(None);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let done: RwSignal<Option<EquipmentApplyDto>> = RwSignal::new(None);
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    Effect::new(move |_| {
        if open.get() {
            leptos::task::spawn_local(async move {
                match crate::api::ws_equipment_library().await {
                    Ok(l) => library.set(l),
                    Err(e) => error.set(Some(e)),
                }
                match crate::api::ws_equipment_pending().await {
                    Ok(p) => staged.set(p),
                    Err(e) => error.set(Some(e)),
                }
            });
        } else {
            library.set(Vec::new());
            staged.set(None);
        }
    });
    let on_pick = Callback::new(move |kind: String| {
        let _ = &kind;
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            done.set(None);
            leptos::task::spawn_local(async move {
                match crate::api::pick_path(&kind).await {
                    Ok(Some(p)) => match crate::api::ws_equipment_stage(&p).await {
                        Ok(s) => {
                            staged.set(Some(s));
                            error.set(None);
                        }
                        Err(e) => error.set(Some(e)),
                    },
                    Ok(None) => {}
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
    });
    let on_decide = Callback::new(move |(pos, accept): (Option<i64>, bool)| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        if let Some(b) = staged.with_untracked(|s| s.as_ref().map(|s| s.batch_id.clone())) {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::ws_equipment_decide(&b, pos, accept).await {
                    Ok(s) => {
                        staged.set(Some(s));
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = (pos, accept);
    });
    let on_apply = Callback::new(move |()| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        if let Some(b) = staged.with_untracked(|s| s.as_ref().map(|s| s.batch_id.clone())) {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::ws_equipment_apply(&b).await {
                    Ok(d) => {
                        done.set(Some(d));
                        staged.set(None);
                        error.set(None);
                        if let Ok(l) = crate::api::ws_equipment_library().await {
                            library.set(l);
                        }
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
    });
    let on_discard = Callback::new(move |()| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        if let Some(b) = staged.with_untracked(|s| s.as_ref().map(|s| s.batch_id.clone())) {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::ws_equipment_discard(&b).await {
                    Ok(()) => {
                        staged.set(None);
                        error.set(None);
                    }
                    Err(e) => error.set(Some(e)),
                }
                busy.set(false);
            });
        }
    });
    view! {
        <EquipmentView open=open library=library staged=staged error=error busy=busy done=done
            on_pick=on_pick on_decide=on_decide on_apply=on_apply on_discard=on_discard />
    }
}
