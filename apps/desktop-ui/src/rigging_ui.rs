//! Rigging page (slice R, ADR-0014): projector throw and lens shift, camera cones and
//! chain-hoist load estimates. Every figure comes from `cablepath-rigging`; this page edits the
//! document, saves it with the project, draws the chosen setup to scale and shows its method.
//! A setup is added by name alone: what is not filled in stays unresolved, never assumed.
//! The load notice wording is PROPOSED and not yet approved by the owner.

use crate::components::{Help, NeedProject};
use crate::format::{UnitMode, format_length, parse_length_text};
use crate::i18n::tr;
use crate::keep_focus::{keep_focus, restore};
use crate::project_ui::ProjectCtl;
use crate::rigging_draw::{self as draw, kg_exact, kg_up};
use cablepath_domain::Length;
use cablepath_rigging::Unresolved;
use cablepath_rigging::camera::Camera;
use cablepath_rigging::load::{Distribution, Group, Hoist, LoadEstimate, LoadItem, estimate};
use cablepath_rigging::project::{
    CameraSetup, ProjectorResult, ProjectorSetup, RiggingProject, analyze,
};
use cablepath_rigging::projector::{Aspect, Lens, ShiftCheck, throw_range_for_width};
use leptos::prelude::*;
use leptos::web_sys::Event;

/// What the page shows: a projector, a camera or a load group, by its place in the document.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pick {
    Projector(usize),
    Camera(usize),
    Group(usize),
}

thread_local! {
    /// The choice survives the page being rebuilt (it is not saved in the project).
    static PICKED: std::cell::Cell<Option<Pick>> = const { std::cell::Cell::new(None) };
}

fn parse(doc: Option<String>) -> RiggingProject {
    doc.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

/// Writes one cell of the two tables of a group.
type SaveCell = Box<dyn Fn(&mut Group, &str) -> Result<(), String>>;

const ZERO: Length = Length::from_um(0);

/// A length in any unit, with its sign. The rounding mark of a shown value is dropped.
pub(crate) fn signed_um(s: &str) -> Result<i64, String> {
    let t = s
        .trim()
        .trim_end_matches(['\u{2191}', '\u{2193}', '\u{2248}']);
    match t.strip_prefix(['-', '\u{2212}']) {
        Some(rest) => parse_length_text(rest).map(|v| -v),
        None => parse_length_text(t),
    }
}

/// A length that has to be above zero; empty means "not known yet".
fn known_length(s: &str) -> Result<Length, String> {
    if s.trim().is_empty() {
        return Ok(ZERO);
    }
    signed_um(s).and_then(|um| {
        if um > 0 {
            Ok(Length::from_um(um))
        } else {
            Err(tr("Entrez une longueur au-dessus de z\u{e9}ro.").into())
        }
    })
}

/// A decimal number of thousandths ("1,5" and "1.5" both work); empty is none.
fn thousandths(s: &str) -> Result<Option<i64>, String> {
    let t = s.trim().trim_end_matches(":1").trim_end();
    if t.is_empty() {
        return Ok(None);
    }
    t.replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| (0.0..=1.0e9).contains(v))
        .map(|v| Some((v * 1000.0).round() as i64))
        .ok_or_else(|| tr("Entrez un nombre, par exemple 1,5.").into())
}

fn milli(s: &str) -> Result<u32, String> {
    let v = thousandths(s)?.unwrap_or(0);
    u32::try_from(v).map_err(|_| tr("Entrez un nombre, par exemple 1,5.").into())
}

/// A shift limit typed in percent of the image; empty is "not published".
fn percent(s: &str) -> Result<Option<u32>, String> {
    // Kept in thousandths of the image: one decimal of a percent, never rounded up.
    let v = thousandths(s.trim().trim_end_matches('%'))?;
    Ok(v.map(|v| u32::try_from(v / 100).unwrap_or(u32::MAX)))
}

/// Thousandths as typed: "1,5", empty for zero.
fn show_milli(v: u32) -> String {
    if v == 0 {
        String::new()
    } else {
        kg_exact(i64::from(v))
    }
}

fn show_percent(v: Option<u32>) -> String {
    v.map(|v| kg_exact(i64::from(v) * 100)).unwrap_or_default()
}

fn ratio(milli: u32) -> String {
    crate::i18n::decimal(format!("{:.2}:1", f64::from(milli) / 1000.0))
}

/// The sentence of the engine, for a case the page has no words for.
fn unresolved(u: &Unresolved) -> String {
    match u {
        Unresolved::Missing(s) => format!("{} : {s}", tr("manquant")),
        Unresolved::Invalid(s) => format!("{} : {s}", tr("invalide")),
        Unresolved::NeedsEngineer(s) => format!("{} : {s}", tr("ing\u{e9}nieur requis")),
    }
}

/// What a projector still needs, by the names of its fields.
fn projector_needs(p: &ProjectorSetup, u: &Unresolved) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if p.lens.throw_min_milli == 0 || p.lens.throw_max_milli == 0 {
        out.push(tr("rapport de projection de l\u{2019}objectif").into());
    } else if p.lens.throw_max_milli < p.lens.throw_min_milli {
        out.push(tr("rapport maximal plus grand que le minimal").into());
    }
    if p.distance == ZERO {
        out.push(tr("distance").into());
    }
    if p.wanted_width == ZERO {
        out.push(tr("largeur d\u{2019}image").into());
    }
    if out.is_empty() {
        out.push(unresolved(u));
    }
    out
}

