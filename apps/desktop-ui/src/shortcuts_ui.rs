//! Réglages card "Raccourcis clavier" (spec §11, stage 11b): every
//! rebindable action with its current keys. "Modifier" waits for the next
//! key; a refused key says why; a key used elsewhere offers "Remplacer".
//! Each change is saved on this computer at once.

#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
use crate::i18n::fr;
use crate::i18n::tr;
use crate::keymap::{Action, BindError, Chord, Keymap};
use crate::workspace_state::Workspace;
use leptos::prelude::*;

/// A pressed key that collides with another action, waiting for the
/// operator's "Remplacer" or "Annuler".
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pending {
    action: Action,
    chord: Chord,
    message: String,
}

/// Saves the keymap on this computer (desktop app only). Errors go to the
/// card's notes; the keymap stays changed for this session either way.
pub fn persist(ws: Workspace) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let text = ws.keymap.with_untracked(Keymap::to_text);
        leptos::task::spawn_local(async move {
            match crate::api::save_shortcuts(&text).await {
                Ok(()) => ws
                    .keymap_notes
                    .update(|n| n.retain(|m| !m.starts_with(tr(SAVE_FAILED)))),
                Err(e) => ws
                    .keymap_notes
                    .set(vec![format!("{} : {e}", tr(SAVE_FAILED))]),
            }
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = ws;
}

#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
const SAVE_FAILED: &str = fr!("Raccourcis non enregistr\u{e9}s");

/// Reads this computer's shortcuts when the app starts (desktop app only).
pub fn load(ws: Workspace) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        match crate::api::load_shortcuts().await {
            Ok(Some(text)) => {
                let (km, warnings) =
                    Keymap::from_text_for(&text, ws.keymap.with_untracked(Keymap::is_mac));
                ws.keymap.set(km);
                ws.keymap_notes.set(warnings);
            }
            Ok(None) => {}
            Err(e) => ws.keymap_notes.set(vec![format!(
                "{} : {e}",
                tr("Raccourcis illisibles, raccourcis par d\u{e9}faut")
            )]),
        }
    });
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = ws;
}

