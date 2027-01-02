//! Gear page (System Design): equipment items with modules and ports, patches
//! between ports, and a patch list that can be exported as CSV. The model and every rule are
//! `cablepath-gear`; this page edits it and saves the document with the
//! project. A bulk patch joins two modules port by port, like GearConnect.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::{Dir, End, Gear, Item, numbered_ports};
use cablepath_library::{diagram, gear_link};
use leptos::prelude::*;
use std::collections::BTreeMap;

thread_local! {
    /// The chosen device survives the page being rebuilt (it is not saved in the project).
    static SELECTED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}


fn parse(doc: Option<String>) -> Gear {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

/// Where a device sits according to the Racks and Gear list pages: "Baie A, 3 U to 5 U, front,
/// half width; case Case 2". Empty when it is in neither. Read only: those pages own the data.
pub fn placement_text(racks: &cablepath_rack::Racks, list: &cablepath_gearlist::GearList, item: &str) -> String {
    let mut parts = Vec::new();
    if let Some((r, p)) = racks.find_device(item) {
        let face = match p.face {
            cablepath_rack::Face::Front => tr("avant"),
            cablepath_rack::Face::Rear => tr("arri\u{e8}re"),
            cablepath_rack::Face::Both => tr("pleine profondeur"),
        };
        let rows = if p.height > 1 { format!("{} U \u{2192} {} U", p.ru, p.top()) } else { format!("{} U", p.ru) };
        let width = if p.parts > 1 { format!(", {}/{}", p.slot + 1, p.parts) } else { String::new() };
        parts.push(format!("{} {}, {rows}, {face}{width}", tr("Baie"), r.name));
    }
    if let Some(c) = list.case_of(item) {
        parts.push(format!("{} {}", tr("caisse"), c.name));
    }
    parts.join(" ; ")
}

/// Watts typed in a field: empty is "not known", anything else must be a whole number.
fn watts(t: &str) -> Option<u32> {
    t.trim().parse().ok()
}

/// Change the electrical data of an item; nothing left means no data at all.
fn set_power(i: &mut Item, f: impl FnOnce(&mut cablepath_gear::PowerSpec)) {
    let mut p = i.power.take().unwrap_or_default();
    f(&mut p);
    i.power =
        (p.draw_w.is_some() || p.capacity_w.is_some() || !p.source.trim().is_empty()).then_some(p);
}

fn power_text(i: &Item, f: fn(&cablepath_gear::PowerSpec) -> Option<u32>) -> String {
    i.power
        .as_ref()
        .and_then(f)
        .map(|w| w.to_string())
        .unwrap_or_default()
}

/// Whole number typed in a field: empty is "not stated", anything else must be a whole number.
fn num(t: &str) -> Result<Option<u32>, String> {
    let t = t.trim();
    if t.is_empty() {
        return Ok(None);
    }
    t.parse()
        .map(Some)
        .map_err(|_| format!("\u{ab}\u{a0}{t}\u{a0}\u{bb} n\u{2019}est pas un nombre entier."))
}

fn opt_text(v: Option<impl ToString>) -> String {
    v.map(|n| n.to_string()).unwrap_or_default()
}

fn standard_label(s: cablepath_gear::Standard) -> &'static str {
    use cablepath_gear::Standard::*;
    match s {
        Hdcp => "HDCP",
        Dante => "Dante",
        Ndi => "NDI",
        Aes67 => "AES67",
        Sdi => "SDI",
        Hdmi => "HDMI",
        DisplayPort => "DisplayPort",
        ArtNet => "Art-Net",
        Sacn => "sACN",
        Osc => "OSC",
        Midi => "MIDI",
        Gpio => "GPIO",
        Timecode => "Timecode",
    }
}

/// "ITEM|PORT" value of a port option.
fn end_of(v: &str) -> Option<End> {
    let (i, p) = v.split_once('|')?;
    Some(End {
        item: i.into(),
        port: p.into(),
    })
}

fn port_options(g: &Gear, want: fn(Dir) -> bool) -> Vec<(String, String)> {
    g.items
        .iter()
        .flat_map(|i| {
            i.ports().filter(|(_, p)| want(p.dir)).map(|(_, p)| {
                (
                    format!("{}|{}", i.id, p.id),
                    format!("{} \u{b7} {} \u{b7} {}", i.name, p.label, p.signal),
                )
            })
        })
        .collect()
}

fn module_options(g: &Gear) -> Vec<(String, String)> {
    g.items
        .iter()
        .flat_map(|i| {
            i.modules.iter().map(|m| {
                (
                    format!("{}|{}", i.id, m.id),
                    format!("{} \u{b7} {}", i.name, m.name),
                )
            })
        })
        .collect()
}

/// A list whose choice is kept in `value` when the page draws it again.
fn picker(
    id: &'static str,
    label: &'static str,
    empty: &'static str,
    options: Vec<(String, String)>,
    value: RwSignal<String>,
) -> impl IntoView {
    view! {
        <select class="field" aria-label=label data-testid=id on:change=move |e| value.set(event_target_value(&e))>
            <option value="">{empty}</option>
            {options.into_iter().map(|(val, text)| {
                let v = val.clone();
                view! { <option value=val selected=move || value.get() == v>{text}</option> }
            }).collect_view()}
        </select>
    }
}

fn dir_text(d: Dir) -> &'static str {
    match d {
        Dir::In => tr("Entr\u{e9}e"),
        Dir::Out => tr("Sortie"),
        Dir::Io => tr("Bidirectionnel"),
    }
}

