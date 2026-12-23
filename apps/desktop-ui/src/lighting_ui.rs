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

fn selected() -> String {
    SELECTED.with(|s| s.borrow().clone())
}

fn select(id: &str) {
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
    let addr = RwSignal::new(String::new());
    let uni = RwSignal::new(String::new());
    let err: RwSignal<Option<String>> = RwSignal::new(None);

    let rows = move || {
        pick.track();
        let l = list.get();
        let cur = current(&l);
        l.fixtures
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let id = f.id.clone();
                view! {
                    <tr class:mx-selected=move || cur == Some(i) data-testid="lt-fixture"
                        on:click=move |_| { select(&id); pick.update(|n| *n += 1); err.set(None); }>
                        <td><span class="lt-sw" style:background=format!("hsl({}, 55%, 45%)", hue(i))></span>{f.name.clone()}</td>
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
            let mut l = list.get_untracked();
            if let Some(x) = l.fixtures.get_mut(i) {
                x.address = a;
                x.universe = u;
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
                <table class="table" data-testid="lt-list">
                    <thead><tr><th>{tr("Nom")}</th><th>{tr("Univers")}</th><th>{tr("Adresse")}</th><th>{tr("Canaux")}</th></tr></thead>
                    <tbody>{rows}</tbody>
                </table>
            </div>
            <div class="cw-pane lt-centre">
                <div class="pane-head">{tr("Univers")}</div>
                <div class="lt-scroll">{grids}</div>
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
