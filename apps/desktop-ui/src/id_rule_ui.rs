//! Cable ID pattern setting (ADR-0022): `{DEPT}-{TYPE}-{nnn}` gives
//! `AUD-XLR-001`. Empty keeps the old `C-nnn`. Ids already issued are never
//! rewritten when the pattern changes. The core checks the pattern; this card
//! only shows an example and the core's refusal.

use leptos::prelude::*;

use crate::i18n::tr;

/// Ready-made patterns offered as one-click choices (empty = `C-nnn`).
pub const PRESETS: [&str; 3] = ["", "{DEPT}-{nnn}", "{DEPT}-{TYPE}-{nnn}"];

/// What an id looks like with `pattern`: an example department (`AUD`), type
/// (`XLR`) and number (`001`). Empty pattern = the old `C-001`.
pub fn example_id(pattern: &str) -> String {
    let p = pattern.trim();
    if p.is_empty() {
        return "C-001".into();
    }
    p.replace("{DEPT}", "AUD")
        .replace("{TYPE}", "XLR")
        .replace("{nnn}", "001")
}

/// The form: pattern box, presets, live example, Save. `saved` is the
/// pattern the project holds now; `on_save` writes the typed one.
#[component]
pub fn IdPatternForm(
    pattern: RwSignal<String>,
    saved: RwSignal<String>,
    error: RwSignal<Option<String>>,
    #[prop(into)] busy: Signal<bool>,
    on_save: Callback<String>,
) -> impl IntoView {
    // Editing is off while the card loads or saves, so a late reply never
    // replaces text typed in the meantime.
    let presets = PRESETS
        .iter()
        .map(|p| {
            let label = if p.is_empty() {
                tr("C-nnn (d\u{e9}sactiv\u{e9})").to_string()
            } else {
                (*p).to_string()
            };
            view! {
                <button type="button" class="btn compact" data-testid="id-rule-preset"
                    data-pattern=*p
                    disabled=move || busy.get()
                    on:click=move |_| pattern.set((*p).to_string())>{label}</button>
            }
        })
        .collect_view();
    view! {
        <section class="card" aria-label=tr("R\u{e8}gle d'identifiant des c\u{e2}bles") data-testid="id-rule-card">
            <h3>{tr("R\u{e8}gle d'identifiant des c\u{e2}bles")}</h3>
            <p class="muted small">{tr("Les identifiants d\u{e9}j\u{e0} donn\u{e9}s ne changent jamais. {DEPT} = d\u{e9}partement, {TYPE} = type de c\u{e2}ble connu au trac\u{e9}, {nnn} = num\u{e9}ro (une seule fois). Sans d\u{e9}partement ou type connu, le c\u{e2}ble prend le prochain C-nnn.")}</p>
            <div class="rd-row">{presets}</div>
            <form class="slack-form" data-testid="id-rule-form"
                on:submit=move |ev| { ev.prevent_default(); on_save.run(pattern.get_untracked()); }>
                <label>
                    <span class="rd-label">{tr("Mod\u{e8}le")}</span>
                    <input type="text" class="field compact mono" maxlength="40" data-testid="id-rule-input"
                        placeholder="{DEPT}-{TYPE}-{nnn}"
                        prop:value=move || pattern.get()
                        disabled=move || busy.get()
                        on:input=move |ev| pattern.set(event_target_value(&ev)) />
                </label>
                <p class="muted small">{tr("Exemple")}" : "
                    <span class="mono" data-testid="id-rule-example">{move || example_id(&pattern.get())}</span></p>
                <div class="rd-row">
                    <button type="submit" class="btn primary compact" data-testid="id-rule-save"
                        disabled=move || busy.get() || pattern.with(|p| p.trim() == saved.get().as_str())>
                        {tr("Appliquer")}</button>
                </div>
            </form>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="id-rule-error">{e}</p> })}
        </section>
    }
}

/// The card wired to the desktop backend (loads and saves the project's rule).
/// `shared_busy` is the project-wide busy flag: nothing is saved while a
/// project opens or saves, and the rule is read again when that ends, so the
/// card never writes one project's pattern into another.
#[cfg(feature = "tauri")]
#[component]
pub fn IdPatternCard(#[prop(into)] shared_busy: Signal<bool>) -> impl IntoView {
    use crate::api::sf_call;
    let pattern = RwSignal::new(String::new());
    let saved = RwSignal::new(String::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let own = RwSignal::new(true);
    Effect::new(move |_| {
        if shared_busy.get() {
            return;
        }
        own.set(true);
        leptos::task::spawn_local(async move {
            if let Ok(p) = sf_call::<String>("ws_cable_id_pattern", serde_json::json!({})).await {
                // An untouched draft follows the project; a typed one is kept.
                if pattern.get_untracked() == saved.get_untracked() {
                    pattern.set(p.clone());
                }
                saved.set(p);
            }
            own.set(false);
        });
    });
    let busy = Signal::derive(move || own.get() || shared_busy.get());
    let on_save = Callback::new(move |p: String| {
        if shared_busy.get_untracked() {
            return;
        }
        own.set(true);
        leptos::task::spawn_local(async move {
            match sf_call::<String>(
                "ws_set_cable_id_pattern",
                serde_json::json!({ "pattern": p }),
            )
            .await
            {
                Ok(done) => {
                    error.set(None);
                    pattern.set(done.clone());
                    saved.set(done);
                }
                Err(e) => error.set(Some(e)),
            }
            own.set(false);
        });
    });
    view! { <IdPatternForm pattern=pattern saved=saved error=error busy=busy on_save=on_save /> }
}

/// Browser demo: no backend.
#[cfg(not(feature = "tauri"))]
#[component]
pub fn IdPatternCard(#[prop(into)] shared_busy: Signal<bool>) -> impl IntoView {
    let _ = shared_busy;
    ().into_view()
}
