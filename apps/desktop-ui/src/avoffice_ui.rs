//! AV OFFICE import card on the Gear page (ADR-0014, slice I). The file is read as data and
//! staged against the project's equipment: the card lists the devices and cables it would add,
//! what is already there and what it could not read. Each new device can be skipped; nothing is
//! written until "Apply". Importing the same file again adds nothing twice.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{AvofficeItemDto, AvofficePreviewDto};
use leptos::prelude::*;

#[component]
pub fn AvofficeImport(ctl: ProjectCtl) -> impl IntoView {
    let path: RwSignal<Option<String>> = RwSignal::new(None);
    let preview: RwSignal<Option<AvofficePreviewDto>> = RwSignal::new(None);
    let skip: RwSignal<Vec<String>> = RwSignal::new(Vec::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let busy = RwSignal::new(false);
    let _ = ctl;

    let on_pick = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        {
            busy.set(true);
            leptos::task::spawn_local(async move {
                match crate::api::pick_path("avoffice").await {
                    Ok(Some(p)) => match crate::api::ws_avoffice_preview(&p).await {
                        Ok(pv) => {
                            skip.set(Vec::new());
                            path.set(Some(p));
                            preview.set(Some(pv));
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
    };
    let on_apply = move |_| {
        if let Some(p) = path.get_untracked() {
            ctl.on_avoffice_apply.run((p, skip.get_untracked()));
            preview.set(None);
            path.set(None);
            skip.set(Vec::new());
        }
    };
    let on_discard = move |_| {
        preview.set(None);
        path.set(None);
        skip.set(Vec::new());
    };

    let review = move || {
        preview.get().map(|pv| {
            view! {
                <AvofficeReview pv=pv skip=skip />
                <div class="side-actions">
                    <button type="button" class="btn primary" data-testid="avo-apply" disabled=move || busy.get() on:click=on_apply>{tr("Appliquer")}</button>
                    <button type="button" class="btn" data-testid="avo-discard" on:click=on_discard>{tr("Abandonner")}</button>
                </div>
            }
        })
    };

    view! {
        <div class="avo-import" data-testid="avo-import">
            <h3>{tr("Importer AV OFFICE")}</h3>
            <crate::components::Help text=tr("Rien n'est \u{e9}crit avant \u{ab} Appliquer \u{bb}. Les signaux ne sont pas dans le fichier : ils restent vides, jamais devin\u{e9}s.") />
            {move || preview.with(Option::is_none).then(|| view! {
                <button type="button" class="btn" data-testid="avo-pick" disabled=move || busy.get() on:click=on_pick>{tr("Choisir un fichier .avoffice\u{2026}")}</button>
            })}
            {move || error.get().map(|e| view! { <p class="blockers foot" role="alert" data-testid="avo-error">{e}</p> })}
            {review}
        </div>
    }
}

/// What the file would add, kind by kind: a tick keeps a line, no tick leaves it out.
/// What cannot be added, and what has to be checked by hand, stands out from the rest.
#[component]
pub fn AvofficeReview(pv: AvofficePreviewDto, skip: RwSignal<Vec<String>>) -> impl IntoView {
    let row = move |i: &AvofficeItemDto, testid: &'static str, detail: String| {
        let id = StoredValue::new(i.id.clone());
        let kept = move || !skip.with(|s| s.contains(&id.get_value()));
        view! {
            <li data-testid=testid><label class:muted=move || !kept()>
                <input type="checkbox" data-testid="avo-skip" prop:checked=kept
                    on:change=move |e| { let on = event_target_checked(&e); skip.update(|s| {
                        let id = id.get_value();
                        s.retain(|x| *x != id);
                        if !on { s.push(id); }
                    }); } />
                <span>{i.name.clone()}</span><span class="muted">{detail}</span>
            </label></li>
        }
        .into_any()
    };
    let group = |title: &'static str, testid: &'static str, n: usize, rows: Vec<AnyView>| {
        (n > 0).then(|| view! {
            <details class="avo-group" open=true data-testid=testid>
                <summary><span>{title}</span><span class="muted">{n}</span></summary><ul>{rows}</ul>
            </details>
        })
    };
    let note = |testid: &'static str, text: String| {
        view! { <p class="chip warn" data-testid=testid>{text}</p> }
    };
    let list = |items: &[AvofficeItemDto], testid: &'static str, unit: &'static str| {
        items
            .iter()
            .map(|i| {
                row(
                    i,
                    testid,
                    if unit.is_empty() {
                        String::new()
                    } else {
                        format!("{} {unit}", i.ports)
                    },
                )
            })
            .collect::<Vec<_>>()
    };
    let items = group(
        tr("Appareils"),
        "avo-items",
        pv.new_items.len(),
        list(&pv.new_items, "avo-item", tr("ports")),
    );
    let racks = group(
        tr("Baies"),
        "avo-racks",
        pv.racks.len(),
        list(&pv.racks, "avo-rack", tr("U")),
    );
    let networks = group(
        tr("R\u{e9}seaux"),
        "avo-networks",
        pv.networks.len(),
        list(&pv.networks, "avo-network", ""),
    );
    let walls = group(
        tr("Murs LED"),
        "avo-walls",
        pv.walls.len(),
        list(&pv.walls, "avo-wall", ""),
    );
    let patches = group(
        tr("C\u{e2}bles"),
        "avo-patches",
        pv.patches.len(),
        pv.patches
            .iter()
            .map(|p| {
                view! { <li><span>{p.from.clone()}</span><span>{p.to.clone()}</span></li> }
                    .into_any()
            })
            .collect(),
    );
    let left_out: Vec<AnyView> = pv
        .rejected
        .iter()
        .chain(&pv.extra_rejected)
        .map(|(id, why)| view! { <li data-testid="avo-rejected"><span>{id.clone()}</span><span>{why.clone()}</span></li> }.into_any())
        .chain(pv.slots_unplaced.iter().map(|t| view! { <li data-testid="avo-unplaced"><span>{t.clone()}</span></li> }.into_any()))
        .chain(pv.warnings.iter().map(|w| view! { <li><span>{w.clone()}</span></li> }.into_any()))
        .collect();
    let left_out = (!left_out.is_empty()).then(|| view! {
        <div class="avo-left" role="status"><strong>{tr("Non repris du fichier")}</strong><ul>{left_out}</ul></div>
    });
    let assumed = (!pv.networks_assumed_24.is_empty()).then(|| {
        note("avo-assumed24", format!("{}{}", pv.networks_assumed_24.len(), tr(" r\u{e9}seau(x) : plage lue comme /24 d'apr\u{e8}s le pr\u{e9}fixe, \u{e0} v\u{e9}rifier")))
    });
    let removed = pv.walls.iter().any(|w| w.ports > 0).then(|| {
        note("avo-wall-removed", tr("Tuiles retir\u{e9}es non appliqu\u{e9}es : l'origine des cases du fichier n'est pas v\u{e9}rifi\u{e9}e, \u{e0} retirer \u{e0} la main. Panneaux = valeurs de catalogue \u{e0} v\u{e9}rifier.").into())
    });
    let nothing = pv.new_items.is_empty()
        && pv.racks.is_empty()
        && pv.networks.is_empty()
        && pv.walls.is_empty()
        && pv.patches.is_empty();
    let fact = |name: &'static str, testid: &'static str, n: usize| {
        (n > 0).then(|| view! { <dt>{name}</dt><dd data-testid=testid>{n}</dd> })
    };
    view! {
        <div data-testid="avo-review">
            {nothing.then(|| view! { <p data-testid="avo-nothing">{tr("Rien de nouveau dans ce fichier.")}</p> })}
            {items}{racks}{networks}{assumed}{walls}{removed}{patches}
            <dl class="facts">
                {fact(tr("D\u{e9}j\u{e0} dans le projet"), "avo-present", pv.already_present.len() + pv.extra_present.len())}
                {fact(tr("Plac\u{e9}s en baie, rang compt\u{e9} depuis le haut"), "avo-slots", pv.slots_placed)}
                {fact(tr("Ports sans signal dans le fichier"), "avo-nosignal", pv.ports_without_signal)}
            </dl>
            {left_out}
        </div>
    }
}
