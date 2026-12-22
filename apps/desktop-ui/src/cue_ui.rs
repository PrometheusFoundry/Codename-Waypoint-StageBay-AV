//! Show Control "Cues" page (ADR-0009): the cue list and lighting patch of the
//! project, with GO, standby, panic and a read-only lighting dashboard. The
//! cue engine and the lighting state are `cablepath-showctl`; this page only
//! edits the lists, drives the engine from the desktop clock, and shows what
//! it returns. No packet is sent yet: network output is the next slice.

use crate::i18n::tr;
use crate::icons;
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

fn state_label(s: &str) -> &'static str {
    match s {
        "running" => tr("En cours"),
        "standby" => tr("Pr\u{ea}te"),
        "done" => tr("Jou\u{e9}e"),
        _ => "",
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
                let length = if c.kind == "light" { c.fade_ms } else { c.duration_ms };
                view! {
                    <tr class=format!("cue-row {state}") data-testid="cue-row" data-state=state>
                        <td class="num mono">{c.number.clone()}</td>
                        <td>{c.name.clone()}
                            {(!probs.is_empty()).then(|| view! { <div class="bad-text small" data-testid="cue-problem">{probs.join(" \u{b7} ")}</div> })}</td>
                        <td>{kind_label(&c.kind)}</td>
                        <td class="mono">{(length > 0).then(|| cablepath_timing::format_length(length))}</td>
                        <td class="mono">{if c.kind == "light" { c.channels.clone() } else { c.osc_address.clone() }}</td>
                        <td>{cont_label(&c.cont)}</td>
                        <td class="cue-state">{state_label(state)}</td>
                        <td><input type="checkbox" data-testid="cue-armed" aria-label=tr("Arm\u{e9}e") prop:checked=armed disabled=move || ctl.busy.get()
                            on:change=move |ev| {
                                let mut l = list.get_untracked();
                                if let Some(c) = l.cues.get_mut(i) { c.armed = event_target_checked(&ev); }
                                save(l);
                            } /></td>
                        <td class="act">
                            <button type="button" class="row-x" aria-label=tr("Monter") disabled=move || ctl.busy.get() on:click=move |_| {
                                let mut l = list.get_untracked();
                                if move_cue(&mut l, i, -1) { save(l); }
                            }>{icons::chevron_up()}</button>
                            <button type="button" class="row-x" aria-label=tr("Descendre") disabled=move || ctl.busy.get() on:click=move |_| {
                                let mut l = list.get_untracked();
                                if move_cue(&mut l, i, 1) { save(l); }
                            }>{icons::chevron_down()}</button>
                            <button type="button" class="row-x" aria-label=tr("Supprimer") disabled=move || ctl.busy.get() on:click=move |_| {
                                let mut l = list.get_untracked();
                                if i < l.cues.len() { l.cues.remove(i); }
                                save(l);
                            }>{icons::close()}</button>
                        </td>
                    </tr>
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
                    <tr data-testid="fixture-row">
                        <td>{f.name.clone()}<div class="muted small">{f.attrs.join(", ")}</div>
                            {(!probs.is_empty()).then(|| view! { <div class="bad-text small">{probs.join(" \u{b7} ")}</div> })}</td>
                        <td>{if f.protocol == "artnet" { "Art-Net" } else { "sACN" }}</td>
                        <td class="num mono">{f.universe}</td>
                        <td class="num mono">{f.address}</td>
                        <td class="act"><button type="button" class="row-x" aria-label=format!("{} {}", tr("Supprimer"), f.name) disabled=move || ctl.busy.get() on:click=move |_| {
                            let mut l = list.get_untracked();
                            if i < l.fixtures.len() { l.fixtures.remove(i); }
                            save(l);
                        }>{icons::close()}</button></td>
                    </tr>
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
    // The cue GO will start, as a cue desk shows it.
    let standby = move || {
        let id = i64::from(run.get().standby?);
        list.get()
            .cues
            .into_iter()
            .find(|c| c.id == id)
            .map(|c| view! { <span class="cue-next" data-testid="cue-standby"><span class="mono">{c.number}</span>" "{c.name}</span> })
    };
    let is = move |k: &'static str| kind.with(|v| v == k);
    view! {
        <div class="page flush cues" data-testid="section-cues">
            <div class="page-head"><h2>{tr("Cues")}</h2></div>
            <div class="split">
                <section class="split-main" aria-label=tr("Cues")>
                    <div class="transport">
                        <button type="button" class="btn primary go" data-testid="cue-go" disabled=move || clock_ms().is_none() on:click=go>{tr("GO")}</button>
                        {standby}
                        {move || clock_ms().is_none().then(|| view! { <span class="muted small" data-testid="cue-no-clock">{tr("Horloge disponible dans l'application de bureau seulement.")}</span> })}
                        <span class="spacer"></span>
                        <button type="button" class="btn danger" data-testid="cue-panic" on:click=panic_btn>{tr("Panique")}</button>
                    </div>
                    {move || net_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-net-error">{e}</p> })}
                    {move || run.get().refused.map(|e| view! { <p role="alert" class="blockers" data-testid="cue-refused">{e}</p> })}
                    {move || ctl.cue_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-save-error">{e}</p> })}
                    <table class="table cue-table" data-testid="cue-list">
                        <thead><tr>
                            <th class="num">{tr("N\u{b0}")}</th><th>{tr("Nom")}</th><th>{tr("Type")}</th><th>{tr("Dur\u{e9}e")}</th><th>{tr("Cible")}</th>
                            <th>{tr("Suite")}</th><th>{tr("\u{c9}tat")}</th><th>{tr("Arm\u{e9}e")}</th><th></th>
                        </tr></thead>
                        <tbody>{rows}</tbody>
                        <tfoot><tr class="entry">
                            <td></td>
                            <td><input class="field" type="text" data-testid="cue-name" aria-label=tr("Nom de la cue") placeholder=tr("Nom de la cue")
                                prop:value=move || name.get() on:input=move |ev| name.set(event_target_value(&ev)) /></td>
                            <td><select class="field" data-testid="cue-kind" aria-label=tr("Type de cue") on:change=move |ev| kind.set(event_target_value(&ev))>
                                <option value="memo">{tr("Note")}</option>
                                <option value="wait">{tr("Attente")}</option>
                                <option value="light">{tr("Lumi\u{e8}re")}</option>
                                <option value="osc">{tr("OSC")}</option>
                            </select></td>
                            <td><input class="field mono" type="text" data-testid="cue-len" aria-label=tr("Dur\u{e9}e ou fondu") title=tr("Dur\u{e9}e ou fondu (30 ou 12:30)") placeholder="12:30" disabled=move || is("osc")
                                prop:value=move || length.get() on:input=move |ev| length.set(event_target_value(&ev)) /></td>
                            // What the cue acts on: channels for light, an address for OSC.
                            <td>{move || if is("osc") {
                                view! { <input class="field mono" type="text" data-testid="cue-address" aria-label=tr("Adresse OSC") placeholder="/cue/12/start"
                                    prop:value=move || address.get() on:input=move |ev| address.set(event_target_value(&ev)) /> }.into_any()
                            } else if is("light") {
                                view! { <input class="field mono" type="text" data-testid="cue-channels" aria-label=tr("Canaux") placeholder=tr("1=full ou \"Face\"=50%")
                                    prop:value=move || channels.get() on:input=move |ev| channels.set(event_target_value(&ev)) /> }.into_any()
                            } else { ().into_any() }}</td>
                            <td colspan="4" class="act"><button type="button" class="btn" data-testid="cue-add" disabled=move || ctl.busy.get() on:click=add_cue>{tr("Ajouter")}</button></td>
                        </tr></tfoot>
                    </table>
                    {move || form_error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="cue-error">{e}</p> })}
                </section>
                <aside class="split-side">
                    <section>
                        <h3>{tr("Sorties")}</h3>
                        <label class="check-inline" data-testid="cue-net-label">
                            <input type="checkbox" data-testid="cue-net" prop:checked=move || net_on.get()
                                disabled=move || clock_ms().is_none()
                                on:change=move |ev| {
                                    let on = event_target_checked(&ev);
                                    net_on.set(on);
                                    if !on { net_error.set(None); }
                                } />
                            {tr("Envoyer sur le r\u{e9}seau local (Art-Net / sACN)")}
                        </label>
                        <label class="check-inline" data-testid="cue-osc-label">
                            <input type="checkbox" data-testid="cue-osc" prop:checked=move || osc_on.get()
                                disabled=move || clock_ms().is_none()
                                on:change=move |ev| osc_on.set(event_target_checked(&ev)) />
                            {tr("Piloter le serveur m\u{e9}dia (OSC, port 53100)")}
                        </label>
                        {move || (!net_on.get()).then(|| view! { <p class="muted small" data-testid="cue-net-off">{tr("Sortie r\u{e9}seau coup\u{e9}e : les niveaux s'affichent seulement.")}</p> })}
                    </section>
                    <section>
                        <h3>{tr("Niveaux")}</h3>
                        <div data-testid="light-dashboard">{dashboard}</div>
                    </section>
                    <section>
                        <h3>{tr("Patch lumi\u{e8}re")}</h3>
                        {move || (!list.get().fixtures.is_empty()).then(|| view! {
                            <table class="table" data-testid="fixture-list">
                                <thead><tr><th>{tr("Projecteur")}</th><th>{tr("R\u{e9}seau")}</th><th class="num">{tr("Univers")}</th><th class="num">{tr("Adresse")}</th><th></th></tr></thead>
                                <tbody>{fixtures}</tbody>
                            </table>
                        })}
                        <div class="side-form">
                            <label class="wide">{tr("Nom du projecteur")}<input class="field" type="text" data-testid="fx-name"
                                prop:value=move || fx_name.get() on:input=move |ev| fx_name.set(event_target_value(&ev)) /></label>
                            <label>{tr("Univers")}<input class="field mono" type="text" inputmode="numeric" data-testid="fx-universe" prop:value=move || fx_universe.get() on:input=move |ev| fx_universe.set(event_target_value(&ev)) /></label>
                            <label>{tr("Adresse")}<input class="field mono" type="text" inputmode="numeric" data-testid="fx-address" prop:value=move || fx_address.get() on:input=move |ev| fx_address.set(event_target_value(&ev)) /></label>
                            <label class="wide">{tr("Attributs")}<input class="field" type="text" data-testid="fx-attrs" placeholder="Red, Green, Blue"
                                prop:value=move || fx_attrs.get() on:input=move |ev| fx_attrs.set(event_target_value(&ev)) /></label>
                            <button type="button" class="btn" data-testid="fx-add" disabled=move || ctl.busy.get() on:click=add_fixture>{tr("Ajouter au patch")}</button>
                        </div>
                    </section>
                </aside>
            </div>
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
