//! Media Server page: StageBay's integrated media playback workspace.
//! The page hosts the isolated playback interface in the desktop shell.

use leptos::prelude::*;
use crate::i18n::tr;

#[component]
pub fn FlashbackWorkspace() -> impl IntoView {
    view! { <flashback-slot data-testid="section-mediaserver" data-loading=tr("Chargement du serveur média...")></flashback-slot> }
}
