//! Gear page (System Design): equipment items with modules and ports, patches
//! between ports, a patch list and its CSV. The model and every rule are
//! `cablepath-gear`; this page edits it and saves the document with the
//! project. A bulk patch joins two modules port by port, like GearConnect.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::{Dir, End, Gear, Item, numbered_ports, patch_list_csv};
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

fn opts(v: Vec<(String, String)>) -> impl IntoView {
    v.into_iter()
        .map(|(val, label)| view! { <option value=val>{label}</option> })
        .collect_view()
}

#[component]
pub fn GearSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-gear">
                <div class="page-head"><h2>{tr("\u{c9}quipement et patch")}</h2></div>
                <p class="muted" data-testid="gear-no-project">{tr("Ouvrez un projet pour g\u{e9}rer son \u{e9}quipement et ses patchs.")}</p>
            </div>
        }
        .into_any();
    };
    let gear = move || parse(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // Apply a change; show its refusal, or save the result.
    // Returns whether the change was accepted.
    let apply = move |f: &dyn Fn(&mut Gear) -> Result<(), String>| -> bool {
        let mut g = gear();
        match f(&mut g) {
            Ok(()) => {
                err.set(None);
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
    let sel = RwSignal::new(SELECTED.with(|s| s.borrow().clone()));
    let pick = move |id: String| {
        SELECTED.with(|s| *s.borrow_mut() = id.clone());
        sel.set(id);
    };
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
    let lib_id = RwSignal::new(String::new());
    let lib_name = RwSignal::new(String::new());

    let add_item = move |_| {
        let (id, name) = (ni_id.get_untracked(), ni_name.get_untracked());
        if apply(&|g| g.add_item(&id, &name)) {
            pick(id.trim().to_string());
            ni_id.set(String::new());
            ni_name.set(String::new());
        }
    };
    let add_lib = move |_| {
        let (id, name, model) = (
            lib_id.get_untracked(),
            lib_name.get_untracked(),
            lib_model.get_untracked(),
        );
        let cards = lib_cards.get_untracked();
        let lens = Some(lib_lens.get_untracked()).filter(|l| !l.is_empty());
        if apply(&|g| gear_link::place_device(g, &id, &name, &model, cards.clone(), lens.clone())) {
            pick(id.trim().to_string());
            lib_id.set(String::new());
            lib_name.set(String::new());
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
        apply(&|g| gear_link::patch(g, a.clone(), b.clone(), &cable).map(|_| ()));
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
        let rows = g
            .items
            .iter()
            .map(|i| {
                let id = i.id.clone();
                let id2 = id.clone();
                let n: usize = i.modules.iter().map(|m| m.ports.len()).sum();
                view! {
                    <li><button type="button" class="btn grow" data-testid=format!("gear-item-{id}")
                        aria-current=move || (sel.get() == id2).then_some("true")
                        on:click=move |_| pick(id.clone())>{format!("{} \u{b7} {}", i.name, n)}</button></li>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Appareils")}</h2></div>
            <ul class="cw-list" data-testid="gear-items">{rows}</ul>
            <div class="concept-rows">
                <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="gear-ni-id"
                    prop:value=move || ni_id.get() on:input=move |e| ni_id.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="gear-ni-name"
                    prop:value=move || ni_name.get() on:input=move |e| ni_name.set(event_target_value(&e)) />
                <div class="concept-row">
                    <button type="button" class="btn" data-testid="gear-add-item" on:click=add_item>{tr("Ajouter l\u{2019}appareil")}</button>
                    <button type="button" class="btn" data-testid="gear-del-item"
                        on:click=move |_| { let id = current(); apply(&|g| { g.remove_item(&id); Ok(()) }); pick(String::new()); }>{tr("Supprimer")}</button>
                </div>
            </div>
            {move || {
                let models = gear_link::models();
                let chosen = models.iter().find(|m| m.id == lib_model.get()).cloned();
                let details = chosen.map(|m| {
                    let slots = m.slots.iter().map(|sl| {
                        let sid = sl.id.clone();
                        let choices = m.cards.iter().filter(|c| sl.accepts.contains(&c.tag))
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
                    <div class="pane-head"><h2>{tr("Biblioth\u{e8}que")}</h2></div>
                    <div class="concept-rows" data-testid="gear-lib">
                        <select class="field" aria-label=tr("Mod\u{e8}le") data-testid="gear-lib-model"
                            on:change=move |e| { lib_model.set(event_target_value(&e)); lib_cards.set(BTreeMap::new()); lib_lens.set(String::new()); }>
                            <option value="">{tr("Mod\u{e8}le\u{2026}")}</option>
                            {models.iter().map(|m| view! { <option value=m.id.clone()>{format!("{} \u{b7} {}", m.manufacturer, m.name)}</option> }).collect_view()}
                        </select>
                        {details}
                        <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="gear-lib-id"
                            prop:value=move || lib_id.get() on:input=move |e| lib_id.set(event_target_value(&e)) />
                        <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="gear-lib-name"
                            prop:value=move || lib_name.get() on:input=move |e| lib_name.set(event_target_value(&e)) />
                        <button type="button" class="btn" data-testid="gear-lib-add" on:click=add_lib>{tr("Ajouter depuis la biblioth\u{e8}que")}</button>
                    </div>
                }
            }}
        }
    };

    let centre = move || {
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
                <label class="field">{label}
                    <input data-testid=format!("gear-f-{what}") prop:value=v
                        on:change=move |e| { let t = event_target_value(&e); let id = id.clone();
                            apply(&|g| { if let Some(i) = g.items.iter_mut().find(|i| i.id == id) { set(i, t.clone()); } Ok(()) }); } />
                </label>
            }
        };
        let mods = it
            .modules
            .iter()
            .map(|m| {
                let (iid, mid) = (it.id.clone(), m.id.clone());
                let ports = m
                    .ports
                    .iter()
                    .map(|p| {
                        view! { <tr><td class="mono">{p.id.clone()}</td><td>{p.label.clone()}</td><td>{p.signal.clone()}</td><td class="mono">{p.dir.code()}</td><td>{p.connector.clone()}</td></tr> }
                    })
                    .collect_view();
                view! {
                    <div data-testid=format!("gear-module-{}", m.id)>
                        <div class="pane-head"><h2>{format!("{} \u{b7} {}", m.id, m.name)}</h2>
                            <button type="button" class="btn" on:click=move |_| { let (i, m) = (iid.clone(), mid.clone()); apply(&|g| { g.remove_module(&i, &m); Ok(()) }); }>{tr("Supprimer")}</button></div>
                        <table class="grid"><tbody>{ports}</tbody></table>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{it.name.clone()}</h2></div>
            <div class="concept-rows">
                {field("name", tr("Nom"), it.name.clone(), |i, t| i.name = t)}
                {field("mfr", tr("Fabricant"), it.mfr.clone(), |i, t| i.mfr = t)}
                {field("model", tr("Mod\u{e8}le"), it.model.clone(), |i, t| i.model = t)}
                {field("group", tr("Groupe"), it.group.clone(), |i, t| i.group = t)}
                {field("ip", tr("Adresse IP"), it.ip.clone(), |i, t| i.ip = t)}
                {field("notes", tr("Notes"), it.notes.clone(), |i, t| i.notes = t)}
            </div>
            {mods}
            <div class="pane-head"><h2>{tr("Ajouter un module")}</h2></div>
            <div class="concept-rows" data-testid="gear-new-module">
                <input class="field" placeholder=tr("Nom du module") aria-label=tr("Nom du module") data-testid="gear-nm-name"
                    prop:value=move || nm_name.get() on:input=move |e| nm_name.set(event_target_value(&e)) />
                <div class="concept-row">
                    <input class="field" placeholder=tr("Pr\u{e9}fixe") aria-label=tr("Pr\u{e9}fixe") data-testid="gear-nm-prefix"
                        prop:value=move || nm_prefix.get() on:input=move |e| nm_prefix.set(event_target_value(&e)) />
                    <input class="field" inputmode="numeric" aria-label=tr("Nombre de ports") data-testid="gear-nm-count"
                        prop:value=move || nm_count.get() on:input=move |e| nm_count.set(event_target_value(&e)) />
                </div>
                <input class="field" placeholder=tr("Signal (XLR analog, SDI, Dante...)") aria-label=tr("Signal") data-testid="gear-nm-signal"
                    prop:value=move || nm_signal.get() on:input=move |e| nm_signal.set(event_target_value(&e)) />
                <div class="concept-row">
                    <select class="field" aria-label=tr("Sens") data-testid="gear-nm-dir" on:change=move |e| nm_dir.set(event_target_value(&e))>
                        <option value="in">{tr("Entr\u{e9}e")}</option><option value="out">{tr("Sortie")}</option><option value="io">{tr("Bidirectionnel")}</option>
                    </select>
                    <input class="field" placeholder=tr("Connecteur") aria-label=tr("Connecteur") data-testid="gear-nm-conn"
                        prop:value=move || nm_conn.get() on:input=move |e| nm_conn.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="gear-add-module" on:click=add_module>{tr("Ajouter le module")}</button>
            </div>
        }
        .into_any()
    };

    let right = move || {
        let g = gear();
        let rows = g
            .patch_list()
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                view! {
                    <tr><td>{format!("{} {}", r.from_item, r.from_port)}</td><td>{format!("{} {}", r.to_item, r.to_port)}</td>
                        <td>{r.signal}</td><td class="mono">{r.cable}</td>
                        <td><button type="button" class="btn" aria-label=tr("Retirer le patch")
                            on:click=move |_| { apply(&|g| { g.remove_patch(i); Ok(()) }); }>{"\u{d7}"}</button></td></tr>
                }
            })
            .collect_view();
        let csv = patch_list_csv(&g.patch_list());
        let free = g.unpatched().len();
        let adapters = gear_link::adapters(&g)
            .into_iter()
            .map(|(n, c)| view! { <li>{format!("{c} \u{d7} {n}")}</li> })
            .collect_view();
        let subs = diagram::all_sub_diagrams(&gear_link::wires(&g))
            .into_iter()
            .map(|d| {
                let lines = d.groups.iter().map(|gr| view! {
                    <li>{format!("{} \u{2192} {} \u{b7} {} \u{b7} {}", gr.from_device, gr.to_device, gr.family.label(), gr.wires.join(", "))}</li>
                }).collect_view();
                view! { <h3>{d.diagram.label()}</h3><ul class="cw-list">{lines}</ul> }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Patch")}</h2></div>
            <div class="concept-rows" data-testid="gear-patch-form">
                <select class="field" aria-label=tr("De") data-testid="gear-p-from" on:change=move |e| p_from.set(event_target_value(&e))>
                    <option value="">{tr("De\u{2026}")}</option>{opts(port_options(&g, |d| d != Dir::In))}</select>
                <select class="field" aria-label=tr("Vers") data-testid="gear-p-to" on:change=move |e| p_to.set(event_target_value(&e))>
                    <option value="">{tr("Vers\u{2026}")}</option>{opts(port_options(&g, |d| d != Dir::Out))}</select>
                <input class="field" placeholder=tr("C\u{e2}ble (optionnel)") aria-label=tr("C\u{e2}ble") data-testid="gear-p-cable"
                    prop:value=move || p_cable.get() on:input=move |e| p_cable.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="gear-add-patch" on:click=add_patch>{tr("Patcher")}</button>
                <p class="muted small">{tr("Patch en bloc : module \u{e0} module, port par port.")}</p>
                <select class="field" aria-label=tr("Module source") data-testid="gear-b-from" on:change=move |e| b_from.set(event_target_value(&e))>
                    <option value="">{tr("Module source\u{2026}")}</option>{opts(module_options(&g))}</select>
                <select class="field" aria-label=tr("Module destination") data-testid="gear-b-to" on:change=move |e| b_to.set(event_target_value(&e))>
                    <option value="">{tr("Module destination\u{2026}")}</option>{opts(module_options(&g))}</select>
                <button type="button" class="btn" data-testid="gear-bulk" on:click=bulk>{tr("Patcher en bloc")}</button>
            </div>
            <div class="pane-head"><h2>{tr("Liste de patch")}</h2></div>
            <table class="grid" data-testid="gear-patch-list"><tbody>{rows}</tbody></table>
            <p class="muted small" data-testid="gear-free">{format!("{} {}", free, tr("ports non patch\u{e9}s"))}</p>
            <div class="pane-head"><h2>{tr("Adaptateurs \u{e0} pr\u{e9}voir")}</h2></div>
            <ul class="cw-list" data-testid="gear-adapters">{adapters}</ul>
            <div class="pane-head"><h2>{tr("Sous-sch\u{e9}mas")}</h2></div>
            <div data-testid="gear-subdiagrams">{subs}</div>
            <textarea class="field mono" readonly rows="6" data-testid="gear-csv" aria-label="CSV">{csv}</textarea>
        }
    };

    view! {
        <div class="concept-ws gear-ws" data-testid="section-gear">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane">{centre}
                <div class="pane-head"><h2>{tr("Sch\u{e9}ma de patch")}</h2></div>
                <crate::diagram_ui::PatchDiagram gear=Signal::derive(gear) />
                {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="gear-error">{e}</p> })}
                {move || ctl.gear_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <div class="cw-pane cw-right">{right}</div>
        </div>
    }
    .into_any()
}
