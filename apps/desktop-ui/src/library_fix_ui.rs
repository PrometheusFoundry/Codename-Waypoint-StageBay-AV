//! Correct a library model (maker, name, height, weight) for every project on this computer
//! (AV OFFICE parity A40). The rules and what is replaced are `cablepath_library::overrides`.

use crate::i18n::tr;
use cablepath_library::gear_link;
use cablepath_library::overrides::{self, Override};
use leptos::prelude::*;

/// Keeps the corrections for this session and, in the desktop app, on this computer.
fn keep(o: overrides::Overrides, err: RwSignal<Option<String>>, done: Callback<()>) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let text = o.to_text();
        leptos::task::spawn_local(async move {
            match crate::api::save_library_overrides(&text).await {
                Ok(()) => {
                    overrides::set_current(o);
                    done.run(());
                }
                Err(e) => err.set(Some(e)),
            }
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        let _ = err;
        overrides::set_current(o);
        done.run(());
    }
}

/// Reads this computer's corrections when the app starts (desktop app only).
pub fn load() {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(Some(text)) = crate::api::load_library_overrides().await
            && let Ok(o) = overrides::Overrides::parse(&text)
        {
            overrides::set_current(o);
        }
    });
}

#[component]
pub fn LibraryFix(
    /// Library model id of the chosen device.
    model: String,
    /// Run after the corrections change, so lists are drawn again.
    on_change: Callback<()>,
) -> impl IntoView {
    let Some(shown) = gear_link::models().into_iter().find(|m| m.id == model) else {
        return ().into_any();
    };
    let set = overrides::current().models.get(&model).cloned();
    let fixed = set.is_some();
    let o = set.unwrap_or_default();
    let maker = RwSignal::new(o.manufacturer.clone().unwrap_or_default());
    let name = RwSignal::new(o.name.clone().unwrap_or_default());
    let units = RwSignal::new(o.rack_units.map(|u| u.to_string()).unwrap_or_default());
    let weight = RwSignal::new(o.weight_g.map(|w| w.to_string()).unwrap_or_default());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let field = move |id: &'static str, label: &'static str, v: RwSignal<String>, now: String| {
        view! {
            <label>{label}<input class="field" data-testid=id placeholder=now
                prop:value=move || v.get() on:input=move |e| v.set(event_target_value(&e)) /></label>
        }
    };
    let id = StoredValue::new(model);
    let save = move |reset: bool| {
        let number = |s: String| -> Result<Option<u32>, String> {
            let s = s.trim().to_string();
            if s.is_empty() {
                return Ok(None);
            }
            s.parse()
                .map(Some)
                .map_err(|_| tr("Entrez un nombre.").to_string())
        };
        let next = if reset {
            Ok(Override::default())
        } else {
            number(units.get_untracked()).and_then(|u| {
                Ok(Override {
                    manufacturer: Some(maker.get_untracked()),
                    name: Some(name.get_untracked()),
                    rack_units: u.map(|u| u8::try_from(u).unwrap_or(u8::MAX)),
                    weight_g: number(weight.get_untracked())?,
                })
            })
        };
        let mut all = overrides::current();
        match next.and_then(|o| all.set(&id.get_value(), o)) {
            Ok(()) => {
                err.set(None);
                keep(all, err, on_change);
            }
            Err(e) => err.set(Some(e)),
        }
    };
    let now_units = shown.rack_units.map(|u| u.to_string()).unwrap_or_default();
    let now_weight = shown.weight_g.map(|w| w.to_string()).unwrap_or_default();
    view! {
        <section data-testid="gear-libfix">
            <div class="card-head"><h3>{tr("Corriger le mod\u{e8}le de biblioth\u{e8}que")}</h3>
                {fixed.then(|| view! { <span class="chip warn" data-testid="gear-libfix-on">{tr("Corrig\u{e9}")}</span> })}
            </div>
            <p class="muted">{tr("Vaut pour tous les projets sur cet ordinateur. Un champ vide garde la valeur du catalogue.")}</p>
            <div class="form-grid">
                {field("libfix-mfr", tr("Fabricant"), maker, shown.manufacturer.clone())}
                {field("libfix-name", tr("Nom"), name, shown.name.clone())}
                {field("libfix-units", tr("Hauteur (U)"), units, now_units)}
                {field("libfix-weight", tr("Poids (g)"), weight, now_weight)}
            </div>
            <div class="side-actions">
                <button type="button" class="btn" data-testid="libfix-save" on:click=move |_| save(false)>{tr("Enregistrer la correction")}</button>
                {fixed.then(|| view! { <button type="button" class="btn ghost" data-testid="libfix-reset" on:click=move |_| save(true)>{tr("Revenir au catalogue")}</button> })}
            </div>
            {move || err.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
        </section>
    }
    .into_any()
}
