//! Keyboard shortcut reference (Shift+?, F1, or the palette): every bound
//! action with its keys on this platform, searchable, grouped, with the
//! scope (everywhere or on the plan) and whether it works right now.
//!
//! The rows are pure (`reference`, tested without a browser) and come from
//! the keymap, so a rebound key shows up here at once.

use crate::i18n::{fr, tr};
use crate::keymap::{Action, Keymap, Scope};
use crate::palette::{PaletteContext, availability, score};
use leptos::prelude::*;

/// What the list needs to know about the screen.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HelpContext {
    /// The Plans page is shown (plan keys work).
    pub on_plan: bool,
    pub palette: PaletteContext,
}

/// One line of the reference.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefRow {
    pub group: String,
    pub label: String,
    /// Each key, as shown on this platform.
    pub keys: Vec<String>,
    /// Works everywhere (`true`) or only on the plan.
    pub global: bool,
    /// `Some(why)`: cannot run right now.
    pub unavailable: Option<String>,
    /// A key that cannot be rebound (Escape, Enter, ...).
    pub fixed: bool,
}

/// Keys that keep one meaning and are not in the keymap.
const FIXED: &[(&str, &str, &str, bool)] = &[
    (
        fr!("\u{c9}chap"),
        fr!("Annuler l'outil, d\u{e9}s\u{e9}lectionner, fermer"),
        fr!("G\u{e9}n\u{e9}ral"),
        true,
    ),
    (
        fr!("Entr\u{e9}e"),
        fr!("Terminer le parcours"),
        fr!("Plan"),
        false,
    ),
    (
        fr!("Retour arri\u{e8}re"),
        fr!("Retirer le dernier point"),
        fr!("Plan"),
        false,
    ),
    (
        fr!("Espace"),
        fr!("Panoramique (maintenu) sur le plan"),
        fr!("Plan"),
        false,
    ),
    (
        fr!("Espace"),
        fr!("GO : d\u{e9}clenche la prochaine cue"),
        fr!("Conduite en direct"),
        true,
    ),
];

/// The reference for `query` (empty: everything). Rows keep the order of
/// `Action::all()`, then the fixed keys; a query keeps the matches, best
/// first.
pub fn reference(km: &Keymap, cx: &HelpContext, query: &str) -> Vec<RefRow> {
    let mut rows: Vec<RefRow> = Vec::new();
    for a in Action::all() {
        let chords = km.chords(a);
        if chords.is_empty() {
            continue;
        }
        let global = a.scope() == Scope::Global;
        let unavailable = match a {
            _ if !global && !cx.on_plan => Some(tr("Sur le plan : ouvrez Plans.").to_string()),
            Action::Command(id) => availability(id, &cx.palette).err(),
            _ => None,
        };
        rows.push(RefRow {
            group: a.group().to_string(),
            label: a.label().to_string(),
            keys: chords.iter().map(|c| km.show(c)).collect(),
            global,
            unavailable,
            fixed: false,
        });
    }
    for (key, what, group, global) in FIXED {
        rows.push(RefRow {
            group: tr(group).to_string(),
            label: tr(what).to_string(),
            keys: vec![tr(key).to_string()],
            global: *global,
            unavailable: None,
            fixed: true,
        });
    }
    let q = query.trim();
    if q.is_empty() {
        return rows;
    }
    let mut scored: Vec<(u32, usize, RefRow)> = rows
        .into_iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let hay = format!("{} {} {}", r.label, r.group, r.keys.join(" "));
            score(q, &hay).map(|s| (s, i, r))
        })
        .collect();
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, r)| r).collect()
}

/// The overlay. `open`: shown; closed by Escape, a click outside or the
/// button.
#[component]
pub fn ShortcutHelp(
    open: RwSignal<bool>,
    keymap: Signal<Keymap>,
    cx: Signal<HelpContext>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let close = move || {
        open.set(false);
        query.set(String::new());
    };
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if open.get() {
            set_timeout(
                move || {
                    if let Some(i) = input_ref.get_untracked() {
                        let _ = i.focus();
                    }
                },
                std::time::Duration::ZERO,
            );
        }
    });
    let rows = move || {
        let list = keymap.with(|km| cx.with(|c| reference(km, c, &query.get())));
        if list.is_empty() {
            return view! { <p class="pal-empty" data-testid="help-empty">{tr("Aucun raccourci ne correspond.")}</p> }.into_any();
        }
        let mut out = Vec::new();
        let mut group = String::new();
        for r in list {
            // With a query the list is ranked, so no group headings.
            if query.with(|q| q.trim().is_empty()) && r.group != group {
                group = r.group.clone();
                out.push(view! { <h4 class="help-group">{r.group.clone()}</h4> }.into_any());
            }
            let scope = if r.global {
                tr("partout")
            } else {
                tr("sur le plan")
            };
            let off = r.unavailable.clone();
            out.push(
                view! {
                    <div class="help-row" class:off=off.is_some() data-testid="help-row"
                        title=off.clone().unwrap_or_default()>
                        <span class="help-label">{r.label.clone()}</span>
                        <span class="help-scope muted small">{scope}</span>
                        <span class="help-keys">
                            {r.keys.iter().map(|k| view! { <kbd class="pal-key">{k.clone()}</kbd> }).collect_view()}
                        </span>
                        <span class="help-note muted small">{off.clone()}</span>
                    </div>
                }
                .into_any(),
            );
        }
        out.into_any()
    };
    view! {
        <div class="pal-backdrop" class:hidden=move || !open.get() data-testid="shortcut-help"
            on:mousedown=move |_| close()>
            <div class="pal help" role="dialog" aria-modal="true" aria-label=tr("Raccourcis clavier")
                on:mousedown=|ev| ev.stop_propagation()>
                <div class="pal-search">
                    <input type="text" node_ref=input_ref data-testid="help-input"
                        placeholder=tr("Rechercher un raccourci\u{2026}") autocomplete="off" spellcheck="false"
                        prop:value=move || query.get()
                        on:input=move |ev| query.set(event_target_value(&ev))
                        on:keydown=move |ev| if ev.key() == "Escape" { ev.prevent_default(); close() } />
                    <kbd class="pal-key">{tr("\u{c9}chap")}</kbd>
                </div>
                <div class="help-list" data-testid="help-list">{rows}</div>
                <p class="pal-foot muted small">
                    {tr("Les touches s'adaptent \u{e0} votre syst\u{e8}me. Modifiez-les dans R\u{e9}glages, Raccourcis clavier.")}
                </p>
            </div>
        </div>
    }
}
