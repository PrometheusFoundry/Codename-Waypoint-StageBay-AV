//! Racks page (Documentation): rack planner of AV OFFICE parity (slice D, ADR-0014).
//! The model and every refusal are `cablepath-rack`; this page edits the document and saves
//! it with the project. Placement is by typed rack unit, face and width slot; an overlap is
//! refused and its message shown. Devices come from the equipment list (single source).

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_rack::{Content, Face, MAX_UNITS, Placement, Racks, Severity, rack_list_csv};
use leptos::prelude::*;

thread_local! {
    /// The placement being dragged (id), read by the drop. Kept here because the drag data
    /// of the browser is not needed and is not readable while dragging.
    static DRAGGING: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// The chosen rack survives the page being rebuilt (it is not saved in the project).
    static SELECTED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn parse<T: serde::de::DeserializeOwned + Default>(doc: Option<String>) -> T {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn face_of(v: &str) -> Face {
    match v {
        "rear" => Face::Rear,
        "both" => Face::Both,
        _ => Face::Front,
    }
}

/// Text shown for a placement: the item name, or the accessory text.
fn content_label(c: &Content, gear: &Gear) -> String {
    match c {
        Content::Device(id) => gear
            .item(id)
            .map(|i| i.name.clone())
            .unwrap_or_else(|| format!("{id} ?")),
        Content::Accessory(t) => t.clone(),
    }
}

fn next_placement_id(racks: &Racks) -> String {
    let n = racks
        .racks
        .iter()
        .flat_map(|r| r.placements.iter())
        .filter_map(|p| p.id.strip_prefix('p').and_then(|n| n.parse::<u32>().ok()))
        .max()
        .unwrap_or(0);
    format!("p{}", n + 1)
}

/// Move a placement so its lowest unit is `ru`, dropped on the front or rear column. A
/// full-depth placement keeps both faces; width slot is kept. All or nothing: an overlap or
/// out-of-range drop is refused with the crate's message and nothing changes.
pub fn drop_move(
    racks: &mut Racks,
    rack: &str,
    id: &str,
    ru: u16,
    front_col: bool,
) -> Result<(), String> {
    let p = racks
        .rack(rack)
        .and_then(|r| r.placements.iter().find(|p| p.id == id))
        .cloned()
        .ok_or("Placement introuvable.")?;
    let face = match p.face {
        Face::Both => Face::Both,
        _ if front_col => Face::Front,
        _ => Face::Rear,
    };
    racks.move_to(rack, id, rack, ru, face, p.slot)
}

fn num<T: std::str::FromStr>(s: &str) -> Option<T> {
    s.trim().parse().ok()
}

#[component]
pub fn RacksSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-racks">
                <div class="page-head"><h2>{tr("Baies")}</h2></div>
                <p class="muted" data-testid="racks-no-project">{tr("Ouvrez un projet pour planifier ses baies.")}</p>
            </div>
        }
        .into_any();
    };
    let racks = move || parse::<Racks>(ctl.racks.get());
    let gear = move || parse::<Gear>(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // Apply a change; show its refusal, or save the result. Returns whether it was accepted.
    let apply = move |f: &dyn Fn(&mut Racks, &Gear) -> Result<(), String>| -> bool {
        let (mut r, g) = (racks(), gear());
        match f(&mut r, &g) {
            Ok(()) => {
                err.set(None);
                match serde_json::to_string(&r) {
                    Ok(j) => {
                        ctl.on_set_racks.run(Some(j));
                        true
                    }
                    Err(e) => {
                        err.set(Some(e.to_string()));
                        false
                    }
                }
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let sel = RwSignal::new(SELECTED.with(|s| s.borrow().clone()));
    let pick = move |id: String| {
        SELECTED.with(|s| *s.borrow_mut() = id.clone());
        sel.set(id);
    };
    // The shown rack: the chosen one, else the first.
    let current = move || {
        let r = racks();
        let want = sel.get_untracked();
        r.rack(&want)
            .or_else(|| r.racks.first())
            .map(|r| r.id.clone())
            .unwrap_or_default()
    };
    let nr_id = RwSignal::new(String::new());
    let nr_name = RwSignal::new(String::new());
    let nr_units = RwSignal::new("42".to_string());
    let rs_units = RwSignal::new(String::new());
    let pl_device = RwSignal::new(String::new());
    let pl_text = RwSignal::new(String::new());
    let pl_face = RwSignal::new("front".to_string());
    let pl_ru = RwSignal::new("1".to_string());
    let pl_height = RwSignal::new("1".to_string());
    let pl_parts = RwSignal::new("1".to_string());
    let pl_slot = RwSignal::new("1".to_string());
    let mv_id = RwSignal::new(String::new());
    let mv_rack = RwSignal::new(String::new());
    let mv_ru = RwSignal::new("1".to_string());
    let mv_face = RwSignal::new("front".to_string());
    let mv_slot = RwSignal::new("1".to_string());

    let add_rack = move |_| {
        let (id, name) = (nr_id.get_untracked(), nr_name.get_untracked());
        let units = num::<u16>(&nr_units.get_untracked()).unwrap_or(0);
        if apply(&|r, _| r.add_rack(&id, &name, units)) {
            pick(id.trim().to_string());
            nr_id.set(String::new());
            nr_name.set(String::new());
        }
    };
    let resize = move |_| {
        let id = current();
        let units = num::<u16>(&rs_units.get_untracked()).unwrap_or(0);
        apply(&|r, _| r.resize(&id, units));
    };
    let place = move |_| {
        let rack = current();
        let device = pl_device.get_untracked();
        let text = pl_text.get_untracked();
        let content = if device.is_empty() {
            Content::Accessory(text.trim().to_string())
        } else {
            Content::Device(device)
        };
        let (Some(ru), Some(height), Some(parts), Some(slot)) = (
            num::<u16>(&pl_ru.get_untracked()),
            num::<u16>(&pl_height.get_untracked()),
            num::<u8>(&pl_parts.get_untracked()),
            num::<u8>(&pl_slot.get_untracked()),
        ) else {
            err.set(Some(
                tr("Entrez des nombres pour U, hauteur et largeur.").into(),
            ));
            return;
        };
        let face = face_of(&pl_face.get_untracked());
        apply(&|r, g| {
            let p = Placement {
                id: next_placement_id(r),
                content: content.clone(),
                face,
                ru,
                height,
                parts,
                slot: slot.saturating_sub(1),
            };
            r.place(&rack, p, g)
        });
    };
    let move_it = move |_| {
        let from = current();
        let id = mv_id.get_untracked();
        let to = Some(mv_rack.get_untracked())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| from.clone());
        let (Some(ru), Some(slot)) = (
            num::<u16>(&mv_ru.get_untracked()),
            num::<u8>(&mv_slot.get_untracked()),
        ) else {
            err.set(Some(tr("Entrez des nombres pour U et largeur.").into()));
            return;
        };
        let face = face_of(&mv_face.get_untracked());
        apply(&|r, _| r.move_to(&from, &id, &to, ru, face, slot.saturating_sub(1)));
    };

    let left = move || {
        let r = racks();
        let rows = r
            .racks
            .iter()
            .map(|k| {
                let (id, id2) = (k.id.clone(), k.id.clone());
                view! {
                    <li><button type="button" class="btn grow" data-testid=format!("rack-item-{id}")
                        aria-current=move || (current() == id2).then_some("true")
                        on:click=move |_| pick(id.clone())>{format!("{} \u{b7} {} U", k.name, k.units)}</button></li>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Baies")}</h2></div>
            <ul class="cw-list" data-testid="rack-list">{rows}</ul>
            <div class="concept-rows">
                <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="rack-nr-id"
                    prop:value=move || nr_id.get() on:input=move |e| nr_id.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="rack-nr-name"
                    prop:value=move || nr_name.get() on:input=move |e| nr_name.set(event_target_value(&e)) />
                <input class="field" inputmode="numeric" aria-label=tr("Hauteur (U)") data-testid="rack-nr-units"
                    prop:value=move || nr_units.get() on:input=move |e| nr_units.set(event_target_value(&e)) />
                <div class="concept-row">
                    <button type="button" class="btn" data-testid="rack-add" on:click=add_rack>{tr("Ajouter la baie")}</button>
                    <button type="button" class="btn" data-testid="rack-del"
                        on:click=move |_| { let id = current(); apply(&|r, _| { r.remove_rack(&id); Ok(()) }); pick(String::new()); }>{tr("Supprimer")}</button>
                </div>
                <div class="concept-row">
                    <input class="field" inputmode="numeric" aria-label=tr("Nouvelle hauteur (U)") data-testid="rack-rs-units"
                        prop:value=move || rs_units.get() on:input=move |e| rs_units.set(event_target_value(&e)) />
                    <button type="button" class="btn" data-testid="rack-resize" on:click=resize>{tr("Changer la hauteur")}</button>
                </div>
                <p class="muted small">{format!("{} {}", tr("Hauteur maximale"), MAX_UNITS)}</p>
            </div>
        }
    };

    let centre = move || {
        let (r, g) = (racks(), gear());
        let Some(k) = r.rack(&current()).cloned() else {
            return view! { <p class="muted" data-testid="rack-empty">{tr("Aucune baie. Ajoutez-en une \u{e0} gauche.")}</p> }.into_any();
        };
        // One row per rack unit, top first. A placement shows on each unit it covers.
        let cell = |ru: u16, front: bool| {
            let rack_id = k.id.clone();
            let items = k
                .placements
                .iter()
                .filter(|p| p.ru <= ru && ru <= p.top())
                .filter(|p| match p.face {
                    Face::Both => true,
                    Face::Front => front,
                    Face::Rear => !front,
                })
                .map(|p| {
                    let w = if p.parts > 1 {
                        format!(" ({}/{})", p.slot + 1, p.parts)
                    } else {
                        String::new()
                    };
                    let (pid, pid2) = (p.id.clone(), p.id.clone());
                    view! {
                        <span draggable="true" data-testid=format!("rack-drag-{pid}")
                            on:dragstart=move |_| DRAGGING.with(|d| *d.borrow_mut() = pid.clone())
                            on:click=move |_| mv_id.set(pid2.clone())>
                            {format!("{}{w} ", content_label(&p.content, &g))}</span>
                    }
                })
                .collect_view();
            view! {
                <td data-testid=format!("rack-drop-{ru}-{}", if front { "front" } else { "rear" })
                    on:dragover=move |e| e.prevent_default()
                    on:drop=move |e| {
                        e.prevent_default();
                        let id = DRAGGING.with(|d| std::mem::take(&mut *d.borrow_mut()));
                        if !id.is_empty() {
                            let rack = rack_id.clone();
                            apply(&|r, _| drop_move(r, &rack, &id, ru, front));
                        }
                    }>{items}</td>
            }
        };
        let units = (1..=k.units)
            .rev()
            .map(|ru| view! { <tr><td class="mono">{format!("U{ru}")}</td>{cell(ru, true)}{cell(ru, false)}</tr> })
            .collect_view();
        let used = k.used_units();
        let list = k
            .placements
            .iter()
            .map(|p| {
                let (rid, pid) = (k.id.clone(), p.id.clone());
                let pid2 = p.id.clone();
                view! {
                    <tr><td class="mono">{p.id.clone()}</td><td>{content_label(&p.content, &g)}</td>
                        <td class="mono">{format!("U{}\u{2013}U{}", p.ru, p.top())}</td>
                        <td><button type="button" class="btn" on:click=move |_| { mv_id.set(pid2.clone()); }>{tr("D\u{e9}placer")}</button>
                            <button type="button" class="btn" aria-label=tr("Retirer")
                                on:click=move |_| { let (r2, p2) = (rid.clone(), pid.clone()); apply(&|r, _| { r.remove_placement(&r2, &p2); Ok(()) }); }>{"\u{d7}"}</button></td></tr>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{format!("{} \u{b7} {} U", k.name, k.units)}</h2></div>
            <table class="grid" data-testid="rack-elevation">
                <thead><tr><th>{tr("U")}</th><th>{tr("Avant")}</th><th>{tr("Arri\u{e8}re")}</th></tr></thead>
                <tbody>{units}</tbody>
            </table>
            <p class="muted small" data-testid="rack-used">{format!("{} / {} U {}", used, k.units, tr("occup\u{e9}s"))}</p>
            <div class="pane-head"><h2>{tr("Placements")}</h2></div>
            <table class="grid" data-testid="rack-placements"><tbody>{list}</tbody></table>
        }
        .into_any()
    };

    let right = move || {
        let (r, g) = (racks(), gear());
        let unplaced = r
            .unplaced(&g)
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        let device_opts = unplaced
            .iter()
            .filter_map(|id| g.item(id))
            .map(|i| view! { <option value=i.id.clone()>{i.name.clone()}</option> })
            .collect_view();
        let rack_opts = r
            .racks
            .iter()
            .map(|k| view! { <option value=k.id.clone()>{k.name.clone()}</option> })
            .collect_view();
        let findings = r
            .check(&g)
            .into_iter()
            .map(|f| {
                let sev = match f.severity {
                    Severity::Error => tr("Erreur"),
                    Severity::Warning => tr("Avertissement"),
                };
                view! { <li>{format!("{sev} \u{b7} {} \u{b7} {}", f.rack, f.message)}</li> }
            })
            .collect_view();
        let csv = rack_list_csv(&r, &g);
        let face_select = |sig: RwSignal<String>, testid: &'static str| {
            view! {
                <select class="field" aria-label=tr("Face") data-testid=testid on:change=move |e| sig.set(event_target_value(&e))>
                    <option value="front">{tr("Avant")}</option>
                    <option value="rear">{tr("Arri\u{e8}re")}</option>
                    <option value="both">{tr("Pleine profondeur")}</option>
                </select>
            }
        };
        view! {
            <div class="pane-head"><h2>{tr("Placer")}</h2></div>
            <div class="concept-rows" data-testid="rack-place-form">
                <select class="field" aria-label=tr("Appareil") data-testid="rack-pl-device" on:change=move |e| pl_device.set(event_target_value(&e))>
                    <option value="">{tr("Accessoire (texte libre)")}</option>{device_opts}</select>
                <input class="field" placeholder=tr("Accessoire : panneau vide, tablette\u{2026}") aria-label=tr("Accessoire") data-testid="rack-pl-text"
                    prop:value=move || pl_text.get() on:input=move |e| pl_text.set(event_target_value(&e)) />
                {face_select(pl_face, "rack-pl-face")}
                <div class="concept-row">
                    <input class="field" inputmode="numeric" aria-label=tr("U de d\u{e9}part") data-testid="rack-pl-ru"
                        prop:value=move || pl_ru.get() on:input=move |e| pl_ru.set(event_target_value(&e)) />
                    <input class="field" inputmode="numeric" aria-label=tr("Hauteur (U)") data-testid="rack-pl-height"
                        prop:value=move || pl_height.get() on:input=move |e| pl_height.set(event_target_value(&e)) />
                </div>
                <div class="concept-row">
                    <input class="field" inputmode="numeric" aria-label=tr("Divisions de largeur") data-testid="rack-pl-parts"
                        prop:value=move || pl_parts.get() on:input=move |e| pl_parts.set(event_target_value(&e)) />
                    <input class="field" inputmode="numeric" aria-label=tr("Case") data-testid="rack-pl-slot"
                        prop:value=move || pl_slot.get() on:input=move |e| pl_slot.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="rack-place" on:click=place>{tr("Placer")}</button>
            </div>
            <div class="pane-head"><h2>{tr("D\u{e9}placer")}</h2></div>
            <div class="concept-rows" data-testid="rack-move-form">
                <input class="field" placeholder=tr("Placement (p1\u{2026})") aria-label=tr("Placement") data-testid="rack-mv-id"
                    prop:value=move || mv_id.get() on:input=move |e| mv_id.set(event_target_value(&e)) />
                <select class="field" aria-label=tr("Baie de destination") data-testid="rack-mv-rack" on:change=move |e| mv_rack.set(event_target_value(&e))>
                    <option value="">{tr("Cette baie")}</option>{rack_opts}</select>
                {face_select(mv_face, "rack-mv-face")}
                <div class="concept-row">
                    <input class="field" inputmode="numeric" aria-label=tr("U de d\u{e9}part") data-testid="rack-mv-ru"
                        prop:value=move || mv_ru.get() on:input=move |e| mv_ru.set(event_target_value(&e)) />
                    <input class="field" inputmode="numeric" aria-label=tr("Case") data-testid="rack-mv-slot"
                        prop:value=move || mv_slot.get() on:input=move |e| mv_slot.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="rack-move" on:click=move_it>{tr("D\u{e9}placer")}</button>
            </div>
            <div class="pane-head"><h2>{tr("Constats")}</h2></div>
            <ul class="cw-list" data-testid="rack-findings">{findings}</ul>
            <p class="muted small" data-testid="rack-unplaced">{format!("{} {}", unplaced.len(), tr("appareils non plac\u{e9}s"))}</p>
            <textarea class="field mono" readonly rows="6" data-testid="rack-csv" aria-label="CSV">{csv}</textarea>
        }
    };

    view! {
        <div class="concept-ws rack-ws" data-testid="section-racks">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane">{centre}
                {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="rack-error">{e}</p> })}
                {move || ctl.racks_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <div class="cw-pane cw-right">{right}</div>
        </div>
    }
    .into_any()
}
