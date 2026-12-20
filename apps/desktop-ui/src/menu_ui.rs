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
    let buttons_len = all.len();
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
    let layouts_index = buttons_len;
    view! {
        <nav class="menubar" aria-label=tr("Menu de l'application") data-testid="menubar"
            on:keydown=move |ev| if ev.key() == "Escape" { open.set(None) }>
            <div class="menu-backdrop" class:hidden=move || open.get().is_none()
                on:click=move |_| open.set(None)></div>
            {buttons}
            <LayoutsMenu ws=ws section=section open=open index=layouts_index />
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

fn name_error_text(e: crate::layout_prefs::NameError) -> &'static str {
    use crate::layout_prefs::NameError;
    match e {
        NameError::Empty => tr("Donnez un nom \u{e0} la disposition."),
        NameError::TooLong => tr("Nom trop long (24 caract\u{e8}res au plus)."),
        NameError::BadChar => {
            tr("Le nom ne peut pas contenir le signe | ni de caract\u{e8}re de commande.")
        }
        NameError::Full => {
            tr("Huit dispositions au plus par espace de travail : supprimez-en une.")
        }
    }
}

/// "Dispositions" menu: named pane layouts of the current workspace. Save the
/// current pane widths, dock height and sidebar fold under a name, apply one
/// with a click, delete one. Display geometry only.
#[component]
fn LayoutsMenu(
    ws: Workspace,
    section: RwSignal<Section>,
    open: RwSignal<Option<usize>>,
    index: usize,
) -> impl IntoView {
    use crate::layout_prefs::{apply, capture, remove, upsert};
    let name = RwSignal::new(String::new());
    let error: RwSignal<Option<&'static str>> = RwSignal::new(None);
    let space = move || Space::of(section.get());
    let save = move || {
        let Some(sp) = Space::of(section.get_untracked()) else {
            return;
        };
        let wanted = name.get_untracked();
        let new = capture(&ws, sp, &wanted);
        let mut result = Ok(());
        ws.layouts.update(|l| result = upsert(l, new));
        match result {
            Ok(()) => {
                name.set(String::new());
                error.set(None);
            }
            Err(e) => error.set(Some(name_error_text(e))),
        }
    };
    let rows = move || {
        let sp = space()?;
        let mine: Vec<_> = ws
            .layouts
            .get()
            .into_iter()
            .filter(|l| l.space == sp)
            .collect();
        if mine.is_empty() {
            return None;
        }
        Some(
            mine.into_iter()
            .map(|l| {
                let for_apply = l.clone();
                let del_name = l.name.clone();
                view! {
                    <div class="menu-row">
                        <button type="button" role="menuitem" class="menu-item" data-testid="layout-apply"
                            on:click=move |_| { open.set(None); apply(&ws, &for_apply); }>{l.name.clone()}</button>
                        <button type="button" class="menu-del" data-testid="layout-delete"
                            aria-label=tr("Supprimer la disposition") title=tr("Supprimer la disposition")
                            on:click=move |_| { ws.layouts.update(|v| { remove(v, sp, &del_name); }); }>"\u{d7}"</button>
                    </div>
                }
            })
            .collect_view(),
        )
    };
    view! {
        <div class="menu">
            <button type="button" class="menu-title" data-testid="menu-layouts"
                aria-haspopup="menu" aria-expanded=move || if open.get() == Some(index) { "true" } else { "false" }
                on:click=move |_| open.update(|o| *o = if *o == Some(index) { None } else { Some(index) })
                on:mouseenter=move |_| if open.get_untracked().is_some() { open.set(Some(index)) }>{tr("Dispositions")}</button>
            <div class="menu-drop" role="menu" data-testid="layouts-drop" class:hidden=move || open.get() != Some(index)>
                {move || if space().is_none() {
                    view! { <p class="menu-note" data-testid="layouts-none">{tr("Choisissez un espace de travail pour enregistrer une disposition.")}</p> }.into_any()
                } else {
                    view! {
                        <div>
                            {move || {
                                match rows() {
                                    None => view! { <p class="menu-note" data-testid="layouts-empty">{tr("Aucune disposition enregistr\u{e9}e pour cet espace.")}</p> }.into_any(),
                                    Some(r) => r.into_any(),
                                }
                            }}
                            <div class="menu-row menu-save">
                                <input type="text" class="menu-name" data-testid="layout-name" maxlength="24"
                                    placeholder=tr("Nom de la disposition")
                                    prop:value=move || name.get()
                                    on:input=move |ev| name.set(event_target_value(&ev))
                                    on:keydown=move |ev| if ev.key() == "Enter" { save() } />
                                <button type="button" class="menu-item" data-testid="layout-save"
                                    on:click=move |_| save()>{tr("Enregistrer")}</button>
                            </div>
                            {move || error.get().map(|e| view! { <p class="menu-note err" data-testid="layout-error">{e}</p> })}
                        </div>
                    }.into_any()
                }}
            </div>
        </div>
    }
}
