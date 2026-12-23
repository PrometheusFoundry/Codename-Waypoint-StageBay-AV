//! Lighting workspace: the patch seen as universes. Every universe is a grid of its 512
//! channels coloured by fixture, clashes in red, with an inspector to move a fixture.
//! The patch is the one of the Cues page (`CueListDto.fixtures`); the slot map and
//! its clash rule are `cablepath_showctl::patch::universe_map`. Nothing is sent here.

use crate::format::{UnitMode, format_length};
use crate::i18n::tr;
use crate::keep_focus::restore;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueListDto, FixtureDto};
use cablepath_showctl::patch::universe_map;
use leptos::prelude::*;

thread_local! {
    /// The chosen fixture id survives the page being rebuilt (it is not saved).
    static SELECTED: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    /// The view shown last: the universes, or the plot.
    static PLOT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

pub(crate) fn selected() -> String {
    SELECTED.with(|s| s.borrow().clone())
}

pub(crate) fn select(id: &str) {
    SELECTED.with(|s| *s.borrow_mut() = id.to_string());
}

/// A length in any unit, with its sign, as the whole millimetres the plot stores.
pub(crate) fn whole_mm(t: &str) -> Result<i64, String> {
    crate::rigging_ui::signed_um(t).map(|um| (um + um.signum() * 500) / 1000)
}

/// Colour of fixture number `i`: hues spread apart so neighbours differ. Red is left out: it
/// means a clash.
pub fn hue(i: usize) -> u32 {
    30 + (i as u32 * 47) % 300
}

/// Writes one field of the chosen fixture.
type SetField = Box<dyn Fn(&mut FixtureDto, &str) -> Result<(), String>>;

/// Channels drawn on one line of a universe.
pub const LINE: usize = 32;

/// One block of a universe: the same fixtures on neighbouring channels of one line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    /// First channel, 1 to 512.
    pub from: usize,
    pub len: usize,
    /// Fixtures on it; two or more is a clash.
    pub who: Vec<usize>,
}

/// The used channels of a universe as blocks, cut at the end of each line.
pub fn blocks(slots: &[Vec<usize>]) -> Vec<Block> {
    let mut out: Vec<Block> = Vec::new();
    for (n, who) in slots.iter().enumerate().filter(|(_, w)| !w.is_empty()) {
        match out.last_mut() {
            Some(b) if b.from + b.len == n + 1 && n % LINE != 0 && b.who == *who => b.len += 1,
            _ => out.push(Block {
                from: n + 1,
                len: 1,
                who: who.clone(),
            }),
        }
    }
    out
}

