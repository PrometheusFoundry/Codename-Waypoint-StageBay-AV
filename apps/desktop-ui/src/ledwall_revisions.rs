//! The revisions table of the LED wall drawing set: one line per issue, the last one current.

use crate::i18n::tr;
use crate::ledwall_ui::edit;
use crate::project_ui::ProjectCtl;
use cablepath_ledwall::{LedProject, TitleRevision};
use leptos::prelude::*;

/// Today as `2026-12-28`; empty where there is no clock.
fn today() -> String {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let iso = String::from(js_sys::Date::new_0().to_iso_string());
        iso.chars().take(10).collect()
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    String::new()
}

#[component]
pub fn Revisions(
    ctl: ProjectCtl,
    parsed: Memo<Option<Result<LedProject, String>>>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    move || {
        crate::keep_focus::keep_focus();
        let Some(Ok(p)) = parsed.get() else {
            return ().into_any();
        };
        let rows = p
            .revisions
            .iter()
            .cloned()
            .enumerate()
            .map(|(i, r)| {
                let field = |key: &'static str, name: String, v: String, set: fn(&mut TitleRevision, String)| {
                    view! { <label class="concept-row"><span class="grow">{name}</span>
                        <input class="field" data-testid=format!("led-rev-{i}-{key}") prop:value=v
                            on:change=move |e| { let v = event_target_value(&e).trim().to_string(); edit(ctl, parsed, |p| if let Some(r) = p.revisions.get_mut(i) { set(r, v); }); } /></label> }
                };
                view! {
                    <div class="concept-rows">
                        {field("rev", tr("R\u{e9}vision").to_string(), r.rev, |r, v| r.rev = v)}
                        {field("date", tr("Date").to_string(), r.date, |r, v| r.date = v)}
                        {field("desc", tr("Description").to_string(), r.description, |r, v| r.description = v)}
                        {field("by", tr("Par").to_string(), r.by, |r, v| r.by = v)}
                        <div class="concept-row"><span class="grow"></span>
                            <button type="button" class="btn" data-testid=format!("led-rev-{i}-del")
                                on:click=move |_| edit(ctl, parsed, |p| if i < p.revisions.len() { p.revisions.remove(i); })>{tr("Retirer")}</button></div>
                    </div>
                }
            })
            .collect_view();
        view! {
            <details class="concept-rows" data-testid="led-revisions" prop:open=move || open.get()
                on:toggle=move |e| {
                    let now = event_target::<leptos::web_sys::Element>(&e).has_attribute("open");
                    if open.get_untracked() != now { open.set(now); }
                }>
                <summary>{format!("{} ({})", tr("R\u{e9}visions des dessins"), p.revisions.len())}</summary>
                <p class="muted small">{tr("Imprim\u{e9}es dans le cartouche de chaque feuille (les cinq derni\u{e8}res). La derni\u{e8}re est la r\u{e9}vision en cours.")}</p>
                {rows}
                <button type="button" class="btn" data-testid="led-rev-add"
                    on:click=move |_| edit(ctl, parsed, |p| {
                        let rev = TitleRevision::next_letter(&p.revisions);
                        p.revisions.push(TitleRevision { rev, date: today(), ..Default::default() });
                    })>{tr("Ajouter une r\u{e9}vision")}</button>
            </details>
        }
        .into_any()
    }
}
