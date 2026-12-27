//! The project's drawings as tabs over the viewer (ADR-0011): open another
//! one, add one, remove an empty one. The core owns the list; a cable stays on
//! its drawing and keeps its length while that drawing is closed.

use crate::i18n::tr;
use crate::icons;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::DrawingDto;
use leptos::prelude::*;

/// Tab strip of the viewer. Nothing without a drawing: the empty viewer has
/// its own button.
#[component]
pub fn DrawingTabs(ctl: ProjectCtl) -> impl IntoView {
    let confirming: RwSignal<Option<String>> = RwSignal::new(None);
    move || {
        let list = ctl.drawings.get();
        if list.is_empty() {
            return None;
        }
        let tabs = list
            .into_iter()
            .map(|d| tab(ctl, confirming, d))
            .collect_view();
        Some(view! {
            <div class="dtabs" data-testid="drawing-tabs">
                <div class="dtabs-list" role="group" aria-label=tr("Plans du projet")>{tabs}</div>
                <button type="button" class="dtab-add" data-testid="drawing-add" disabled=move || ctl.busy.get()
                    title=tr("Ajouter un plan DWG ou DXF au projet") aria-label=tr("Ajouter un plan DWG ou DXF au projet")
                    on:click=move |_| ctl.on_add_drawing.run(())>{icons::plus()}</button>
            </div>
        })
    }
}

fn tab(ctl: ProjectCtl, confirming: RwSignal<Option<String>>, d: DrawingDto) -> impl IntoView {
    let id = d.source_id.clone();
    let (id_open, id_ask, id_is, id_yes) = (id.clone(), id.clone(), id.clone(), id.clone());
    let active = d.active;
    let owns = d.route_count + d.run_count > 0;
    let title = format!("{} : {} {}", d.name, d.route_count, tr("c\u{e2}ble(s)"));
    let remove = format!("{} {}", tr("Retirer le plan"), d.name);
    let remove_title = if owns {
        tr("Ce plan porte des c\u{e2}bles ou des parcours communs : ouvrez-le et retirez-les d'abord")
            .to_string()
    } else {
        remove.clone()
    };
    let asking = move || confirming.with(|c| c.as_deref() == Some(id_is.as_str()));
    view! {
        <div class="dtab" class:on=active data-testid="drawing-tab" data-drawing=id>
            <button type="button" class="dtab-name" aria-pressed=active.to_string() title=title
                disabled=move || !active && ctl.busy.get()
                on:click=move |_| if !active { ctl.on_activate_drawing.run(id_open.clone()) }>
                {d.name.clone()}
            </button>
            {(!active).then(|| view! {
                {move || if asking() {
                    let yes = id_yes.clone();
                    view! {
                        <span class="dtab-ask">
                            <button type="button" class="btn danger" data-testid="drawing-remove-yes" disabled=move || ctl.busy.get()
                                on:click=move |_| { confirming.set(None); ctl.on_remove_drawing.run(yes.clone()) }>{tr("Retirer")}</button>
                            <button type="button" class="btn" data-testid="drawing-remove-no"
                                on:click=move |_| confirming.set(None)>{tr("Annuler")}</button>
                        </span>
                    }.into_any()
                } else {
                    let ask = id_ask.clone();
                    view! {
                        <button type="button" class="dtab-x" data-testid="drawing-remove" aria-label=remove.clone() title=remove_title.clone()
                            disabled=move || owns || ctl.busy.get()
                            on:click=move |_| confirming.set(Some(ask.clone()))>{icons::close()}</button>
                    }.into_any()
                }}
            })}
        </div>
    }
}

/// The drawing a "next" (+1) or "previous" (-1) key switches to, wrapping
/// round the list. `None` with fewer than two drawings, or when the open
/// drawing is not in the list.
pub fn neighbour(list: &[DrawingDto], step: isize) -> Option<String> {
    if list.len() < 2 {
        return None;
    }
    let at = list.iter().position(|d| d.active)? as isize;
    let n = list.len() as isize;
    let to = (at + step).rem_euclid(n) as usize;
    Some(list[to].source_id.clone())
}
