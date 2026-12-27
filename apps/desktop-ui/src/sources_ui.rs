//! Network sources (ADR-0019): the NDI senders that announce themselves. The
//! listener is OFF until switched on here. Announced is not connected, and the
//! page never says it is.

use crate::i18n::tr;
use crate::i18n_msg::tr_msg;
use cablepath_app_dto::NdiStatusDto;
use leptos::prelude::*;

/// "3 s ago" style age of an announcement.
pub fn seen_text(seconds: u64) -> String {
    format!("{} {seconds} s", tr("il y a"))
}

/// `address:port`, or the host name when no address was announced.
pub fn address_text(s: &cablepath_app_dto::NdiSourceDto) -> String {
    match s.addresses.first() {
        Some(a) => format!("{a}:{}", s.port),
        None => format!("{}:{}", s.host, s.port),
    }
}

/// The table of announced sources.
#[component]
pub fn SourceList(status: RwSignal<NdiStatusDto>) -> impl IntoView {
    view! {
        {move || {
            let st = status.get();
            if !st.on {
                view! { <p data-testid="ndi-off">{tr("L\u{2019}\u{e9}coute est \u{e9}teinte : rien n\u{2019}est envoy\u{e9} sur le r\u{e9}seau.")}</p> }.into_any()
            } else if st.sources.is_empty() {
                view! { <p data-testid="ndi-none">{tr("Aucune source annonc\u{e9}e pour l\u{2019}instant.")}</p> }.into_any()
            } else {
                view! {
                    <table class="table" data-testid="ndi-table">
                        <thead><tr>
                            <th>{tr("Source")}</th><th>{tr("Adresse")}</th>
                            <th>{tr("Machine")}</th><th>{tr("Derni\u{e8}re annonce")}</th>
                        </tr></thead>
                        <tbody>
                            {st.sources.iter().map(|s| view! {
                                <tr data-testid="ndi-row">
                                    <td>{s.name.clone()}</td>
                                    <td>{address_text(s)}</td>
                                    <td>{s.host.clone()}</td>
                                    <td>{seen_text(s.seen_ago_s)}</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                }.into_any()
            }
        }}
    }
}

#[component]
pub fn SourcesSection() -> impl IntoView {
    let status = RwSignal::new(NdiStatusDto::default());
    let card = RwSignal::new(String::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    // The switch lives in the host, so it survives leaving the page: ask again
    // every second while the page is shown.
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let refresh = move || {
            leptos::task::spawn_local(async move {
                match crate::api::ndi_status().await {
                    Ok(s) => {
                        let _ = status.try_set(s);
                    }
                    Err(e) => {
                        let _ = error.try_set(Some(e));
                    }
                }
            });
        };
        refresh();
        if let Ok(h) = set_interval_with_handle(refresh, std::time::Duration::from_secs(1)) {
            on_cleanup(move || h.clear());
        }
    }
    let on_switch = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            let result = if status.get_untracked().on {
                crate::api::ndi_stop()
                    .await
                    .map(|()| NdiStatusDto::default())
            } else {
                crate::api::ndi_start(&card.get_untracked()).await
            };
            match result {
                Ok(s) => {
                    status.set(s);
                    error.set(None);
                }
                Err(e) => error.set(Some(e)),
            }
        });
    };
    view! {
        <div class="page" data-testid="section-sources">
            <div class="pane-head"><h2>{tr("Sources NDI\u{ae} sur le r\u{e9}seau")}</h2></div>
            <p>
                <label>{tr("Carte r\u{e9}seau (adresse IPv4, facultatif)")}" "
                    <input class="field" data-testid="ndi-card" placeholder="192.168.1.20"
                        prop:value=move || card.get()
                        prop:disabled=move || status.get().on
                        on:input=move |ev| card.set(event_target_value(&ev)) />
                </label>" "
                <button type="button" class="btn" data-testid="ndi-switch" on:click=on_switch>
                    {move || if status.get().on { tr("Arr\u{ea}ter l\u{2019}\u{e9}coute") } else { tr("\u{c9}couter le r\u{e9}seau") }}
                </button>
            </p>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers foot" data-testid="ndi-error">{tr_msg(&e)}</p> })}
            <SourceList status=status />
            <p>{tr("Une source annonc\u{e9}e n\u{2019}est pas forc\u{e9}ment lisible : StageBay ne re\u{e7}oit pas encore la vid\u{e9}o.")}</p>
            <p data-testid="ndi-legal">
                <a href="https://ndi.video" target="_blank" rel="noreferrer">"ndi.video"</a>
                " \u{b7} NDI\u{ae} is a registered trademark of Vizrt NDI AB"
            </p>
        </div>
    }
}
