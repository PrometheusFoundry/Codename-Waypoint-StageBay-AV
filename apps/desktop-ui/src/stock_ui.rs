//! Stock catalogue (the whole product export): every product the company owns, with a search
//! box, and on the right the staged import of a newer export. A file is only staged: counts of
//! new, changed and unchanged products are shown, the operator accepts or skips (one by one or
//! all), and "Appliquer" writes the accepted rows in one step. Nothing is deleted; products
//! missing from a file stay. Quantities are display information; a weight of 0 in the export
//! is shown as unknown, never as 0 kg; negative quantities are flagged, never corrected.

use crate::i18n::tr;
use cablepath_app_dto::equipment::EquipmentApplyDto;
use cablepath_app_dto::stock::*;
use leptos::prelude::*;

/// Items listed at most; the search narrows the rest.
pub const LIST_LIMIT: usize = 300;

/// Case-insensitive match on name, manufacturer, part number and product id.
pub fn matches(i: &StockItemDto, q: &str) -> bool {
    let q = q.trim().to_lowercase();
    q.is_empty()
        || [
            Some(i.name.as_str()),
            i.manufacturer.as_deref(),
            i.part_no.as_deref(),
            Some(i.product_id.as_str()),
        ]
        .into_iter()
        .flatten()
        .any(|f| f.to_lowercase().contains(&q))
}

fn weight(g: Option<i64>) -> String {
    match g {
        Some(g) => crate::i18n::decimal(format!("{:.1} kg", g as f64 / 1000.0)),
        None => tr("inconnu").to_string(),
    }
}

