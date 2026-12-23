//! Media Server page: StageBay's integrated media playback workspace.
//! The page hosts the isolated playback interface in the desktop shell.

use crate::i18n::tr;
use leptos::prelude::*;

#[component]
pub fn FlashbackWorkspace() -> impl IntoView {
    if cfg!(feature = "tauri") {
        view! { <flashback-slot data-testid="section-mediaserver" data-loading=tr("Chargement du serveur média...")></flashback-slot> }.into_any()
    } else {
        view! {
            <section class="cw-pane cw-centre" data-testid="section-mediaserver" aria-label=tr("Serveur média")>
                <div class="cw-canvas"><p class="muted">{tr("Le serveur média fonctionne dans l'application StageBay, pas dans la démo du navigateur.")}</p></div>
            </section>
        }
        .into_any()
    }
}
