//! Réglages card "Langue": Français / English, saved on this computer.

use crate::i18n::{self, Lang, tr};
use leptos::prelude::*;

#[component]
pub fn LanguageCard() -> impl IntoView {
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let button = move |l: Lang| {
        view! {
            <button type="button" data-testid=format!("lang-{}", l.code())
                aria-pressed=if i18n::current() == l { "true" } else { "false" }
                on:click=move |_| {
                    i18n::set(l);
                    leptos::task::spawn_local(async move {
                        if let Err(e) = i18n::save(l).await {
                            error.set(Some(format!("{} : {e}", tr("Langue non enregistr\u{e9}e"))));
                        }
                    });
                }>
                {l.name()}
            </button>
        }
    };
    view! {
        <section class="card" aria-label=tr("Langue") data-testid="language-card">
            <h3>{tr("Langue")}" / Language"</h3>
            <p class="muted small">{tr("Langue de l'interface. Enregistr\u{e9}e sur cet ordinateur ; le fran\u{e7}ais est la langue par d\u{e9}faut. Les nombres, les identifiants et les longueurs ne changent jamais.")}</p>
            <div class="seg-control" role="group" aria-label=tr("Langue")>
                {Lang::ALL.map(button).collect_view()}
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="language-error">{e}</p> })}
        </section>
    }
}
