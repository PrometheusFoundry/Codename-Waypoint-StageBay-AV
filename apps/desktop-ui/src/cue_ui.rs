//! Show Control "Cues" page (ADR-0009): the cue list and lighting patch of the
//! project, with GO, standby, panic and a read-only lighting dashboard. The
//! cue engine and the lighting state are `cablepath-showctl`; this page only
//! edits the lists, drives the engine from the desktop clock, and shows what
//! it returns. No packet is sent yet: network output is the next slice.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, FixtureDto};
use cablepath_showctl::patch::Protocol;
use cablepath_showctl::{CueKind, Engine, Fired, Fixture, Lights, RunView};
use leptos::prelude::*;

/// Smallest id not used by any cue (ids are never reused within a save).
pub fn next_cue_id(l: &CueListDto) -> i64 {
    l.cues.iter().map(|c| c.id).max().unwrap_or(0) + 1
}

/// A new cue of `kind` (`memo`, `wait`, `light` or `osc`) with safe defaults.
pub fn new_cue(l: &CueListDto, kind: &str) -> CueDto {
    let id = next_cue_id(l);
    CueDto {
        id,
        number: id.to_string(),
        kind: kind.into(),
        cont: "none".into(),
        armed: true,
        protocol: if kind == "light" {
            "sacn".into()
        } else {
            String::new()
        },
        universe: if kind == "light" { 1 } else { 0 },
        ..CueDto::default()
    }
}

/// Move cue `i` by `delta` places (never off the list). Returns whether it moved.
pub fn move_cue(l: &mut CueListDto, i: usize, delta: isize) -> bool {
    let j = i as isize + delta;
    if i >= l.cues.len() || j < 0 || j as usize >= l.cues.len() {
        return false;
    }
    l.cues.swap(i, j as usize);
    true
}

/// The patch typed as one line per attribute list: "Red, Green, Blue".
pub fn parse_attrs(text: &str) -> Vec<String> {
    text.split(',')
        .map(|a| a.trim().to_string())
        .filter(|a| !a.is_empty())
        .collect()
}

/// Run a started cue against the lighting state. Light cues set channels over
/// their fade; the other kinds do nothing here (the bridge sends OSC later).
/// Returns the reason when a light cue is refused.
pub fn apply_fired(lights: &mut Lights, fired: &Fired, patch: &[Fixture]) -> Result<(), String> {
    let CueKind::Light {
        spec,
        channels,
        fade_ms,
    } = &fired.kind
    else {
        return Ok(());
    };
    let groups = cablepath_showctl::resolve(channels, patch, spec).map_err(|e| e.to_string())?;
    for g in groups {
        lights.apply(&g.spec, &g.levels, *fade_ms, fired.at_ms, false);
    }
    Ok(())
}

/// Dashboard rows: universe label and levels (see `Lights::snapshot`).
pub fn dashboard_rows(lights: &Lights) -> Vec<(String, Vec<u8>, bool)> {
    lights
        .snapshot()
        .into_iter()
        .map(|(s, levels, fading)| {
            let p = if s.protocol == Protocol::ArtNet {
                "Art-Net"
            } else {
                "sACN"
            };
            let to = if s.host.is_empty() {
                String::new()
            } else {
                format!(" \u{2192} {}", s.host)
            };
            (format!("{p} {}{to}", s.universe), levels, fading)
        })
        .collect()
}

fn clock_ms() -> Option<i64> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        Some(js_sys::Date::now() as i64)
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        None
    }
}

/// Hand the frames to the desktop shell, which sends them on the local
/// network. Does nothing outside the desktop build.
#[allow(unused_variables)]
fn send_frames(frames: &[cablepath_showctl::Frame], error: RwSignal<Option<String>>) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let dtos: Vec<_> = frames
            .iter()
            .map(cablepath_app_dto::showcontrol::frame_dto)
            .collect();
        leptos::task::spawn_local(async move {
            match crate::api::dmx_send(&dtos).await {
                Ok(_) => error.set(None),
                Err(e) => error.set(Some(e)),
            }
        });
    }
}

