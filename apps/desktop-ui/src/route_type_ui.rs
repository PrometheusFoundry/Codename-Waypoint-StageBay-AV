//! Route type picker (ADR-0022): how a cable travels (tray, conduit,
//! rack to rack, room to room, or a free-text "other"). Display and
//! reporting only: no length depends on it, and "not set" never blocks a
//! cable. The same picker serves the bulk bar and the new-cable pop-up.

use leptos::prelude::*;

use crate::i18n::tr;

/// Choice value for "remove the route type" (bulk bar only).
pub const CLEAR_ROUTE_TYPE: &str = "\u{1f}aucun";
/// Choice value while "Other" is picked and nothing is typed yet.
const OTHER_EMPTY: &str = "other";

/// The fixed keys, in the order shown (same keys as the core).
pub const ROUTE_TYPE_KEYS: [&str; 4] = ["tray", "conduit", "rack_to_rack", "room_to_room"];

/// Label of a route type key in the current language; `other:<text>` shows
/// the text, anything else (an older key) is shown as stored.
pub fn route_type_label(key: &str) -> String {
    match key {
        "tray" => tr("Chemin de c\u{e2}bles").to_string(),
        "conduit" => tr("Conduit").to_string(),
        "rack_to_rack" => tr("Baie \u{e0} baie").to_string(),
        "room_to_room" => tr("Salle \u{e0} salle").to_string(),
        other => other
            .strip_prefix("other:")
            .map_or_else(|| other.to_string(), str::to_string),
    }
}

/// The value the core takes for a picker `choice`: `None` for nothing chosen,
/// "remove" or an empty "other" text.
pub fn route_type_of(choice: &str) -> Option<String> {
    match choice {
        "" | CLEAR_ROUTE_TYPE | OTHER_EMPTY => None,
        c => Some(c.to_string()),
    }
}

/// Picker writing a `choice` string: `""` = nothing chosen, `CLEAR_ROUTE_TYPE`
/// = remove (only offered with `allow_clear`), a key, or `other:<text>`.
#[component]
pub fn RouteTypePicker(
    choice: RwSignal<String>,
    #[prop(into)] disabled: Signal<bool>,
    allow_clear: bool,
    testid: &'static str,
) -> impl IntoView {
    let select_value = move || {
        let c = choice.get();
        if c.starts_with("other") {
            OTHER_EMPTY.to_string()
        } else {
            c
        }
    };
    let other_open = move || choice.with(|c| c.starts_with("other"));
    let options = ROUTE_TYPE_KEYS
        .iter()
        .map(|k| view! { <option value=*k>{route_type_label(k)}</option> })
        .collect_view();
    view! {
        <span class="route-type-picker">
            <select data-testid=testid aria-label=tr("Type de parcours")
                disabled=move || disabled.get()
                prop:value=select_value
                on:change=move |ev| choice.set(event_target_value(&ev))>
                <option value="">{tr("\u{2014} choisir \u{2014}")}</option>
                {allow_clear.then(|| view! { <option value=CLEAR_ROUTE_TYPE>{tr("Retirer le type de parcours")}</option> })}
                {options}
                <option value=OTHER_EMPTY>{tr("Autre\u{2026}")}</option>
            </select>
            {move || other_open().then(|| view! {
                <input type="text" maxlength="40" data-testid=format!("{testid}-other")
                    placeholder=tr("Type de parcours (1 \u{e0} 40 caract\u{e8}res)")
                    disabled=move || disabled.get()
                    prop:value=move || choice.get().strip_prefix("other:").unwrap_or("").to_string()
                    on:input=move |ev| {
                        let t = event_target_value(&ev);
                        let t = t.trim();
                        choice.set(if t.is_empty() { OTHER_EMPTY.to_string() } else { format!("other:{t}") });
                    } />
            })}
        </span>
    }
}