#[component]
pub fn StockView(
    open: Signal<bool>,
    items: RwSignal<Vec<StockItemDto>>,
    staged: RwSignal<Option<StagedStockImportDto>>,
    error: RwSignal<Option<String>>,
    busy: RwSignal<bool>,
    done: RwSignal<Option<EquipmentApplyDto>>,
    on_pick: Callback<()>,
    /// (position or `None` for all, accept).
    on_decide: Callback<(Option<i64>, bool)>,
    on_apply: Callback<()>,
    on_discard: Callback<()>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let rows = move || {
        let q = query.get();
        items
            .get()
            .into_iter()
            .filter(|i| matches(i, &q))
            .take(LIST_LIMIT)
            .map(|i| {
                let neg = i.owned < 0;
                view! {
                    <tr data-testid="stock-row">
                        <td>{i.name.clone()}</td>
                        <td>{i.manufacturer.clone().unwrap_or_default()}<div class="muted small mono">{i.part_no.clone().unwrap_or_default()}</div></td>
                        <td class="mono" class:warn=neg title=neg.then(|| tr("quantit\u{e9} n\u{e9}gative dans le fichier"))>{i.owned}</td>
                        <td class="mono">{weight(i.weight_g)}</td>
                        <td class="small">{i.bin.clone().unwrap_or_default()}{i.is_package.then(|| view! { <span class="chip mini">{tr("ensemble")}</span> })}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let total = move || items.with(Vec::len);
    let shown = move || {
        let q = query.get();
        items.with(|l| l.iter().filter(|i| matches(i, &q)).count())
    };
    let review = move || {
        staged.get().map(|s| {
            let has_pending = s.pending > 0;
            let rows_view = s
                .rows
                .iter()
                .map(|r| {
                    let pos = r.position;
                    let decision = r.decision.clone();
                    view! {
                        <li class="chip" data-testid="stock-staged-row" data-op=r.op.clone() data-decision=decision.clone()>
                            <span class="grow">
                                <strong>{r.name.clone()}</strong>" \u{b7} "{r.owned}
                                {(!r.changed_fields.is_empty()).then(|| view! { <div class="muted small mono">{r.changed_fields.join(", ")}</div> })}
                            </span>
                            <button type="button" class="btn compact" data-testid="stock-accept" aria-pressed=(decision == "accept").to_string()
                                disabled=move || busy.get() on:click=move |_| on_decide.run((Some(pos), true))>{tr("Accepter")}</button>
                            <button type="button" class="btn compact" data-testid="stock-skip" aria-pressed=(decision == "skip").to_string()
                                disabled=move || busy.get() on:click=move |_| on_decide.run((Some(pos), false))>{tr("Ignorer")}</button>
                        </li>
                    }
                })
                .collect_view();
            let notes = s.notes.iter().map(|n| view! { <li class="muted small">{n.clone()}</li> }).collect_view();
            let more = (s.added + s.changed > s.rows_shown).then(|| format!("{} {}", s.added + s.changed - s.rows_shown, tr("autre(s) ligne(s) : utilisez Tout accepter ou Tout ignorer")));
            view! {
                <div data-testid="stock-review">
                    <h4>{tr("Import en attente")}</h4>
                    <p class="muted small"><span class="mono">{s.source_name.clone()}</span>
                        {tr(" \u{b7} rien n'est \u{e9}crit dans le catalogue avant \u{ab} Appliquer \u{bb}.")}</p>
                    <p data-testid="stock-counts">
                        {s.added}{tr(" nouveau(x) \u{b7} ")}{s.changed}{tr(" modifi\u{e9}(s) \u{b7} ")}{s.unchanged}{tr(" identique(s)")}
                    </p>
                    <ul class="list-plain" data-testid="stock-notes">{notes}</ul>
                    <ul class="list-plain">{rows_view}</ul>
                    {more.map(|m| view! { <p class="muted small" data-testid="stock-more">{m}</p> })}
                    <p class="muted small" data-testid="stock-waiting">{s.pending}{tr(" ligne(s) \u{e0} d\u{e9}cider")}</p>
                    <div class="row">
                        <button type="button" class="btn compact" data-testid="stock-accept-all" disabled=move || busy.get()
                            on:click=move |_| on_decide.run((None, true))>{tr("Tout accepter")}</button>
                        <button type="button" class="btn compact" data-testid="stock-skip-all" disabled=move || busy.get()
                            on:click=move |_| on_decide.run((None, false))>{tr("Tout ignorer")}</button>
                        <button type="button" class="btn primary" data-testid="stock-apply"
                            disabled=move || busy.get() || has_pending on:click=move |_| on_apply.run(())>{tr("Appliquer")}</button>
                        <button type="button" class="btn compact" data-testid="stock-discard" disabled=move || busy.get()
                            on:click=move |_| on_discard.run(())>{tr("Abandonner")}</button>
                    </div>
                </div>
            }
        })
    };
    view! {
        <div class="page flush" data-testid="section-stock">
            <div class="page-head"><h2>{tr("Inventaire")}</h2></div>
            <div class="split">
            <section class="split-main" aria-label=tr("Inventaire")>
                <div class="split-bar">
                    <input class="field" type="search" data-testid="stock-search" aria-label=tr("Rechercher un produit")
                        placeholder=tr("Rechercher (nom, fabricant, r\u{e9}f\u{e9}rence)")
                        prop:value=move || query.get() on:input=move |ev| query.set(event_target_value(&ev)) />
                    <span class="muted small" data-testid="stock-count">{shown}" / "{total}</span>
                </div>
                {move || (!open.get()).then(|| view! { <p class="muted" data-testid="stock-closed">{tr("Ouvrez un projet enregistr\u{e9} pour g\u{e9}rer son inventaire.")}</p> })}
                {move || (open.get() && items.with(Vec::is_empty)).then(|| view! { <p class="muted gear-note" data-testid="stock-empty">{tr("Inventaire vide. Importez l'export de produits (.csv).")}</p> })}
                <table class="table" data-testid="stock-table">
                    <thead><tr><th>{tr("Produit")}</th><th>{tr("Fabricant")}</th><th>{tr("Poss\u{e9}d\u{e9}")}</th><th>{tr("Poids")}</th><th>{tr("Bac")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </section>
            <aside class="split-side">
                <section class="card" aria-label=tr("Importer l'inventaire")>
                    <h3>{tr("Importer l'inventaire")}</h3>
                    <crate::components::Help text=tr("Le fichier est lu comme des donn\u{e9}es, copi\u{e9} tel quel dans le projet, puis compar\u{e9} au catalogue. Un poids de 0 reste inconnu, une quantit\u{e9} n\u{e9}gative est signal\u{e9}e mais jamais corrig\u{e9}e, et les produits absents du fichier sont conserv\u{e9}s.") />
                    {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="stock-error">{e}</p> })}
                    {move || done.get().map(|d| view! {
                        <p class="chip ok" role="status" data-testid="stock-done">
                            {d.added}{tr(" ajout\u{e9}(s), ")}{d.revised}{tr(" r\u{e9}vis\u{e9}(s), ")}{d.skipped}{tr(" ignor\u{e9}(s).")}
                        </p>
                    })}
                    <div class="row">
                        <button type="button" class="btn primary" data-testid="stock-pick"
                            disabled=move || !open.get() || busy.get() || staged.with(Option::is_some)
                            on:click=move |_| on_pick.run(())>{tr("Choisir un fichier .csv\u{2026}")}</button>
                    </div>
                    {review}
                </section>
            </aside>
            </div>
        </div>
    }
}

/// The stateful page (desktop app only; elsewhere nothing happens).
#[component]
pub fn StockSection(open: Signal<bool>) -> impl IntoView {
    let items: RwSignal<Vec<StockItemDto>> = RwSignal::new(Vec::new());
    let staged: RwSignal<Option<StagedStockImportDto>> = RwSignal::new(None);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let done: RwSignal<Option<EquipmentApplyDto>> = RwSignal::new(None);
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    Effect::new(move |_| {
        if open.get() {
            leptos::task::spawn_local(async move {
                match crate::api::ws_stock_catalogue().await {
                    Ok(l) => items.set(l),
                    Err(e) => error.set(Some(e)),
                }
                match crate::api::ws_stock_pending().await {
                    Ok(p) => staged.set(p),
                    Err(e) => error.set(Some(e)),
                }
            });
        } else {
            items.set(Vec::new());
            staged.set(None);
        }
    });
    let on_pick = Callback::new(move |()| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            done.set(None);
            leptos::task::spawn_local(async move {
                match crate::api::pick_path("stockcsv").await {
                    Ok(Some(p)) => match crate::api::ws_stock_stage(&p).await {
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
                match crate::api::ws_stock_decide(&b, pos, accept).await {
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
                match crate::api::ws_stock_apply(&b).await {
                    Ok(d) => {
                        done.set(Some(d));
                        staged.set(None);
                        error.set(None);
                        if let Ok(l) = crate::api::ws_stock_catalogue().await {
                            items.set(l);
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
                match crate::api::ws_stock_discard(&b).await {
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
        <StockView open=open items=items staged=staged error=error busy=busy done=done
            on_pick=on_pick on_decide=on_decide on_apply=on_apply on_discard=on_discard />
    }
}
