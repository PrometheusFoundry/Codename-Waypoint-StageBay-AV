//! Racks page (Documentation): rack planner of AV OFFICE parity (slice D, ADR-0014).
//! The model and every refusal are `cablepath-rack`; this page edits the document and saves
//! it with the project. The rack is drawn front and rear; a placement is dragged, moved with the
//! arrow keys or typed in the panel, and an overlap is refused with its message. Devices come from
//! the equipment list (single source).

use crate::i18n::tr;
use crate::keep_focus::restore;
use crate::project_ui::ProjectCtl;
use cablepath_gear::{End, Gear};
use cablepath_library::gear_link;
use cablepath_rack::{Content, Face, MAX_PARTS, MAX_UNITS, Placement, Racks, Severity};
use leptos::prelude::*;

thread_local! {
    /// The placement being dragged (id), or `+device` for one that is not placed yet, read by the drop. Kept here because the drag data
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

/// First free id for a new rack. Nobody has to invent one: racks are told apart by name.
fn next_rack_id(racks: &Racks) -> String {
    (1..)
        .map(|n| format!("r{n}"))
        .find(|id| racks.rack(id).is_none())
        .unwrap_or_default()
}

fn face_code(f: Face) -> &'static str {
    match f {
        Face::Front => "front",
        Face::Rear => "rear",
        Face::Both => "both",
    }
}