#[component]
pub fn GearSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-gear">
                <crate::components::NeedProject testid="gear-no-project" text=tr("Ouvrez un projet pour g\u{e9}rer son \u{e9}quipement et ses patchs.") />
            </div>
        }
        .into_any();
    };
    let gear = move || parse(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // The document before each change to the diagram (spots, patches, devices; newest last),
    // for "Annuler la derni\u{e8}re modification".
    let dg_history: RwSignal<Vec<Gear>> = RwSignal::new(Vec::new());
    let undoing: RwSignal<bool> = RwSignal::new(false);
    // Apply a change; show its refusal, or save the result.
    // Returns whether the change was accepted.
    let apply = move |f: &dyn Fn(&mut Gear) -> Result<(), String>| -> bool {
        let mut g = gear();
        let before = g.clone();
        match f(&mut g).and_then(|()| Gear::check_locks(&before, &g)) {
            Ok(()) => {
                err.set(None);
                let shape = |a: &Gear, b: &Gear| a.patches != b.patches || a.diagram_pos != b.diagram_pos || a.items.len() != b.items.len();
                if !undoing.get_untracked() && before.patches != g.patches {
                    crate::diagram_ui::freeze_layout(&before, &mut g);
                }
                if !undoing.get_untracked() && shape(&before, &g) {
                    dg_history.update(|h| {
                        h.push(before.clone());
                        let extra = h.len().saturating_sub(50);
                        h.drain(..extra);
                    });
                }
                match serde_json::to_string(&g) {
                    Ok(j) => {
                        ctl.on_set_gear.run(Some(j));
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
    let equipment: RwSignal<Vec<cablepath_app_dto::equipment::EquipmentTypeDto>> =
        RwSignal::new(Vec::new());
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(l) = crate::api::ws_equipment_library().await {
            equipment.set(l);
        }
    });
    let undo = Callback::new(move |()| {
        let Some(back) = dg_history.try_update(|h| h.pop()).flatten() else { return };
        undoing.set(true);
        apply(&|g| { *g = back.clone(); Ok(()) });
        undoing.set(false);
    });
    // The diagram tab shown, and the palette (placing a device into the shown diagram).
    let dg_tab: RwSignal<Option<cablepath_library::Diagram>> = RwSignal::new(None);
    let place_at = move |entry: String, diagram: String, x: i32, y: i32| {
        let Some(e) = crate::gear_catalog::entries(&equipment.get_untracked())
            .into_iter()
            .find(|e| e.id == entry)
        else {
            err.set(Some(tr("Appareil de la palette introuvable.").into()));
            return;
        };
        apply(&|g| {
            let id = crate::gear_catalog::add(g, &e)?;
            g.set_diagram_pos(&diagram, &id, x, y)
        });
    };
    let on_place = move |entry: String| {
        let g = gear();
        let subs = crate::diagram_ui::subs_of(&g);
        let label = crate::diagram_ui::shown_diagram(&subs, dg_tab.get_untracked()).label();
        let (x, y) = crate::diagram_ui::next_free_spot(g.diagram_pos.get(label));
        place_at(entry, label.to_string(), x, y);
    };
    // Bumped when a library correction is saved, so model lists are read again.
    let lib_rev = RwSignal::new(0u32);
    let sel = RwSignal::new(SELECTED.with(|s| s.borrow().clone()));
    let pick = move |id: String| {
        SELECTED.with(|s| *s.borrow_mut() = id.clone());
        sel.set(id);
    };
    let move_group = RwSignal::new(false);
    let dev_q = RwSignal::new(String::new());
    let dev_group = RwSignal::new(String::new());
    let ni_id = RwSignal::new(String::new());
    let ni_name = RwSignal::new(String::new());
    let nm_name = RwSignal::new(String::new());
    let nm_prefix = RwSignal::new("IN".to_string());
    let nm_count = RwSignal::new("8".to_string());
    let nm_signal = RwSignal::new(String::new());
    let nm_dir = RwSignal::new("in".to_string());
    let nm_conn = RwSignal::new(String::new());
    let p_from = RwSignal::new(String::new());
    let p_to = RwSignal::new(String::new());
    let p_cable = RwSignal::new(String::new());
    let b_from = RwSignal::new(String::new());
    let b_to = RwSignal::new(String::new());
    // Device library block: model, one card per slot, lens.
    let lib_model = RwSignal::new(String::new());
    let lib_cards: RwSignal<BTreeMap<String, String>> = RwSignal::new(BTreeMap::new());
    let lib_lens = RwSignal::new(String::new());

    // One form for both: an empty device, or a model of the library.
    let add_item = move |_| {
        let (id, name, model) = (
            ni_id.get_untracked(),
            ni_name.get_untracked(),
            lib_model.get_untracked(),
        );
        let cards = lib_cards.get_untracked();
        let lens = Some(lib_lens.get_untracked()).filter(|l| !l.is_empty());
        let done = apply(&|g| {
            if model.is_empty() {
                g.add_item(&id, &name)
            } else {
                gear_link::place_device(g, &id, &name, &model, cards.clone(), lens.clone())
            }
        });
        if done {
            pick(id.trim().to_string());
            ni_id.set(String::new());
            ni_name.set(String::new());
        }
    };
    // The shown device: the chosen one, else the first (the page can rebuild and forget the choice).
    let current = move || {
        let g = gear();
        let want = sel.get_untracked();
        g.item(&want)
            .or_else(|| g.items.first())
            .map(|i| i.id.clone())
            .unwrap_or_default()
    };
    let add_module = move |_| {
        let item = current();
        let count = nm_count.get_untracked().trim().parse::<u32>().unwrap_or(0);
        let dir = match nm_dir.get_untracked().as_str() {
            "out" => Dir::Out,
            "io" => Dir::Io,
            _ => Dir::In,
        };
        let ports = numbered_ports(
            &nm_prefix.get_untracked(),
            count,
            &nm_signal.get_untracked(),
            dir,
            &nm_conn.get_untracked(),
        );
        match ports {
            Ok(ports) => {
                let name = nm_name.get_untracked();
                apply(&|g| g.add_module(&item, &name, ports.clone()));
            }
            Err(e) => err.set(Some(e)),
        }
    };
    let add_patch = move |_| {
        let (Some(a), Some(b)) = (
            end_of(&p_from.get_untracked()),
            end_of(&p_to.get_untracked()),
        ) else {
            err.set(Some(tr("Choisissez les deux ports.").into()));
            return;
        };
        let cable = p_cable.get_untracked();
        if apply(&|g| gear_link::patch(g, a.clone(), b.clone(), &cable).map(|_| ())) {
            p_from.set(String::new());
            p_to.set(String::new());
            p_cable.set(String::new());
        }
    };
    let bulk = move |_| {
        let (Some(a), Some(b)) = (
            end_of(&b_from.get_untracked()),
            end_of(&b_to.get_untracked()),
        ) else {
            err.set(Some(tr("Choisissez les deux modules.").into()));
            return;
        };
        apply(&|g| {
            g.bulk_patch((&a.item, &a.port), (&b.item, &b.port))
                .map(|_| ())
        });
    };

    let left = move || {
        let g = gear();
        // Every device sits in a category: its group, or "Autres" when none is typed.
        let cat = |i: &Item| match i.group.trim() {
            "" => tr("Autres").to_string(),
            t => t.to_string(),
        };
        let mut cats: Vec<String> = g.items.iter().map(&cat).collect();
        cats.sort();
        cats.dedup();
        let q = dev_q.get().trim().to_lowercase();
        let only = dev_group.get();
        let filtering = !q.is_empty() || !only.is_empty();
        let blocks = cats
            .iter()
            .filter(|c| only.is_empty() || **c == only)
            .filter_map(|c| {
                let rows = g
                    .items
                    .iter()
                    .filter(|i| cat(i) == *c)
                    .filter(|i| {
                        q.is_empty()
                            || [&i.name, &i.mfr, &i.model, &i.id, &i.group]
                                .iter()
                                .any(|f| f.to_lowercase().contains(&q))
                    })
                    .map(|i| {
                        let id = i.id.clone();
                        let id2 = id.clone();
                        let n: usize = i.modules.iter().map(|m| m.ports.len()).sum();
                        view! {
                            <li><button type="button" class="nav-row" data-testid=format!("gear-item-{id}")
                                aria-current=move || { sel.track(); (current() == id2).then_some("true") }
                                on:click=move |_| pick(id.clone())>
                                <span>{i.name.clone()}</span>
                                <span class="muted">{format!("{n} {}", tr("ports"))}</span>
                            </button></li>
                        }
                    })
                    .collect::<Vec<_>>();
                (!rows.is_empty()).then(|| {
                    let count = rows.len();
                    view! {
                        <details class="dg-dept" data-testid="gear-cat" open=filtering || cats.len() == 1>
                            <summary>{c.clone()}<span class="muted small">{format!(" \u{b7} {count}")}</span></summary>
                            <ul class="gear-items">{rows}</ul>
                        </details>
                    }
                })
            })
            .collect_view();
        let options = cats.iter().map(|c| view! { <option value=c.clone() selected=*c == only>{c.clone()}</option> }).collect_view();
        let rows = view! {
            <input class="field" type="search" placeholder=tr("Chercher un appareil") aria-label=tr("Chercher un appareil")
                data-testid="gear-search" prop:value=move || dev_q.get()
                on:input=move |e| dev_q.set(event_target_value(&e)) />
            <select class="field" aria-label=tr("Groupe") data-testid="gear-filter"
                on:change=move |e| dev_group.set(event_target_value(&e))>
                <option value="">{tr("Tous les groupes")}</option>{options}
            </select>
            <div data-testid="gear-items">{blocks}</div>
        };
        view! {
            <div class="pane-head"><h2>{tr("Appareils")}</h2></div>
            {rows}
            <div class="pane-head"><h2>{tr("Catalogue")}</h2></div>
            <crate::gear_catalog::GearCatalog equipment=equipment.into() on_add=Callback::new(move |e: crate::gear_catalog::Entry| {
                let added = std::cell::RefCell::new(String::new());
                if apply(&|g| crate::gear_catalog::add(g, &e).map(|id| *added.borrow_mut() = id)) {
                    pick(added.into_inner());
                }
            }) />
            <div class="pane-head"><h2>{tr("Ajouter un appareil")}</h2></div>
            {move || {
                lib_rev.track();
                let models = gear_link::models();
                let chosen = models.iter().find(|m| m.id == lib_model.get()).cloned();
                let details = chosen.map(|m| {
                    let slots = m.slots.iter().map(|sl| {
                        let sid = sl.id.clone();
                        let choices = m.cards.iter().filter(|c| sl.accepts_card(c))
                            .map(|c| view! { <option value=c.id.clone()>{c.name.clone()}</option> }).collect_view();
                        view! {
                            <select class="field" aria-label=sl.label.clone() data-testid=format!("gear-lib-slot-{}", sl.id)
                                on:change=move |e| lib_cards.update(|c| {
                                    let v = event_target_value(&e);
                                    if v.is_empty() { c.remove(&sid); } else { c.insert(sid.clone(), v); }
                                })>
                                <option value="">{format!("{} : {}", sl.label, tr("vide"))}</option>{choices}
                            </select>
                        }
                    }).collect_view();
                    let lenses = (!m.lenses.is_empty()).then(|| view! {
                        <select class="field" aria-label=tr("Objectif") data-testid="gear-lib-lens"
                            on:change=move |e| lib_lens.set(event_target_value(&e))>
                            <option value="">{tr("Objectif\u{2026}")}</option>
                            {m.lenses.iter().map(|l| view! { <option value=l.id.clone()>{l.name.clone()}</option> }).collect_view()}
                        </select>
                    });
                    view! { {slots}{lenses} }
                });
                view! {
                    <div class="concept-rows" data-testid="gear-lib">
                        <select class="field" aria-label=tr("Mod\u{e8}le") data-testid="gear-lib-model"
                            on:change=move |e| { lib_model.set(event_target_value(&e)); lib_cards.set(BTreeMap::new()); lib_lens.set(String::new()); }>
                            <option value="">{tr("Sans mod\u{e8}le")}</option>
                            {models.iter().map(|m| view! { <option value=m.id.clone()>{format!("{} \u{b7} {}", m.manufacturer, m.name)}</option> }).collect_view()}
                        </select>
                        {details}
                        <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="gear-ni-id"
                            prop:value=move || ni_id.get() on:input=move |e| ni_id.set(event_target_value(&e)) />
                        <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="gear-ni-name"
                            prop:value=move || ni_name.get() on:input=move |e| ni_name.set(event_target_value(&e)) />
                        <button type="button" class="btn" data-testid="gear-add-item"
                            disabled=move || ni_id.with(|i| i.trim().is_empty())
                            on:click=add_item>{tr("Ajouter l\u{2019}appareil")}</button>
                    </div>
                }
            }}
        }
    };

    let centre = move || {
        lib_rev.track();
        let g = gear();
        let Some(it) = g
            .item(&sel.get())
            .cloned()
            .or_else(|| g.items.first().cloned())
        else {
            return view! { <p class="muted" data-testid="gear-empty">{tr("Aucun appareil. Ajoutez-en un \u{e0} gauche.")}</p> }.into_any();
        };
        let id = it.id.clone();
        let field = move |what: &'static str,
                          label: &'static str,
                          v: String,
                          set: fn(&mut Item, String)| {
            let id = id.clone();
            view! {
                <label>{label}
                    <input data-testid=format!("gear-f-{what}") prop:value=v
                        on:change=move |e| { let t = event_target_value(&e); let id = id.clone();
                            apply(&|g| { if let Some(i) = g.items.iter_mut().find(|i| i.id == id) { set(i, t.clone()); } Ok(()) }); } />
                </label>
            }
        };
        let ident_id = it.id.clone();
        let ident = move |what: &'static str,
                          label: &'static str,
                          v: String,
                          set: fn(&mut cablepath_gear::Identity, String)| {
            let id = ident_id.clone();
            view! {
                <label>{label}
                    <input data-testid=format!("gear-f-{what}") prop:value=v
                        on:change=move |e| { let t = event_target_value(&e); let id = id.clone();
                            apply(&|g| {
                                let mut cur = g.item(&id).and_then(|i| i.identity.clone()).unwrap_or_default();
                                set(&mut cur, t.clone());
                                g.set_identity(&id, cur)
                            }); } />
                </label>
            }
        };
        let phys_id = it.id.clone();
        let phys =
            move |what: &'static str,
                  label: &'static str,
                  v: String,
                  set: fn(&mut cablepath_gear::Physical, &str) -> Result<(), String>| {
                let id = phys_id.clone();
                view! {
                    <label>{label}
                        <input data-testid=format!("gear-f-{what}") prop:value=v
                            on:change=move |e| { let t = event_target_value(&e); let id = id.clone();
                                apply(&|g| {
                                    let mut cur = g.item(&id).and_then(|i| i.physical.clone()).unwrap_or_default();
                                    set(&mut cur, &t)?;
                                    g.set_physical(&id, cur)
                                }); } />
                    </label>
                }
            };
        let ph = it.physical.clone().unwrap_or_default();
        let idn = it.identity.clone().unwrap_or_default();
        let standards = cablepath_gear::Standard::ALL.into_iter().map(|st| {
            let (id, on) = (it.id.clone(), it.standards.contains(&st));
            view! {
                <label class="check"><input type="checkbox" data-testid=format!("gear-std-{}", st.code()) prop:checked=on
                    on:change=move |e| { let want = event_target_checked(&e); let id = id.clone();
                        apply(&|g| {
                            let mut cur = g.item(&id).map(|i| i.standards.clone()).unwrap_or_default();
                            cur.retain(|x| *x != st);
                            if want { cur.push(st); }
                            g.set_standards(&id, cur)
                        }); } />{standard_label(st)}</label>
            }
        }).collect_view();
        let mods = it
            .modules
            .iter()
            .map(|m| {
                let (iid, mid) = (it.id.clone(), m.id.clone());
                let ports = m
                    .ports
                    .iter()
                    .map(|p| {
                        let info = it.port_info.get(&p.id).cloned().unwrap_or_default();
                        let cell = |what: &'static str, label: &'static str, v: String, set: fn(&mut cablepath_gear::PortInfo, String)| {
                            let (iid, pid) = (it.id.clone(), p.id.clone());
                            view! { <td><input class="field" aria-label=label data-testid=format!("gear-pi-{what}-{}", p.id) prop:value=v
                                on:change=move |e| { let t = event_target_value(&e); let (iid, pid) = (iid.clone(), pid.clone());
                                    apply(&|g| {
                                        let mut cur = g.item(&iid).and_then(|i| i.port_info.get(&pid).cloned()).unwrap_or_default();
                                        set(&mut cur, t.clone());
                                        g.set_port_info(&iid, &pid, cur)
                                    }); } /></td> }
                        };
                        view! { <tr><td class="mono">{p.id.clone()}</td><td>{p.label.clone()}</td><td>{p.signal.clone()}</td><td>{dir_text(p.dir)}</td><td>{p.connector.clone()}</td>
                            {cell("ip", tr("Adresse IP du port"), info.ip, |i, t| i.ip = t)}
                            {cell("res", tr("R\u{e9}solution"), info.resolution, |i, t| i.resolution = t)}
                            {cell("rate", tr("Fr\u{e9}quence"), info.rate, |i, t| i.rate = t)}</tr> }
                    })
                    .collect_view();
                view! {
                    <section data-testid=format!("gear-module-{}", m.id)>
                        <div class="card-head"><h3>{m.name.clone()}</h3>
                            <button type="button" class="btn ghost" on:click=move |_| { let (i, m) = (iid.clone(), mid.clone()); apply(&|g| { g.remove_module(&i, &m); Ok(()) }); }>{tr("Supprimer")}</button></div>
                        <table class="table">
                            <thead><tr><th>{tr("Port")}</th><th>{tr("Nom")}</th><th>{tr("Signal")}</th><th>{tr("Sens")}</th><th>{tr("Connecteur")}</th><th>{tr("IP du port")}</th><th>{tr("R\u{e9}solution")}</th><th>{tr("Fr\u{e9}quence")}</th></tr></thead>
                            <tbody>{ports}</tbody>
                        </table>
                    </section>
                }
            })
            .collect_view();
        let where_text = placement_text(
            &serde_json::from_str(&ctl.racks.get().unwrap_or_default()).unwrap_or_default(),
            &serde_json::from_str(&ctl.gear_list.get().unwrap_or_default()).unwrap_or_default(),
            &it.id,
        );
        // Matrix crosspoints: only for a device with at least two inputs and one output.
        let ins: Vec<cablepath_gear::Port> = it.ports().filter(|(_, p)| p.dir != Dir::Out).map(|(_, p)| p.clone()).collect();
        let outs: Vec<cablepath_gear::Port> = it.ports().filter(|(_, p)| p.dir != Dir::In).map(|(_, p)| p.clone()).collect();
        let routing = (ins.len() >= 2 && !outs.is_empty()).then(|| {
            let g_now = g.clone();
            let rows = outs.into_iter().map(|o| {
                let (iid, oid) = (it.id.clone(), o.id.clone());
                let cur = it.routes.get(&o.id).cloned().unwrap_or_default();
                let res = g_now.resolution_at(&it.id, &o.id).unwrap_or_default();
                let opts = ins.iter().map(|i| {
                    let (v, sel) = (i.id.clone(), i.id == cur);
                    view! { <option value=v selected=sel>{i.label.clone()}</option> }
                }).collect_view();
                view! {
                    <tr><td>{o.label.clone()}</td>
                        <td><select class="field" aria-label=o.label.clone() data-testid=format!("gear-route-{}", o.id)
                            on:change=move |e| { let v = event_target_value(&e); let (iid, oid) = (iid.clone(), oid.clone());
                                apply(&|g| g.set_route(&iid, &oid, &v)); }>
                            <option value="" selected=cur.is_empty()>{tr("Aucune entr\u{e9}e")}</option>{opts}</select></td>
                        <td class="mono">{res}</td></tr>
                }
            }).collect_view();
            view! {
                <section data-testid="gear-routing">
                    <div class="card-head"><h3>{tr("Routage matriciel")}</h3></div>
                    <table class="table">
                        <thead><tr><th>{tr("Sortie")}</th><th>{tr("Entr\u{e9}e")}</th><th>{tr("R\u{e9}solution")}</th></tr></thead>
                        <tbody>{rows}</tbody>
                    </table>
                </section>
            }
        });
        view! {
            <div class="pane-head"><h2>{it.name.clone()}</h2>
                {it.locked.then(|| view! { <span class="chip warn" data-testid="gear-locked">{tr("Verrouill\u{e9}")}</span> })}
                <button type="button" class="btn ghost" data-testid="gear-lock" aria-pressed=it.locked.to_string()
                    on:click={ let (id, to) = (it.id.clone(), !it.locked); move |_| { apply(&|g| g.set_locked(&id, to)); } }>
                    {if it.locked { tr("D\u{e9}verrouiller") } else { tr("Verrouiller") }}</button>
                {(!it.group.trim().is_empty()).then(|| {
                    let area = it.group.trim().to_string();
                    let all = g.items.iter().filter(|i| i.group.trim() == area).all(|i| i.locked);
                    let label = format!("{} {area}", if all { tr("D\u{e9}verrouiller la zone") } else { tr("Verrouiller la zone") });
                    view! { <button type="button" class="btn ghost" data-testid="gear-lock-area"
                        on:click=move |_| { apply(&|g| { g.set_area_locked(&area, !all); Ok(()) }); }>{label}</button> }
                })}
                <button type="button" class="btn ghost" data-testid="gear-del-item"
                    on:click=move |_| { let id = current(); apply(&|g| { g.remove_item(&id); Ok(()) }); pick(String::new()); }>{tr("Supprimer l\u{2019}appareil")}</button>
            </div>
            <div class="gear-body">
            {(!where_text.is_empty()).then(|| view! { <p class="muted" data-testid="gear-placement">{tr("Emplacement")}" : "{where_text.clone()}</p> })}
            <div class="form-grid">
                {field("name", tr("Nom"), it.name.clone(), |i, t| i.name = t)}
                {field("mfr", tr("Fabricant"), it.mfr.clone(), |i, t| i.mfr = t)}
                {field("model", tr("Mod\u{e8}le"), it.model.clone(), |i, t| i.model = t)}
                {field("group", tr("Groupe"), it.group.clone(), |i, t| i.group = t)}
                {field("ip", tr("Adresse IP"), it.ip.clone(), |i, t| i.ip = t)}
                {field("notes", tr("Notes"), it.notes.clone(), |i, t| i.notes = t)}
                {field("draw-w", tr("Puissance absorb\u{e9}e (W)"), power_text(&it, |p| p.draw_w), |i, t| set_power(i, |p| p.draw_w = watts(&t)))}
                {field("cap-w", tr("Puissance fournie (W)"), power_text(&it, |p| p.capacity_w), |i, t| set_power(i, |p| p.capacity_w = watts(&t)))}
                {field("power-src", tr("Source des puissances"), it.power.as_ref().map(|p| p.source.clone()).unwrap_or_default(), |i, t| set_power(i, |p| p.source = t))}
                {ident("serial", tr("Num\u{e9}ro de s\u{e9}rie"), idn.serial.clone(), |i, t| i.serial = t)}
                {ident("asset", tr("Asset ID"), idn.asset_id.clone(), |i, t| i.asset_id = t)}
                {ident("firmware", tr("Micrologiciel"), idn.firmware.clone(), |i, t| i.firmware = t)}
                {ident("image", tr("Image (fichier ou lien)"), idn.image.clone(), |i, t| i.image = t)}
                {phys("weight", tr("Poids (g)"), opt_text(ph.weight_g), |p, t| { p.weight_g = num(t)?; Ok(()) })}
                {phys("width", tr("Largeur (mm)"), opt_text(ph.width_mm), |p, t| { p.width_mm = num(t)?; Ok(()) })}
                {phys("height", tr("Hauteur (mm)"), opt_text(ph.height_mm), |p, t| { p.height_mm = num(t)?; Ok(()) })}
                {phys("depth", tr("Profondeur (mm)"), opt_text(ph.depth_mm), |p, t| { p.depth_mm = num(t)?; Ok(()) })}
                {phys("rack-u", tr("Hauteur en U"), opt_text(ph.rack_u), |p, t| { p.rack_u = num(t)?.map(|n| u16::try_from(n).map_err(|_| "Hauteur en U trop grande.".to_string())).transpose()?; Ok(()) })}
                {phys("clear-front", tr("D\u{e9}gagement avant (mm)"), opt_text(ph.clearance_front_mm), |p, t| { p.clearance_front_mm = num(t)?; Ok(()) })}
                {phys("clear-rear", tr("D\u{e9}gagement arri\u{e8}re (mm)"), opt_text(ph.clearance_rear_mm), |p, t| { p.clearance_rear_mm = num(t)?; Ok(()) })}
                {phys("mounting", tr("Montage"), ph.mounting.clone(), |p, t| { p.mounting = t.into(); Ok(()) })}
                {phys("orientation", tr("Orientation"), ph.orientation.clone(), |p, t| { p.orientation = t.into(); Ok(()) })}
                {phys("cooling", tr("Refroidissement"), ph.cooling.clone(), |p, t| { p.cooling = t.into(); Ok(()) })}
                {phys("phys-src", tr("Source des dimensions"), ph.source.clone(), |p, t| { p.source = t.into(); Ok(()) })}
                {field("datasheet", tr("Fiche technique (fichier ou lien)"), it.datasheet.clone(), |i, t| i.datasheet = t.trim().to_string())}
            </div>
            <fieldset class="gear-standards" data-testid="gear-standards"><legend>{tr("Normes d\u{e9}clar\u{e9}es")}</legend>{standards}</fieldset>
            {mods}
            {routing}
            {it.library.as_ref().map(|l| view! { <crate::library_fix_ui::LibraryFix model=l.model.clone()
                on_change=Callback::new(move |()| lib_rev.update(|r| *r += 1)) /> })}
            <section>
                <div class="card-head"><h3>{tr("Ajouter un module")}</h3></div>
                <div class="gear-line" data-testid="gear-new-module">
                    <label class="grow">{tr("Nom du module")}<input data-testid="gear-nm-name"
                        prop:value=move || nm_name.get() on:input=move |e| nm_name.set(event_target_value(&e)) /></label>
                    <label>{tr("Pr\u{e9}fixe")}<input data-testid="gear-nm-prefix"
                        prop:value=move || nm_prefix.get() on:input=move |e| nm_prefix.set(event_target_value(&e)) /></label>
                    <label>{tr("Nombre de ports")}<input inputmode="numeric" data-testid="gear-nm-count"
                        prop:value=move || nm_count.get() on:input=move |e| nm_count.set(event_target_value(&e)) /></label>
                    <label class="grow">{tr("Signal")}<input placeholder=tr("XLR analog, SDI, Dante\u{2026}") data-testid="gear-nm-signal"
                        prop:value=move || nm_signal.get() on:input=move |e| nm_signal.set(event_target_value(&e)) /></label>
                    <label>{tr("Sens")}<select data-testid="gear-nm-dir" on:change=move |e| nm_dir.set(event_target_value(&e))>
                        {[Dir::In, Dir::Out, Dir::Io].into_iter().map(|d| view! {
                            <option value=d.code() selected=move || nm_dir.get() == d.code()>{dir_text(d)}</option>
                        }).collect_view()}
                    </select></label>
                    <label>{tr("Connecteur")}<input data-testid="gear-nm-conn"
                        prop:value=move || nm_conn.get() on:input=move |e| nm_conn.set(event_target_value(&e)) /></label>
                    <button type="button" class="btn" data-testid="gear-add-module" on:click=add_module>{tr("Ajouter le module")}</button>
                </div>
            </section>
            </div>
        }
        .into_any()
    };

    // Patch list under the device: a new patch is a row under the table.
    let patches = move || {
        let g = gear();
        let list = g.patch_list();
        let (none, free) = (list.is_empty(), g.unpatched().len());
        let rows = list
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                view! {
                    <tr><td>{r.from_item}</td><td class="mono">{r.from_port}</td>
                        <td>{r.to_item}</td><td class="mono">{r.to_port}</td>
                        <td>{r.signal}</td><td class="mono">{r.cable}</td>
                        <td class="end"><button type="button" class="btn ghost" aria-label=tr("Retirer le patch") title=tr("Retirer le patch")
                            on:click=move |_| { apply(&|g| { g.remove_patch(i); Ok(()) }); }>{"\u{d7}"}</button></td></tr>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Liste de patch")}</h2>
                <span class="muted grow" data-testid="gear-free">{format!("{} {}", free, tr("ports non patch\u{e9}s"))}</span>
                <button type="button" class="btn" data-testid="gear-export" disabled=move || none || ctl.busy.get()
                    on:click=move |_| ctl.on_export_gear.run(())>{tr("Exporter (CSV)")}</button>
            </div>
            {move || ctl.gear_export.get().map(|r| match r {
                Ok(r) => view! { <p class="gear-note" data-testid="gear-export-result"><span class="chip ok">{tr("Export \u{e9}crit")}</span>" "<span class="mono">{r.path}</span></p> }.into_any(),
                Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
            })}
            <div class="table-page">
                <table class="table" data-testid="gear-patch-list">
                    <thead><tr><th>{tr("De")}</th><th>{tr("Port")}</th><th>{tr("Vers")}</th><th>{tr("Port")}</th><th>{tr("Signal")}</th><th>{tr("C\u{e2}ble")}</th><th></th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
                {none.then(|| view! { <p class="muted gear-note">{tr("Aucun patch. Choisissez deux ports ci-dessous.")}</p> })}
            </div>
            <div class="gear-line gear-add" data-testid="gear-patch-form">
                {picker("gear-p-from", tr("De"), tr("De\u{2026}"), port_options(&g, |d| d != Dir::In), p_from)}
                {picker("gear-p-to", tr("Vers"), tr("Vers\u{2026}"), port_options(&g, |d| d != Dir::Out), p_to)}
                <input class="field" placeholder=tr("C\u{e2}ble (optionnel)") aria-label=tr("C\u{e2}ble") data-testid="gear-p-cable"
                    prop:value=move || p_cable.get() on:input=move |e| p_cable.set(event_target_value(&e)) />
                <button type="button" class="btn primary" data-testid="gear-add-patch"
                    disabled=move || p_from.with(String::is_empty) || p_to.with(String::is_empty)
                    on:click=add_patch>{tr("Patcher")}</button>
            </div>
        }
    };

    let right = move || {
        let g = gear();
        let adapters: Vec<_> = gear_link::adapters(&g).into_iter().collect();
        let none = adapters.is_empty();
        let adapters = adapters
            .into_iter()
            .map(|(n, c)| view! { <li>{format!("{c} \u{d7} {n}")}</li> })
            .collect_view();
        let subs: Vec<_> = diagram::all_sub_diagrams(&gear_link::wires(&g))
            .into_iter()
            .map(|d| {
                let lines = d.groups.iter().map(|gr| view! {
                    <li><span>{format!("{} \u{2192} {}", gr.from_device, gr.to_device)}</span>
                        <span class="muted">{format!("{} : {}", gr.family.label(), gr.wires.join(", "))}</span></li>
                }).collect_view();
                view! { <h3>{d.diagram.label()}</h3><ul class="gear-list">{lines}</ul> }
            })
            .collect();
        let no_subs = subs.is_empty();
        view! {
            <section>
                <h3>{tr("Patch en bloc")}</h3>
                <crate::components::Help text=tr("Patch en bloc : module \u{e0} module, port par port.") />
                {picker("gear-b-from", tr("Module source"), tr("Module source\u{2026}"), module_options(&g), b_from)}
                {picker("gear-b-to", tr("Module destination"), tr("Module destination\u{2026}"), module_options(&g), b_to)}
                <button type="button" class="btn" data-testid="gear-bulk"
                    disabled=move || b_from.with(String::is_empty) || b_to.with(String::is_empty)
                    on:click=bulk>{tr("Patcher en bloc")}</button>
            </section>
            <section>
                <h3>{tr("Adaptateurs \u{e0} pr\u{e9}voir")}</h3>
                <ul class="gear-list" data-testid="gear-adapters">{adapters}</ul>
                {none.then(|| view! { <p class="muted">{tr("Aucun")}</p> })}
            </section>
            <section data-testid="gear-subdiagrams">
                {no_subs.then(|| view! { <h3>{tr("Sous-sch\u{e9}mas")}</h3><p class="muted">{tr("Ils apparaissent avec les premiers patchs.")}</p> })}
                {subs.into_iter().collect_view()}
            </section>
        }
    };

    view! {
        <div class="concept-ws gear-ws" data-testid="section-gear">
            <div class="cw-pane cw-left">{left}</div>
            <div class="gear-main">
                <div class="cw-pane">{centre}
                    {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="gear-error">{e}</p> })}
                    {move || ctl.gear_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
                </div>
                <div class="cw-pane">{patches}
                    <div class="pane-head"><h2>{tr("Sch\u{e9}ma de patch")}</h2>
                        <button type="button" class="btn" data-testid="gear-export-diagrams" disabled=move || ctl.busy.get()
                            on:click=move |_| ctl.on_export_diagrams.run(false)>{tr("Exporter (SVG)")}</button>
                        <button type="button" class="btn" data-testid="gear-export-diagrams-pdf" disabled=move || ctl.busy.get()
                            on:click=move |_| ctl.on_export_diagrams.run(true)>{tr("Exporter (PDF)")}</button></div>
                    <crate::diagram_ui::PowerLoads gear=Signal::derive(gear) />
                    <button type="button" class="btn ghost" data-testid="diagram-undo"
                        disabled=move || dg_history.with(Vec::is_empty)
                        on:click=move |_| undo.run(())>{tr("Annuler la derni\u{e8}re modification")}</button>
                    <label class="check"><input type="checkbox" data-testid="diagram-move-group"
                        prop:checked=move || move_group.get() on:change=move |e| move_group.set(event_target_checked(&e)) />
                        {tr("D\u{e9}placer le groupe ensemble")}</label>
                    <div class="dg-wrap">
                    <crate::diagram_palette::DiagramPalette equipment=equipment.into()
                        on_place=Callback::new(on_place) />
                    <crate::diagram_ui::PatchDiagram gear=Signal::derive(gear) tab=dg_tab
                        on_drop=Callback::new(move |(e, d, x, y): (String, String, i32, i32)| place_at(e, d, x, y))
                        on_move=Callback::new(move |(d, id, x, y): (String, String, i32, i32)| {
                            if !move_group.get_untracked() {
                                apply(&|g| g.set_diagram_pos(&d, &id, x, y));
                                return;
                            }
                            apply(&|g| {
                                let names: BTreeMap<String, String> = g.items.iter().map(|i| (i.id.clone(), i.name.clone())).collect();
                                let subs = crate::diagram_ui::subs_of(g);
                                let sub = subs.iter().find(|s| s.diagram.label() == d).ok_or("Sch\u{e9}ma introuvable.")?;
                                let pins = g.diagram_pos.get(&d).cloned().unwrap_or_default();
                                let now: BTreeMap<String, (i32, i32)> = cablepath_library::layout::layout_with(sub, &names, &pins)
                                    .nodes.into_iter().map(|n| (n.id, (n.x, n.y))).collect();
                                g.move_group(&d, &id, x, y, &now).map(|_| ())
                            });
                        })
                        on_reset=Callback::new(move |d: String| {
                            apply(&|g| { g.clear_diagram_pos(&d); Ok(()) });
                        })
                        on_connect=Callback::new(move |(ai, ap, bi, bp): (String, String, String, String)| {
                            let dir_of = |i: &str, p: &str| gear().item(i).and_then(|it| it.port(p).map(|(_, p)| p.dir));
                            let (from, to) = if dir_of(&ai, &ap) == Some(cablepath_gear::Dir::In) {
                                ((bi, bp), (ai, ap))
                            } else {
                                ((ai, ap), (bi, bp))
                            };
                            let end = |(item, port): (String, String)| cablepath_gear::End { item, port };
                            apply(&|g| gear_link::patch(g, end(from.clone()), end(to.clone()), "").map(|_| ()));
                        })
                        on_delete=Callback::new(move |s: crate::diagram_ui::Sel| {
                            apply(&|g| {
                                match &s {
                                    crate::diagram_ui::Sel::Node(d, id) => gear_link::remove_from_diagram(g, *d, id),
                                    crate::diagram_ui::Sel::Link(a, b, f) => gear_link::remove_link(g, a, b, *f),
                                }
                                Ok(())
                            });
                        })
                        on_undo=undo />
                    </div>
                </div>
            </div>
            <div class="cw-pane cw-right split-side">{right}</div>
        </div>
    }
    .into_any()
}
