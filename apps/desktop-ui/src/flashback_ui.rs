//! Media Server page: StageBay's integrated media playback workspace.
//! The page hosts the isolated playback interface in the desktop shell.

use leptos::prelude::*;
use crate::i18n::tr;

#[component]
pub fn MediaServerWorkspace() -> impl IntoView {
    view! { <stagebay-media-slot data-testid="section-mediaserver" data-loading=tr("Chargement du serveur média...")></stagebay-media-slot> }
}
