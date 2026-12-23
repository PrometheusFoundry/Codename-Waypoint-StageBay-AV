//! AV OFFICE import card on the Gear page (ADR-0014, slice I). The file is read as data and
//! staged against the project's equipment: the card lists the devices and cables it would add,
//! what is already there and what it could not read. Each new device can be skipped; nothing is
//! written until "Apply". Importing the same file again adds nothing twice.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::AvofficePreviewDto;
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
            let items = pv
                .new_items
                .iter()
                .map(|i| {
                    let id = StoredValue::new(i.id.clone());
                    let skipped = move || skip.with(|s| s.contains(&id.get_value()));
                    view! {
                        <li class="chip" data-testid="avo-item" class:muted=skipped>
                            <span class="grow"><strong>{i.name.clone()}</strong>" \u{b7} "{i.ports}" "{tr("ports")}</span>
                            <button type="button" class="btn compact" data-testid="avo-skip" aria-pressed=move || skipped().to_string()
                                on:click=move |_| skip.update(|s| {
                                    let id = id.get_value();
                                    if let Some(k) = s.iter().position(|x| *x == id) { s.remove(k); } else { s.push(id); }
                                })>
                                {move || if skipped() { tr("Inclure") } else { tr("Ignorer") }}
                            </button>
                        </li>
                    }
                })
                .collect_view();
            let patches = pv
                .patches
                .iter()
                .take(50)
                .map(|p| view! { <li class="muted small mono">{format!("{} \u{2192} {}", p.from, p.to)}</li> })
                .collect_view();
            let more = (pv.patches.len() > 50).then(|| format!("+{}", pv.patches.len() - 50));
            let rejected = pv
                .rejected
                .iter()
                .map(|(id, why)| view! { <li class="chip warn" data-testid="avo-rejected">{format!("{id} : {why}")}</li> })
                .collect_view();
            let warnings = pv
                .warnings
                .iter()
                .map(|w| view! { <li class="muted small">{w.clone()}</li> })
                .collect_view();
            view! {
                <div data-testid="avo-review">
                    <p class="muted small">{tr("Rien n'est \u{e9}crit avant \u{ab} Appliquer \u{bb}. Les signaux ne sont pas dans le fichier : ils restent vides, jamais devin\u{e9}s.")}</p>
                    <p data-testid="avo-counts">
                        {pv.new_items.len()}{tr(" appareil(s) \u{e0} ajouter \u{b7} ")}{pv.patches.len()}{tr(" c\u{e2}ble(s) \u{b7} ")}{pv.already_present.len()}{tr(" d\u{e9}j\u{e0} pr\u{e9}sent(s)")}
                    </p>
                    <p class="muted small" data-testid="avo-nosignal">{pv.ports_without_signal}{tr(" port(s) sans signal dans le fichier")}</p>
                    <ul class="list-plain">{items}</ul>
                    <ul class="list-plain" data-testid="avo-patches">{patches}</ul>
                    {more.map(|m| view! { <p class="muted small">{m}</p> })}
                    <ul class="list-plain">{rejected}</ul>
                    <ul class="list-plain">{warnings}</ul>
                    <div class="row">
                        <button type="button" class="btn primary" data-testid="avo-apply" disabled=move || busy.get() on:click=on_apply>{tr("Appliquer")}</button>
                        <button type="button" class="btn compact" data-testid="avo-discard" on:click=on_discard>{tr("Abandonner")}</button>
                    </div>
                </div>
            }
        })
    };

    view! {
        <div data-testid="avo-import">
            <div class="pane-head"><h2>{tr("Importer AV OFFICE")}</h2></div>
            <div class="concept-rows">
                {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="avo-error">{e}</p> })}
                <button type="button" class="btn" data-testid="avo-pick"
                    disabled=move || busy.get() || preview.with(Option::is_some) on:click=on_pick>{tr("Choisir un fichier .avoffice\u{2026}")}</button>
            </div>
            {review}
        </div>
    }
}