/// Hand the OSC cues that just fired to the desktop shell, which sends them to
/// Flashback. Does nothing outside the desktop build.
#[allow(unused_variables)]
fn send_osc(fired: &[Fired], error: RwSignal<Option<String>>) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    for f in fired {
        if let CueKind::Osc { address, args } = &f.kind {
            let (address, args) = (address.clone(), args.clone());
            leptos::task::spawn_local(async move {
                if let Err(e) = crate::api::osc_send(&address, &args).await {
                    error.set(Some(e));
                }
            });
        }
    }
}

fn kind_label(k: &str) -> &'static str {
    match k {
        "memo" => tr("Note"),
        "wait" => tr("Attente"),
        "light" => tr("Lumi\u{e8}re"),
        "osc" => tr("OSC"),
        _ => tr("Inconnu"),
    }
}

fn cont_label(c: &str) -> &'static str {
    match c {
        "continue" => tr("Encha\u{ee}ner"),
        "follow" => tr("Suivre"),
        _ => tr("Aucun"),
    }
}

/// What the engine and the lights show, refreshed from the clock.
#[derive(Clone, Default, PartialEq)]
struct RunState {
    standby: Option<u32>,
    running: Vec<RunView>,
    played: Vec<u32>,
    dash: Vec<(String, Vec<u8>, bool)>,
    refused: Option<String>,
}

