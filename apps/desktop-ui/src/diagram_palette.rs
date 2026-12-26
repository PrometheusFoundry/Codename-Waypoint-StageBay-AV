//! Equipment palette of the patch diagram: every device model of the library and every imported
//! fixture type, grouped by department, searchable. A row is dragged onto the diagram grid to
//! place the device there; the "Placer" button puts it on the next free grid cell for keyboard
//! use. Same entries as the Gear catalogue (`gear_catalog`): nothing is fetched from outside.

use crate::diagram_ui::DRAG_PREFIX;
use crate::gear_catalog::{Entry, dept_label, entries, grouped, kind_label, DEPARTMENTS};
use crate::i18n::tr;
use cablepath_app_dto::equipment::EquipmentTypeDto;
use leptos::prelude::*;

#[component]
pub fn DiagramPalette(
    equipment: Signal<Vec<EquipmentTypeDto>>,
    /// Entry id: place it on the next free cell of the shown diagram.
    on_place: Callback<String>,
) -> impl IntoView {
    let query = RwSignal::new(String::new());
    let dept = RwSignal::new(String::new());
    view! {
        <aside class="dg-palette" data-testid="diagram-palette" aria-label=tr("Palette d\u{2019}\u{e9}quipement")>
            <input class="field" type="search" placeholder=tr("Chercher un appareil") aria-label=tr("Chercher un appareil")
                data-testid="palette-search" prop:value=move || query.get()
                on:input=move |e| query.set(event_target_value(&e)) />
            <select class="field" aria-label=tr("D\u{e9}partement") data-testid="palette-dept"
                on:change=move |e| dept.set(event_target_value(&e))>
                <option value="">{tr("Tous les d\u{e9}partements")}</option>
                {DEPARTMENTS.iter().map(|d| view! { <option value=*d>{dept_label(d)}</option> }).collect_view()}
            </select>
            {move || {
                let all = entries(&equipment.get());
                let q = query.get();
                let groups = grouped(&all, &q, &dept.get());
                let n: usize = groups.iter().map(|(_, r)| r.len()).sum();
                // A search opens every group that matches; otherwise they start folded.
                let open = !q.trim().is_empty() || !dept.get().is_empty();
                let blocks = groups.into_iter().map(|(d, rows)| {
                    let count = rows.len();
                    let items = rows.into_iter().map(|e| row(e, on_place)).collect_view();
                    view! {
                        <details class="dg-dept" data-testid=format!("palette-dept-{d}") open=open>
                            <summary>{dept_label(d)}<span class="muted small">{format!(" \u{b7} {count}")}</span></summary>
                            <ul class="list-plain">{items}</ul>
                        </details>
                    }
                }).collect_view();
                view! {
                    <p class="muted small" data-testid="palette-count">{n}{tr(" entr\u{e9}e(s)")}</p>
                    <div class="dg-groups">{blocks}</div>
                }
            }}
        </aside>
    }
}

fn row(e: &Entry, on_place: Callback<String>) -> impl IntoView + use<> {
    let label = if e.manufacturer.is_empty() {
        e.name.clone()
    } else {
        format!("{} \u{b7} {}", e.manufacturer, e.name)
    };
    let (drag_id, place_id) = (e.id.clone(), e.id.clone());
    view! {
        <li class="row dg-row" draggable="true" data-testid="palette-row" data-entry=e.id.clone()
            on:dragstart=move |ev| {
                if let Some(dt) = ev.data_transfer() {
                    let _ = dt.set_data("text/plain", &format!("{DRAG_PREFIX}{drag_id}"));
                    dt.set_effect_allowed("copy");
                }
            }>
            <span class="grow">{label}<span class="muted small">{kind_label(e.kind)}</span></span>
            <button type="button" class="btn compact" data-testid="palette-place"
                on:click=move |_| on_place.run(place_id.clone())>{tr("Placer")}</button>
        </li>
    }
}
