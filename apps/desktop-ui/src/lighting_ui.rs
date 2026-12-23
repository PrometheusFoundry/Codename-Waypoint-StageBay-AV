//! Lighting workspace: the patch seen as universes. Every universe is a grid of its 512
//! channels coloured by fixture, clashes in red, with an inspector to move a fixture.
//! The patch is the one of the Cues page (`CueListDto.fixtures`); the slot map and
//! its clash rule are `cablepath_showctl::patch::universe_map`. Nothing is sent here.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::CueListDto;
use cablepath_showctl::patch::universe_map;
use leptos::prelude::*;

thread_local! {
    /// The chosen fixture id survives the page being rebuilt (it is not saved).
    static SELECTED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub(crate) fn selected() -> String {
    SELECTED.with(|s| s.borrow().clone())
}

pub(crate) fn select(id: &str) {
    SELECTED.with(|s| *s.borrow_mut() = id.to_string());
}

/// Cell colour of fixture number `i`: hues spread apart so neighbours differ.
pub fn hue(i: usize) -> u32 {
    (i as u32 * 47) % 360
}

/// The chosen fixture, or the first one.
fn current(l: &CueListDto) -> Option<usize> {
    let id = selected();
    l.fixtures
        .iter()
        .position(|f| f.id == id)
        .or((!l.fixtures.is_empty()).then_some(0))
}

/// A patch fixture for one mode of a library fixture type, at the first free address of
/// universe 1 (sACN). `slots` are the slot names the library kept from the GDTF file: when
/// there are some, they name the channels and set the width. A type stored before names were
/// kept has none, so its channels are named `Ch1`, `Ch2`, ... from `channels` until they are
/// renamed. Refused when the mode has no channels or no gap fits.
pub fn fixture_from_mode(
    l: &CueListDto,
    type_name: &str,
    channels: u32,
    slots: &[String],
) -> Result<cablepath_app_dto::FixtureDto, String> {
    let channels = if slots.is_empty() {
        channels
    } else {
        slots.len() as u32
    };
    use cablepath_showctl::patch::{Protocol, UniverseSpec, next_free};
    let width = u16::try_from(channels)
        .ok()
        .filter(|w| (1..=512).contains(w))
        .ok_or_else(|| tr("Ce mode n\u{2019}a aucun canal utilisable.").to_string())?;
    let spec = UniverseSpec {
        protocol: Protocol::Sacn,
        universe: 1,
        host: String::new(),
    };
    let patch = cablepath_app_dto::showcontrol::fixtures(l);
    let address = next_free(&patch, &spec, width)
        .ok_or_else(|| tr("Plus de place dans l\u{2019}univers 1.").to_string())?;
    let base: String = type_name
        .chars()
        .map(|c| {
            if matches!(c, '"' | '=' | ',' | '.') {
                '-'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let base = if base.is_empty() {
        "Fixture".to_string()
    } else {
        base
    };
    let taken = |n: &str| {
        l.fixtures
            .iter()
            .any(|f| f.name.trim().eq_ignore_ascii_case(n))
    };
    let mut name = base.clone();
    let mut k = 2;
    while taken(&name) {
        name = format!("{base} {k}");
        k += 1;
    }
    let id = (1..)
        .map(|n| format!("fx{n}"))
        .find(|id| l.fixtures.iter().all(|f| &f.id != id))
        .expect("an unused id exists");
    Ok(cablepath_app_dto::FixtureDto {
        id,
        name,
        protocol: "sacn".into(),
        universe: 1,
        host: String::new(),
        address: i64::from(address),
        attrs: if slots.is_empty() {
            (1..=width).map(|n| format!("Ch{n}")).collect()
        } else {
            slots.to_vec()
        },
        ..Default::default()
    })
}

#[component]
pub fn LightingSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-lighting">
                <div class="page-head"><h2>{tr("\u{c9}clairage")}</h2></div>
                <crate::components::NeedProject text=tr("Ouvrez un projet pour voir son patch lumi\u{e8}re.") testid="lighting-no-project" />
            </div>
        }
        .into_any();
    };
    let list = ctl.cue_list;
    let save = move |l: CueListDto| ctl.on_set_cue_list.run(l);
    let pick = RwSignal::new(0u32); // bumps to redraw after a selection
    let tab = RwSignal::new(false); // false = universes, true = plan
    let gfilter = RwSignal::new(String::new());
    let grp = RwSignal::new(String::new());
    let px = RwSignal::new(String::new());
    let py = RwSignal::new(String::new());
    let addr = RwSignal::new(String::new());
    let uni = RwSignal::new(String::new());
    let err: RwSignal<Option<String>> = RwSignal::new(None);
    let library: RwSignal<Vec<cablepath_app_dto::equipment::EquipmentTypeDto>> =
        RwSignal::new(Vec::new());
    let lib_pick = RwSignal::new(String::new());
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    leptos::task::spawn_local(async move {
        if let Ok(l) = crate::api::ws_equipment_library().await {
            library.set(l);
        }
    });
    let add_from_library = move |_| {
        let v = lib_pick.get_untracked();
        let Some((tid, mode)) = v.split_once('|') else {
            return;
        };
        let lib = library.get_untracked();
        let Some((t, n)) = lib.iter().find(|t| t.id == tid).and_then(|t| {
            t.modes
                .iter()
                .find(|(m, _)| m == mode)
                .map(|(_, n)| (t.clone(), *n))
        }) else {
            return;
        };
        let slots = t
            .mode_slots
            .iter()
            .find(|(m, _)| m == mode)
            .map(|(_, s)| s.clone())
            .unwrap_or_default();
        let mut l = list.get_untracked();
        match fixture_from_mode(&l, &t.name, n, &slots) {
            Ok(f) => {
                select(&f.id);
                l.fixtures.push(f);
                err.set(None);
                save(l);
            }
            Err(e) => err.set(Some(e)),
        }
    };

    let mvr: RwSignal<Option<cablepath_app_dto::mvr::MvrPreviewDto>> = RwSignal::new(None);
    let decisions: RwSignal<crate::lighting_mvr::Decisions> = RwSignal::new(Vec::new());
    let mvr_err: RwSignal<Option<String>> = RwSignal::new(None);
    let on_mvr_pick = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            match crate::api::pick_path("mvr").await {
                Ok(Some(p)) => match crate::api::ws_mvr_read(&p).await {
                    Ok(v) => {
                        decisions.set(vec![None; v.rows.len()]);
                        mvr.set(Some(v));
                        mvr_err.set(None);
                    }
                    Err(e) => mvr_err.set(Some(e)),
                },
                Ok(None) => {}
                Err(e) => mvr_err.set(Some(e)),
            }
        });
    };
    let on_mvr_apply = Callback::new(move |()| {
        let Some(p) = mvr.get_untracked() else {
            return;
        };
        let l = list.get_untracked();
        let take = crate::lighting_mvr::accepted(&l, &p, &decisions.get_untracked());
        match cablepath_app_dto::mvr::apply(&l, &p.rows, &take) {
            Ok(new) => {
                mvr.set(None);
                mvr_err.set(None);
                save(new);
            }
            Err(e) => mvr_err.set(Some(format!(
                "{} : {}",
                e.who,
                crate::lighting_mvr::why_label(e.reason)
            ))),
        }
    });
    let on_mvr_discard = Callback::new(move |()| {
        mvr.set(None);
        mvr_err.set(None);
    });

    let rows = move || {
        pick.track();
        let l = list.get();
        let cur = current(&l);
        let only = gfilter.get();
        l.fixtures
            .iter()
            .enumerate()
            .filter(|(_, f)| only.is_empty() || f.group == only)
            .map(|(i, f)| {
                let id = f.id.clone();
                view! {
                    <tr class:mx-selected=move || cur == Some(i) data-testid="lt-fixture"
                        on:click=move |_| { select(&id); pick.update(|n| *n += 1); err.set(None); }>
                        <td><span class="lt-sw" style:background=format!("hsl({}, 55%, 45%)", hue(i))></span>{f.name.clone()}</td>
                        <td class="muted">{f.group.clone()}</td>
                        <td class="num mono">{f.universe}</td>
                        <td class="num mono">{f.address}</td>
                        <td class="num mono">{f.attrs.len()}</td>
                    </tr>
                }
            })
            .collect_view()
    };

    let grids = move || {
        pick.track();
        let l = list.get();
        let patch = cablepath_app_dto::showcontrol::fixtures(&l);
        let cur = current(&l);
        universe_map(&patch)
            .into_iter()
            .map(|m| {
                let clashes = m.clashes();
                let used = m.used();
                let proto = match m.spec.protocol {
                    cablepath_showctl::patch::Protocol::ArtNet => "Art-Net",
                    cablepath_showctl::patch::Protocol::Sacn => "sACN",
                };
                let cells = m
                    .slots
                    .iter()
                    .enumerate()
                    .map(|(n, who)| {
                        let first = who.first().copied();
                        let clash = who.len() > 1;
                        let bg = match (clash, first) {
                            (false, Some(i)) => Some(format!("hsl({}, 55%, 45%)", hue(i))),
                            _ => None,
                        };
                        let title = who
                            .iter()
                            .map(|i| patch[*i].name.clone())
                            .collect::<Vec<_>>()
                            .join(" + ");
                        let id = first.map(|i| patch[i].id.clone());
                        let on = first.is_some_and(|i| cur == Some(i));
                        view! {
                            <button type="button" class="lt-cell" class:lt-clash=clash class:lt-used=first.is_some() class:lt-on=on
                                style:background=bg
                                title=format!("{}: {}", n + 1, title)
                                on:click=move |_| { if let Some(id) = &id { select(id); pick.update(|n| *n += 1); err.set(None); } }>
                            </button>
                        }
                    })
                    .collect_view();
                view! {
                    <div class="lt-univ" data-testid="lt-universe">
                        <div class="lt-head">
                            {format!("{proto} {}", m.spec.universe)}
                            {(!m.spec.host.is_empty()).then(|| format!(" \u{b7} {}", m.spec.host))}
                            <span class="muted">{format!(" \u{b7} {used}/512")}</span>
                            {(!clashes.is_empty()).then(|| view! {
                                <span class="bad-text" data-testid="lt-clashes">
                                    {format!(" \u{b7} {} {}", tr("conflit aux canaux"),
                                        clashes.iter().take(6).map(|c| c.to_string()).collect::<Vec<_>>().join(", "))}
                                </span>
                            })}
                        </div>
                        <div class="lt-grid">{cells}</div>
                    </div>
                }
            })
            .collect_view()
    };

    let inspector = move || {
        pick.track();
        let l = list.get();
        let Some(i) = current(&l) else {
            return view! { <p class="muted" data-testid="lt-empty">{tr("Aucun projecteur : ajoutez-en dans la page Cues.")}</p> }.into_any();
        };
        let f = l.fixtures[i].clone();
        addr.set(f.address.to_string());
        uni.set(f.universe.to_string());
        grp.set(f.group.clone());
        px.set(f.plot_x_mm.map(|v| v.to_string()).unwrap_or_default());
        py.set(f.plot_y_mm.map(|v| v.to_string()).unwrap_or_default());
        let probs: Vec<String> = ctl
            .cue_problems
            .get()
            .iter()
            .filter(|p| p.fixture_id.as_deref() == Some(f.id.as_str()))
            .map(|p| p.text.clone())
            .collect();
        let end = f.address + f.attrs.len().max(1) as i64 - 1;
        let apply = move |_| {
            let (Ok(a), Ok(u)) = (
                addr.get_untracked().trim().parse::<i64>(),
                uni.get_untracked().trim().parse::<i64>(),
            ) else {
                err.set(Some(tr("Adresse ou univers illisible.").into()));
                return;
            };
            let at = match (px.get_untracked().trim(), py.get_untracked().trim()) {
                ("", "") => None,
                (x, y) => match (x.parse::<i64>(), y.parse::<i64>()) {
                    (Ok(x), Ok(y)) => Some((x, y)),
                    _ => {
                        err.set(Some(tr("Position illisible : X et Y en millim\u{e8}tres entiers, ou les deux vides.").into()));
                        return;
                    }
                },
            };
            let mut l = list.get_untracked();
            let id = l.fixtures.get(i).map(|x| x.id.clone()).unwrap_or_default();
            if let Err(m) = cablepath_app_dto::plot::place(&mut l, &id, at) {
                err.set(Some(match m {
                    "position hors limites (1 km au plus)" => {
                        tr("position hors limites (1 km au plus)").into()
                    }
                    _ => tr("projecteur inconnu").into(),
                }));
                return;
            }
            if let Some(x) = l.fixtures.get_mut(i) {
                x.address = a;
                x.universe = u;
                x.group = cablepath_app_dto::plot::clean_group(&grp.get_untracked());
            }
            err.set(None);
            save(l);
        };
        view! {
            <div class="concept-rows">
                <div class="field"><b>{f.name.clone()}</b></div>
                <p class="muted small">{f.attrs.join(", ")}</p>
                <p class="mono small" data-testid="lt-span">{format!("{} \u{2192} {}", f.address, end)}</p>
                {(!probs.is_empty()).then(|| view! { <p class="bad-text small">{probs.join(" \u{b7} ")}</p> })}
                <label class="field">{tr("Univers")}
                    <input data-testid="lt-universe-in" prop:value=move || uni.get() on:input=move |e| uni.set(event_target_value(&e)) />
                </label>
                <label class="field">{tr("Adresse de d\u{e9}part")}
                    <input data-testid="lt-address-in" prop:value=move || addr.get() on:input=move |e| addr.set(event_target_value(&e)) />
                </label>
                <label class="field">{tr("Groupe")}
                    <input data-testid="lt-group-in" list="lt-groups" prop:value=move || grp.get() on:input=move |e| grp.set(event_target_value(&e)) />
                </label>
                <datalist id="lt-groups">
                    {cablepath_app_dto::plot::groups(&l).into_iter().map(|g| view! { <option value=g></option> }).collect_view()}
                </datalist>
                <label class="field">{tr("Position X (mm)")}
                    <input data-testid="lt-x-in" prop:value=move || px.get() on:input=move |e| px.set(event_target_value(&e)) />
                </label>
                <label class="field">{tr("Position Y (mm)")}
                    <input data-testid="lt-y-in" prop:value=move || py.get() on:input=move |e| py.set(event_target_value(&e)) />
                </label>
                <button type="button" class="btn" data-testid="lt-apply" disabled=move || ctl.busy.get() on:click=apply>{tr("Appliquer")}</button>
                {move || err.get().map(|e| view! { <p class="bad-text small" data-testid="lt-error">{e}</p> })}
            </div>
        }
        .into_any()
    };

    view! {
        <div class="concept-ws lighting-ws" data-testid="section-lighting">
            <div class="cw-pane cw-left">
                <div class="pane-head">{tr("Projecteurs")}</div>
                {move || {
                    let lib = library.get();
                    (!lib.is_empty()).then(|| view! {
                        <div class="concept-rows">
                            <label class="field">{tr("Ajouter depuis la biblioth\u{e8}que")}
                                <select data-testid="lt-lib" on:change=move |e| lib_pick.set(event_target_value(&e))>
                                    <option value="">{"\u{2014}"}</option>
                                    {lib.iter().flat_map(|t| t.modes.iter().map(move |(m, n)| {
                                        view! { <option value=format!("{}|{}", t.id, m)>{format!("{} \u{b7} {} ({n})", t.name, m)}</option> }
                                    })).collect_view()}
                                </select>
                            </label>
                            <button type="button" class="btn" data-testid="lt-lib-add" disabled=move || ctl.busy.get() on:click=add_from_library>{tr("Ajouter au patch")}</button>
                        </div>
                    })
                }}
                <div class="concept-rows">
                    {move || {
                        let names = cablepath_app_dto::plot::groups(&list.get());
                        (!names.is_empty()).then(|| view! {
                            <label class="field">{tr("Groupe")}
                                <select data-testid="lt-group-filter" on:change=move |e| { gfilter.set(event_target_value(&e)); }>
                                    <option value="">{tr("Tous")}</option>
                                    {names.into_iter().map(|g| view! { <option value=g.clone()>{g.clone()}</option> }).collect_view()}
                                </select>
                            </label>
                        })
                    }}
                    <button type="button" class="btn" data-testid="lt-mvr-pick" disabled=move || ctl.busy.get() on:click=on_mvr_pick>{tr("Importer une sc\u{e8}ne MVR\u{2026}")}</button>
                    {move || mvr.with(Option::is_none).then(|| mvr_err.get().map(|e| view! { <p class="bad-text small" data-testid="mvr-error">{e}</p> }))}
                </div>
                <table class="table" data-testid="lt-list">
                    <thead><tr><th>{tr("Nom")}</th><th>{tr("Groupe")}</th><th>{tr("Univers")}</th><th>{tr("Adresse")}</th><th>{tr("Canaux")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            <div class="cw-pane lt-centre">
                <div class="pane-head">{tr("Univers")}</div>
                <div class="tabs" role="tablist">
                    <button type="button" role="tab" data-testid="lt-tab-universes" aria-selected=move || (!tab.get()).to_string() on:click=move |_| tab.set(false)>{tr("Univers")}</button>
                    <button type="button" role="tab" data-testid="lt-tab-plot" aria-selected=move || tab.get().to_string() on:click=move |_| tab.set(true)>{tr("Plan de feu")}</button>
                </div>
                <div class="lt-scroll">
                    {move || tab.get().then(|| view! { <crate::lighting_plot::PlotView list=list pick=pick on_save=Callback::new(save) busy=ctl.busy /> })}
                    <crate::lighting_mvr::MvrReview preview=mvr decisions=decisions list=list error=mvr_err
                        busy=ctl.busy on_apply=on_mvr_apply on_discard=on_mvr_discard />
                    {move || (!tab.get()).then(&grids)}
                </div>
            </div>
            <div class="cw-pane cw-right">
                <div class="pane-head">{tr("Inspecteur")}</div>
                {inspector}
            </div>
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbouring_fixtures_get_different_hues() {
        assert_ne!(hue(0), hue(1));
        assert!(hue(1000) < 360);
    }
}
