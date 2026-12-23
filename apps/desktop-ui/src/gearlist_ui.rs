//! Gear list page (Documentation): cases with their equipment, cable bundles, the spare
//! percentage, and the merged list counted from the equipment (AV OFFICE parity A32 to A36,
//! slice D, ADR-0014). The model and every rule are `cablepath-gearlist`. No deliveries or
//! logistics. A weight or length that is not typed stays empty.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_gear::Gear;
use cablepath_gearlist::{Content, GearList, Severity, gear_list_csv, part_label};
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

#[component]
pub fn GearListSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-gearlist">
                <div class="page-head"><h2>{tr("Liste mat\u{e9}riel")}</h2></div>
                <p class="muted" data-testid="gearlist-no-project">{tr("Ouvrez un projet pour pr\u{e9}parer sa liste de mat\u{e9}riel.")}</p>
            </div>
        }
        .into_any();
    };
    let list = move || parse::<GearList>(ctl.gear_list.get());
    let gear = move || parse::<Gear>(ctl.gear.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let apply = move |f: &dyn Fn(&mut GearList, &Gear) -> Result<(), String>| -> bool {
        let (mut l, g) = (list(), gear());
        match f(&mut l, &g) {
            Ok(()) => {
                err.set(None);
                match serde_json::to_string(&l) {
                    Ok(j) => {
                        ctl.on_set_gear_list.run(Some(j));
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
    let current = move || {
        let l = list();
        let want = sel.get_untracked();
        l.case(&want)
            .or_else(|| l.cases.first())
            .map(|c| c.id.clone())
            .unwrap_or_default()
    };
    let nc_id = RwSignal::new(String::new());
    let nc_name = RwSignal::new(String::new());
    let nc_kind = RwSignal::new(String::new());
    let cw = RwSignal::new(String::new());
    let nb_id = RwSignal::new(String::new());
    let nb_name = RwSignal::new(String::new());
    let nb_color = RwSignal::new(String::new());
    let nb_len = RwSignal::new(String::new());
    let nb_count = RwSignal::new("1".to_string());
    let spare = RwSignal::new(String::new());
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

    let add_case = move |_| {
        let (id, name, kind) = (
            nc_id.get_untracked(),
            nc_name.get_untracked(),
            nc_kind.get_untracked(),
        );
        if apply(&|l, _| l.add_case(&id, &name, &kind)) {
            pick(id.trim().to_string());
            for s in [nc_id, nc_name, nc_kind] {
                s.set(String::new());
            }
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
        apply(&|l, g| l.add_rack_case(&racks, &id, g));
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
        apply(&|l, _| l.add_led_cases(&label, tiles, per, &prefix).map(|_| ()));
    };
    let set_weight = move |_| {
        let id = current();
        // Kilograms with decimals in the field, grams in the document.
        let t = cw.get_untracked();
        let grams = if t.trim().is_empty() {
            Ok(None)
        } else {
            t.trim()
                .replace(',', ".")
                .parse::<f64>()
                .ok()
                .filter(|k| *k >= 0.0 && *k < 100_000.0)
                .map(|k| Some((k * 1000.0).round() as u32))
                .ok_or(())
        };
        match grams {
            Ok(g) => {
                apply(&|l, _| l.set_weight(&id, g));
            }
            Err(()) => err.set(Some(tr("Le poids doit \u{ea}tre un nombre en kg.").into())),
        }
    };
    let add_bundle = move |_| {
        let (id, name, color) = (
            nb_id.get_untracked(),
            nb_name.get_untracked(),
            nb_color.get_untracked(),
        );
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
        if apply(&|l, _| l.add_bundle(&id, &name, &color, len_mm, count)) {
            for s in [nb_id, nb_name, nb_color, nb_len] {
                s.set(String::new());
            }
        }
    };
    let set_spare = move |_| {
        let Some(p) = num::<u8>(&spare.get_untracked()) else {
            err.set(Some(tr("Le pourcentage doit \u{ea}tre un nombre.").into()));
            return;
        };
        apply(&|l, _| l.set_spare_percent(p));
    };
    let add_line = move |_| {
        let case = current();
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
        }
    };

    let left = move || {
        let l = list();
        let cases = l
            .cases
            .iter()
            .map(|c| {
                let (id, id2) = (c.id.clone(), c.id.clone());
                view! {
                    <li><button type="button" class="btn grow" data-testid=format!("case-item-{id}")
                        aria-current=move || (current() == id2).then_some("true")
                        on:click=move |_| pick(id.clone())>{format!("{} \u{b7} {}", c.name, c.lines.len())}</button></li>
                }
            })
            .collect_view();
        let racks: cablepath_rack::Racks = parse(ctl.racks.get());
        let rack_opts = racks
            .racks
            .iter()
            .map(|r| view! { <option value=r.id.clone()>{r.name.clone()}</option> })
            .collect_view();
        let led: Option<LedProject> = ctl
            .led_project
            .get()
            .and_then(|j| serde_json::from_str(&j).ok());
        let wall_opts = led
            .iter()
            .flat_map(|p| p.walls.iter().enumerate())
            .map(|(i, w)| view! { <option value=i.to_string()>{format!("{} \u{b7} {}", w.name, w.panel_count())}</option> })
            .collect_view();
        let bundles = l
            .bundles
            .iter()
            .map(|b| {
                let id = b.id.clone();
                let len = b.length_mm.map(|m| format!(" \u{b7} {} m", m as f64 / 1000.0)).unwrap_or_default();
                view! {
                    <li class="run-row">{format!("{} \u{d7} {}{len}", b.cables, b.name)}
                        <button type="button" class="btn" aria-label=tr("Retirer le paquet")
                            on:click=move |_| { let id = id.clone(); apply(&|l, _| { l.remove_bundle(&id); Ok(()) }); }>{"\u{d7}"}</button></li>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Caisses")}</h2></div>
            <ul class="cw-list" data-testid="case-list">{cases}</ul>
            <div class="concept-rows" data-testid="case-form">
                <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="case-nc-id"
                    prop:value=move || nc_id.get() on:input=move |e| nc_id.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="case-nc-name"
                    prop:value=move || nc_name.get() on:input=move |e| nc_name.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Type (rack, malle\u{2026})") aria-label=tr("Type") data-testid="case-nc-kind"
                    prop:value=move || nc_kind.get() on:input=move |e| nc_kind.set(event_target_value(&e)) />
                <div class="concept-row">
                    <button type="button" class="btn" data-testid="case-add" on:click=add_case>{tr("Ajouter la caisse")}</button>
                    <button type="button" class="btn" data-testid="case-del"
                        on:click=move |_| { let id = current(); apply(&|l, _| { l.remove_case(&id); Ok(()) }); pick(String::new()); }>{tr("Supprimer")}</button>
                </div>
            </div>
            <div class="concept-rows" data-testid="case-range-form">
                <div class="concept-row">
                    <input class="field" placeholder=tr("Pr\u{e9}fixe") aria-label=tr("Pr\u{e9}fixe") data-testid="case-range-prefix"
                        prop:value=move || nr_prefix.get() on:input=move |e| nr_prefix.set(event_target_value(&e)) />
                    <input class="field" placeholder="1-20" aria-label=tr("Plage") data-testid="case-range"
                        prop:value=move || nr_range.get() on:input=move |e| nr_range.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="case-range-add" on:click=add_range>{tr("Ajouter la plage de caisses")}</button>
                <select class="field" aria-label=tr("Baie") data-testid="case-rack-pick" on:change=move |e| rk_pick.set(event_target_value(&e))>
                    <option value="">{tr("Baie en caisse\u{2026}")}</option>{rack_opts}</select>
                <button type="button" class="btn" data-testid="case-rack-add" on:click=add_rack_case>{tr("Faire une caisse de la baie")}</button>
                <select class="field" aria-label=tr("Mur LED") data-testid="case-led-wall" on:change=move |e| led_wall.set(event_target_value(&e))>
                    <option value="">{tr("Mur LED\u{2026}")}</option>{wall_opts}</select>
                <div class="concept-row">
                    <input class="field" inputmode="numeric" placeholder=tr("Dalles par caisse") aria-label=tr("Dalles par caisse") data-testid="case-led-per"
                        prop:value=move || led_per.get() on:input=move |e| led_per.set(event_target_value(&e)) />
                    <input class="field" aria-label=tr("Pr\u{e9}fixe") data-testid="case-led-prefix"
                        prop:value=move || led_prefix.get() on:input=move |e| led_prefix.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="case-led-add" on:click=add_led_cases>{tr("Ajouter les caisses de dalles")}</button>
            </div>
            <div class="pane-head"><h2>{tr("Paquets de c\u{e2}bles")}</h2></div>
            <ul class="cw-list" data-testid="bundle-list">{bundles}</ul>
            <div class="concept-rows" data-testid="bundle-form">
                <input class="field" placeholder=tr("Identifiant") aria-label=tr("Identifiant") data-testid="bundle-id"
                    prop:value=move || nb_id.get() on:input=move |e| nb_id.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Nom") aria-label=tr("Nom") data-testid="bundle-name"
                    prop:value=move || nb_name.get() on:input=move |e| nb_name.set(event_target_value(&e)) />
                <input class="field" placeholder=tr("Couleur") aria-label=tr("Couleur") data-testid="bundle-color"
                    prop:value=move || nb_color.get() on:input=move |e| nb_color.set(event_target_value(&e)) />
                <div class="concept-row">
                    <input class="field" inputmode="decimal" placeholder=tr("Longueur (m)") aria-label=tr("Longueur (m)") data-testid="bundle-len"
                        prop:value=move || nb_len.get() on:input=move |e| nb_len.set(event_target_value(&e)) />
                    <input class="field" inputmode="numeric" aria-label=tr("Nombre de c\u{e2}bles") data-testid="bundle-count"
                        prop:value=move || nb_count.get() on:input=move |e| nb_count.set(event_target_value(&e)) />
                </div>
                <button type="button" class="btn" data-testid="bundle-add" on:click=add_bundle>{tr("Ajouter le paquet")}</button>
                <div class="concept-row">
                    <input class="field" inputmode="numeric" placeholder=format!("{} {} %", tr("Rechange"), l.spare_percent) aria-label=tr("Rechange (%)") data-testid="spare-percent"
                        prop:value=move || spare.get() on:input=move |e| spare.set(event_target_value(&e)) />
                    <button type="button" class="btn" data-testid="spare-set" on:click=set_spare>{tr("Fixer le rechange")}</button>
                </div>
            </div>
        }
    };

    let centre = move || {
        let (l, g) = (list(), gear());
        let Some(c) = l.case(&current()).cloned() else {
            return view! { <p class="muted" data-testid="case-empty">{tr("Aucune caisse. Ajoutez-en une \u{e0} gauche.")}</p> }.into_any();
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
                    <tr><td>{name}</td><td class="mono">{ln.qty}</td>
                        <td><button type="button" class="btn" aria-label=tr("Retirer")
                            on:click=move |_| { let cid = cid.clone(); apply(&|l, _| { l.remove_line(&cid, i); Ok(()) }); }>{"\u{d7}"}</button></td></tr>
                }
            })
            .collect_view();
        let free_devices = l
            .uncased(&g)
            .into_iter()
            .filter_map(|id| g.item(id))
            .map(|i| view! { <option value=i.id.clone()>{i.name.clone()}</option> })
            .collect_view();
        let weight = c
            .weight_g
            .map(|w| format!("{} kg", w as f64 / 1000.0))
            .unwrap_or_else(|| tr("poids non indiqu\u{e9}").to_string());
        view! {
            <div class="pane-head"><h2>{format!("{} \u{b7} {}", c.name, c.kind)}</h2></div>
            <p class="muted small" data-testid="case-weight">{weight}</p>
            <div class="concept-row">
                <input class="field" inputmode="decimal" placeholder=tr("Poids (kg)") aria-label=tr("Poids (kg)") data-testid="case-weight-input"
                    prop:value=move || cw.get() on:input=move |e| cw.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="case-weight-set" on:click=set_weight>{tr("Fixer le poids")}</button>
            </div>
            <table class="grid" data-testid="case-lines"><tbody>{lines}</tbody></table>
            <div class="pane-head"><h2>{tr("Ajouter une ligne")}</h2></div>
            <div class="concept-rows" data-testid="case-line-form">
                <select class="field" aria-label=tr("Appareil") data-testid="line-device" on:change=move |e| nl_device.set(event_target_value(&e))>
                    <option value="">{tr("Ligne libre (texte)")}</option>{free_devices}</select>
                <input class="field" placeholder=tr("Texte de la ligne") aria-label=tr("Texte de la ligne") data-testid="line-text"
                    prop:value=move || nl_text.get() on:input=move |e| nl_text.set(event_target_value(&e)) />
                <input class="field" inputmode="numeric" aria-label=tr("Quantit\u{e9}") data-testid="line-qty"
                    prop:value=move || nl_qty.get() on:input=move |e| nl_qty.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="line-add" on:click=add_line>{tr("Ajouter la ligne")}</button>
            </div>
        }
        .into_any()
    };

    let right = move || {
        let (l, g) = (list(), gear());
        let rows = l.merged(&g);
        let table = rows
            .iter()
            .map(|r| {
                view! { <tr><td>{tr(part_label(r.part))}</td><td>{r.name.clone()}</td><td class="mono">{r.qty}</td><td class="mono">{r.case.clone()}</td><td>{r.note.clone()}</td></tr> }
            })
            .collect_view();
        let findings = l
            .check(&g)
            .into_iter()
            .map(|f| {
                let sev = match f.severity {
                    Severity::Error => tr("Erreur"),
                    Severity::Warning => tr("Avertissement"),
                };
                view! { <li>{format!("{sev} \u{b7} {}", f.message)}</li> }
            })
            .collect_view();
        let (w, unknown) = l.total_weight();
        let csv = gear_list_csv(&rows);
        view! {
            <div class="pane-head"><h2>{tr("Liste fusionn\u{e9}e")}</h2></div>
            <table class="grid" data-testid="gearlist-merged"><tbody>{table}</tbody></table>
            <p class="muted small" data-testid="gearlist-weight">{format!("{} {} kg \u{b7} {} {}", tr("Poids indiqu\u{e9} :"), w as f64 / 1000.0, unknown, tr("caisse(s) sans poids"))}</p>
            <div class="pane-head"><h2>{tr("Constats")}</h2></div>
            <ul class="cw-list" data-testid="gearlist-findings">{findings}</ul>
            <textarea class="field mono" readonly rows="6" data-testid="gearlist-csv" aria-label="CSV">{csv}</textarea>
            <div class="pane-head"><h2>{tr("Documentation")}</h2></div>
            <div class="concept-rows" data-testid="gearlist-docs">
                <button type="button" class="btn" data-testid="docs-export" disabled=move || ctl.busy.get()
                    on:click=move |_| ctl.on_export_docs.run(())>{tr("Exporter la documentation (PDF)")}</button>
                {move || ctl.docs_export.get().map(|r| match r {
                    Ok(r) => view! { <p data-testid="docs-export-result"><span class="chip ok">{tr("Export \u{e9}crit")}</span>" "<span class="mono">{r.path}</span></p> }.into_any(),
                    Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
                })}
                <input class="field" placeholder=tr("Votre nom") aria-label=tr("Votre nom") data-testid="docs-who"
                    prop:value=move || who.get() on:input=move |e| who.set(event_target_value(&e)) />
                <button type="button" class="btn" data-testid="docs-publish" disabled=move || ctl.busy.get()
                    on:click=move |_| {
                        let w = who.get_untracked();
                        if w.trim().is_empty() {
                            err.set(Some(tr("Indiquez votre nom pour publier.").into()));
                        } else {
                            ctl.on_publish_docs.run(w.trim().to_string());
                        }
                    }>{tr("Publier dans le fichier show")}</button>
                {move || ctl.docs_publish.get().map(|r| match r {
                    Ok(t) => view! { <p class="muted small" data-testid="docs-publish-result">{t}</p> }.into_any(),
                    Err(e) => view! { <p role="alert" class="blockers">{e}</p> }.into_any(),
                })}
            </div>
        }
    };

    view! {
        <div class="concept-ws gearlist-ws" data-testid="section-gearlist">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane">{centre}
                {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="gearlist-error">{e}</p> })}
                {move || ctl.gear_list_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <div class="cw-pane cw-right">{right}</div>
        </div>
    }
    .into_any()
}
