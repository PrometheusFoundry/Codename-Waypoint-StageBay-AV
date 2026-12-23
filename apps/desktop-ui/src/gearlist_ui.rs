//! Gear list page (Documentation): cases with their equipment, cable bundles, the spare
//! percentage, and the merged list counted from the equipment (AV OFFICE parity A32 to A36,
//! slice D, ADR-0014). The model and every rule are `cablepath-gearlist`. No deliveries or
//! logistics. A weight or length that is not typed stays empty.

use crate::i18n::tr;
use crate::keep_focus::restore;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_gearlist::{Content, GearList, Row, Severity, part_label};
use cablepath_ledwall::LedProject;
use leptos::prelude::*;

thread_local! {
    /// The chosen case survives the page being rebuilt (it is not saved in the project).
    static SELECTED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn parse<T: serde::de::DeserializeOwned + Default>(doc: Option<String>) -> T {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

fn num<T: std::str::FromStr>(s: &str) -> Option<T> {
    s.trim().parse().ok()
}

/// Optional number: empty text is "not stated", anything else must parse.
fn opt_num<T: std::str::FromStr>(s: &str) -> Result<Option<T>, ()> {
    if s.trim().is_empty() {
        Ok(None)
    } else {
        num(s).map(Some).ok_or(())
    }
}

/// First free id for a new bundle: two bundles can share a name and differ in length.
fn next_bundle_id(l: &GearList) -> String {
    (1..)
        .map(|n| format!("b{n}"))
        .find(|id| l.bundles.iter().all(|b| b.id != *id))
        .unwrap_or_default()
}

/// Kilograms with decimals in the field, grams in the document. Empty is "not stated".
fn grams(text: &str) -> Result<Option<u32>, ()> {
    match opt_num::<f64>(&text.replace(',', "."))? {
        None => Ok(None),
        Some(k) if (0.0..100_000.0).contains(&k) => Ok(Some((k * 1000.0).round() as u32)),
        Some(_) => Err(()),
    }
}

fn kg(g: u32) -> String {
    crate::i18n::decimal((f64::from(g) / 1000.0).to_string())
}

#[component]
pub fn GearListSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-gearlist">
                <crate::components::NeedProject testid="gearlist-no-project" text=tr("Ouvrez un projet pour pr\u{e9}parer sa liste de mat\u{e9}riel.") />
            </div>
        }
        .into_any();
    };
    let list = move || parse::<GearList>(ctl.gear_list.get());
    let gear = move || parse::<Gear>(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let apply = move |f: &dyn Fn(&mut GearList, &Gear) -> Result<(), String>| -> bool {
        let mut l = parse::<GearList>(ctl.gear_list.get_untracked());
        let g = parse::<Gear>(ctl.gear.get_untracked());
        let done =
            f(&mut l, &g).and_then(|()| serde_json::to_string(&l).map_err(|e| e.to_string()));
        match done {
            Ok(j) => {
                err.set(None);
                ctl.on_set_gear_list.run(Some(j));
                true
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
        err.set(None);
        sel.set(id);
    };
    // The shown case: the chosen one, else the first.
    let current = move || {
        let (l, want) = (list(), sel.get());
        l.case(&want)
            .or_else(|| l.cases.first())
            .map(|c| c.id.clone())
            .unwrap_or_default()
    };
    let here = move || untrack(current);
    // Which way of adding cases the form shows.
    let way = RwSignal::new("one".to_string());
    let nc_name = RwSignal::new(String::new());
    let nc_kind = RwSignal::new(String::new());
    let nb_name = RwSignal::new(String::new());
    let nb_color = RwSignal::new(String::new());
    let nb_len = RwSignal::new(String::new());
    let nb_count = RwSignal::new("1".to_string());
    let who = RwSignal::new(String::new());
    let nr_prefix = RwSignal::new(String::new());
    let nr_range = RwSignal::new(String::new());
    let rk_pick = RwSignal::new(String::new());
    let led_wall = RwSignal::new(String::new());
    let led_per = RwSignal::new(String::new());
    let led_prefix = RwSignal::new("LED".to_string());
    let nl_device = RwSignal::new(String::new());
    let nl_text = RwSignal::new(String::new());
    let nl_qty = RwSignal::new("1".to_string());

    // The name is also the case's mark in the exported list, so two cases cannot share one.
    let add_case = move |_| {
        let (name, kind) = (nc_name.get_untracked(), nc_kind.get_untracked());
        if apply(&|l, _| l.add_case(&name, &name, &kind)) {
            pick(name.trim().to_string());
            nc_name.set(String::new());
        }
    };
    let add_range = move |_| {
        let (prefix, range) = (nr_prefix.get_untracked(), nr_range.get_untracked());
        if apply(&|l, _| l.add_numbered_cases(&prefix, &range, "").map(|_| ())) {
            nr_range.set(String::new());
        }
    };
    let add_rack_case = move |_| {
        let id = rk_pick.get_untracked();
        let racks: cablepath_rack::Racks = parse(ctl.racks.get_untracked());
        if apply(&|l, g| l.add_rack_case(&racks, &id, g)) {
            pick(format!("rack-{id}"));
        }
    };
    let add_led_cases = move |_| {
        let led: Option<LedProject> = ctl
            .led_project
            .get_untracked()
            .and_then(|j| serde_json::from_str(&j).ok());
        let Some(led) = led else {
            err.set(Some(tr("Aucun mur LED dans le projet.").into()));
            return;
        };
        let Ok(idx) = led_wall.get_untracked().parse::<usize>() else {
            err.set(Some(tr("Choisissez un mur LED.").into()));
            return;
        };
        let Some(wall) = led.walls.get(idx) else {
            err.set(Some(tr("Choisissez un mur LED.").into()));
            return;
        };
        let Some(per) = num::<u32>(&led_per.get_untracked()) else {
            err.set(Some(tr("Entrez le nombre de dalles par caisse.").into()));
            return;
        };
        let label = led
            .panel_types
            .get(wall.panel_type)
            .map(|p| format!("{} {}", p.mfr, p.name).trim().to_string())
            .unwrap_or_else(|| tr("Dalle LED").to_string());
        let (tiles, prefix) = (wall.panel_count(), led_prefix.get_untracked());
        if apply(&|l, _| l.add_led_cases(&label, tiles, per, &prefix).map(|_| ())) {
            pick(format!("{}-1", prefix.trim()));
        }
    };
    let add_bundle = move |_| {
        let (name, color) = (nb_name.get_untracked(), nb_color.get_untracked());
        let (Ok(len), Some(count)) = (
            opt_num::<f64>(&nb_len.get_untracked().replace(',', ".")),
            num::<u32>(&nb_count.get_untracked()),
        ) else {
            err.set(Some(
                tr("Longueur (m) et nombre doivent \u{ea}tre des nombres.").into(),
            ));
            return;
        };
        let len_mm = len.map(|m| (m * 1000.0).round() as u32);
        if apply(&|l, _| l.add_bundle(&next_bundle_id(l), &name, &color, len_mm, count)) {
            for s in [nb_name, nb_color, nb_len] {
                s.set(String::new());
            }
            nb_count.set("1".into());
        }
    };
    let add_line = move |_| {
        let case = here();
        let device = nl_device.get_untracked();
        let content = if device.is_empty() {
            Content::Free(nl_text.get_untracked().trim().to_string())
        } else {
            Content::Device(device)
        };
        let Some(qty) = num::<u32>(&nl_qty.get_untracked()) else {
            err.set(Some(
                tr("La quantit\u{e9} doit \u{ea}tre un nombre.").into(),
            ));
            return;
        };
        if apply(&|l, g| l.add_line(&case, content.clone(), qty, g)) {
            nl_text.set(String::new());
            nl_device.set(String::new());
            nl_qty.set("1".into());
        }
    };

    let cases = move || {
        let l = list();
        let none = l.cases.is_empty();
        let rows = l
            .cases
            .iter()
            .map(|c| {
                let (id, id2) = (c.id.clone(), c.id.clone());
                let weight = c.weight_g.map(|w| format!("{} kg", kg(w)));
                view! {
                    <li><button type="button" class="nav-row" data-testid=format!("case-item-{id}")
                        aria-current=move || (current() == id2).then_some("true")
                        on:click=move |_| pick(id.clone())>
                        <span>{c.name.clone()}</span>
                        <span class="muted">{weight.unwrap_or_else(|| tr("sans poids").to_string())}</span>
                    </button></li>
                }
            })
            .collect_view();
        view! {
            <ul class="gear-items" data-testid="case-list">{rows}</ul>
            {none.then(|| view! { <p class="muted" data-testid="case-empty">{tr("Aucune caisse. Ajoutez la premi\u{e8}re ci-dessous.")}</p> })}
        }
    };
    let rack_opts = move || {
        parse::<cablepath_rack::Racks>(ctl.racks.get())
            .racks
            .into_iter()
            .map(|r| {
                let id = r.id.clone();
                view! { <option value=r.id selected=move || rk_pick.get() == id>{r.name}</option> }
            })
            .collect_view()
    };
    let wall_opts = move || {
        ctl.led_project
            .get()
            .and_then(|j| serde_json::from_str::<LedProject>(&j).ok())
            .iter()
            .flat_map(|p| p.walls.iter().enumerate())
            .map(|(i, w)| {
                let v = i.to_string();
                view! { <option value=v.clone() selected=move || led_wall.get() == v>{format!("{}, {} {}", w.name, w.panel_count(), tr("dalles"))}</option> }
            })
            .collect_view()
    };
    let is = move |w: &'static str| move || way.get() != w;
    let forms = view! {
        <div class="side-form">
            <label class="wide">{tr("Ajouter")}<select class="field" data-testid="case-way" on:change=move |e| way.set(event_target_value(&e))>
                {[("one", tr("Une caisse")), ("range", tr("Une plage num\u{e9}rot\u{e9}e")), ("rack", tr("Une baie du projet")), ("led", tr("Les dalles d\u{2019}un mur LED"))]
                    .into_iter().map(|(v, t)| view! { <option value=v selected=move || way.get() == v>{t}</option> }).collect_view()}
            </select></label>
        </div>
        <div class="side-form" data-testid="case-form" hidden=is("one")>
            <label class="wide">{tr("Nom")}<input class="field" data-testid="case-nc-name"
                prop:value=move || nc_name.get() on:input=move |e| nc_name.set(event_target_value(&e)) /></label>
            <label class="wide">{tr("Type")}<input class="field" placeholder=tr("Rack, malle\u{2026}") data-testid="case-nc-kind"
                prop:value=move || nc_kind.get() on:input=move |e| nc_kind.set(event_target_value(&e)) /></label>
            <button type="button" class="btn wide" data-testid="case-add" disabled=move || nc_name.with(|n| n.trim().is_empty())
                on:click=add_case>{tr("Ajouter la caisse")}</button>
        </div>
        <div class="side-form" data-testid="case-range-form" hidden=is("range")>
            <label>{tr("Pr\u{e9}fixe")}<input class="field" placeholder=tr("Caisse") data-testid="case-range-prefix"
                prop:value=move || nr_prefix.get() on:input=move |e| nr_prefix.set(event_target_value(&e)) /></label>
            <label>{tr("Num\u{e9}ros")}<input class="field" placeholder="1-20" data-testid="case-range"
                prop:value=move || nr_range.get() on:input=move |e| nr_range.set(event_target_value(&e)) /></label>
            <button type="button" class="btn wide" data-testid="case-range-add"
                disabled=move || nr_prefix.with(|n| n.trim().is_empty()) || nr_range.with(|n| n.trim().is_empty())
                on:click=add_range>{tr("Ajouter les caisses")}</button>
        </div>
        <div class="side-form" hidden=is("rack")>
            <label class="wide">{tr("Baie")}<select class="field" data-testid="case-rack-pick" on:change=move |e| rk_pick.set(event_target_value(&e))>
                <option value="" selected=move || rk_pick.with(String::is_empty)>{tr("Choisir\u{2026}")}</option>{rack_opts}</select></label>
            <button type="button" class="btn wide" data-testid="case-rack-add" disabled=move || rk_pick.with(String::is_empty)
                on:click=add_rack_case>{tr("Faire une caisse de la baie")}</button>
        </div>
        <div class="side-form" hidden=is("led")>
            <label class="wide">{tr("Mur LED")}<select class="field" data-testid="case-led-wall" on:change=move |e| led_wall.set(event_target_value(&e))>
                <option value="" selected=move || led_wall.with(String::is_empty)>{tr("Choisir\u{2026}")}</option>{wall_opts}</select></label>
            <label>{tr("Dalles par caisse")}<input class="field" inputmode="numeric" data-testid="case-led-per"
                prop:value=move || led_per.get() on:input=move |e| led_per.set(event_target_value(&e)) /></label>
            <label>{tr("Pr\u{e9}fixe")}<input class="field" data-testid="case-led-prefix"
                prop:value=move || led_prefix.get() on:input=move |e| led_prefix.set(event_target_value(&e)) /></label>
            <button type="button" class="btn wide" data-testid="case-led-add"
                disabled=move || led_wall.with(String::is_empty) || led_per.with(|n| n.trim().is_empty())
                on:click=add_led_cases>{tr("Ajouter les caisses de dalles")}</button>
        </div>
    };

    // The chosen case: its own facts, then what is in it.
    let case = move || {
        crate::keep_focus::keep_focus();
        let (l, g) = (list(), gear());
        let Some(c) = l.case(&current()).cloned() else {
            return view! {
                <div class="empty"><p>{tr("Le contenu d\u{2019}une caisse se remplit ici, avec les appareils du projet ou du texte libre.")}</p></div>
            }
            .into_any();
        };
        let lines = c
            .lines
            .iter()
            .enumerate()
            .map(|(i, ln)| {
                let name = match &ln.content {
                    Content::Device(d) => g.item(d).map(|x| x.name.clone()).unwrap_or_else(|| format!("{d} ?")),
                    Content::Free(t) => t.clone(),
                };
                let cid = c.id.clone();
                view! {
                    <tr><td>{name}</td><td class="num">{ln.qty}</td>
                        <td class="act"><button type="button" class="row-x" aria-label=tr("Retirer") title=tr("Retirer")
                            on:click=move |_| { let cid = cid.clone(); apply(&|l, _| { l.remove_line(&cid, i); Ok(()) }); }>{crate::icons::close()}</button></td></tr>
                }
            })
            .collect_view();
        let devices = l
            .uncased(&g)
            .into_iter()
            .filter_map(|id| g.item(id))
            .map(|i| {
                let id = i.id.clone();
                view! { <option value=i.id.clone() selected=move || nl_device.get() == id>{i.name.clone()}</option> }
            })
            .collect_view();
        let (a, b, d, del) = (c.id.clone(), c.id.clone(), c.id.clone(), c.id.clone());
        let (name, weight) = (c.name.clone(), c.weight_g.map(kg).unwrap_or_default());
        let saved = weight.clone();
        view! {
            <div class="pane-head"><h2>{c.name.clone()}</h2>
                <button type="button" class="btn" data-testid="case-del"
                    on:click=move |_| { if apply(&|l, _| { l.remove_case(&del); Ok(()) }) { pick(String::new()); } }>{tr("Supprimer la caisse")}</button>
            </div>
            <div class="gear-line case-facts">
                <label class="grow">{tr("Nom")}<input class="field" data-testid="case-name" prop:value=c.name.clone()
                    on:change=move |e| { let t = event_target_value(&e).trim().to_string(); if !apply(&|l, _| {
                        if t.is_empty() { return Err(tr("Une caisse a besoin d\u{2019}un nom.").into()); }
                        if let Some(c) = l.cases.iter_mut().find(|c| c.id == a) { c.name = t.clone(); }
                        Ok(())
                    }) { restore(&e, &name); } } /></label>
                <label class="grow">{tr("Type")}<input class="field" placeholder=tr("Rack, malle\u{2026}") data-testid="case-kind" prop:value=c.kind.clone()
                    on:change=move |e| { let t = event_target_value(&e).trim().to_string(); apply(&|l, _| {
                        if let Some(c) = l.cases.iter_mut().find(|c| c.id == b) { c.kind = t.clone(); }
                        Ok(())
                    }); } /></label>
                <label>{tr("Poids (kg)")}<input class="field" inputmode="decimal" placeholder=tr("non indiqu\u{e9}") data-testid="case-weight-input" prop:value=weight
                    on:change=move |e| match grams(&event_target_value(&e)) {
                        Ok(g) => { apply(&|l, _| l.set_weight(&d, g)); }
                        Err(()) => { err.set(Some(tr("Le poids doit \u{ea}tre un nombre en kg.").into())); restore(&e, &saved); }
                    } /></label>
            </div>
            <div class="table-page">
                <table class="table" data-testid="case-lines">
                    <thead><tr><th>{tr("Contenu")}</th><th class="num">{tr("Quantit\u{e9}")}</th><th></th></tr></thead>
                    <tbody>{lines}</tbody>
                    <tfoot><tr class="entry" data-testid="case-line-form">
                        <td><div class="case-entry">
                            <select class="field" aria-label=tr("Appareil") data-testid="line-device" on:change=move |e| nl_device.set(event_target_value(&e))>
                                <option value="" selected=move || nl_device.with(String::is_empty)>{tr("Ligne libre (texte)")}</option>{devices}</select>
                            {move || nl_device.with(String::is_empty).then(|| view! {
                                <input class="field" placeholder=tr("Texte de la ligne") aria-label=tr("Texte de la ligne") data-testid="line-text"
                                    prop:value=move || nl_text.get() on:input=move |e| nl_text.set(event_target_value(&e)) />
                            })}
                        </div></td>
                        <td class="num"><input class="field" inputmode="numeric" aria-label=tr("Quantit\u{e9}") data-testid="line-qty"
                            prop:value=move || nl_qty.get() on:input=move |e| nl_qty.set(event_target_value(&e)) /></td>
                        <td class="act"><button type="button" class="btn primary" data-testid="line-add"
                            disabled=move || nl_device.with(String::is_empty) && nl_text.with(|t| t.trim().is_empty())
                            on:click=add_line>{tr("Ajouter")}</button></td>
                    </tr></tfoot>
                </table>
            </div>
        }
        .into_any()
    };

    let merged = move || {
        let (l, g) = (list(), gear());
        let rows = l.merged(&g);
        let none = rows.is_empty();
        let mut last = None;
        let table = rows
            .into_iter()
            .map(|r: Row| {
                // The kind is written once, on its first row.
                let first = last != Some(r.part);
                last = Some(r.part);
                view! { <tr class:part=first><td class="muted">{first.then(|| tr(part_label(r.part)))}</td><td>{r.name}</td><td class="num">{r.qty}</td><td>{r.case}</td><td>{r.note}</td></tr> }
            })
            .collect_view();
        let (w, unknown) = l.total_weight();
        let total = (!l.cases.is_empty()).then(|| {
            view! {
                {(unknown < l.cases.len()).then(|| view! { <span class="muted" data-testid="gearlist-weight">{format!("{} kg", w as f64 / 1000.0)}</span> })}
                {(unknown > 0).then(|| view! { <span class="chip warn">{format!("{unknown} {}", if unknown == 1 { tr("caisse sans poids") } else { tr("caisses sans poids") })}</span> })}
            }
        });
        view! {
            <div class="pane-head"><h2>{tr("Liste fusionn\u{e9}e")}</h2>{total}<span class="grow"></span>
                <crate::components::ExportCsv ctl=ctl kind="gearlist" disabled=none testid="gearlist-export" />
            </div>
            <crate::components::ExportNote ctl=ctl kind="gearlist" />
            <div class="table-page">
                <table class="table" data-testid="gearlist-merged">
                    <thead><tr><th>{tr("Partie")}</th><th>{tr("\u{c9}l\u{e9}ment")}</th><th class="num">{tr("Quantit\u{e9}")}</th><th>{tr("Caisse")}</th><th>{tr("Note")}</th></tr></thead>
                    <tbody>{table}</tbody>
                </table>
                {none.then(|| view! { <p class="muted gear-note">{tr("La liste se remplit avec l\u{2019}\u{e9}quipement du projet, les caisses et les paquets.")}</p> })}
            </div>
        }
    };

    let findings = move || {
        let list = list().check(&gear());
        (!list.is_empty()).then(|| {
            let rows = list
                .into_iter()
                .map(|f| {
                    let (class, sev) = match f.severity {
                        Severity::Error => ("chip bad", tr("Erreur")),
                        Severity::Warning => ("chip warn", tr("Avertissement")),
                    };
                    view! { <li><span class=class>{sev}</span><span>{f.message}</span></li> }
                })
                .collect_view();
            view! { <section><h3>{tr("Constats")}</h3><ul class="gear-list" data-testid="gearlist-findings">{rows}</ul></section> }
        })
    };
    let bundles = move || {
        let rows = list()
            .bundles
            .into_iter()
            .map(|b| {
                let len = b.length_mm.map(|m| format!("{} m", f64::from(m) / 1000.0));
                let facts = [Some(b.color).filter(|c| !c.is_empty()), len]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join(", ");
                let id = b.id;
                view! {
                    <li><span class="grow">{format!("{} \u{d7} {}", b.cables, b.name)}<small>{facts}</small></span>
                        <button type="button" class="row-x" aria-label=tr("Retirer le paquet") title=tr("Retirer le paquet")
                            on:click=move |_| { let id = id.clone(); apply(&|l, _| { l.remove_bundle(&id); Ok(()) }); }>{crate::icons::close()}</button></li>
                }
            })
            .collect_view();
        view! { <ul class="ip-nets flush" data-testid="bundle-list">{rows}</ul> }
    };
    let spare = move || {
        let p = list().spare_percent.to_string();
        let saved = p.clone();
        view! {
            <label>{tr("Rechange (%)")}<input class="field" inputmode="numeric" data-testid="spare-percent" prop:value=p
                on:change=move |e| {
                    let ok = match num::<u8>(&event_target_value(&e)) {
                        Some(p) => apply(&|l, _| l.set_spare_percent(p)),
                        None => { err.set(Some(tr("Le pourcentage doit \u{ea}tre un nombre.").into())); false }
                    };
                    if !ok { restore(&e, &saved); }
                } /></label>
        }
    };

    view! {
        <div class="concept-ws doc-ws" data-testid="section-gearlist">
            <div class="cw-pane cw-left">
                <div class="pane-head"><h2>{tr("Caisses")}</h2></div>
                {cases}
                <div class="pane-head"><h2>{tr("Ajouter des caisses")}</h2></div>
                {forms}
            </div>
            <div class="gear-main">
                <div class="cw-pane">{case}
                    {move || err.get().or_else(|| ctl.gear_list_error.get()).map(|e| view! { <p role="alert" class="blockers foot" data-testid="gearlist-error">{e}</p> })}
                </div>
                <div class="cw-pane">{merged}</div>
            </div>
            <div class="cw-pane cw-right split-side">
                {findings}
                <section>
                    <h3>{tr("Paquets de c\u{e2}bles")}</h3>
                    {bundles}
                    <div class="side-form" data-testid="bundle-form">
                        <label>{tr("Nom")}<input class="field" data-testid="bundle-name"
                            prop:value=move || nb_name.get() on:input=move |e| nb_name.set(event_target_value(&e)) /></label>
                        <label>{tr("Couleur")}<input class="field" data-testid="bundle-color"
                            prop:value=move || nb_color.get() on:input=move |e| nb_color.set(event_target_value(&e)) /></label>
                        <label>{tr("Longueur (m)")}<input class="field" inputmode="decimal" data-testid="bundle-len"
                            prop:value=move || nb_len.get() on:input=move |e| nb_len.set(event_target_value(&e)) /></label>
                        <label>{tr("Nombre de c\u{e2}bles")}<input class="field" inputmode="numeric" data-testid="bundle-count"
                            prop:value=move || nb_count.get() on:input=move |e| nb_count.set(event_target_value(&e)) /></label>
                        <button type="button" class="btn wide" data-testid="bundle-add" disabled=move || nb_name.with(|n| n.trim().is_empty())
                            on:click=add_bundle>{tr("Ajouter le paquet")}</button>
                        {spare}
                    </div>
                </section>
                <section data-testid="gearlist-docs">
                    <h3>{tr("Documentation")}</h3>
                    <crate::components::Help text=tr("Le PDF r\u{e9}unit les baies, la liste IP, la liste de mat\u{e9}riel et leurs constats. Publier inscrit les baies, les r\u{e9}seaux et les caisses dans le fichier show, sous votre nom.") />
                    <button type="button" class="btn" data-testid="docs-export" disabled=move || ctl.busy.get()
                        on:click=move |_| ctl.on_export_docs.run(())>{tr("Exporter la documentation (PDF)")}</button>
                    {move || ctl.docs_export.get().map(|r| match r {
                        Ok(r) => view! { <p data-testid="docs-export-result"><span class="chip ok">{tr("Export \u{e9}crit")}</span>" "<span class="mono">{r.path}</span></p> }.into_any(),
                        Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
                    })}
                    <div class="side-form">
                        <label class="wide">{tr("Votre nom")}<input class="field" data-testid="docs-who"
                            prop:value=move || who.get() on:input=move |e| who.set(event_target_value(&e)) /></label>
                        <button type="button" class="btn wide" data-testid="docs-publish" disabled=move || ctl.busy.get() || who.with(|w| w.trim().is_empty())
                            on:click=move |_| ctl.on_publish_docs.run(who.get_untracked().trim().to_string())>{tr("Publier dans le fichier show")}</button>
                    </div>
                    {move || ctl.docs_publish.get().map(|r| match r {
                        Ok(t) => view! { <p class="muted" data-testid="docs-publish-result">{t}</p> }.into_any(),
                        Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
                    })}
                </section>
            </div>
        </div>
    }
    .into_any()
}
