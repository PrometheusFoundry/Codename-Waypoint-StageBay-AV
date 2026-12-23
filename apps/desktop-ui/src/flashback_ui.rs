//! Media Server page: Flashback Player itself, hosted by `cablepath-showplayer`
//! (ADR-0012). The page only marks the place; `flashback-slot.js` lays the one
//! long-lived player frame over it, so a running show survives page changes.

use crate::i18n::tr;
use leptos::prelude::*;

#[component]
pub fn FlashbackWorkspace() -> impl IntoView {
    if cfg!(feature = "tauri") {
        view! { <flashback-slot data-testid="section-mediaserver" data-loading=tr("Chargement du serveur m\u{e9}dia...")></flashback-slot> }.into_any()
    } else {
        view! {
            <section class="cw-pane cw-centre" data-testid="section-mediaserver" aria-label=tr("Serveur m\u{e9}dia")>
                <div class="cw-canvas"><p class="muted">{tr("Le serveur m\u{e9}dia fonctionne dans l'application StageBay, pas dans la d\u{e9}mo du navigateur.")}</p></div>
            </section>
        }
        .into_any()
    }
}