fn camera_needs(c: &CameraSetup, u: &Unresolved) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if c.camera.sensor_w == ZERO || c.camera.sensor_h == ZERO {
        out.push(tr("taille du capteur").into());
    }
    if c.camera.focal_min == ZERO || c.camera.focal_max == ZERO {
        out.push(tr("focales de l\u{2019}objectif").into());
    } else if c.camera.focal_max < c.camera.focal_min {
        out.push(tr("focale maximale plus grande que la minimale").into());
    }
    if c.distance == ZERO {
        out.push(tr("distance").into());
    }
    if out.is_empty() {
        out.push(unresolved(u));
    }
    out
}

fn group_needs(g: &Group, est: &LoadEstimate) -> Vec<String> {
    let mut out: Vec<String> = g
        .items
        .iter()
        .filter(|i| i.weight_g.is_none())
        .map(|i| format!("{} {}", tr("poids de"), i.label))
        .collect();
    if g.factor_milli == 0 {
        out.push(tr("facteur de charge").into());
    } else if g.factor_milli < 1000 {
        out.push(tr("facteur de charge d\u{2019}au moins 1").into());
    }
    match g.hoists.len() {
        0 => out.push(tr("au moins un palan").into()),
        2 if g.distribution == Distribution::Statics
            && g.hoists[0].position == g.hoists[1].position =>
        {
            out.push(tr("deux palans \u{e0} des positions diff\u{e9}rentes").into());
        }
        n if n > 2 && g.distribution == Distribution::Statics => out.push(format!(
            "{n} {}",
            tr("palans : la r\u{e9}partition doit venir d\u{2019}un ing\u{e9}nieur")
        )),
        _ => {}
    }
    if out.is_empty() {
        out.extend(est.unresolved.iter().map(unresolved));
    }
    out
}

fn aspect_code(a: Aspect) -> String {
    format!("{}:{}", a.w, a.h)
}

/// An unresolved result is never subtle.
fn open_block(needs: Vec<String>, testid: &'static str) -> AnyView {
    let rows = needs
        .into_iter()
        .map(|n| view! { <li>{n}</li> })
        .collect_view();
    view! {
        <div class="rig-open" role="status" data-testid=testid>
            <strong>{tr("NON R\u{c9}SOLU")}</strong><span>{tr("Il manque :")}</span><ul>{rows}</ul>
        </div>
    }
    .into_any()
}

fn fact(name: &'static str, value: String) -> AnyView {
    view! { <dt>{name}</dt><dd>{value}</dd> }.into_any()
}

/// A labelled field that saves when it is left, and takes back its value when refused.
fn field(
    label: &'static str,
    testid: &'static str,
    value: String,
    hint: &'static str,
    wide: bool,
    save: impl Fn(&str) -> bool + 'static,
) -> AnyView {
    let saved = value.clone();
    view! {
        <label class:wide=wide>{label}<input class="field" data-testid=testid placeholder=hint prop:value=value
            on:change=move |e: Event| if !save(&event_target_value(&e)) { restore(&e, &saved) } /></label>
    }
    .into_any()
}

