//! Application menu bar (master UI prompt, section 4) and the integration
//! status chips of the header (section 5). Every menu item runs something that
//! already exists: it opens a page, folds the sidebar, opens the command
//! palette, sets the text size or resets the pane widths. Nothing is
//! simulated: the integration chips say "not configured" because no Dante,
//! QLab, Resolume or console link exists yet.

use crate::i18n::tr;
use crate::pane_resize::{CONTEXT_DEFAULT, SIDEBAR_DEFAULT};
use crate::typography::{self, TextSize};
use crate::workspace_state::{Section, Space, Workspace};
use leptos::prelude::*;

/// One menu entry: label, then what it does.
struct Item {
    label: &'static str,
    run: Callback<()>,
    /// True when the item cannot run now (shown disabled).
    off: Signal<bool>,
}

fn item(label: &'static str, f: impl Fn() + Send + Sync + 'static) -> Item {
    Item {
        label,
        run: Callback::new(move |()| f()),
        off: Signal::stored(false),
    }
}

fn menus(ws: Workspace, section: RwSignal<Section>) -> Vec<(&'static str, Vec<Item>)> {
    let go = move |s: Section| move || section.set(s);
    let workspaces = Space::ALL
        .into_iter()
        .map(|sp| {
            item(crate::shell::space_label(sp), move || {
                section.set(sp.sections()[0])
            })
        })
        .collect();
    vec![
        (
            tr("Fichier"),
            vec![
                item(tr("Projets"), go(Section::Projects)),
                item(tr("Exporter"), go(Section::Reports)),
                item(tr("R\u{e9}glages"), go(Section::Settings)),
            ],
        ),
        (
            tr("\u{c9}dition"),
            vec![
                Item {
                    label: tr("Retirer le dernier c\u{e2}ble trac\u{e9}"),
                    run: Callback::new(move |()| {
                        if let Some((undo, can)) = ws.edit_undo.get_untracked()
                            && can.get_untracked()
                        {
                            undo.run(());
                        }
                    }),
                    off: Signal::derive(move || {
                        ws.edit_undo.get().is_none_or(|(_, can)| !can.get())
                    }),
                },
                Item {
                    label: tr("R\u{e9}tablir (\u{e0} venir)"),
                    run: Callback::new(|()| {}),
                    off: Signal::stored(true),
                },
            ],
        ),
        (
            tr("Affichage"),
            vec![
                item(tr("Replier le menu lat\u{e9}ral"), move || {
                    ws.sidebar_collapsed.update(|c| *c = !*c)
                }),
                item(tr("Palette de commandes"), move || {
                    ws.palette_open.set(true)
                }),
                item(tr("Texte compact"), || typography::set(TextSize::Compact)),
                item(tr("Texte standard"), || typography::set(TextSize::Standard)),
                item(tr("Texte grand"), || typography::set(TextSize::Large)),
                item(
                    tr("R\u{e9}initialiser la largeur des panneaux"),
                    move || {
                        ws.sidebar_width.set(SIDEBAR_DEFAULT);
                        ws.context_width.set(CONTEXT_DEFAULT);
                    },
                ),
            ],
        ),
        (tr("Espace de travail"), workspaces),
        (
            tr("Aide"),
            vec![item(tr("Raccourcis clavier"), go(Section::Settings))],
        ),
    ]
}

#[component]
pub fn MenuBar(ws: Workspace, section: RwSignal<Section>) -> impl IntoView {
    let open: RwSignal<Option<usize>> = RwSignal::new(None);
    let all = menus(ws, section);
    let buttons = all
        .into_iter()
        .enumerate()
        .map(|(i, (title, items))| {
            let rows = items
                .into_iter()
                .map(|it| {
                    let (run, off) = (it.run, it.off);
                    view! {
                        <button type="button" role="menuitem" class="menu-item" data-testid="menu-item"
                            disabled=move || off.get()
                            on:click=move |_| { open.set(None); run.run(()); }>{it.label}</button>
                    }
                })
                .collect_view();
            view! {
                <div class="menu">
                    <button type="button" class="menu-title" data-testid=format!("menu-{i}")
                        aria-haspopup="menu" aria-expanded=move || if open.get() == Some(i) { "true" } else { "false" }
                        on:click=move |_| open.update(|o| *o = if *o == Some(i) { None } else { Some(i) })
                        on:mouseenter=move |_| if open.get_untracked().is_some() { open.set(Some(i)) }>{title}</button>
                    <div class="menu-drop" role="menu" class:hidden=move || open.get() != Some(i)>{rows}</div>
                </div>
            }
        })
        .collect_view();
    view! {
        <nav class="menubar" aria-label=tr("Menu de l'application") data-testid="menubar"
            on:keydown=move |ev| if ev.key() == "Escape" { open.set(None) }>
            <div class="menu-backdrop" class:hidden=move || open.get().is_none()
                on:click=move |_| open.set(None)></div>
            {buttons}
        </nav>
    }
}

/// Integration status chips of the header. None is connected today.
#[component]
pub fn IntegrationChips() -> impl IntoView {
    let chip = |name: &'static str| {
        view! {
            <span class="chip concept" data-testid="integration-chip" title=tr("Int\u{e9}gration \u{e0} venir : aucun lien n'existe encore")>
                {name}" \u{b7} "{tr("non configur\u{e9}")}
            </span>
        }
    };
    view! {
        <span class="integrations" data-testid="integrations">
            {chip("Dante")}{chip("QLab")}{chip("Resolume")}{chip(tr("Console audio"))}
        </span>
    }
}
