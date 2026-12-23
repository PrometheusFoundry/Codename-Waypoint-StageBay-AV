//! Rigging page (slice R, ADR-0014): projector throw and lens shift, camera cones and
//! chain-hoist load estimates. Data and calculations only, no drawing surface. Every figure
//! comes from `cablepath-rigging`; this page edits the document, saves it with the project
//! and shows each result with its method. A missing input stays "unresolved", never filled in.
//! The load notice wording is PROPOSED and not yet approved by the owner.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_domain::Length;
use cablepath_rigging::Unresolved;
use cablepath_rigging::camera::Camera;
use cablepath_rigging::load::{Distribution, Group, Hoist, LoadItem};
use cablepath_rigging::project::{CameraSetup, ProjectorSetup, RiggingProject, analyze};
use cablepath_rigging::projector::{Aspect, Lens, ShiftCheck};
use leptos::prelude::*;

fn parse(doc: Option<String>) -> RiggingProject {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

/// A decimal number as typed ("1,5" and "1.5" both work).
fn num(s: &str) -> Option<f64> {
    let v: f64 = s.trim().replace(',', ".").parse().ok()?;
    v.is_finite().then_some(v)
}

/// Metres typed by the user to a length (micrometres, rounded).
fn metres(s: &str) -> Option<Length> {
    num(s).map(|v| Length::from_um((v * 1_000_000.0).round() as i64))
}

/// Millimetres typed by the user to a length.
fn millimetres(s: &str) -> Option<Length> {
    num(s).map(|v| Length::from_um((v * 1_000.0).round() as i64))
}

/// A ratio typed as a decimal ("1.5") to thousandths.
fn milli(s: &str) -> Option<u32> {
    num(s)
        .filter(|v| *v >= 0.0)
        .map(|v| (v * 1000.0).round() as u32)
}

/// Kilograms typed by the user to grams.
fn grams(s: &str) -> Option<i64> {
    num(s).map(|v| (v * 1000.0).round() as i64)
}

fn m(l: Length) -> String {
    format!("{:.3} m", l.um() as f64 / 1_000_000.0).replace('.', ",")
}

fn kg(g: i64) -> String {
    format!("{:.1} kg", g as f64 / 1000.0).replace('.', ",")
}

fn ratio(milli: u32) -> String {
    format!("{:.2}:1", milli as f64 / 1000.0).replace('.', ",")
}

fn unresolved(u: &Unresolved) -> String {
    match u {
        Unresolved::Missing(s) => format!("{} : {s}", tr("manquant")),
        Unresolved::Invalid(s) => format!("{} : {s}", tr("invalide")),
        Unresolved::NeedsEngineer(s) => format!("{} : {s}", tr("ing\u{e9}nieur requis")),
    }
}

#[component]
pub fn RiggingSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-rigging">
                <div class="page-head"><h2>{tr("Gr\u{e9}age et optique")}</h2></div>
                <p class="muted" data-testid="rigging-no-project">{tr("Ouvrez un projet pour calculer ses projecteurs, cam\u{e9}ras et charges.")}</p>
            </div>
        }
        .into_any();
    };
    let doc = move || parse(ctl.rigging.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let save = move |f: &dyn Fn(&mut RiggingProject) -> Result<(), String>| {
        let mut d = doc();
        match f(&mut d) {
            Ok(()) => match serde_json::to_string(&d) {
                Ok(j) => {
                    err.set(None);
                    ctl.on_set_rigging.run(Some(j));
                }
                Err(e) => err.set(Some(e.to_string())),
            },
            Err(e) => err.set(Some(e)),
        }
    };

    // Projector form.
    let pj_label = RwSignal::new(String::new());
    let pj_lens = RwSignal::new(String::new());
    let pj_min = RwSignal::new(String::new());
    let pj_max = RwSignal::new(String::new());
    let pj_up = RwSignal::new(String::new());
    let pj_down = RwSignal::new(String::new());
    let pj_side = RwSignal::new(String::new());
    let pj_src = RwSignal::new(String::new());
    let pj_aspect = RwSignal::new("16:9".to_string());
    let pj_dist = RwSignal::new(String::new());
    let pj_width = RwSignal::new(String::new());
    let pj_off_up = RwSignal::new("0".to_string());
    let pj_off_side = RwSignal::new("0".to_string());
    let add_projector = move |_| {
        let (label, lens) = (pj_label.get(), pj_lens.get());
        save(&|d| {
            if label.trim().is_empty() {
                return Err(tr("Donnez un nom au projecteur.").into());
            }
            let (Some(min), Some(max)) = (milli(&pj_min.get()), milli(&pj_max.get())) else {
                return Err(tr("Rapport de projection min et max requis (ex. 1,5).").into());
            };
            let (Some(dist), Some(width)) = (metres(&pj_dist.get()), metres(&pj_width.get()))
            else {
                return Err(tr("Distance et largeur d'image requises (m\u{e8}tres).").into());
            };
            let aspect = match pj_aspect.get().as_str() {
                "16:10" => Aspect::SIXTEEN_TEN,
                "4:3" => Aspect::FOUR_THREE,
                _ => Aspect::SIXTEEN_NINE,
            };
            // Shift limits in percent of the image; empty = not published (unresolved).
            let pct = |s: String| {
                num(&s)
                    .filter(|v| *v >= 0.0)
                    .map(|v| (v * 10.0).round() as u32)
            };
            d.projectors.push(ProjectorSetup {
                label: label.trim().into(),
                lens: Lens {
                    name: lens.trim().into(),
                    throw_min_milli: min,
                    throw_max_milli: max,
                    shift_up_milli: pct(pj_up.get()),
                    shift_down_milli: pct(pj_down.get()),
                    shift_side_milli: pct(pj_side.get()),
                    source: pj_src.get().trim().into(),
                },
                aspect,
                distance: dist,
                wanted_width: width,
                offset_up_um: metres(&pj_off_up.get()).map_or(0, |l| l.um()),
                offset_side_um: metres(&pj_off_side.get()).map_or(0, |l| l.um()),
            });
            Ok(())
        });
    };

    // Camera form.
    let cm_label = RwSignal::new(String::new());
    let cm_name = RwSignal::new(String::new());
    let cm_sw = RwSignal::new(String::new());
    let cm_sh = RwSignal::new(String::new());
    let cm_fmin = RwSignal::new(String::new());
    let cm_fmax = RwSignal::new(String::new());
    let cm_src = RwSignal::new(String::new());
    let cm_dist = RwSignal::new(String::new());
    let add_camera = move |_| {
        save(&|d| {
            let label = cm_label.get();
            if label.trim().is_empty() {
                return Err(tr("Donnez un nom \u{e0} la cam\u{e9}ra.").into());
            }
            let (Some(sw), Some(sh), Some(f0), Some(f1)) = (
                millimetres(&cm_sw.get()),
                millimetres(&cm_sh.get()),
                millimetres(&cm_fmin.get()),
                millimetres(&cm_fmax.get()),
            ) else {
                return Err(tr("Capteur (mm) et focales min et max (mm) requis.").into());
            };
            let Some(dist) = metres(&cm_dist.get()) else {
                return Err(tr("Distance au sujet requise (m\u{e8}tres).").into());
            };
            d.cameras.push(CameraSetup {
                label: label.trim().into(),
                camera: Camera {
                    name: cm_name.get().trim().into(),
                    sensor_w: sw,
                    sensor_h: sh,
                    focal_min: f0,
                    focal_max: f1,
                    source: cm_src.get().trim().into(),
                },
                distance: dist,
            });
            Ok(())
        });
    };

    // Load group form and its item and hoist forms.
    let gp_label = RwSignal::new(String::new());
    let gp_factor = RwSignal::new(String::new());
    let gp_equal = RwSignal::new(false);
    let add_group = move |_| {
        save(&|d| {
            let label = gp_label.get();
            if label.trim().is_empty() {
                return Err(tr("Donnez un nom au groupe.").into());
            }
            // No default factor: the reviewer states it, below 1,000 stays unresolved.
            let Some(f) = milli(&gp_factor.get()) else {
                return Err(tr("Facteur requis (ex. 1,25).").into());
            };
            d.groups.push(Group {
                label: label.trim().into(),
                items: vec![],
                hoists: vec![],
                factor_milli: f,
                distribution: if gp_equal.get() {
                    Distribution::EqualShare
                } else {
                    Distribution::Statics
                },
            });
            Ok(())
        });
    };
    let sel_group = RwSignal::new(0usize);
    let it_label = RwSignal::new(String::new());
    let it_weight = RwSignal::new(String::new());
    let it_qty = RwSignal::new("1".to_string());
    let it_pos = RwSignal::new(String::new());
    let it_src = RwSignal::new(String::new());
    let add_item = move |_| {
        save(&|d| {
            let gi = sel_group.get();
            let Some(g) = d.groups.get_mut(gi) else {
                return Err(tr("Cr\u{e9}ez d'abord un groupe.").into());
            };
            let Some(pos) = metres(&it_pos.get()) else {
                return Err(tr(
                    "Position requise (m\u{e8}tres depuis l'extr\u{e9}mit\u{e9} gauche).",
                )
                .into());
            };
            let qty = it_qty.get().trim().parse::<u32>().unwrap_or(0);
            if qty == 0 || it_label.get().trim().is_empty() {
                return Err(tr("Nom et quantit\u{e9} requis.").into());
            }
            // An empty weight stays unknown: the estimate then reports it as missing.
            g.items.push(LoadItem {
                label: it_label.get().trim().into(),
                weight_g: grams(&it_weight.get()),
                quantity: qty,
                position: pos,
                source: it_src.get().trim().into(),
            });
            Ok(())
        });
    };
    let hs_label = RwSignal::new(String::new());
    let hs_pos = RwSignal::new(String::new());
    let hs_wll = RwSignal::new(String::new());
    let add_hoist = move |_| {
        save(&|d| {
            let gi = sel_group.get();
            let Some(g) = d.groups.get_mut(gi) else {
                return Err(tr("Cr\u{e9}ez d'abord un groupe.").into());
            };
            let Some(pos) = metres(&hs_pos.get()) else {
                return Err(tr("Position du palan requise (m\u{e8}tres).").into());
            };
            if hs_label.get().trim().is_empty() {
                return Err(tr("Donnez un nom au palan.").into());
            }
            g.hoists.push(Hoist {
                label: hs_label.get().trim().into(),
                position: pos,
                wll_g: grams(&hs_wll.get()),
            });
            Ok(())
        });
    };

    let inp = |sig: RwSignal<String>, ph: &'static str, tid: &'static str| {
        view! {
            <input class="field" placeholder=ph aria-label=ph data-testid=tid
                prop:value=move || sig.get() on:input=move |e| sig.set(event_target_value(&e)) />
        }
    };

    let left = move || {
        let d = doc();
        let pj = d
            .projectors
            .iter()
            .enumerate()
            .map(|(i, p)| view! {
                <li><span class="grow">{format!("{} \u{b7} {}", p.label, p.lens.name)}</span>
                    <button type="button" class="btn compact" aria-label=tr("Retirer")
                        on:click=move |_| save(&|d| { if i < d.projectors.len() { d.projectors.remove(i); } Ok(()) })>{"\u{d7}"}</button></li>
            })
            .collect_view();
        let cm = d
            .cameras
            .iter()
            .enumerate()
            .map(|(i, c)| view! {
                <li><span class="grow">{format!("{} \u{b7} {}", c.label, c.camera.name)}</span>
                    <button type="button" class="btn compact" aria-label=tr("Retirer")
                        on:click=move |_| save(&|d| { if i < d.cameras.len() { d.cameras.remove(i); } Ok(()) })>{"\u{d7}"}</button></li>
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Projecteurs")}</h2></div>
            <ul class="cw-list" data-testid="rigging-projectors">{pj}</ul>
            <div class="concept-rows" data-testid="rigging-new-projector">
                {inp(pj_label, tr("Nom du projecteur"), "rig-pj-label")}
                {inp(pj_lens, tr("Objectif (mod\u{e8}le)"), "rig-pj-lens")}
                <div class="concept-row">{inp(pj_min, tr("Rapport min (ex. 1,2)"), "rig-pj-min")}{inp(pj_max, tr("Rapport max (ex. 1,8)"), "rig-pj-max")}</div>
                <p class="muted small">{tr("D\u{e9}calage publi\u{e9} de l'objectif, en % de l'image (vide = non publi\u{e9}).")}</p>
                <div class="concept-row">{inp(pj_up, tr("Haut %"), "rig-pj-up")}{inp(pj_down, tr("Bas %"), "rig-pj-down")}{inp(pj_side, tr("C\u{f4}t\u{e9} %"), "rig-pj-side")}</div>
                {inp(pj_src, tr("Source (fiche technique)"), "rig-pj-src")}
                <select class="field" aria-label=tr("Format d'image") data-testid="rig-pj-aspect" on:change=move |e| pj_aspect.set(event_target_value(&e))>
                    <option value="16:9">"16:9"</option><option value="16:10">"16:10"</option><option value="4:3">"4:3"</option>
                </select>
                <div class="concept-row">{inp(pj_dist, tr("Distance (m)"), "rig-pj-dist")}{inp(pj_width, tr("Largeur d'image (m)"), "rig-pj-width")}</div>
                <div class="concept-row">{inp(pj_off_up, tr("Centre au-dessus de l'axe (m)"), "rig-pj-offup")}{inp(pj_off_side, tr("Centre \u{e0} droite de l'axe (m)"), "rig-pj-offside")}</div>
                <button type="button" class="btn" data-testid="rig-add-projector" on:click=add_projector>{tr("Ajouter le projecteur")}</button>
            </div>
            <div class="pane-head"><h2>{tr("Cam\u{e9}ras")}</h2></div>
            <ul class="cw-list" data-testid="rigging-cameras">{cm}</ul>
            <div class="concept-rows" data-testid="rigging-new-camera">
                {inp(cm_label, tr("Nom de la cam\u{e9}ra"), "rig-cm-label")}
                {inp(cm_name, tr("Mod\u{e8}le"), "rig-cm-name")}
                <div class="concept-row">{inp(cm_sw, tr("Capteur L (mm)"), "rig-cm-sw")}{inp(cm_sh, tr("Capteur H (mm)"), "rig-cm-sh")}</div>
                <div class="concept-row">{inp(cm_fmin, tr("Focale min (mm)"), "rig-cm-fmin")}{inp(cm_fmax, tr("Focale max (mm)"), "rig-cm-fmax")}</div>
                {inp(cm_src, tr("Source (fiche technique)"), "rig-cm-src")}
                {inp(cm_dist, tr("Distance au sujet (m)"), "rig-cm-dist")}
                <button type="button" class="btn" data-testid="rig-add-camera" on:click=add_camera>{tr("Ajouter la cam\u{e9}ra")}</button>
            </div>
        }
    };

    let right = move || {
        let d = doc();
        let groups = d
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| {
                let items = g.items.iter().enumerate().map(|(k, it)| view! {
                    <li><span class="grow">{format!("{} \u{d7} {} \u{b7} {} \u{b7} {}", it.quantity, it.label,
                        it.weight_g.map_or_else(|| tr("poids inconnu").to_string(), kg), m(it.position))}</span>
                        <button type="button" class="btn compact" aria-label=tr("Retirer")
                            on:click=move |_| save(&|d| { if let Some(g) = d.groups.get_mut(i) { if k < g.items.len() { g.items.remove(k); } } Ok(()) })>{"\u{d7}"}</button></li>
                }).collect_view();
                let hoists = g.hoists.iter().enumerate().map(|(k, h)| view! {
                    <li><span class="grow">{format!("{} \u{b7} {} \u{b7} {}", h.label, m(h.position),
                        h.wll_g.map_or_else(|| tr("CMU inconnue").to_string(), kg))}</span>
                        <button type="button" class="btn compact" aria-label=tr("Retirer")
                            on:click=move |_| save(&|d| { if let Some(g) = d.groups.get_mut(i) { if k < g.hoists.len() { g.hoists.remove(k); } } Ok(()) })>{"\u{d7}"}</button></li>
                }).collect_view();
                view! {
                    <div data-testid="rigging-group">
                        <div class="pane-head"><h2>{g.label.clone()}</h2>
                            <button type="button" class="btn compact" aria-label=tr("Retirer le groupe")
                                on:click=move |_| save(&|d| { if i < d.groups.len() { d.groups.remove(i); } Ok(()) })>{"\u{d7}"}</button></div>
                        <ul class="cw-list">{items}</ul>
                        <ul class="cw-list">{hoists}</ul>
                    </div>
                }
            })
            .collect_view();
        let opts = d
            .groups
            .iter()
            .enumerate()
            .map(|(i, g)| view! { <option value=i.to_string() selected=move || sel_group.get() == i>{g.label.clone()}</option> })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("Charges et palans")}</h2></div>
            <p class="muted small">{tr("Estimation seulement : un gr\u{e9}eur ou un ing\u{e9}nieur doit approuver toute charge.")}</p>
            {groups}
            <div class="concept-rows" data-testid="rigging-new-group">
                {inp(gp_label, tr("Nom du groupe (ex. Truss FOH)"), "rig-gp-label")}
                {inp(gp_factor, tr("Facteur (ex. 1,25)"), "rig-gp-factor")}
                <label class="field"><input type="checkbox" data-testid="rig-gp-equal" prop:checked=move || gp_equal.get()
                    on:change=move |e| gp_equal.set(event_target_checked(&e)) />" "{tr("Charge \u{e9}gale par palan (hypoth\u{e8}se du r\u{e9}viseur)")}</label>
                <button type="button" class="btn" data-testid="rig-add-group" on:click=add_group>{tr("Ajouter le groupe")}</button>
            </div>
            <div class="pane-head"><h2>{tr("Ajouter au groupe")}</h2></div>
            <div class="concept-rows" data-testid="rigging-new-line">
                <select class="field" aria-label=tr("Groupe") data-testid="rig-sel-group" on:change=move |e| sel_group.set(event_target_value(&e).parse().unwrap_or(0))>{opts}</select>
                {inp(it_label, tr("Charge (nom)"), "rig-it-label")}
                <div class="concept-row">{inp(it_weight, tr("Poids unitaire (kg)"), "rig-it-weight")}{inp(it_qty, tr("Quantit\u{e9}"), "rig-it-qty")}</div>
                {inp(it_pos, tr("Position (m depuis la gauche)"), "rig-it-pos")}
                {inp(it_src, tr("Source du poids"), "rig-it-src")}
                <button type="button" class="btn" data-testid="rig-add-item" on:click=add_item>{tr("Ajouter la charge")}</button>
                {inp(hs_label, tr("Palan (nom)"), "rig-hs-label")}
                <div class="concept-row">{inp(hs_pos, tr("Position (m)"), "rig-hs-pos")}{inp(hs_wll, tr("CMU (kg)"), "rig-hs-wll")}</div>
                <button type="button" class="btn" data-testid="rig-add-hoist" on:click=add_hoist>{tr("Ajouter le palan")}</button>
            </div>
        }
    };

    let centre = move || {
        let report = analyze(&doc());
        let pj = report
            .projectors
            .iter()
            .map(|r| {
                let fit = match &r.fit {
                    Ok(f) => view! {
                        <p data-testid="rig-fit">{format!("{} {} \u{b7} {} {}", tr("Rapport requis"), ratio(f.required_throw_milli), tr("hauteur d'image"), m(f.image_height))}
                            <span class=if f.in_range { "chip ok mini" } else { "chip warn mini" }>{if f.in_range { tr("dans la plage") } else { tr("hors plage de l'objectif") }}</span></p>
                        <p class="muted small mono">{f.method}</p>
                    }.into_any(),
                    Err(u) => view! { <p class="chip warn" data-testid="rig-fit-unresolved">{unresolved(u)}</p> }.into_any(),
                };
                let shift = match &r.shift {
                    ShiftCheck::Within { margin_um, combined_shift_unchecked } => format!(
                        "{} {}{}", tr("D\u{e9}calage : marge"), m(Length::from_um(*margin_um)),
                        if *combined_shift_unchecked { format!(" \u{b7} {}", tr("limite combin\u{e9}e du fabricant non v\u{e9}rifi\u{e9}e")) } else { String::new() }),
                    ShiftCheck::Exceeds { axis, by_um } => format!("{} {} : {} {}", tr("D\u{e9}calage hors limite"), axis, tr("de"), m(Length::from_um(*by_um))),
                    ShiftCheck::Unresolved(u) => format!("{} \u{2014} {}", tr("D\u{e9}calage non r\u{e9}solu"), unresolved(u)),
                };
                view! { <div data-testid="rig-projector-result"><h3>{r.label.clone()}</h3>{fit}<p data-testid="rig-shift">{shift}</p></div> }
            })
            .collect_view();
        let cm = report
            .cameras
            .iter()
            .map(|r| match &r.cone {
                Ok(c) => view! { <div data-testid="rig-camera-result"><h3>{r.label.clone()}</h3>
                    <p>{format!("{} {} \u{d7} {}", tr("Large :"), m(c.wide.width), m(c.wide.height))}</p>
                    <p>{format!("{} {} \u{d7} {}", tr("Serr\u{e9} :"), m(c.tight.width), m(c.tight.height))}</p>
                    <p class="muted small mono">{c.method}</p></div> }.into_any(),
                Err(u) => view! { <div data-testid="rig-camera-result"><h3>{r.label.clone()}</h3><p class="chip warn">{unresolved(u)}</p></div> }.into_any(),
            })
            .collect_view();
        let has_loads = !report.loads.is_empty();
        let loads = report
            .loads
            .iter()
            .map(|l| {
                let rows = l.reactions.iter().map(|r| view! {
                    <tr data-testid="rig-reaction"><td>{r.hoist.clone()}</td><td class="mono">{kg(r.static_g)}</td><td class="mono">{kg(r.factored_g)}</td>
                        <td class="mono">{r.wll_g.map_or_else(|| tr("inconnue").to_string(), kg)}</td>
                        <td>{r.utilisation_milli.map_or_else(String::new, |u| format!("{:.1} %", u as f64 / 10.0).replace('.', ","))}
                            {r.over_wll.unwrap_or(false).then(|| view! { <span class="chip warn mini">{tr("d\u{e9}passe la CMU")}</span> })}
                            {r.uplift.then(|| view! { <span class="chip warn mini">{tr("soul\u{e8}vement")}</span> })}</td></tr>
                }).collect_view();
                let un = l.unresolved.iter().map(|u| view! { <li class="chip warn" data-testid="rig-load-unresolved">{unresolved(u)}</li> }).collect_view();
                view! {
                    <div data-testid="rig-load-result"><h3>{l.group.clone()}</h3>
                        <p>{format!("{} {}", tr("Charge totale"), kg(l.total_g))}</p>
                        <table class="grid"><thead><tr><th>{tr("Palan")}</th><th>{tr("Statique")}</th><th>{tr("Major\u{e9}e")}</th><th>{tr("CMU")}</th><th>{tr("Utilisation")}</th></tr></thead><tbody>{rows}</tbody></table>
                        <ul class="list-plain">{un}</ul>
                        <p class="muted small mono">{format!("{} \u{b7} {}", l.method, l.engine_version)}</p>
                    </div>
                }
            })
            .collect_view();
        view! {
            <div class="pane-head"><h2>{tr("R\u{e9}sultats")}</h2><span class="chip mini mono">{report.engine_version.clone()}</span></div>
            {pj}{cm}
            {has_loads.then(|| view! {
                <div class="blockers" role="note" data-testid="rig-notice">
                    <p>{tr("Estimation seulement. Ce n'est pas un calcul d'ing\u{e9}nierie. Un gr\u{e9}eur qualifi\u{e9} ou un ing\u{e9}nieur en structure doit r\u{e9}viser et approuver chaque charge avant son utilisation.")}</p>
                    <p class="muted small" data-testid="rig-notice-status">{tr("Texte PROPOS\u{c9} : en attente d'approbation.")}</p>
                </div>
            })}
            {loads}
        }
    };

    view! {
        <div class="concept-ws" data-testid="section-rigging">
            <div class="cw-pane cw-left">{left}</div>
            <div class="cw-pane cw-left">{centre}
                {move || err.get().map(|e| view! { <p role="alert" class="blockers" data-testid="rigging-error">{e}</p> })}
                {move || ctl.rigging_error.get().map(|e| view! { <p role="alert" class="blockers">{e}</p> })}
            </div>
            <div class="cw-pane cw-right">{right}</div>
        </div>
    }
    .into_any()
}