#[component]
pub fn ShortcutsCard(ws: Workspace) -> impl IntoView {
    // The action waiting for a key, and the outcome of the last attempt.
    let capturing: RwSignal<Option<Action>> = RwSignal::new(None);
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let pending: RwSignal<Option<Pending>> = RwSignal::new(None);
    let stop_capture = move || {
        capturing.set(None);
        ws.key_capture.set(false);
    };
    let apply = move |f: &dyn Fn(&mut Keymap) -> Result<(), BindError>| {
        let mut km = ws.keymap.get_untracked();
        match f(&mut km) {
            Ok(()) => {
                ws.keymap.set(km);
                error.set(None);
                pending.set(None);
                persist(ws);
            }
            Err(BindError::Refused(why)) => error.set(Some(why)),
            Err(e @ BindError::Conflict(_)) => error.set(Some(e.message())),
        }
    };
    // A key pressed while capturing: Escape cancels, anything else binds.
    let on_capture_key = move |ev: leptos::ev::KeyboardEvent| {
        let Some(action) = capturing.get_untracked() else {
            return;
        };
        ev.prevent_default();
        ev.stop_propagation();
        if ev.key() == "Escape" {
            stop_capture();
            return;
        }
        let ctrl = ev.ctrl_key() || ev.meta_key();
        let Some(chord) =
            Chord::from_key_event(&ev.key(), &ev.code(), ctrl, ev.alt_key(), ev.shift_key())
        else {
            // A modifier alone: keep waiting for the key.
            return;
        };
        stop_capture();
        let mut km = ws.keymap.get_untracked();
        match km.bind(action, chord.clone()) {
            Ok(()) => {
                ws.keymap.set(km);
                error.set(None);
                pending.set(None);
                persist(ws);
            }
            Err(BindError::Refused(why)) => {
                pending.set(None);
                error.set(Some(why));
            }
            Err(e @ BindError::Conflict(_)) => {
                error.set(None);
                pending.set(Some(Pending {
                    action,
                    chord,
                    message: format!("{} {}", e.message(), tr("Remplacer ?")),
                }));
            }
        }
    };
    let row = move |a: Action| {
        let keys = move || {
            let k = ws.keymap.with(|km| km.labels(a));
            if k.is_empty() {
                "\u{2014}".to_string()
            } else {
                k
            }
        };
        let waiting = move || capturing.get() == Some(a);
        let is_default = move || ws.keymap.with(|km| km.is_default(a));
        view! {
            <tr data-testid="sc-row" data-action=a.id()>
                <td class="muted small">{a.group()}</td>
                <td>{a.label()}</td>
                <td>
                    <kbd class="pal-key" class:capturing=waiting data-testid="sc-keys">
                        {move || if waiting() { tr("Appuyez sur une touche\u{2026}").to_string() } else { keys() }}
                    </kbd>
                </td>
                <td class="sc-actions">
                    <button type="button" class="btn compact" data-testid="sc-edit"
                        aria-pressed=move || waiting().to_string()
                        on:click=move |_| {
                            pending.set(None);
                            error.set(None);
                            capturing.set(Some(a));
                            ws.key_capture.set(true);
                        }
                        on:keydown=on_capture_key
                        on:blur=move |_| if capturing.get_untracked() == Some(a) { stop_capture() }>
                        {move || if waiting() { tr("\u{c9}chap pour annuler") } else { tr("Modifier") }}
                    </button>
                    <button type="button" class="btn compact" data-testid="sc-clear"
                        disabled=move || a == Action::Palette || ws.keymap.with(|km| km.chords(a).is_empty())
                        on:click=move |_| apply(&|km| km.clear(a))>{tr("Aucun")}</button>
                    <button type="button" class="btn compact" data-testid="sc-reset"
                        disabled=is_default
                        on:click=move |_| apply(&|km| km.reset(a))>{tr("Par d\u{e9}faut")}</button>
                </td>
            </tr>
        }
    };
    let rows = Action::all().into_iter().map(row).collect_view();
    let changed = move || {
        ws.keymap.with(|km| {
            Action::all()
                .into_iter()
                .filter(|a| !km.is_default(*a))
                .count()
        })
    };
    view! {
        <section class="card" aria-label=tr("Raccourcis clavier") data-testid="shortcuts-card">
            <h3>{tr("Raccourcis clavier")}</h3>
            <p class="muted small">
                {tr("Enregistr\u{e9}s sur cet ordinateur (pr\u{e9}f\u{e9}rence de l'op\u{e9}rateur, pas du projet). Les touches Plan agissent sur le plan ; les autres partout. \u{c9}chap, Entr\u{e9}e, Tab, Retour arri\u{e8}re, les fl\u{e8}ches, Espace et Ctrl+A/C/V/X/Z/Y gardent leur r\u{f4}le.")}
            </p>
            {move || pending.get().map(|p| {
                let (a, c) = (p.action, p.chord.clone());
                view! {
                    <div class="chip warn sc-pending" role="alert" data-testid="sc-conflict">
                        <span class="grow">{p.message}</span>
                        <button type="button" class="btn small" data-testid="sc-replace"
                            on:click=move |_| { let c = c.clone(); apply(&move |km| km.bind_replacing(a, c.clone())) }>{tr("Remplacer")}</button>
                        <button type="button" class="btn small ghost" data-testid="sc-cancel"
                            on:click=move |_| pending.set(None)>{tr("Annuler")}</button>
                    </div>
                }
            })}
            {move || error.get().map(|e| view! { <p class="chip warn" role="alert" data-testid="sc-error">{e}</p> })}
            {move || {
                let notes = ws.keymap_notes.get();
                (!notes.is_empty()).then(|| view! {
                    <ul class="muted small" data-testid="sc-notes">
                        {notes.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}
                    </ul>
                })
            }}
            <table class="table sc-table">
                <thead><tr><th>{tr("Groupe")}</th><th>{tr("Action")}</th><th>{tr("Touches")}</th><th></th></tr></thead>
                <tbody>{rows}</tbody>
            </table>
            <div class="sc-foot">
                <span class="muted small" data-testid="sc-changed">
                    {move || match changed() { 0 => tr("Raccourcis par d\u{e9}faut").to_string(), 1 => tr("1 raccourci modifi\u{e9}").to_string(), n => format!("{n} {}", tr("raccourcis modifi\u{e9}s")) }}
                </span>
                <button type="button" class="btn small ghost" data-testid="sc-reset-all"
                    disabled=move || changed() == 0
                    on:click=move |_| apply(&|km| { *km = Keymap::default_for(km.is_mac()); Ok(()) })>{tr("Tout r\u{e9}initialiser")}</button>
            </div>
        </section>
    }
}