/// "U3" or "U3–U4".
fn span_text(p: &Placement) -> String {
    if p.height > 1 {
        format!("U{}\u{2013}U{}", p.ru, p.top())
    } else {
        format!("U{}", p.ru)
    }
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
                <crate::components::NeedProject testid="racks-no-project" text=tr("Ouvrez un projet pour planifier ses baies.") />
            </div>
        }
        .into_any();
    };
    let racks = move || parse::<Racks>(ctl.racks.get());
    let gear = move || parse::<Gear>(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // Apply a change; show its refusal, or save the result. Returns whether it was accepted.
    let apply = move |f: &dyn Fn(&mut Racks, &Gear) -> Result<(), String>| -> bool {
        let (mut r, g) = (
            parse::<Racks>(ctl.racks.get_untracked()),
            parse::<Gear>(ctl.gear.get_untracked()),
        );
        let done =
            f(&mut r, &g).and_then(|()| serde_json::to_string(&r).map_err(|e| e.to_string()));
        match done {
            Ok(j) => {
                err.set(None);
                ctl.on_set_racks.run(Some(j));
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let sel = RwSignal::new(SELECTED.with(|s| s.borrow().clone()));
    // The placement shown in the panel; empty shows the form for a new one.
    let picked = RwSignal::new(String::new());
    let pick = move |id: String| {
        SELECTED.with(|s| *s.borrow_mut() = id.clone());
        picked.set(String::new());
        err.set(None);
        sel.set(id);
    };
    // The shown rack: the chosen one, else the first.
    let current = move || {
        let (r, want) = (racks(), sel.get());
        r.rack(&want)
            .or_else(|| r.racks.first())
            .map(|r| r.id.clone())
            .unwrap_or_default()
    };
    let here = move || untrack(current);
    let nr_name = RwSignal::new(String::new());
    let nr_units = RwSignal::new("42".to_string());
    let pl_device = RwSignal::new(String::new());
    let pl_text = RwSignal::new(String::new());
    let pl_face = RwSignal::new("front".to_string());
    let pl_ru = RwSignal::new("1".to_string());
    let pl_height = RwSignal::new("1".to_string());
    let pl_parts = RwSignal::new("1".to_string());
    let pl_slot = RwSignal::new("1".to_string());

    let add_rack = move |_| {
        let name = nr_name.get_untracked();
        let units = num::<u16>(&nr_units.get_untracked()).unwrap_or(0);
        let id = next_rack_id(&parse::<Racks>(ctl.racks.get_untracked()));
        if apply(&|r, _| r.add_rack(&id, &name, units)) {
            pick(id.clone());
            nr_name.set(String::new());
        }
    };
    // Places what the form holds at `ru`, then moves the form to the next free unit above.
    // Choosing a device fills the height from the library catalogue when it gives one; the
    // field stays editable and nothing is filled for a device without a library model.
    let choose_device = move |id: String| {
        let h = gear()
            .item(&id)
            .and_then(|i| i.library.as_ref())
            .and_then(|l| gear_link::rack_units_of(&l.model));
        if let Some(h) = h {
            pl_height.set(h.to_string());
        }
        if let Some(l) = gear().item(&id).and_then(|i| i.library.as_ref()) {
            pl_parts.set(gear_link::rack_parts_of(&l.model).to_string());
            pl_slot.set("1".into());
        }
        pl_device.set(id);
    };
    let place = move |device: String, ru: Option<u16>, face: Face| {
        let rack = here();
        let text = pl_text.get_untracked();
        let content = if device.is_empty() {
            Content::Accessory(text.trim().to_string())
        } else {
            Content::Device(device)
        };
        let (Some(ru), Some(height), Some(parts), Some(slot)) = (
            ru,
            num::<u16>(&pl_height.get_untracked()),
            num::<u8>(&pl_parts.get_untracked()),
            num::<u8>(&pl_slot.get_untracked()),
        ) else {
            err.set(Some(
                tr("Entrez des nombres pour U, hauteur et largeur.").into(),
            ));
            return;
        };
        if matches!(&content, Content::Accessory(t) if t.is_empty()) {
            err.set(Some(
                tr("Choisissez un appareil ou nommez l\u{2019}accessoire.").into(),
            ));
            return;
        }
        if apply(&|r, g| {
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
        }) {
            pl_device.set(String::new());
            pl_text.set(String::new());
            if parts == 1 {
                pl_ru.set(ru.saturating_add(height).to_string());
            }
        }
    };
    // The rear panel patches the equipment list itself, so it shows on the Gear page too.
    let apply_gear = move |f: &dyn Fn(&mut Gear) -> Result<(), String>| {
        let mut g = parse::<Gear>(ctl.gear.get_untracked());
        let before = g.clone();
        let done = f(&mut g)
            .and_then(|()| Gear::check_locks(&before, &g))
            .and_then(|()| serde_json::to_string(&g).map_err(|e| e.to_string()));
        match done {
            Ok(j) => {
                err.set(None);
                ctl.on_set_gear.run(Some(j));
            }
            Err(e) => err.set(Some(e)),
        }
    };
    // The port whose possible connections are listed, as (device, port).
    let rear_open = RwSignal::new((String::new(), String::new()));
    let rear_to = RwSignal::new(String::new());
    let rear_panel = move |g: &Gear, device: &str| {
        let name_of = |e: &End| {
            let item = g.item(&e.item);
            let port = item
                .and_then(|i| i.port(&e.port))
                .map(|(_, p)| p.label.clone());
            format!(
                "{} \u{b7} {}",
                item.map_or(e.item.clone(), |i| i.name.clone()),
                port.unwrap_or_else(|| e.port.clone())
            )
        };
        let rows = gear_link::rear_ports(g, device)
            .into_iter()
            .map(|p| {
                let here = End {
                    item: device.to_string(),
                    port: p.port.clone(),
                };
                let key = (here.item.clone(), here.port.clone());
                let links = p
                    .links
                    .iter()
                    .map(|l| {
                        let n = l.patch;
                        let mut text = format!("\u{2192} {}", name_of(&l.other));
                        if !l.adapter.is_empty() {
                            text.push_str(&format!(" ({} : {})", tr("adaptateur"), l.adapter));
                        }
                        view! {
                            <div class="side-actions"><span class="grow">{text}</span>
                                <button type="button" class="btn" data-testid=format!("rear-unpatch-{}", p.port)
                                    on:click=move |_| apply_gear(&|g| { g.remove_patch(n); Ok(()) })>{tr("D\u{e9}brancher")}</button></div>
                        }
                    })
                    .collect_view();
                let targets = gear_link::patch_targets(g, &here);
                let open = {
                    let key = key.clone();
                    move || rear_open.with(|o| *o == key)
                };
                let chooser = (!targets.is_empty()).then(|| {
                    let opts = targets
                        .iter()
                        .enumerate()
                        .map(|(n, t)| {
                            let mut text = name_of(&t.other);
                            if let Some(a) = &t.adapter {
                                text.push_str(&format!(" ({} : {a})", tr("adaptateur")));
                            }
                            view! { <option value=n.to_string()>{text}</option> }
                        })
                        .collect_view();
                    let targets = StoredValue::new(targets);
                    let port = p.port.clone();
                    view! {
                        <div class="side-actions">
                            <select class="field grow" data-testid=format!("rear-to-{port}")
                                on:focus={ let key = key.clone(); move |_| if !rear_open.with_untracked(|o| *o == key) {
                                    rear_open.set(key.clone());
                                    rear_to.set(String::new());
                                } }
                                on:change=move |e| rear_to.set(event_target_value(&e))>
                                <option value="" selected=true>{tr("Brancher vers\u{2026}")}</option>{opts}</select>
                            <button type="button" class="btn" data-testid=format!("rear-patch-{port}")
                                disabled={ let open = open.clone(); move || !open() || rear_to.with(String::is_empty) }
                                on:click=move |_| {
                                    let chosen = num::<usize>(&rear_to.get_untracked())
                                        .and_then(|n| targets.with_value(|t| t.get(n).cloned()));
                                    if let Some(t) = chosen {
                                        rear_to.set(String::new());
                                        apply_gear(&|g| gear_link::patch(g, t.from.clone(), t.to.clone(), "").map(|_| ()));
                                    }
                                }>{tr("Brancher")}</button>
                        </div>
                    }
                });
                view! {
                    <li><div class="side-form">
                        <span class="wide">{format!("{} \u{b7} {} \u{b7} {}", p.label, p.signal, p.connector)}</span>
                    </div>{links}{chooser}</li>
                }
            })
            .collect::<Vec<_>>();
        let none = rows.is_empty();
        view! {
            <section data-testid="rack-rear">
                <h3>{tr("Panneau arri\u{e8}re")}</h3>
                {none.then(|| view! { <p class="muted">{tr("Aucun port. Ajoutez-en dans \u{c9}quipement.")}</p> })}
                <ul class="gear-list">{rows}</ul>
            </section>
        }
    };
    let move_by = move |id: &str, up: bool| {
        let rack = here();
        apply(&|r, _| {
            let p = r
                .rack(&rack)
                .and_then(|k| k.placements.iter().find(|p| p.id == id))
                .cloned()
                .ok_or("Placement introuvable.")?;
            let ru = if up { p.ru + 1 } else { p.ru.saturating_sub(1) };
            r.move_to(&rack, id, &rack, ru, p.face, p.slot)
        });
    };
    let remove = move |id: &str| {
        let rack = here();
        apply(&|r, _| {
            r.remove_placement(&rack, id);
            Ok(())
        });
        picked.set(String::new());
    };

    let left = move || {
        crate::keep_focus::keep_focus();
        let r = racks();
        let none = r.racks.is_empty();
        let rows = r
            .racks
            .iter()
            .map(|k| {
                let under =
                    k.on.as_deref()
                        .and_then(|u| r.rack(u))
                        .map(|u| format!("{} {}", tr("sur"), u.name));
                let (id, id2) = (k.id.clone(), k.id.clone());
                view! {
                    <li><button type="button" class="nav-row" data-testid=format!("rack-item-{id}")
                        aria-current=move || (current() == id2).then_some("true")
                        on:click=move |_| pick(id.clone())>
                        <span>{k.name.clone()}</span>
                        {under.map(|t| view! { <span class="muted">{t}</span> })}
                        <span class="muted">{format!("{} / {} U", k.used_units(), k.units)}</span>
                    </button></li>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Baies")}</h2></div>
            <ul class="gear-items" data-testid="rack-list">{rows}</ul>
            {none.then(|| view! { <p class="muted" data-testid="rack-empty">{tr("Aucune baie. Nommez la premi\u{e8}re ci-dessous.")}</p> })}
            <div class="pane-head"><h2>{tr("Ajouter une baie")}</h2></div>
            <div class="side-form" data-testid="rack-form">
                <label class="wide">{tr("Nom")}<input class="field" data-testid="rack-nr-name"
                    prop:value=move || nr_name.get() on:input=move |e| nr_name.set(event_target_value(&e)) /></label>
                <label>{tr("Hauteur (U)")}<input class="field" inputmode="numeric" data-testid="rack-nr-units" title=format!("{} {MAX_UNITS}", tr("Hauteur maximale"))
                    prop:value=move || nr_units.get() on:input=move |e| nr_units.set(event_target_value(&e)) /></label>
                <button type="button" class="btn wide" data-testid="rack-add"
                    disabled=move || nr_name.with(|n| n.trim().is_empty())
                    on:click=add_rack>{tr("Ajouter la baie")}</button>
            </div>
        }
    };

    // The frame is drawn once per rack; its placements are keyed, so a block keeps the keyboard
    // while it moves and never stands in for another one.
    let shape = Memo::new(move |_| {
        let (r, id) = (racks(), current());
        r.rack(&id).map(|k| (k.id.clone(), k.units))
    });
    let shown = move || {
        let id = current();
        racks().rack(&id).cloned()
    };
    let head = move || {
        let k = shown()?;
        let empty = racks().racks.iter().all(|k| k.placements.is_empty());
        Some(view! {
            <div class="pane-head"><h2>{k.name.clone()}</h2>
                <span class="muted grow" data-testid="rack-used">{format!("{} / {} U {}", k.used_units(), k.units, tr("occup\u{e9}s"))}</span>
                <crate::components::ExportCsv ctl=ctl kind="racks" disabled=empty testid="rack-export" />
            </div>
        })
    };
    let elevation = move || {
        let Some((rack_id, units)) = shape.get() else {
            return view! {
                <div class="empty"><p>{tr("Une baie se dessine ici, avant et arri\u{e8}re, avec les appareils du projet.")}</p></div>
            }
            .into_any();
        };
        // Rows count from the top, rack units from the bottom.
        let row = move |top: u16| units.saturating_sub(top) + 1;
        let face_view = |front: bool| {
            let cells = (1..=units)
                .rev()
                .map(|ru| {
                    let rack_id = rack_id.clone();
                    let target = move || {
                        picked.with(String::is_empty)
                            && match pl_face.get().as_str() {
                                "rear" => !front,
                                "both" => true,
                                _ => front,
                            }
                            && match (num::<u16>(&pl_ru.get()), num::<u16>(&pl_height.get())) {
                                (Some(a), Some(h)) => ru >= a && ru < a.saturating_add(h),
                                _ => false,
                            }
                    };
                    view! {
                        <div class="ru" class:target=target style:grid-row=row(ru).to_string()
                            data-testid=format!("rack-drop-{ru}-{}", if front { "front" } else { "rear" })
                            on:click=move |_| {
                                picked.set(String::new());
                                pl_ru.set(ru.to_string());
                                if pl_face.get_untracked() != "both" {
                                    pl_face.set(if front { "front" } else { "rear" }.into());
                                }
                            }
                            on:dragover=move |e| e.prevent_default()
                            on:drop=move |e| {
                                e.prevent_default();
                                let id = DRAGGING.with(|d| std::mem::take(&mut *d.borrow_mut()));
                                if let Some(device) = id.strip_prefix('+') {
                                    let face = match pl_face.get_untracked().as_str() {
                                        "both" => Face::Both,
                                        _ if front => Face::Front,
                                        _ => Face::Rear,
                                    };
                                    place(device.to_string(), Some(ru), face);
                                } else if !id.is_empty() {
                                    let rack = rack_id.clone();
                                    apply(&|r, _| drop_move(r, &rack, &id, ru, front));
                                }
                            }></div>
                    }
                })
                .collect_view();
            let blocks = move || {
                crate::keep_focus::keep_focus();
                let g = gear();
                shown()
                    .map(|k| k.placements)
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|p| match p.face {
                        Face::Both => true,
                        Face::Front => front,
                        Face::Rear => !front,
                    })
                    .map(|p| (content_label(&p.content, &g), p))
                    .collect::<Vec<_>>()
            };
            let block = move |(name, p): (String, Placement)| {
                let id = StoredValue::new(p.id.clone());
                // 60 columns: halves, thirds, quarters and fifths all fall on a line.
                let w = 60 / u16::from(p.parts.max(1));
                let col = format!("{} / span {w}", u16::from(p.slot) * w + 1);
                let rows = format!("{} / span {}", row(p.top()), p.height);
                let accessory = matches!(p.content, Content::Accessory(_));
                let suffix = if p.face == Face::Both && !front {
                    "-rear"
                } else {
                    ""
                };
                view! {
                    <div class="ru-block" class:accessory=accessory role="button" tabindex="0" draggable="true"
                        style:grid-row=rows style:grid-column=col
                        data-testid=format!("rack-drag-{}{suffix}", p.id)
                        aria-label=format!("{name}, {}", span_text(&p)) title=format!("{name}, {}", span_text(&p))
                        aria-pressed=move || if picked.with(|x| *x == id.get_value()) { "true" } else { "false" }
                        on:dragstart=move |_| DRAGGING.with(|x| *x.borrow_mut() = id.get_value())
                        on:dragover=move |e| e.prevent_default()
                        on:click=move |_| picked.set(id.get_value())
                        on:keydown=move |ev| match ev.key().as_str() {
                            "ArrowUp" => { ev.prevent_default(); move_by(&id.get_value(), true) }
                            "ArrowDown" => { ev.prevent_default(); move_by(&id.get_value(), false) }
                            "Enter" | " " => { ev.prevent_default(); picked.set(id.get_value()) }
                            "Delete" => remove(&id.get_value()),
                            _ => {}
                        }>
                        <span>{name.clone()}</span>
                        <span class="muted">{span_text(&p)}</span>
                    </div>
                }
            };
            view! {
                <div class="ru-face" style:--units=units.to_string()>
                    {cells}
                    <For each=blocks key=|(name, p)| format!("{name} {p:?}") children=block />
                </div>
            }
        };
        let rail = (1..=units)
            .rev()
            .map(|ru| view! { <span>{format!("U{ru}")}</span> })
            .collect_view();
        view! {
            <div class="rack-scroll">
                <div class="rack-elev" data-testid="rack-elevation">
                    <span>{tr("Avant")}</span><span></span><span>{tr("Arri\u{e8}re")}</span>
                    {face_view(true)}
                    <div class="ru-rail" aria-hidden="true">{rail}</div>
                    {face_view(false)}
                </div>
            </div>
        }
        .into_any()
    };

    let face_options = |now: String| {
        [
            ("front", tr("Avant")),
            ("rear", tr("Arri\u{e8}re")),
            ("both", tr("Pleine profondeur")),
        ]
        .into_iter()
        .map(|(v, t)| view! { <option value=v selected=now == v>{t}</option> })
        .collect_view()
    };

    // The panel: the chosen placement, or what to place next.
    let panel = move || {
        crate::keep_focus::keep_focus();
        let (r, g) = (racks(), gear());
        let rack = current();
        let k = r.rack(&rack)?.clone();
        let chosen = k.placements.iter().find(|p| p.id == picked.get()).cloned();
        let Some(p) = chosen else {
            let devices = r
                .unplaced(&g)
                .into_iter()
                .filter_map(|id| g.item(id))
                .map(|i| {
                    let id = i.id.clone();
                    view! { <option value=i.id.clone() selected=move || pl_device.get() == id>{i.name.clone()}</option> }
                })
                .collect_view();
            return Some(view! {
                <section>
                    <h3>{tr("Placer")}</h3>
                    <crate::components::Help text=tr("Cliquez une case libre de la baie pour choisir la position, ou d\u{e9}posez-y un appareil de la liste. La hauteur et la largeur sont celles du formulaire. Les fl\u{e8}ches haut et bas d\u{e9}placent le placement choisi.") />
                    <div class="side-form" data-testid="rack-place-form">
                        <label class="wide">{tr("Appareil")}<select class="field" data-testid="rack-pl-device" on:change=move |e| choose_device(event_target_value(&e))>
                            <option value="" selected=move || pl_device.with(String::is_empty)>{tr("Accessoire (texte libre)")}</option>{devices}</select></label>
                        {move || pl_device.with(String::is_empty).then(|| view! {
                            <label class="wide">{tr("Accessoire")}<input class="field" placeholder=tr("Panneau vide, tablette\u{2026}") data-testid="rack-pl-text"
                                prop:value=move || pl_text.get() on:input=move |e| pl_text.set(event_target_value(&e)) /></label>
                        })}
                        <label class="wide">{tr("Face")}<select class="field" data-testid="rack-pl-face" on:change=move |e| pl_face.set(event_target_value(&e))>
                            {move || face_options(pl_face.get())}</select></label>
                        <label>{tr("U de d\u{e9}part")}<input class="field" inputmode="numeric" data-testid="rack-pl-ru"
                            prop:value=move || pl_ru.get() on:input=move |e| pl_ru.set(event_target_value(&e)) /></label>
                        <label>{tr("Hauteur (U)")}<input class="field" inputmode="numeric" data-testid="rack-pl-height"
                            prop:value=move || pl_height.get() on:input=move |e| pl_height.set(event_target_value(&e)) /></label>
                        <label>{tr("Largeur")}<select class="field" data-testid="rack-pl-parts"
                            on:change=move |e| { pl_parts.set(event_target_value(&e)); pl_slot.set("1".into()); }>
                            {(1..=MAX_PARTS).map(|n| {
                                let v = n.to_string();
                                let t = if n == 1 { tr("Pleine").to_string() } else { format!("1/{n}") };
                                view! { <option value=v.clone() selected=move || pl_parts.get() == v>{t}</option> }
                            }).collect_view()}</select></label>
                        <label>{tr("Position")}<select class="field" data-testid="rack-pl-slot" disabled=move || pl_parts.get() == "1"
                            on:change=move |e| pl_slot.set(event_target_value(&e))>
                            {move || (1..=num::<u8>(&pl_parts.get()).unwrap_or(1)).map(|n| {
                                let v = n.to_string();
                                view! { <option value=v.clone() selected=pl_slot.get_untracked() == v>{v.clone()}</option> }
                            }).collect_view()}</select></label>
                        <button type="button" class="btn primary wide" data-testid="rack-place"
                            on:click=move |_| place(pl_device.get_untracked(), num(&pl_ru.get_untracked()), face_of(&pl_face.get_untracked()))>{tr("Placer")}</button>
                    </div>
                </section>
            }.into_any());
        };
        // Each field saves on its own, as on the equipment page.
        let change = {
            let (p, rack) = (p.clone(), rack.clone());
            move |saved: &str,
                  e: &leptos::web_sys::Event,
                  f: &dyn Fn(&mut String, &mut Placement) -> bool| {
                let (mut to, mut q) = (rack.clone(), p.clone());
                if !f(&mut to, &mut q) {
                    err.set(Some(tr("Entrez un nombre.").into()));
                    restore(e, saved);
                } else if !apply(&|r, _| r.move_to(&rack, &q.id, &to, q.ru, q.face, q.slot)) {
                    restore(e, saved);
                } else if to != rack {
                    pick(to);
                    picked.set(q.id.clone());
                }
            }
        };
        let (c1, c2, c3, c4) = (change.clone(), change.clone(), change.clone(), change);
        let rack_opts = r
            .racks
            .iter()
            .map(|x| view! { <option value=x.id.clone() selected=x.id == rack>{x.name.clone()}</option> })
            .collect_view();
        let rear = match &p.content {
            Content::Device(d) if g.item(d).is_some() => Some(rear_panel(&g, d)),
            _ => None,
        };
        let (id, rack2) = (p.id.clone(), rack.clone());
        let (name, height, span) = (content_label(&p.content, &g), p.height, span_text(&p));
        let slot = (p.parts > 1).then(|| {
            let opts = (0..p.parts)
                .map(|n| view! { <option value=n.to_string() selected=n == p.slot>{format!("{}/{}", n + 1, p.parts)}</option> })
                .collect_view();
            view! {
                <label>{tr("Position")}<select class="field" data-testid="rack-mv-slot"
                    on:change=move |e| c4(&p.slot.to_string(), &e, &|_, q| num(&event_target_value(&e)).map(|n| q.slot = n).is_some())>{opts}</select></label>
            }
        });
        Some(view! {
            <section>
                <h3 data-testid="rack-picked">{name}</h3>
                <p class="muted">{format!("{height} U, {span}")}</p>
                <div class="side-form" data-testid="rack-move-form">
                    <label class="wide">{tr("Baie")}<select class="field" data-testid="rack-mv-rack"
                        on:change=move |e| c1(&rack2, &e, &|to, _| { *to = event_target_value(&e); true })>{rack_opts}</select></label>
                    <label class="wide">{tr("Face")}<select class="field" data-testid="rack-mv-face"
                        on:change=move |e| c2(face_code(p.face), &e, &|_, q| { q.face = face_of(&event_target_value(&e)); true })>{face_options(face_code(p.face).into())}</select></label>
                    <label>{tr("U de d\u{e9}part")}<input class="field" inputmode="numeric" data-testid="rack-mv-ru" prop:value=p.ru.to_string()
                        on:change=move |e| c3(&p.ru.to_string(), &e, &|_, q| num(&event_target_value(&e)).map(|n| q.ru = n).is_some()) /></label>
                    {slot}
                </div>
                <div class="side-actions">
                    <button type="button" class="btn" data-testid="rack-new" on:click=move |_| picked.set(String::new())>{tr("Placer autre chose")}</button>
                    <button type="button" class="btn" data-testid="rack-remove" on:click=move |_| remove(&id)>{tr("Retirer")}</button>
                </div>
            </section>
            {rear}
        }.into_any())
    };

    let unplaced = move || {
        let (r, g) = (racks(), gear());
        if r.racks.is_empty() {
            return None;
        }
        let ids: Vec<String> = r.unplaced(&g).into_iter().map(String::from).collect();
        let n = ids.len();
        let rows = ids
            .iter()
            .filter_map(|id| g.item(id))
            .map(|i| {
                let (a, b, c) = (i.id.clone(), i.id.clone(), i.id.clone());
                view! {
                    <li><button type="button" class="nav-row" draggable="true" data-testid=format!("rack-free-{}", i.id)
                        aria-current=move || (picked.with(String::is_empty) && pl_device.with(|d| *d == a)).then_some("true")
                        on:dragstart=move |_| DRAGGING.with(|x| *x.borrow_mut() = format!("+{b}"))
                        on:click=move |_| { picked.set(String::new()); choose_device(c.clone()); }>
                        <span>{i.name.clone()}</span><span class="muted">{i.model.clone()}</span>
                    </button></li>
                }
            })
            .collect_view();
        Some(view! {
            <section>
                <h3 data-testid="rack-unplaced">{format!("{n} {}", if n == 1 { tr("appareil non plac\u{e9}") } else { tr("appareils non plac\u{e9}s") })}</h3>
                <ul class="gear-items flush">{rows}</ul>
            </section>
        })
    };

    let findings = move || {
        let (r, g) = (racks(), gear());
        let list = r.check(&g);
        (!list.is_empty()).then(|| {
            let rows = list
                .into_iter()
                .map(|f| {
                    let (class, sev) = match f.severity {
                        Severity::Error => ("chip bad", tr("Erreur")),
                        Severity::Warning => ("chip warn", tr("Avertissement")),
                    };
                    let name = r.rack(&f.rack).map(|k| k.name.clone()).unwrap_or_default();
                    view! { <li><span class=class>{sev}</span><span>{format!("{name} : {}", f.message)}</span></li> }
                })
                .collect_view();
            view! { <section><h3>{tr("Constats")}</h3><ul class="gear-list" data-testid="rack-findings">{rows}</ul></section> }
        })
    };

    let settings = move || {
        crate::keep_focus::keep_focus();
        let (r, id) = (racks(), current());
        let k = r.rack(&id)?.clone();
        // Only a rack with nothing on it can take this one, and never one standing on it.
        let bases = r
            .racks
            .iter()
            .filter(|x| {
                k.on.as_deref() == Some(x.id.as_str())
                    || r.clone().stack(&id, Some(&x.id)).is_ok()
            })
            .map(|x| view! { <option value=x.id.clone() selected=k.on.as_deref() == Some(x.id.as_str())>{x.name.clone()}</option> })
            .collect_view();
        let column = r
            .stacks()
            .into_iter()
            .find(|c| c.iter().any(|x| x.id == id));
        let stacked = column.filter(|c| c.len() > 1).map(|c| {
            let names: Vec<&str> = c.iter().map(|x| x.name.as_str()).collect();
            format!(
                "{} : {} U. {} : {}",
                tr("Pile"),
                r.units_in_stack(&id),
                tr("De bas en haut"),
                names.join(", ")
            )
        });
        let was_on = k.on.clone().unwrap_or_default();
        let (depth0, load0) = (k.depth_mm, k.max_load_g);
        let (f, g2, pw, fr) = (id.clone(), id.clone(), id.clone(), id.clone());
        let front0 = k.front_space_mm;
        let power0 = k.max_power_w;
        let (a, b, c, d, name) = (id.clone(), id.clone(), id.clone(), id, k.name.clone());
        Some(view! {
            <section>
                <h3>{tr("Baie")}</h3>
                <div class="side-form">
                    <label class="wide">{tr("Nom")}<input class="field" data-testid="rack-name" prop:value=k.name.clone()
                        on:change=move |e| { let t = event_target_value(&e).trim().to_string(); if !apply(&|r, _| {
                            if t.is_empty() { return Err(tr("Une baie a besoin d\u{2019}un nom.").into()); }
                            if let Some(k) = r.racks.iter_mut().find(|k| k.id == a) { k.name = t.clone(); }
                            Ok(())
                        }) { restore(&e, &name); } } /></label>
                    <label>{tr("Hauteur (U)")}<input class="field" inputmode="numeric" data-testid="rack-rs-units" prop:value=k.units.to_string()
                        on:change=move |e| { let n = num::<u16>(&event_target_value(&e)).unwrap_or(0); if !apply(&|r, _| r.resize(&b, n)) { restore(&e, &k.units.to_string()); } } /></label>
                    <label>{tr("Profondeur utile (mm)")}<input class="field" inputmode="numeric" data-testid="rack-depth" placeholder=tr("Non indiqu\u{e9}e") prop:value=k.depth_mm.map(|v| v.to_string()).unwrap_or_default()
                        on:change=move |e| { let t = event_target_value(&e); let t = t.trim();
                            let v = if t.is_empty() { Ok(None) } else { num::<u32>(t).map(Some).ok_or(()) };
                            let (keep_d, keep_l) = (depth0, load0);
                            if !v.is_ok_and(|v| apply(&|r, _| r.set_limits(&f, v, keep_l))) { restore(&e, &keep_d.map(|x| x.to_string()).unwrap_or_default()); } } /></label>
                    <label>{tr("Charge max. (kg)")}<input class="field" inputmode="decimal" data-testid="rack-load" placeholder=tr("Non indiqu\u{e9}e") prop:value=k.max_load_g.map(|g| (f64::from(g) / 1000.0).to_string()).unwrap_or_default()
                        on:change=move |e| { let t = event_target_value(&e); let t = t.trim().replace(',', ".");
                            // kg typed, whole grams stored, nearest
                            let v = if t.is_empty() { Ok(None) } else { t.parse::<f64>().ok().filter(|k| k.is_finite() && *k >= 0.0 && *k <= 4.0e6).map(|k| Some((k * 1000.0).round() as u32)).ok_or(()) };
                            let keep_d = depth0;
                            if !v.is_ok_and(|v| apply(&|r, _| r.set_limits(&g2, keep_d, v))) { restore(&e, &load0.map(|x| (f64::from(x) / 1000.0).to_string()).unwrap_or_default()); } } /></label>
                    <label>{tr("Puissance max. (W)")}<input class="field" inputmode="numeric" data-testid="rack-power" placeholder=tr("Non indiqu\u{e9}e") prop:value=k.max_power_w.map(|v| v.to_string()).unwrap_or_default()
                        on:change=move |e| { let t = event_target_value(&e); let t = t.trim();
                            let v = if t.is_empty() { Ok(None) } else { num::<u32>(t).map(Some).ok_or(()) };
                            if !v.is_ok_and(|v| apply(&|r, _| r.set_max_power(&pw, v))) { restore(&e, &power0.map(|x| x.to_string()).unwrap_or_default()); } } /></label>
                    <label>{tr("Espace libre devant (mm)")}<input class="field" inputmode="numeric" data-testid="rack-front" placeholder=tr("Non indiqu\u{e9}e") prop:value=k.front_space_mm.map(|v| v.to_string()).unwrap_or_default()
                        on:change=move |e| { let t = event_target_value(&e); let t = t.trim();
                            let v = if t.is_empty() { Ok(None) } else { num::<u32>(t).map(Some).ok_or(()) };
                            if !v.is_ok_and(|v| apply(&|r, _| r.set_front_space(&fr, v))) { restore(&e, &front0.map(|x| x.to_string()).unwrap_or_default()); } } /></label>
                    <label class="wide">{tr("Pos\u{e9}e sur")}<select class="field" data-testid="rack-on"
                        on:change=move |e| { let v = event_target_value(&e); if !apply(&|r, _| r.stack(&d, (!v.is_empty()).then_some(v.as_str()))) { restore(&e, &was_on); } }>
                        <option value="" selected=k.on.is_none()>{tr("Au sol")}</option>{bases}</select></label>
                </div>
                {stacked.map(|t| view! { <p class="muted" data-testid="rack-stack">{t}</p> })}
                <div class="side-actions">
                    <button type="button" class="btn" data-testid="rack-del"
                        on:click=move |_| { if apply(&|r, _| { r.remove_rack(&c); Ok(()) }) { pick(String::new()); } }>{tr("Supprimer la baie")}</button>
                </div>
            </section>
        })
    };

    view! {
        <div class="concept-ws doc-ws" data-testid="section-racks">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane">
                {head}
                <crate::components::ExportNote ctl=ctl kind="racks" />
                {elevation}
                // Under the rack: a refusal must not move the unit being aimed at.
                {move || err.get().or_else(|| ctl.racks_error.get()).map(|e| view! { <p role="alert" class="blockers foot" data-testid="rack-error">{e}</p> })}
            </div>
            <div class="cw-pane cw-right split-side">{panel}{unplaced}{findings}{settings}</div>
        </div>
    }
    .into_any()
}
