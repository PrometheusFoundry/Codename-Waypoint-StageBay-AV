//! Réglages card "Langue": Français / English, saved on this computer.

use crate::i18n::{self, Lang, tr};
use crate::workspace_state::Section;
use cablepath_app_dto::i18n_msg::ExportLang;
use leptos::prelude::*;

#[component]
pub fn LanguageCard() -> impl IntoView {
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let button = move |l: Lang| {
        view! {
            <button type="button" data-testid=format!("lang-{}", l.code())
                aria-pressed=if i18n::current() == l { "true" } else { "false" }
                on:click=move |_| {
                    // The app is rebuilt: come back to this page, not the first one.
                    crate::workspace_state::reopen_at(Section::Settings);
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
    // Language of exported files: its own choice, saved on this computer.
    let export_lang = RwSignal::new(ExportLang::Fr);
    let export_error: RwSignal<Option<String>> = RwSignal::new(None);
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(Some(code)) = crate::api::load_export_language().await
            && let Some(l) = ExportLang::from_code(&code)
        {
            export_lang.set(l);
        }
    });
    let export_button = move |l: ExportLang, name: &'static str| {
        view! {
            <button type="button" data-testid=format!("export-lang-{}", l.code())
                aria-pressed=move || if export_lang.get() == l { "true" } else { "false" }
                on:click=move |_| {
                    export_lang.set(l);
                    export_error.set(None);
                    leptos::task::spawn_local(async move {
                        if let Err(e) = set_export_language(l.code()).await {
                            export_error.set(Some(format!("{} : {e}", tr("Langue des exports non enregistr\u{e9}e"))));
                        }
                    });
                }>
                {name}
            </button>
        }
    };
    view! {
        <section class="card" aria-label=tr("Langue") data-testid="language-card">
            <h3>{if i18n::current() == Lang::En { "Language / Langue" } else { "Langue / Language" }}</h3>
            <p class="muted small">{tr("Langue de l'interface. Enregistr\u{e9}e sur cet ordinateur ; le fran\u{e7}ais est la langue par d\u{e9}faut. Les identifiants et les longueurs ne changent jamais.")}</p>
            <div class="seg-control" role="group" aria-label=tr("Langue")>
                {Lang::ALL.map(button).collect_view()}
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="language-error">{e}</p> })}
        </section>
        <section class="card" aria-label=tr("Langue des exports")>
            <h3>{tr("Langue des exports")}</h3>
            <p class="muted small">{tr("Langue des fichiers export\u{e9}s (CSV, XLSX, PDF, DXF, \u{e9}tiquettes). Enregistr\u{e9}e sur cet ordinateur ; le fran\u{e7}ais reste la langue par d\u{e9}faut, car les en-t\u{ea}tes de colonnes font partie du format du fichier.")}</p>
            <div class="seg-control" role="group" aria-label=tr("Langue des exports") data-testid="export-lang">
                {export_button(ExportLang::Fr, "Fran\u{e7}ais")}
                {export_button(ExportLang::En, "English")}
            </div>
            {move || export_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="export-lang-error">{e}</p> })}
        </section>
    }
}

/// Tells the backend which language to write exports in (desktop app only).
async fn set_export_language(code: &str) -> Result<(), String> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        crate::api::set_export_language(code).await
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        let _ = code;
        Ok(())
    }
}