#[component]
pub fn CuesSection(ctl: Option<ProjectCtl>) -> impl IntoView {
    let Some(ctl) = ctl else {
        return view! {
            <div class="page" data-testid="section-cues">
                <div class="page-head"><h2>{tr("Cues")}</h2></div>
                <crate::components::NeedProject text=tr("Ouvrez un projet pour g\u{e9}rer ses cues.") testid="cues-no-project" />
            </div>
        }
        .into_any();
    };
    let list = ctl.cue_list;
    let save = move |l: CueListDto| ctl.on_set_cue_list.run(l);
    let engine: StoredValue<Engine> = StoredValue::new(Engine::default());
    let lights: StoredValue<Lights> = StoredValue::new(Lights::new());
    let run: RwSignal<RunState> = RwSignal::new(RunState::default());
    // Network output: OFF until the operator turns it on, every session.
    let net_on = RwSignal::new(false);
    let net_error: RwSignal<Option<String>> = RwSignal::new(None);
    // OSC to Flashback: also OFF until the operator turns it on.
    let osc_on = RwSignal::new(false);
    let kind = RwSignal::new("memo".to_string());
    let name = RwSignal::new(String::new());
    let length = RwSignal::new(String::new());
    let channels = RwSignal::new(String::new());
    let address = RwSignal::new(String::new());
    let form_error: RwSignal<Option<String>> = RwSignal::new(None);
    let fx_name = RwSignal::new(String::new());
    let fx_universe = RwSignal::new("1".to_string());
    let fx_address = RwSignal::new("1".to_string());
    let fx_attrs = RwSignal::new("Dimmer".to_string());

    let patch_of = move || crate::cue_ui::patch(&list.get_untracked());
    let refresh = move |now: i64| {
        let st = engine.with_value(|e| RunState {
            standby: e.standby_id(),
            running: e.running(now),
            played: e
                .cues()
                .iter()
                .filter(|c| e.has_played(c.id))
                .map(|c| c.id)
                .collect(),
            ..RunState::default()
        });
        let dash = lights.with_value(dashboard_rows);
        run.update(|r| {
            r.standby = st.standby;
            r.running = st.running;
            r.played = st.played;
            r.dash = dash;
        });
    };
    let run_fired = move |fired: Vec<Fired>, now: i64| {
        let patch = patch_of();
        let mut refused = None;
        lights.update_value(|l| {
            for f in &fired {
                if let Err(e) = apply_fired(l, f, &patch) {
                    refused = Some(e);
                }
            }
        });
        if osc_on.get_untracked() {
            send_osc(&fired, net_error);
        }
        if refused.is_some() {
            run.update(|r| r.refused = refused);
        }
        let _ = now;
    };
    let step = move |now: i64| {
        let fired = engine.try_update_value(|e| e.tick(now)).unwrap_or_default();
        run_fired(fired, now);
        let frames = lights.try_update_value(|l| l.tick(now)).unwrap_or_default();
        if net_on.get_untracked() && !frames.is_empty() {
            send_frames(&frames, net_error);
        }
        refresh(now);
    };
    // Rebuild the engine when the saved list changes and nothing is running.
    Effect::new(move |_| {
        let l = list.get();
        let idle = engine.with_value(|e| e.is_idle());
        if idle && let Ok(cues) = crate::cue_ui::engine_cues(&l) {
            engine.set_value(Engine::new(cues));
            lights.update_value(|x| x.clear());
            run.update(|r| *r = RunState::default());
            if let Some(n) = clock_ms() {
                refresh(n);
            }
        }
    });
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let h = set_interval_with_handle(
            move || {
                if let Some(n) = clock_ms() {
                    step(n)
                }
            },
            std::time::Duration::from_millis(100),
        );
        on_cleanup(move || {
            if let Ok(h) = h {
                h.clear();
            }
        });
    }
    let go = move |_| {
        let Some(n) = clock_ms() else { return };
        run.update(|r| r.refused = None);
        let fired = engine.try_update_value(|e| e.go(n)).unwrap_or_default();
        run_fired(fired, n);
        step(n);
    };
    let panic_btn = move |_| {
        engine.update_value(|e| e.panic());
        lights.update_value(|l| l.clear());
        if let Some(n) = clock_ms() {
            refresh(n);
        }
    };
    let add_cue = move |_| {
        let mut l = list.get_untracked();
        let mut c = new_cue(&l, &kind.get_untracked());
        c.name = name.get_untracked().trim().to_string();
        let ms = |s: &str| cablepath_timing::parse_duration(s);
        match c.kind.as_str() {
            "wait" | "memo" => match ms(&length.get_untracked())
                .or_else(|| length.get_untracked().trim().is_empty().then_some(0))
            {
                Some(v) => c.duration_ms = v,
                None => {
                    form_error.set(Some(
                        tr("Dur\u{e9}e invalide : saisissez 30 (minutes), 12:30 ou 1:02:03.")
                            .into(),
                    ));
                    return;
                }
            },
            "light" => {
                c.channels = channels.get_untracked().trim().to_string();
                match ms(&length.get_untracked())
                    .or_else(|| length.get_untracked().trim().is_empty().then_some(0))
                {
                    Some(v) => c.fade_ms = v,
                    None => {
                        form_error.set(Some(
                            tr("Dur\u{e9}e invalide : saisissez 30 (minutes), 12:30 ou 1:02:03.")
                                .into(),
                        ));
                        return;
                    }
                }
            }
            _ => c.osc_address = address.get_untracked().trim().to_string(),
        }
        form_error.set(None);
        l.cues.push(c);
        name.set(String::new());
        length.set(String::new());
        save(l);
    };
    let add_fixture = move |_| {
        let (Ok(u), Ok(a)) = (
            fx_universe.get_untracked().trim().parse::<i64>(),
            fx_address.get_untracked().trim().parse::<i64>(),
        ) else {
            form_error.set(Some(
                tr("Univers et adresse doivent \u{ea}tre des nombres.").into(),
            ));
            return;
        };
        form_error.set(None);
        let mut l = list.get_untracked();
        let id = format!(
            "fx{}",
            l.fixtures.len() + 1 + l.fixtures.iter().filter(|f| f.id.starts_with("fx")).count()
        );
        l.fixtures.push(FixtureDto {
            id,
            name: fx_name.get_untracked().trim().to_string(),
            protocol: "sacn".into(),
            universe: u,
            host: String::new(),
            address: a,
            attrs: parse_attrs(&fx_attrs.get_untracked()),
        });
        fx_name.set(String::new());
        save(l);
    };
    let rows = move || {
        let l = list.get();
        let r = run.get();
        let problems = ctl.cue_problems.get();
        l.cues
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let id = c.id;
                let state = if r.running.iter().any(|x| x.cue_id as i64 == id) {
                    "running"
                } else if r.standby.is_some_and(|s| i64::from(s) == id) {
                    "standby"
                } else if r.played.iter().any(|p| i64::from(*p) == id) {
                    "done"
                } else {
                    "idle"
                };
                let probs: Vec<String> = problems.iter().filter(|p| p.cue_id == Some(id)).map(|p| p.text.clone()).collect();
                let armed = c.armed;
                view! {
                    <li class=format!("sf-row cue-row {state}") data-testid="cue-row" data-state=state>
                        <span class="mono">{c.number.clone()}</span>
                        <span>{c.name.clone()}</span>
                        <span class="muted small">{kind_label(&c.kind)}</span>
                        <span class="muted small">{cont_label(&c.cont)}</span>
                        <span class="mono small">{if c.kind == "light" { c.channels.clone() } else { c.osc_address.clone() }}</span>
                        {(!probs.is_empty()).then(|| view! { <span class="blockers small" data-testid="cue-problem">{probs.join(" \u{b7} ")}</span> })}
                        <button type="button" class="btn" disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if let Some(c) = l.cues.get_mut(i) { c.armed = !c.armed; }
                            save(l);
                        }>{if armed { tr("Arm\u{e9}e") } else { tr("D\u{e9}sarm\u{e9}e") }}</button>
                        <button type="button" class="btn" aria-label=tr("Monter") disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if move_cue(&mut l, i, -1) { save(l); }
                        }>{"\u{2191}"}</button>
                        <button type="button" class="btn" aria-label=tr("Descendre") disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if move_cue(&mut l, i, 1) { save(l); }
                        }>{"\u{2193}"}</button>
                        <button type="button" class="btn" disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if i < l.cues.len() { l.cues.remove(i); }
                            save(l);
                        }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view()
    };
    let fixtures = move || {
        let l = list.get();
        let problems = ctl.cue_problems.get();
        l.fixtures
            .iter()
            .enumerate()
            .map(|(i, f)| {
                let probs: Vec<String> = problems.iter().filter(|p| p.fixture_id.as_deref() == Some(f.id.as_str())).map(|p| p.text.clone()).collect();
                view! {
                    <li class="sf-row" data-testid="fixture-row">
                        <span>{f.name.clone()}</span>
                        <span class="mono small">{format!("{} {} \u{b7} {}", if f.protocol == "artnet" { "Art-Net" } else { "sACN" }, f.universe, f.address)}</span>
                        <span class="muted small">{f.attrs.join(", ")}</span>
                        {(!probs.is_empty()).then(|| view! { <span class="blockers small">{probs.join(" \u{b7} ")}</span> })}
                        <button type="button" class="btn" disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if i < l.fixtures.len() { l.fixtures.remove(i); }
                            save(l);
                        }>{tr("Supprimer")}</button>
                    </li>
                }
            })
            .collect_view()
    };
    let dashboard = move || {
        let r = run.get();
        if r.dash.is_empty() {
            return view! { <p class="muted small" data-testid="dash-empty">{tr("Aucun univers actif : lancez une cue lumi\u{e8}re.")}</p> }.into_any();
        }
        r.dash
            .into_iter()
            .map(|(label, levels, fading)| {
                let cells = levels
                    .iter()
                    .enumerate()
                    .filter(|(_, v)| **v > 0)
                    .map(|(i, v)| view! { <span class="mono small dash-cell">{format!("{}:{}", i + 1, v)}</span> })
                    .collect_view();
                view! { <div data-testid="dash-universe"><strong>{label}</strong>{fading.then(|| view! { <span class="muted small">{format!(" {}", tr("(fondu)"))}</span> })}<div>{cells}</div></div> }
            })
            .collect_view()
            .into_any()
    };
    view! {
        <div class="page cues" data-testid="section-cues">
            <div class="page-head"><h2>{tr("Cues")}</h2></div>
            <div class="rd-row">
                <button type="button" class="btn primary" data-testid="cue-go" disabled=move || clock_ms().is_none() on:click=go>{tr("GO")}</button>
                <button type="button" class="btn" data-testid="cue-panic" on:click=panic_btn>{tr("Panique")}</button>
                {move || clock_ms().is_none().then(|| view! { <span class="muted small" data-testid="cue-no-clock">{tr("Horloge disponible dans l'application de bureau seulement.")}</span> })}
                <label class="muted small" data-testid="cue-net-label">
                    <input type="checkbox" data-testid="cue-net" prop:checked=move || net_on.get()
                        disabled=move || clock_ms().is_none()
                        on:change=move |ev| {
                            let on = event_target_checked(&ev);
                            net_on.set(on);
                            if !on { net_error.set(None); }
                        } />
                    " "{tr("Envoyer sur le r\u{e9}seau local (Art-Net / sACN)")}
                </label>
                <label class="muted small" data-testid="cue-osc-label">
                    <input type="checkbox" data-testid="cue-osc" prop:checked=move || osc_on.get()
                        disabled=move || clock_ms().is_none()
                        on:change=move |ev| osc_on.set(event_target_checked(&ev)) />
                    " "{tr("Piloter Flashback (OSC, port 53100)")}
                </label>
                {move || (!net_on.get()).then(|| view! { <span class="muted small" data-testid="cue-net-off">{tr("Sortie r\u{e9}seau coup\u{e9}e : les niveaux s'affichent seulement.")}</span> })}
            </div>
            {move || net_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-net-error">{e}</p> })}
            {move || run.get().refused.map(|e| view! { <p role="alert" class="blockers" data-testid="cue-refused">{e}</p> })}
            <ul class="sf-list" data-testid="cue-list">{rows}</ul>
            <div class="rd-row">
                <select class="field compact" data-testid="cue-kind" aria-label=tr("Type de cue") on:change=move |ev| kind.set(event_target_value(&ev))>
                    <option value="memo">{tr("Note")}</option>
                    <option value="wait">{tr("Attente")}</option>
                    <option value="light">{tr("Lumi\u{e8}re")}</option>
                    <option value="osc">{tr("OSC")}</option>
                </select>
                <input class="field compact" type="text" data-testid="cue-name" aria-label=tr("Nom de la cue") placeholder=tr("Nom de la cue")
                    prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="cue-len" aria-label=tr("Dur\u{e9}e ou fondu") placeholder=tr("Dur\u{e9}e ou fondu (30 ou 12:30)")
                    prop:value=move || length.get() on:input=move |ev| length.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="cue-channels" aria-label=tr("Canaux") placeholder=tr("Canaux : 1=full ou \"Face\"=50%")
                    prop:value=move || channels.get() on:input=move |ev| channels.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="cue-osc" aria-label=tr("Adresse OSC") placeholder=tr("Adresse OSC : /cue/12/start")
                    prop:value=move || address.get() on:input=move |ev| address.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="cue-add" disabled=move || ctl.busy.get() on:click=add_cue>{tr("Ajouter")}</button>
            </div>
            <h3>{tr("Patch lumi\u{e8}re")}</h3>
            <ul class="sf-list" data-testid="fixture-list">{fixtures}</ul>
            <div class="rd-row">
                <input class="field compact" type="text" data-testid="fx-name" aria-label=tr("Nom du projecteur") placeholder=tr("Nom du projecteur")
                    prop:value=move || fx_name.get() on:input=move |ev| fx_name.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="fx-universe" aria-label=tr("Univers") prop:value=move || fx_universe.get() on:input=move |ev| fx_universe.set(event_target_value(&ev)) />
                <input class="field compact mono" type="text" data-testid="fx-address" aria-label=tr("Adresse") prop:value=move || fx_address.get() on:input=move |ev| fx_address.set(event_target_value(&ev)) />
                <input class="field compact" type="text" data-testid="fx-attrs" aria-label=tr("Attributs") placeholder=tr("Attributs : Red, Green, Blue")
                    prop:value=move || fx_attrs.get() on:input=move |ev| fx_attrs.set(event_target_value(&ev)) />
                <button type="button" class="btn" data-testid="fx-add" disabled=move || ctl.busy.get() on:click=add_fixture>{tr("Ajouter")}</button>
            </div>
            {move || form_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-error">{e}</p> })}
            {move || ctl.cue_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-save-error">{e}</p> })}
            <h3>{tr("Tableau de bord lumi\u{e8}re")}</h3>
            <div data-testid="light-dashboard">{dashboard}</div>
        </div>
    }
    .into_any()
}

/// The patch as showctl fixtures.
pub fn patch(l: &CueListDto) -> Vec<Fixture> {
    cablepath_app_dto::showcontrol::fixtures(l)
}

/// Cues for the engine.
pub fn engine_cues(l: &CueListDto) -> Result<Vec<cablepath_showctl::Cue>, String> {
    cablepath_app_dto::showcontrol::engine_cues(l)
}