/// The chosen fixture, or the first one.
pub(crate) fn current(l: &CueListDto) -> Option<usize> {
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
pub fn LightingSection(
    ctl: Option<ProjectCtl>,
    #[prop(optional, into)] units: Signal<UnitMode>,
) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-lighting">
                <crate::components::NeedProject text=tr("Ouvrez un projet pour voir son patch lumi\u{e8}re.") testid="lighting-no-project" />
            </div>
        }
        .into_any();
    };
    let list = ctl.cue_list;
    let save = move |l: CueListDto| ctl.on_set_cue_list.run(l);
    let pick = RwSignal::new(0u32); // bumps to redraw after a selection
    let tab = RwSignal::new(PLOT.get()); // false = universes, true = plan
    let set_tab = move |plot: bool| {
        PLOT.set(plot);
        tab.set(plot);
    };
    let gfilter = RwSignal::new(String::new());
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

    let choose = move |id: &str| {
        select(id);
        err.set(None);
        pick.update(|n| *n += 1);
    };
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
                    <li><button type="button" class="nav-row" data-testid="lt-fixture" title=f.group.clone()
                        aria-current=(cur == Some(i)).then_some("true") on:click=move |_| choose(&id)>
                        <span><i class="lt-sw" style:--h=hue(i).to_string()></i>{f.name.clone()}</span>
                        <span class="muted">{format!("{}.{}", f.universe, f.address)}</span>
                    </button></li>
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
                let proto = match m.spec.protocol {
                    cablepath_showctl::patch::Protocol::ArtNet => "Art-Net",
                    cablepath_showctl::patch::Protocol::Sacn => "sACN",
                };
                let marks = (0..512 / LINE)
                    .map(|r| view! { <span class="lt-no" style:--r=(r + 1).to_string()>{r * LINE + 1}</span> })
                    .collect_view();
                let cells = blocks(&m.slots)
                    .into_iter()
                    .map(|b| {
                        let i = b.who[0];
                        let clash = b.who.len() > 1;
                        let name = b.who.iter().map(|i| patch[*i].name.clone()).collect::<Vec<_>>().join(" + ");
                        let last = b.from + b.len - 1;
                        let span = if b.len == 1 { b.from.to_string() } else { format!("{}\u{2013}{last}", b.from) };
                        let id = patch[i].id.clone();
                        // The list is the way in by keyboard: a block a second time would only add stops.
                        view! {
                            <button type="button" tabindex="-1" class="lt-block" class:lt-clash=clash
                                class:lt-on=cur.is_some_and(|c| b.who.contains(&c))
                                style:--h=hue(i).to_string() style:--c=((b.from - 1) % LINE + 2).to_string()
                                style:--n=b.len.to_string() style:--r=((b.from - 1) / LINE + 1).to_string()
                                title=format!("{name}, {span}") on:click=move |_| choose(&id)>{name.clone()}</button>
                        }
                    })
                    .collect_view();
                view! {
                    <section class="lt-univ" data-testid="lt-universe">
                        <h3>{format!("{proto} {}", m.spec.universe)}
                            {(!m.spec.host.is_empty()).then(|| view! { <span class="muted">{m.spec.host.clone()}</span> })}
                            <span class="muted">{format!("{} / 512", m.used())}</span>
                            {(!clashes.is_empty()).then(|| view! {
                                <span class="chip bad" data-testid="lt-clashes">
                                    {format!("{} {}{}", tr("conflit aux canaux"),
                                        clashes.iter().take(6).map(|c| c.to_string()).collect::<Vec<_>>().join(", "),
                                        if clashes.len() > 6 { "\u{2026}" } else { "" })}
                                </span>
                            })}
                        </h3>
                        <div class="lt-grid">{marks}{cells}</div>
                    </section>
                }
            })
            .collect_view()
    };

    // Changes the chosen fixture and saves the patch; a refused change says why.
    let edit = move |f: &dyn Fn(&mut FixtureDto) -> Result<(), String>| -> bool {
        let mut l = list.get_untracked();
        let Some(i) = current(&l) else { return false };
        match f(&mut l.fixtures[i]) {
            Ok(()) => {
                err.set(None);
                save(l);
                true
            }
            Err(e) => {
                err.set(Some(e));
                false
            }
        }
    };
    let whole = |t: &str| {
        t.trim()
            .parse::<i64>()
            .map_err(|_| tr("Adresse ou univers illisible.").to_string())
    };
    let field = move |label: &'static str, testid: &'static str, value: String, f: SetField| {
        let saved = value.clone();
        view! {
            <label>{label}<input class="field" data-testid=testid prop:value=value
                on:change=move |e| { let t = event_target_value(&e); if !edit(&|x| f(x, &t)) { restore(&e, &saved); } } /></label>
        }
    };
    // Half a position is no position: X waits for Y, and Y for X.
    let px = RwSignal::new(String::new());
    let py = RwSignal::new(String::new());
    let place_at = move |_| {
        let (x, y) = (px.get_untracked(), py.get_untracked());
        let at = match (x.trim(), y.trim()) {
            ("", "") => None,
            ("", _) | (_, "") => {
                err.set(Some(tr("Il faut X et Y pour placer le projecteur.").into()));
                return;
            }
            (x, y) => match (whole_mm(x), whole_mm(y)) {
                (Ok(x), Ok(y)) => Some((x, y)),
                (Err(e), _) | (_, Err(e)) => return err.set(Some(e)),
            },
        };
        let mut l = list.get_untracked();
        let Some(id) = current(&l).map(|i| l.fixtures[i].id.clone()) else {
            return;
        };
        match cablepath_app_dto::plot::place(&mut l, &id, at) {
            Ok(()) => {
                err.set(None);
                save(l);
            }
            Err(m) => err.set(Some(crate::lighting_plot::why(m).into())),
        }
    };

    let inspector = move || {
        crate::keep_focus::keep_focus();
        pick.track();
        let l = list.get();
        let Some(i) = current(&l) else {
            return view! { <p class="muted" data-testid="lt-empty">{tr("Aucun projecteur : ajoutez-en dans la page Cues.")}</p> }.into_any();
        };
        let f = l.fixtures[i].clone();
        let mm = |v: Option<i64>| {
            v.map(|v| format_length(v * 1000, units.get().compact()))
                .unwrap_or_default()
        };
        px.set(mm(f.plot_x_mm));
        py.set(mm(f.plot_y_mm));
        let probs = ctl
            .cue_problems
            .get()
            .into_iter()
            .filter(|p| p.fixture_id.as_deref() == Some(f.id.as_str()))
            .map(|p| view! { <li>{p.text}</li> })
            .collect::<Vec<_>>();
        let end = f.address + f.attrs.len().max(1) as i64 - 1;
        let channels = f
            .attrs
            .iter()
            .enumerate()
            .map(|(n, a)| view! { <li><span class="muted">{f.address + n as i64}</span><span>{a.clone()}</span></li> })
            .collect_view();
        view! {
            <section>
                <h3>{f.name.clone()}</h3>
                {(!probs.is_empty()).then(|| view! { <ul class="blockers">{probs}</ul> })}
                <div class="side-form">
                    {field(tr("Univers"), "lt-universe-in", f.universe.to_string(), Box::new(move |x, t| { x.universe = whole(t)?; Ok(()) }))}
                    {field(tr("Adresse de d\u{e9}part"), "lt-address-in", f.address.to_string(), Box::new(move |x, t| { x.address = whole(t)?; Ok(()) }))}
                    <label class="wide">{tr("Groupe")}<input class="field" data-testid="lt-group-in" list="lt-groups" prop:value=f.group.clone()
                        on:change=move |e| { let t = event_target_value(&e); edit(&|x| { x.group = cablepath_app_dto::plot::clean_group(&t); Ok(()) }); } /></label>
                    <datalist id="lt-groups">
                        {cablepath_app_dto::plot::groups(&l).into_iter().map(|g| view! { <option value=g></option> }).collect_view()}
                    </datalist>
                </div>
            </section>
            <section>
                <h3>{tr("Place sur le plan de feu")}</h3>
                <crate::components::Help text=tr("X va vers la droite, Y vers le haut, depuis l\u{2019}origine du plan. Videz les deux pour retirer le projecteur du plan.") />
                <div class="side-form">
                    <label>"X"<input class="field" data-testid="lt-x-in" prop:value=move || px.get()
                        on:input=move |e| px.set(event_target_value(&e)) on:change=place_at /></label>
                    <label>"Y"<input class="field" data-testid="lt-y-in" prop:value=move || py.get()
                        on:input=move |e| py.set(event_target_value(&e)) on:change=place_at /></label>
                </div>
            </section>
            <section>
                <h3>{tr("Canaux")}<span class="muted" data-testid="lt-span">{format!("{} \u{2192} {}", f.address, end)}</span></h3>
                <ul class="lt-channels">{channels}</ul>
            </section>
        }
        .into_any()
    };

    view! {
        <div class="concept-ws doc-ws lighting-ws" data-testid="section-lighting">
            <div class="cw-pane cw-left">
                <div class="pane-head"><h2>{tr("Projecteurs")}</h2></div>
                {move || {
                    let names = cablepath_app_dto::plot::groups(&list.get());
                    (!names.is_empty()).then(|| view! {
                        <div class="side-form">
                            <label class="wide">{tr("Groupe")}
                                <select class="field" data-testid="lt-group-filter" on:change=move |e| gfilter.set(event_target_value(&e))>
                                    <option value="">{tr("Tous")}</option>
                                    {names.into_iter().map(|g| view! { <option value=g.clone() selected=gfilter.get_untracked() == g>{g.clone()}</option> }).collect_view()}
                                </select>
                            </label>
                        </div>
                    })
                }}
                <ul class="gear-items" data-testid="lt-list">{rows}</ul>
                <div class="side-form">
                    {move || {
                        let lib = library.get();
                        (!lib.is_empty()).then(|| view! {
                            <label class="wide">{tr("Ajouter depuis la biblioth\u{e8}que")}
                                <select class="field" data-testid="lt-lib" on:change=move |e| lib_pick.set(event_target_value(&e))>
                                    <option value="">{"\u{2014}"}</option>
                                    {lib.iter().flat_map(|t| t.modes.iter().map(move |(m, n)| {
                                        view! { <option value=format!("{}|{}", t.id, m)>{format!("{}, {} ({n})", t.name, m)}</option> }
                                    })).collect_view()}
                                </select>
                            </label>
                            <button type="button" class="btn wide" data-testid="lt-lib-add" disabled=move || ctl.busy.get() || lib_pick.with(String::is_empty)
                                on:click=add_from_library>{tr("Ajouter au patch")}</button>
                        })
                    }}
                    <button type="button" class="btn wide" data-testid="lt-mvr-pick" disabled=move || ctl.busy.get() on:click=on_mvr_pick>{tr("Importer une sc\u{e8}ne MVR\u{2026}")}</button>
                </div>
            </div>
            <div class="cw-pane">
                <div class="pane-head">
                    <div class="tabs" role="tablist">
                        <button type="button" role="tab" data-testid="lt-tab-universes" aria-selected=move || (!tab.get()).to_string() on:click=move |_| set_tab(false)>{tr("Univers")}</button>
                        <button type="button" role="tab" data-testid="lt-tab-plot" aria-selected=move || tab.get().to_string() on:click=move |_| set_tab(true)>{tr("Plan de feu")}</button>
                    </div>
                </div>
                <div class="table-page lt-page">
                    // A scene waiting for a decision takes the place of the page: it changes what is under it.
                    {move || match (mvr.with(Option::is_some), tab.get()) {
                        (true, _) => view! {
                            <crate::lighting_mvr::MvrReview preview=mvr decisions=decisions list=list error=mvr_err
                                busy=ctl.busy on_apply=on_mvr_apply on_discard=on_mvr_discard />
                        }.into_any(),
                        (_, true) => view! { <crate::lighting_plot::PlotView list=list pick=pick on_save=Callback::new(save) busy=ctl.busy units=units /> }.into_any(),
                        _ => grids().into_any(),
                    }}
                </div>
                {move || err.get().map(|e| view! { <p class="blockers foot" role="alert" data-testid="lt-error">{e}</p> })}
                {move || mvr.with(Option::is_none).then(|| mvr_err.get().map(|e| view! { <p class="blockers foot" role="alert" data-testid="mvr-error">{e}</p> }))}
            </div>
            <div class="cw-pane cw-right split-side">{inspector}</div>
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
        assert!((0..1000).all(|i| (30..330).contains(&hue(i))));
    }

    #[test]
    fn a_fixture_is_one_block_per_line_and_a_clash_is_its_own() {
        let mut slots = vec![Vec::new(); 512];
        (29..37).for_each(|n| slots[n].push(0)); // channels 30 to 37: over the end of line 1
        slots[36].push(1); // channel 37: two fixtures
        slots[37].push(1);
        let b: Vec<_> = blocks(&slots)
            .into_iter()
            .map(|b| (b.from, b.len, b.who))
            .collect();
        assert_eq!(
            b,
            [
                (30, 3, vec![0]),
                (33, 4, vec![0]),
                (37, 1, vec![0, 1]),
                (38, 1, vec![1])
            ]
        );
    }

    #[test]
    fn a_position_is_whole_millimetres_whatever_the_unit() {
        assert_eq!(whole_mm("10'"), Ok(3048));
        assert_eq!(whole_mm("-2.5 m"), Ok(-2500));
        assert_eq!(whole_mm("0"), Ok(0));
        assert_eq!(whole_mm("10' 6\""), Ok(3200)); // 3200.4 mm
        assert!(whole_mm("12").is_err() && whole_mm("abc").is_err());
    }
}