#[component]
pub fn RiggingSection(
    ctl: Option<ProjectCtl>,
    #[prop(optional, into)] units: Signal<UnitMode>,
) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-rigging">
                <NeedProject testid="rigging-no-project" text=tr("Ouvrez un projet pour calculer ses projecteurs, cam\u{e9}ras et charges.") />
            </div>
        }
        .into_any();
    };
    let doc = move || parse(ctl.rigging.get());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    // Apply a change; show its refusal, or save the result. Returns whether it was accepted.
    let edit = move |f: &dyn Fn(&mut RiggingProject) -> Result<(), String>| -> bool {
        let mut d = parse(ctl.rigging.get_untracked());
        match f(&mut d).and_then(|()| serde_json::to_string(&d).map_err(|e| e.to_string())) {
            Ok(j) => {
                err.set(None);
                ctl.on_set_rigging.run(Some(j));
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let picked = RwSignal::new(PICKED.get());
    let pick = move |p: Option<Pick>| {
        PICKED.set(p);
        err.set(None);
        picked.set(p);
    };
    // The chosen setup while it exists, else the first there is.
    let current = Memo::new(move |_| {
        let d = doc();
        let (p, c, g) = (d.projectors.len(), d.cameras.len(), d.groups.len());
        picked
            .get()
            .filter(|x| match *x {
                Pick::Projector(i) => i < p,
                Pick::Camera(i) => i < c,
                Pick::Group(i) => i < g,
            })
            .or((p > 0).then_some(Pick::Projector(0)))
            .or((c > 0).then_some(Pick::Camera(0)))
            .or((g > 0).then_some(Pick::Group(0)))
    });
    let here = move || current.get_untracked();
    // Lengths in a field and in a cell: one system, the project's.
    let len = move |l: Length| format_length(l.um(), units.get().compact());
    let len_or_empty = move |l: Length| {
        if l == ZERO { String::new() } else { len(l) }
    };
    let hint = move || {
        if units.get().is_imperial() {
            "24' 6\""
        } else {
            "7.5 m"
        }
    };

    // ---- left: the three lists ----
    let new_names: [RwSignal<String>; 3] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let add = move |kind: usize| {
        let name = new_names[kind].get_untracked().trim().to_string();
        if name.is_empty() {
            return;
        }
        let at = std::cell::Cell::new(0);
        if edit(&|d| {
            match kind {
                0 => {
                    at.set(d.projectors.len());
                    d.projectors.push(ProjectorSetup {
                        label: name.clone(),
                        lens: Lens {
                            name: String::new(),
                            throw_min_milli: 0,
                            throw_max_milli: 0,
                            shift_up_milli: None,
                            shift_down_milli: None,
                            shift_side_milli: None,
                            source: String::new(),
                        },
                        aspect: Aspect::SIXTEEN_NINE,
                        distance: ZERO,
                        wanted_width: ZERO,
                        offset_up_um: 0,
                        offset_side_um: 0,
                    });
                }
                1 => {
                    at.set(d.cameras.len());
                    d.cameras.push(CameraSetup {
                        label: name.clone(),
                        camera: Camera {
                            name: String::new(),
                            sensor_w: ZERO,
                            sensor_h: ZERO,
                            focal_min: ZERO,
                            focal_max: ZERO,
                            source: String::new(),
                        },
                        distance: ZERO,
                    });
                }
                _ => {
                    at.set(d.groups.len());
                    // No default factor: the reviewer states it.
                    d.groups.push(Group {
                        label: name.clone(),
                        items: vec![],
                        hoists: vec![],
                        factor_milli: 0,
                        distribution: Distribution::Statics,
                    });
                }
            }
            Ok(())
        }) {
            new_names[kind].set(String::new());
            pick(Some([Pick::Projector, Pick::Camera, Pick::Group][kind](
                at.get(),
            )));
        }
    };
    let row = move |p: Pick, testid: String, name: String, state: (&'static str, String)| {
        view! {
            <li><button type="button" class="nav-row" data-testid=testid
                aria-current=move || (current.get() == Some(p)).then_some("true")
                on:click=move |_| pick(Some(p))>
                <span>{name}</span><span class=state.0>{state.1}</span>
            </button></li>
        }
    };
    let open = || ("chip warn", tr("non r\u{e9}solu").to_string());
    let adder = move |kind: usize,
                      testid: &'static str,
                      name_id: &'static str,
                      ph: &'static str| {
        view! {
            <div class="case-entry rig-add">
                <input class="field" placeholder=ph aria-label=ph data-testid=name_id
                    prop:value=move || new_names[kind].get() on:input=move |e| new_names[kind].set(event_target_value(&e))
                    on:keydown=move |e| if e.key() == "Enter" { add(kind) } />
                <button type="button" class="btn" data-testid=testid disabled=move || new_names[kind].with(|n| n.trim().is_empty())
                    on:click=move |_| add(kind)>{tr("Ajouter")}</button>
            </div>
        }
    };
    let projector_rows = move || {
        let d = doc();
        analyze(&d)
            .projectors
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let state = match &r.fit {
                    Err(_) => open(),
                    Ok(f) if !f.in_range => ("chip bad", tr("hors plage").into()),
                    Ok(_) if matches!(r.shift, ShiftCheck::Exceeds { .. }) => {
                        ("chip bad", tr("d\u{e9}calage").into())
                    }
                    Ok(_) if matches!(r.shift, ShiftCheck::Unresolved(_)) => open(),
                    Ok(f) => ("muted", ratio(f.required_throw_milli)),
                };
                row(
                    Pick::Projector(i),
                    format!("rig-projector-{i}"),
                    r.label,
                    state,
                )
            })
            .collect_view()
    };
    let camera_rows = move || {
        let d = doc();
        analyze(&d)
            .cameras
            .into_iter()
            .zip(d.cameras)
            .enumerate()
            .map(|(i, (r, c))| {
                let state = match r.cone {
                    Err(_) => open(),
                    Ok(_) => ("muted", len(c.distance)),
                };
                row(Pick::Camera(i), format!("rig-camera-{i}"), r.label, state)
            })
            .collect_view()
    };
    let group_rows = move || {
        doc()
            .groups
            .into_iter()
            .enumerate()
            .map(|(i, g)| {
                let e = estimate(&g);
                let state = if !e.unresolved.is_empty() {
                    open()
                } else if e.reactions.iter().any(|r| r.over_wll == Some(true)) {
                    ("chip bad", tr("d\u{e9}passe la CMU").into())
                } else if e.reactions.iter().any(|r| r.uplift) {
                    ("chip bad", tr("soul\u{e8}vement").into())
                } else {
                    ("muted", kg_up(e.total_g))
                };
                row(Pick::Group(i), format!("rig-group-{i}"), g.label, state)
            })
            .collect_view()
    };

    // ---- middle: the drawing and the results of the chosen setup ----
    let remove = move |_| {
        let Some(p) = here() else { return };
        if edit(&|d| {
            match p {
                Pick::Projector(i) => drop(d.projectors.remove(i)),
                Pick::Camera(i) => drop(d.cameras.remove(i)),
                Pick::Group(i) => drop(d.groups.remove(i)),
            }
            Ok(())
        }) {
            pick(None);
        }
    };
    let head = move || {
        let d = doc();
        let name = match current.get()? {
            Pick::Projector(i) => d.projectors.get(i)?.label.clone(),
            Pick::Camera(i) => d.cameras.get(i)?.label.clone(),
            Pick::Group(i) => d.groups.get(i)?.label.clone(),
        };
        Some(view! {
            <div class="pane-head"><h2 data-testid="rig-title">{name}</h2>
                <button type="button" class="btn" data-testid="rig-remove" on:click=remove>{tr("Supprimer")}</button></div>
        })
    };
    let shift_text = move |p: &ProjectorSetup, s: &ShiftCheck| -> (&'static str, String) {
        let l = |um: i64| len(Length::from_um(um));
        match s {
            _ if p.offset_up_um == 0 && p.offset_side_um == 0 => {
                ("", tr("image centr\u{e9}e sur l\u{2019}objectif").into())
            }
            ShiftCheck::Within {
                margin_um,
                combined_shift_unchecked,
            } => {
                let mut t = format!("{} {}", tr("possible, marge"), l(*margin_um));
                if *combined_shift_unchecked {
                    t.push_str(". ");
                    t.push_str(tr(
                        "La limite combin\u{e9}e du fabricant n\u{2019}est pas v\u{e9}rifi\u{e9}e.",
                    ));
                }
                (
                    if *combined_shift_unchecked {
                        "chip warn"
                    } else {
                        "chip ok"
                    },
                    t,
                )
            }
            ShiftCheck::Exceeds { axis, by_um } => {
                let what = match *axis {
                    "vertical up" => tr("vers le haut"),
                    "vertical down" => tr("vers le bas"),
                    _ => tr("de c\u{f4}t\u{e9}"),
                };
                (
                    "chip bad",
                    format!("{} {what} {} {}", tr("trop"), tr("de"), l(*by_um)),
                )
            }
            ShiftCheck::Unresolved(_) => (
                "chip warn",
                tr("NON R\u{c9}SOLU : limite de l\u{2019}objectif non indiqu\u{e9}e").into(),
            ),
        }
    };
    let projector_view = move |p: &ProjectorSetup, r: &ProjectorResult| {
        let f = match &r.fit {
            Err(u) => return open_block(projector_needs(p, u), "rig-fit-unresolved"),
            Ok(f) => f,
        };
        let zone = throw_range_for_width(&p.lens, p.wanted_width)
            .map(|z| {
                format!(
                    "{} {} {}",
                    len(z.distance_min),
                    tr("\u{e0}"),
                    len(z.distance_max)
                )
            })
            .unwrap_or_default();
        let (sc, st) = shift_text(p, &r.shift);
        let (fc, ft) = if f.in_range {
            ("chip ok", tr("dans la plage de l\u{2019}objectif"))
        } else {
            ("chip bad", tr("hors plage de l\u{2019}objectif"))
        };
        view! {
            {draw::projector(p, f, units.get().compact())}
            <dl class="facts" data-testid="rig-projector-result">
                <dt>{tr("Rapport requis")}</dt><dd data-testid="rig-fit">{ratio(f.required_throw_milli)}" "<span class=fc>{ft}</span></dd>
                {fact(tr("Distances possibles pour cette largeur"), zone)}
                <dt>{tr("D\u{e9}calage")}</dt><dd data-testid="rig-shift"><span class=sc>{st}</span></dd>
                {fact(tr("Hauteur d\u{2019}image"), len(f.image_height))}
                {fact(tr("M\u{e9}thode"), f.method.to_string())}
            </dl>
        }
        .into_any()
    };
    let camera_view = move |c: &CameraSetup, r: &cablepath_rigging::project::CameraResult| {
        let k = match &r.cone {
            Err(u) => return open_block(camera_needs(c, u), "rig-cone-unresolved"),
            Ok(k) => k,
        };
        let size = |v: &cablepath_rigging::camera::Coverage| {
            format!("{} \u{d7} {}", len(v.width), len(v.height))
        };
        view! {
            {draw::camera(c, k, units.get().compact())}
            <dl class="facts" data-testid="rig-camera-result">
                {fact(tr("Cadre large"), size(&k.wide))}
                {fact(tr("Cadre serr\u{e9}"), size(&k.tight))}
                {fact(tr("M\u{e9}thode"), k.method.to_string())}
            </dl>
        }
        .into_any()
    };

    // Loads: two tables under the drawing. The new row is typed under each table.
    let it: [RwSignal<String>; 5] = std::array::from_fn(|_| RwSignal::new(String::new()));
    let hs: [RwSignal<String>; 3] = std::array::from_fn(|_| RwSignal::new(String::new()));
    it[1].set("1".into());
    let group_edit = move |f: &dyn Fn(&mut Group) -> Result<(), String>| -> bool {
        let Some(Pick::Group(i)) = here() else {
            return false;
        };
        edit(&|d| f(d.groups.get_mut(i).ok_or("?")?))
    };
    let quantity = |s: &str| {
        s.trim()
            .parse::<u32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or_else(|| tr("Entrez une quantit\u{e9} d\u{2019}au moins 1.").to_string())
    };
    let named = |s: &str| match s.trim() {
        "" => Err(tr("Il faut un nom.").to_string()),
        t => Ok(t.to_string()),
    };
    let add_item = move |_| {
        let v = it.map(|s| s.get_untracked());
        if group_edit(&|g| {
            g.items.push(LoadItem {
                label: named(&v[0])?,
                quantity: quantity(&v[1])?,
                // An empty weight stays unknown and the estimate says so.
                weight_g: thousandths(&v[2])?,
                position: Length::from_um(signed_um(&v[3])?),
                source: v[4].trim().into(),
            });
            Ok(())
        }) {
            for s in it {
                s.set(String::new());
            }
            it[1].set("1".into());
        }
    };
    let add_hoist = move |_| {
        let v = hs.map(|s| s.get_untracked());
        if group_edit(&|g| {
            g.hoists.push(Hoist {
                label: named(&v[0])?,
                position: Length::from_um(signed_um(&v[1])?),
                wll_g: thousandths(&v[2])?,
            });
            Ok(())
        }) {
            for s in hs {
                s.set(String::new());
            }
        }
    };
    let entry =
        move |s: RwSignal<String>, label: &'static str, ph: String, testid: &'static str| {
            view! {
                <input class="field" placeholder=ph aria-label=label data-testid=testid
                    prop:value=move || s.get() on:input=move |e| s.set(event_target_value(&e)) />
            }
        };
    let cell = move |label: &'static str, testid: String, value: String, save: SaveCell| {
        let saved = value.clone();
        view! {
            <input class="field" aria-label=label data-testid=testid prop:value=value
                on:change=move |e: Event| { let t = event_target_value(&e); if !group_edit(&|g| save(g, &t)) { restore(&e, &saved); } } />
        }
    };
    let cur_group = move || match current.get() {
        Some(Pick::Group(i)) => doc().groups.into_iter().nth(i),
        _ => None,
    };
    let item_list = move || {
        keep_focus();
        let u = units.get();
        cur_group()
            .map(|g| g.items)
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(k, i)| (k, i, u))
            .collect::<Vec<_>>()
    };
    let item_row = move |(k, i, _): (usize, LoadItem, UnitMode)| {
        let no_weight = i.weight_g.is_none();
        view! {
            <tr class:warn=no_weight data-testid="rig-item">
                <td>{cell(tr("Charge"), format!("rig-it-{k}-name"), i.label, Box::new(move |g, t| { g.items[k].label = named(t)?; Ok(()) }))}</td>
                <td class="num">{cell(tr("Quantit\u{e9}"), format!("rig-it-{k}-qty"), i.quantity.to_string(), Box::new(move |g, t| { g.items[k].quantity = quantity(t)?; Ok(()) }))}</td>
                <td class="num">{cell(tr("Poids unitaire (kg)"), format!("rig-it-{k}-weight"), i.weight_g.map(kg_exact).unwrap_or_default(), Box::new(move |g, t| { g.items[k].weight_g = thousandths(t)?; Ok(()) }))}</td>
                <td>{cell(tr("Position"), format!("rig-it-{k}-pos"), untrack(|| len(i.position)), Box::new(move |g, t| { g.items[k].position = Length::from_um(signed_um(t)?); Ok(()) }))}</td>
                <td>{cell(tr("Source du poids"), format!("rig-it-{k}-source"), i.source, Box::new(move |g, t| { g.items[k].source = t.trim().into(); Ok(()) }))}</td>
                <td class="act"><button type="button" class="row-x" aria-label=tr("Retirer") title=tr("Retirer") data-testid=format!("rig-it-{k}-del")
                    on:click=move |_| { group_edit(&|g| { if k < g.items.len() { g.items.remove(k); } Ok(()) }); }>{crate::icons::close()}</button></td>
            </tr>
        }
    };
    let hoist_list = move || {
        keep_focus();
        let u = units.get();
        let Some(g) = cur_group() else {
            return Vec::new();
        };
        let e = estimate(&g);
        g.hoists
            .into_iter()
            .enumerate()
            .map(|(k, h)| (k, h, e.reactions.get(k).cloned(), u))
            .collect::<Vec<_>>()
    };
    let hoist_row = move |(k, h, r, _): (
        usize,
        Hoist,
        Option<cablepath_rigging::load::Reaction>,
        UnitMode,
    )| {
        let over = r.as_ref().is_some_and(|r| r.over_wll == Some(true));
        let uplift = r.as_ref().is_some_and(|r| r.uplift);
        let result = match &r {
            None => {
                view! { <td colspan="3"><span class="chip warn">{tr("NON R\u{c9}SOLU")}</span></td> }
                    .into_any()
            }
            Some(r) => {
                let used = r.utilisation_milli.map_or_else(
                    || tr("CMU inconnue").to_string(),
                    |u| crate::i18n::decimal(format!("{},{} %", u / 10, u % 10)),
                );
                let class = if over || uplift {
                    "chip bad"
                } else if r.utilisation_milli.is_none() {
                    "chip warn"
                } else {
                    ""
                };
                let note = match (over, uplift) {
                    (true, _) => format!("{used}, {}", tr("d\u{e9}passe la CMU")),
                    (_, true) => format!("{used}, {}", tr("soul\u{e8}vement")),
                    _ => used,
                };
                view! {
                    <td class="num">{kg_up(r.static_g)}</td><td class="num"><strong>{kg_up(r.factored_g)}</strong></td>
                    <td><span class=class>{note}</span></td>
                }
                .into_any()
            }
        };
        view! {
            <tr class:bad=over || uplift data-testid="rig-reaction">
                <td>{cell(tr("Palan"), format!("rig-hs-{k}-name"), h.label, Box::new(move |g, t| { g.hoists[k].label = named(t)?; Ok(()) }))}</td>
                <td>{cell(tr("Position"), format!("rig-hs-{k}-pos"), untrack(|| len(h.position)), Box::new(move |g, t| { g.hoists[k].position = Length::from_um(signed_um(t)?); Ok(()) }))}</td>
                <td class="num">{cell(tr("CMU (kg)"), format!("rig-hs-{k}-wll"), h.wll_g.map(kg_exact).unwrap_or_default(), Box::new(move |g, t| { g.hoists[k].wll_g = thousandths(t)?; Ok(()) }))}</td>
                {result}
                <td class="act"><button type="button" class="row-x" aria-label=tr("Retirer") title=tr("Retirer") data-testid=format!("rig-hs-{k}-del")
                    on:click=move |_| { group_edit(&|g| { if k < g.hoists.len() { g.hoists.remove(k); } Ok(()) }); }>{crate::icons::close()}</button></td>
            </tr>
        }
    };
    let group_top = move || {
        let g = cur_group()?;
        let e = estimate(&g);
        let drawing = draw::group(&g, &e, units.get().compact());
        let open = (!e.unresolved.is_empty())
            .then(|| open_block(group_needs(&g, &e), "rig-load-unresolved"));
        Some(view! { {drawing}{open} })
    };
    let group_facts = move || {
        let g = cur_group().filter(|g| !g.items.is_empty() && !g.hoists.is_empty())?;
        let e = estimate(&g);
        let total = if g.items.iter().any(|i| i.weight_g.is_none()) {
            tr("NON R\u{c9}SOLU").to_string()
        } else {
            kg_up(e.total_g)
        };
        Some(view! {
            <dl class="facts" data-testid="rig-load-result">
                {fact(tr("Charge totale"), total)}
                {fact(tr("M\u{e9}thode"), format!("{} ({})", e.method, e.engine_version))}
            </dl>
        })
    };
    let kind = Memo::new(move |_| current.get().map(|p| std::mem::discriminant(&p)));
    let centre = move || {
        let is_group = kind.get() == Some(std::mem::discriminant(&Pick::Group(0)));
        if is_group {
            return view! {
                {group_top}
                <h3>{tr("Palans")}</h3>
                <table class="table" data-testid="rig-hoists">
                    <thead><tr><th>{tr("Palan")}</th><th>{tr("Position")}</th><th class="num">{tr("CMU (kg)")}</th><th class="num">{tr("Statique")}</th><th class="num">{tr("Major\u{e9}e")}</th><th>{tr("Utilisation")}</th><th></th></tr></thead>
                    <tbody><For each=hoist_list key=|r| format!("{r:?}") children=hoist_row /></tbody>
                    <tfoot><tr class="entry">
                        <td>{entry(hs[0], tr("Palan"), tr("Nom du palan").into(), "rig-hs-label")}</td>
                        <td>{move || entry(hs[1], tr("Position"), hint().into(), "rig-hs-pos")}</td>
                        <td class="num">{entry(hs[2], tr("CMU (kg)"), "kg".into(), "rig-hs-wll")}</td>
                        <td></td><td></td><td></td>
                        <td class="act"><button type="button" class="btn primary" data-testid="rig-add-hoist"
                            disabled=move || hs[0].with(|t| t.trim().is_empty()) || hs[1].with(|t| t.trim().is_empty()) on:click=add_hoist>{tr("Ajouter")}</button></td>
                    </tr></tfoot>
                </table>
                <h3>{tr("Charges")}</h3>
                <table class="table" data-testid="rig-items">
                    <thead><tr><th>{tr("Charge")}</th><th class="num">{tr("Quantit\u{e9}")}</th><th class="num">{tr("Poids unitaire (kg)")}</th><th>{tr("Position")}</th><th>{tr("Source du poids")}</th><th></th></tr></thead>
                    <tbody><For each=item_list key=|r| format!("{r:?}") children=item_row /></tbody>
                    <tfoot><tr class="entry">
                        <td>{entry(it[0], tr("Charge"), tr("Nom de la charge").into(), "rig-it-label")}</td>
                        <td class="num">{entry(it[1], tr("Quantit\u{e9}"), "1".into(), "rig-it-qty")}</td>
                        <td class="num">{entry(it[2], tr("Poids unitaire (kg)"), "kg".into(), "rig-it-weight")}</td>
                        <td>{move || entry(it[3], tr("Position"), hint().into(), "rig-it-pos")}</td>
                        <td>{entry(it[4], tr("Source du poids"), tr("Fiche technique").into(), "rig-it-src")}</td>
                        <td class="act"><button type="button" class="btn primary" data-testid="rig-add-item"
                            disabled=move || it[0].with(|t| t.trim().is_empty()) || it[3].with(|t| t.trim().is_empty()) on:click=add_item>{tr("Ajouter")}</button></td>
                    </tr></tfoot>
                </table>
                {group_facts}
            }
            .into_any();
        }
        (move || {
            let d = doc();
            let report = analyze(&d);
            match current.get() {
                Some(Pick::Projector(i)) => {
                    d.projectors
                        .get(i)
                        .zip(report.projectors.get(i))
                        .map(|(p, r)| projector_view(p, r))
                }
                Some(Pick::Camera(i)) => {
                    d.cameras
                        .get(i)
                        .zip(report.cameras.get(i))
                        .map(|(c, r)| camera_view(c, r))
                }
                Some(Pick::Group(_)) => None,
                None => Some(
                    view! {
                        <div class="empty"><p>{tr("Ajoutez un projecteur, une cam\u{e9}ra ou un groupe suspendu \u{e0} gauche. Il se dessine ici, \u{e0} l\u{2019}\u{e9}chelle.")}</p></div>
                    }
                    .into_any(),
                ),
            }
        })
        .into_any()
    };

    // ---- right: the values of the chosen setup ----
    let projector_form = move |i: usize, p: ProjectorSetup| {
        let set = move |f: &dyn Fn(&mut ProjectorSetup) -> Result<(), String>| {
            edit(&|d| f(d.projectors.get_mut(i).ok_or("?")?))
        };
        let aspects = [
            Aspect::SIXTEEN_NINE,
            Aspect::SIXTEEN_TEN,
            Aspect::FOUR_THREE,
        ];
        let opts = aspects
            .into_iter()
            .map(|a| view! { <option value=aspect_code(a) selected=a == p.aspect>{aspect_code(a)}</option> })
            .collect_view();
        let off = |um: i64| {
            if um == 0 {
                "0".into()
            } else {
                len(Length::from_um(um))
            }
        };
        view! {
            <section>
                <h3>{tr("Projecteur")}</h3>
                <div class="side-form">
                    {field(tr("Nom"), "rig-pj-label", p.label.clone(), "", true, move |t| set(&|p| { p.label = named(t)?; Ok(()) }))}
                    {field(tr("Distance"), "rig-pj-dist", len_or_empty(p.distance), hint(), false, move |t| set(&|p| { p.distance = known_length(t)?; Ok(()) }))}
                    {field(tr("Largeur d\u{2019}image"), "rig-pj-width", len_or_empty(p.wanted_width), hint(), false, move |t| set(&|p| { p.wanted_width = known_length(t)?; Ok(()) }))}
                    <label>{tr("Format d\u{2019}image")}<select class="field" data-testid="rig-pj-aspect"
                        on:change=move |e| { let v = event_target_value(&e); set(&|p| { if let Some(a) = aspects.iter().find(|a| aspect_code(**a) == v) { p.aspect = *a; } Ok(()) }); }>{opts}</select></label>
                </div>
            </section>
            <section>
                <h3>{tr("Objectif")}</h3>
                <Help text=tr("Le rapport de projection et le d\u{e9}calage viennent de la fiche technique. Le d\u{e9}calage est en % de la hauteur d\u{2019}image vers le haut et le bas, en % de la largeur de c\u{f4}t\u{e9}. Laissez vide ce qui n\u{2019}est pas publi\u{e9}.") />
                <div class="side-form">
                    {field(tr("Mod\u{e8}le"), "rig-pj-lens", p.lens.name.clone(), "", true, move |t| set(&|p| { p.lens.name = t.trim().into(); Ok(()) }))}
                    {field(tr("Rapport minimal"), "rig-pj-min", show_milli(p.lens.throw_min_milli), "1,2", false, move |t| set(&|p| { p.lens.throw_min_milli = milli(t)?; Ok(()) }))}
                    {field(tr("Rapport maximal"), "rig-pj-max", show_milli(p.lens.throw_max_milli), "1,8", false, move |t| set(&|p| { p.lens.throw_max_milli = milli(t)?; Ok(()) }))}
                    {field(tr("D\u{e9}calage haut (%)"), "rig-pj-up", show_percent(p.lens.shift_up_milli), "", false, move |t| set(&|p| { p.lens.shift_up_milli = percent(t)?; Ok(()) }))}
                    {field(tr("D\u{e9}calage bas (%)"), "rig-pj-down", show_percent(p.lens.shift_down_milli), "", false, move |t| set(&|p| { p.lens.shift_down_milli = percent(t)?; Ok(()) }))}
                    {field(tr("D\u{e9}calage c\u{f4}t\u{e9} (%)"), "rig-pj-side", show_percent(p.lens.shift_side_milli), "", false, move |t| set(&|p| { p.lens.shift_side_milli = percent(t)?; Ok(()) }))}
                    {field(tr("Source"), "rig-pj-src", p.lens.source.clone(), tr("Fiche technique"), true, move |t| set(&|p| { p.lens.source = t.trim().into(); Ok(()) }))}
                </div>
            </section>
            <section>
                <h3>{tr("Centre de l\u{2019}image")}</h3>
                <Help text=tr("O\u{f9} tombe le centre de l\u{2019}image par rapport \u{e0} l\u{2019}objectif. Un signe moins va vers le bas ou vers la gauche.") />
                <div class="side-form">
                    {field(tr("Au-dessus"), "rig-pj-offup", off(p.offset_up_um), "0", false, move |t| set(&|p| { p.offset_up_um = if t.trim().is_empty() { 0 } else { signed_um(t)? }; Ok(()) }))}
                    {field(tr("\u{c0} droite"), "rig-pj-offside", off(p.offset_side_um), "0", false, move |t| set(&|p| { p.offset_side_um = if t.trim().is_empty() { 0 } else { signed_um(t)? }; Ok(()) }))}
                </div>
            </section>
        }
        .into_any()
    };
    let camera_form = move |i: usize, c: CameraSetup| {
        let set = move |f: &dyn Fn(&mut CameraSetup) -> Result<(), String>| {
            edit(&|d| f(d.cameras.get_mut(i).ok_or("?")?))
        };
        // Sensors and lenses are published in millimetres everywhere.
        let mm = |l: Length| show_milli(u32::try_from(l.um()).unwrap_or(0));
        let from_mm = |t: &str| {
            thousandths(t.trim().trim_end_matches("mm")).map(|v| Length::from_um(v.unwrap_or(0)))
        };
        view! {
            <section>
                <h3>{tr("Cam\u{e9}ra")}</h3>
                <div class="side-form">
                    {field(tr("Nom"), "rig-cm-label", c.label.clone(), "", true, move |t| set(&|c| { c.label = named(t)?; Ok(()) }))}
                    {field(tr("Distance au sujet"), "rig-cm-dist", len_or_empty(c.distance), hint(), true, move |t| set(&|c| { c.distance = known_length(t)?; Ok(()) }))}
                </div>
            </section>
            <section>
                <h3>{tr("Capteur et objectif")}</h3>
                <div class="side-form">
                    {field(tr("Mod\u{e8}le"), "rig-cm-name", c.camera.name.clone(), "", true, move |t| set(&|c| { c.camera.name = t.trim().into(); Ok(()) }))}
                    {field(tr("Capteur, largeur (mm)"), "rig-cm-sw", mm(c.camera.sensor_w), "9,59", false, move |t| set(&|c| { c.camera.sensor_w = from_mm(t)?; Ok(()) }))}
                    {field(tr("Capteur, hauteur (mm)"), "rig-cm-sh", mm(c.camera.sensor_h), "5,39", false, move |t| set(&|c| { c.camera.sensor_h = from_mm(t)?; Ok(()) }))}
                    {field(tr("Focale minimale (mm)"), "rig-cm-fmin", mm(c.camera.focal_min), "9", false, move |t| set(&|c| { c.camera.focal_min = from_mm(t)?; Ok(()) }))}
                    {field(tr("Focale maximale (mm)"), "rig-cm-fmax", mm(c.camera.focal_max), "200", false, move |t| set(&|c| { c.camera.focal_max = from_mm(t)?; Ok(()) }))}
                    {field(tr("Source"), "rig-cm-src", c.camera.source.clone(), tr("Fiche technique"), true, move |t| set(&|c| { c.camera.source = t.trim().into(); Ok(()) }))}
                </div>
            </section>
        }
        .into_any()
    };
    let group_form = move |g: Group| {
        let equal = g.distribution == Distribution::EqualShare;
        view! {
            <section>
                <div class="rig-notice" role="note" data-testid="rig-notice">
                    <p>{tr("Estimation seulement. Ce n'est pas un calcul d'ing\u{e9}nierie. Un gr\u{e9}eur qualifi\u{e9} ou un ing\u{e9}nieur en structure doit r\u{e9}viser et approuver chaque charge avant son utilisation.")}</p>
                    <p class="muted" data-testid="rig-notice-status">{tr("Texte PROPOS\u{c9} : en attente d'approbation.")}</p>
                </div>
            </section>
            <section>
                <h3>{tr("Groupe suspendu")}</h3>
                <Help text=tr("Les positions se mesurent le long du pont, depuis son extr\u{e9}mit\u{e9} gauche. Un ou deux palans se calculent. \u{c0} partir de trois, la r\u{e9}partition doit venir d\u{2019}un ing\u{e9}nieur, ou vous posez vous-m\u{ea}me l\u{2019}hypoth\u{e8}se d\u{2019}une charge \u{e9}gale.") />
                <div class="side-form">
                    {field(tr("Nom"), "rig-gp-label", g.label.clone(), "", true, move |t| group_edit(&|g| { g.label = named(t)?; Ok(()) }))}
                    {field(tr("Facteur de charge"), "rig-gp-factor", show_milli(g.factor_milli), "1,25", false, move |t| group_edit(&|g| { g.factor_milli = milli(t)?; Ok(()) }))}
                    <label class="wide">{tr("R\u{e9}partition")}<select class="field" data-testid="rig-gp-share"
                        on:change=move |e| { let eq = event_target_value(&e) == "equal"; group_edit(&|g| { g.distribution = if eq { Distribution::EqualShare } else { Distribution::Statics }; Ok(()) }); }>
                        <option value="statics" selected=!equal>{tr("Selon les positions")}</option>
                        <option value="equal" selected=equal>{tr("Charge \u{e9}gale par palan (votre hypoth\u{e8}se)")}</option>
                    </select></label>
                </div>
            </section>
        }
        .into_any()
    };
    let panel = move || {
        keep_focus();
        let d = doc();
        match current.get()? {
            Pick::Projector(i) => Some(projector_form(i, d.projectors.get(i)?.clone())),
            Pick::Camera(i) => Some(camera_form(i, d.cameras.get(i)?.clone())),
            Pick::Group(i) => Some(group_form(d.groups.get(i)?.clone())),
        }
    };

    view! {
        <div class="concept-ws doc-ws rig-ws" data-testid="section-rigging">
            <div class="cw-pane cw-left">
                <div class="pane-head"><h2>{tr("Projecteurs")}</h2></div>
                <ul class="gear-items" data-testid="rigging-projectors">{projector_rows}</ul>
                {adder(0, "rig-add-projector", "rig-add-projector-name", tr("Nom du projecteur"))}
                <div class="pane-head"><h2>{tr("Cam\u{e9}ras")}</h2></div>
                <ul class="gear-items" data-testid="rigging-cameras">{camera_rows}</ul>
                {adder(1, "rig-add-camera", "rig-add-camera-name", tr("Nom de la cam\u{e9}ra"))}
                <div class="pane-head"><h2>{tr("Groupes suspendus")}</h2></div>
                <ul class="gear-items" data-testid="rigging-groups">{group_rows}</ul>
                {adder(2, "rig-add-group", "rig-add-group-name", tr("Nom du groupe"))}
            </div>
            <div class="cw-pane">
                {head}
                <div class="table-page rig-page">{centre}</div>
                {move || err.get().or_else(|| ctl.rigging_error.get()).map(|e| view! { <p role="alert" class="blockers foot" data-testid="rigging-error">{e}</p> })}
            </div>
            <div class="cw-pane cw-right split-side">{panel}</div>
        </div>
    }
    .into_any()
}
