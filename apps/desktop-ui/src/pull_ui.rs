//! Pull list ("liste de sortie", Rapports section): the cables to take out
//! of the warehouse, per inventory product, with the shortfall against
//! `Owned`. Every number comes from the core (`WorkspaceStateDto.pull_list`);
//! this view adds nothing up.

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{PullListDto, PullOutsideDto};
use leptos::prelude::*;

/// Text of a reason a stock line is not from the applied inventory.
pub fn outside_label(reason: &str) -> &'static str {
    match reason {
        "no_inventory" => tr("Aucun inventaire appliqu\u{e9}"),
        "library" => tr("Longueurs propres de la biblioth\u{e8}que"),
        "other_inventory" => tr("Autre r\u{e9}vision d'inventaire : recalculez"),
        "not_in_inventory" => tr("Longueur absente de l'inventaire"),
        _ => tr("Autre catalogue"),
    }
}

fn outside_row(o: PullOutsideDto, units: Signal<UnitMode>) -> impl IntoView {
    let len = o.length_um;
    view! {
        <tr class="pull-outside">
            <td class="mono small">{o.catalog_revision.clone()}</td>
            <td class="mono num">{move || format_length(len, units.get())}</td>
            <td class="mono num">{o.count}</td>
            <td colspan="3"><span class="chip warn">{outside_label(&o.reason)}</span></td>
        </tr>
    }
}

/// The pull list card: summary chips, one row per family and length, the
/// lines outside the inventory, and the CSV export.
#[component]
pub fn PullListCard(ctl: ProjectCtl, units: Signal<UnitMode>) -> impl IntoView {
    let list = ctl.pull_list;
    let summary = move || {
        list.with(|l: &PullListDto| {
            let pieces: u32 = l.lines.iter().map(|x| x.needed).sum();
            let inv = match &l.inventory_revision {
                Some(r) => format!("{} {r}", tr("Inventaire")),
                None => tr("Aucun inventaire appliqu\u{e9}").into(),
            };
            (
                inv,
                pieces,
                l.lines.len(),
                l.short_count,
                l.unresolved_count,
            )
        })
    };
    let rows = move || {
        let u = units;
        list.get()
            .lines
            .into_iter()
            .map(|l| {
                let len = l.length_um;
                let short = l.shortfall > 0;
                let products = l
                    .products
                    .iter()
                    .map(|p| {
                        view! {
                            <span class="pull-product">
                                <span class="mono small">{p.product_id.clone()}</span>" "{p.name.clone()}
                            </span>
                        }
                    })
                    .collect_view();
                view! {
                    <tr class:pull-short=short data-testid="pull-row">
                        <td><strong>{l.family.clone()}</strong><span class="muted small">{format!(" \u{b7} {}", l.connector)}</span></td>
                        <td class="mono num">{move || format_length(len, u.get())}</td>
                        <td class="mono num">{l.needed}</td>
                        <td class="mono num">{l.owned}</td>
                        <td>{if short {
                            view! { <span class="chip warn" data-testid="pull-short">{format!("{} {}", tr("Manque"), l.shortfall)}</span> }.into_any()
                        } else {
                            view! { <span class="chip ok">{tr("OK")}</span> }.into_any()
                        }}</td>
                        <td class="pull-products">{products}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    let outside = move || {
        let o = list.get().outside;
        (!o.is_empty()).then(|| {
            view! {
                <p class="eyebrow">{tr("Hors inventaire")}</p>
                <table class="table" data-testid="pull-outside">
                    <thead><tr><th>{tr("Catalogue")}</th><th class="num">{tr("Longueur")}</th><th class="num">{tr("Requis")}</th><th colspan="3">{tr("Raison")}</th></tr></thead>
                    <tbody>{o.into_iter().map(|x| outside_row(x, units)).collect_view()}</tbody>
                </table>
            }
        })
    };
    let empty = move || list.with(|l| l.lines.is_empty() && l.outside.is_empty());
    let result = move || {
        ctl.pull_export.get().map(|r| match r {
            Ok(r) => view! {
                <div class="export-result" data-testid="pull-export-result">
                    <p class="chip ok">{tr("Liste de sortie \u{e9}crite")}</p>
                    <p class="mono small">{r.path}</p>
                </div>
            }
            .into_any(),
            Err(e) => {
                view! { <p role="alert" class="blockers" data-testid="pull-export-error">{e}</p> }
                    .into_any()
            }
        })
    };
    view! {
        <section class="card" aria-label=tr("Liste de sortie") data-testid="pull-list">
            <div class="card-head">
                <h3>{tr("Liste de sortie")}</h3>
                <button type="button" class="btn" data-testid="pull-export-csv"
                    disabled=move || ctl.busy.get() || empty()
                    on:click=move |_| ctl.on_export_pull.run(())>{tr("Exporter la liste (CSV)")}</button>
            </div>
            <crate::components::Help text=tr("Les c\u{e2}bles \u{e0} sortir de l'entrep\u{f4}t pour ce takeoff, par produit de l'inventaire. Chaque morceau d'un c\u{e2}ble joint compte. \u{ab} Poss\u{e9}d\u{e9} \u{bb} vient de l'export d'inventaire ; rien n'est r\u{e9}serv\u{e9}.") />
            <div class="plan-bar" data-testid="pull-summary">
                {move || {
                    let (inv, pieces, lines, short, unresolved) = summary();
                    view! {
                        <span class="chip mini mono">{inv}</span>
                        <span class="chip mini">{format!("{pieces} {} \u{b7} {lines} {}", tr("morceau(x)"), tr("ligne(s)"))}</span>
                        <span class=if short == 0 { "chip mini ok" } else { "chip mini warn" } data-testid="pull-short-count">{format!("{short} {}", tr("en manque"))}</span>
                        {(unresolved > 0).then(|| view! { <span class="chip mini warn">{format!("{unresolved} {}", tr("c\u{e2}ble(s) non r\u{e9}solu(s) non compt\u{e9}(s)"))}</span> })}
                    }
                }}
            </div>
            {move || if list.with(|l| l.lines.is_empty() && !l.outside.is_empty()) {
                ().into_any()
            } else if empty() {
                view! { <p class="muted" data-testid="pull-empty">{tr("Aucun c\u{e2}ble r\u{e9}solu : assignez un type de c\u{e2}ble aux parcours trac\u{e9}s.")}</p> }.into_any()
            } else {
                view! {
                    <div class="table-page">
                        <table class="table" data-testid="pull-table">
                            <thead><tr><th>{tr("Famille")}</th><th class="num">{tr("Longueur")}</th><th class="num">{tr("Requis")}</th><th class="num">{tr("Poss\u{e9}d\u{e9}")}</th><th>{tr("Statut")}</th><th>{tr("Produits")}</th></tr></thead>
                            <tbody>{rows}</tbody>
                        </table>
                    </div>
                }.into_any()
            }}
            {outside}
            {result}
        </section>
    }
}
