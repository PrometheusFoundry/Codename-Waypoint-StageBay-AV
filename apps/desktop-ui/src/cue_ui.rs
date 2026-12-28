//! Show Control "Cues" page (ADR-0009): the cue list and lighting patch of the
//! project, under the same desk as the live view, with a read-only lighting
//! dashboard. The show itself runs in `show_run`; this page only edits the
//! lists and shows where the show is.

use crate::i18n::tr;
use crate::icons;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, FixtureDto};
use cablepath_showctl::live::RowState;
use cablepath_showctl::patch::Protocol;
use cablepath_showctl::{CueKind, Fired, Fixture, Lights};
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

/// The kind the lists show for a section title. It is saved as a disarmed note
/// without a length, which the engine never starts.
pub const SECTION: &str = "section";

pub fn is_section(c: &CueDto) -> bool {
    c.kind == "memo" && !c.armed && c.duration_ms == 0
}

/// How long the cue runs: a light lasts its fade.
pub fn length(c: &CueDto) -> i64 {
    match c.kind.as_str() {
        "light" => c.fade_ms,
        "osc" | "goto" => 0,
        "countdown" => match cablepath_app_dto::showcontrol::countdown_to(&c.payload) {
            Ok(cablepath_showctl::cues::CountdownTo::After(ms)) => ms,
            // To a time of day: the length is known when it starts.
            _ => 0,
        },
        _ => c.duration_ms,
    }
}

/// Add a cue of `kind` ([`SECTION`] included) at the end and return it. Cues
/// are numbered on their own: a section takes no number.
pub fn add_to<'a>(l: &'a mut CueListDto, kind: &str) -> &'a mut CueDto {
    let mut c = if kind == SECTION {
        CueDto {
            armed: false,
            number: String::new(),
            ..new_cue(l, "memo")
        }
    } else {
        new_cue(l, kind)
    };
    if kind != SECTION {
        let last = l.cues.iter().filter_map(|c| c.number.parse::<i64>().ok());
        c.number = (last.max().unwrap_or(0) + 1).to_string();
    }
    l.cues.push(c);
    let i = l.cues.len() - 1;
    &mut l.cues[i]
}

/// A countdown typed as a length ("12:30") or, after an at sign, a time of day ("@20:30").
pub fn parse_countdown(text: &str) -> Option<cablepath_showctl::cues::CountdownTo> {
    use cablepath_showctl::cues::CountdownTo;
    let t = text.trim();
    match t.strip_prefix('@') {
        Some(at) => cablepath_timing::parse_time_of_day(at).map(CountdownTo::At),
        None => cablepath_timing::parse_duration(t)
            .filter(|ms| *ms > 0)
            .map(CountdownTo::After),
    }
}

/// The message the media player takes to start this cue (see `cue-link.js`).
pub fn media_message(cue_id: u32, m: &cablepath_showctl::media::MediaCue) -> serde_json::Value {
    serde_json::json!({ "op": "run", "id": cue_id, "cue": m.player_cue("") })
}

/// The message that lays an edited media cue's settings over the copy that is
/// playing (see `cue-link.js`).
pub fn media_update_message(cue_id: u32, m: &cablepath_showctl::media::MediaCue) -> serde_json::Value {
    serde_json::json!({ "op": "update", "id": cue_id, "cue": m.player_cue("") })
}

/// The media cues of `new` whose settings differ from `old` and that are
/// playing now (`running` ids): what a live edit has to send.
pub fn live_edits(
    old: &CueListDto,
    new: &CueListDto,
    running: &[u32],
) -> Vec<(u32, cablepath_showctl::media::MediaCue)> {
    let mut out = Vec::new();
    for c in new.cues.iter().filter(|c| c.kind == "media") {
        let Ok(id) = u32::try_from(c.id) else { continue };
        if !running.contains(&id) {
            continue;
        }
        let Some(before) = old.cues.iter().find(|o| o.id == c.id) else { continue };
        if before.payload == c.payload {
            continue;
        }
        if let Ok(m) = cablepath_app_dto::showcontrol::media_cue(&c.payload) {
            out.push((id, m));
        }
    }
    out
}

/// Cues the media player plays: media files and the graphics (lower thirds, stills).
fn is_playable(c: &CueDto) -> bool {
    matches!(c.kind.as_str(), "media" | "lower_third" | "still" | "text" | "timer")
}

/// The cues the media player runs for the cue numbered `target`: that cue and a
/// video's linked audio, or every such member of a group.
pub fn played_by<'a>(l: &'a CueListDto, target: &str) -> Vec<&'a CueDto> {
    let t = target.trim();
    let Some(found) = l
        .cues
        .iter()
        .find(|c| (is_playable(c) || c.kind == "group") && c.number.trim().eq_ignore_ascii_case(t))
    else {
        return Vec::new();
    };
    let roots = if found.kind == "group" {
        crate::stage_ui::members(l, found)
    } else {
        vec![found]
    };
    let mut out: Vec<&CueDto> = Vec::new();
    for c in roots.into_iter().filter(|c| is_playable(c)) {
        let linked = (c.kind == "media")
            .then(|| crate::media_server_ui::linked_audio(l, c.id))
            .flatten()
            .and_then(|a| l.cues.iter().find(|x| x.id == a));
        for x in std::iter::once(c).chain(linked) {
            if !out.iter().any(|o| o.id == x.id) {
                out.push(x);
            }
        }
    }
    out
}

/// The first message a control cue sends; `None` when its target number names
/// nothing the media player runs.
pub fn control_message(
    l: &CueListDto,
    control: &cablepath_showctl::control::ControlCue,
) -> Option<serde_json::Value> {
    control_messages(l, control).into_iter().next()
}

/// Every message a control cue sends: one for each cue the player runs for the
/// numbered cue (see [`played_by`]), so picture, sound and group members act
/// together.
pub fn control_messages(
    l: &CueListDto,
    control: &cablepath_showctl::control::ControlCue,
) -> Vec<serde_json::Value> {
    played_by(l, &control.target)
        .into_iter()
        .filter_map(|c| message_for(c, control))
        .collect()
}

fn message_for(
    target: &CueDto,
    control: &cablepath_showctl::control::ControlCue,
) -> Option<serde_json::Value> {
    use cablepath_showctl::control::ControlOp;
    let id = target.id;
    Some(match control.op {
        ControlOp::Start if matches!(target.kind.as_str(), "text" | "timer") => {
            crate::stage_ui::player_messages(&CueListDto::default(), target).pop()?
        }
        ControlOp::Start if target.kind != "media" => {
            crate::graphics_ui::player_message(target, u32::try_from(id).ok()?)?
        }
        ControlOp::Start => {
            let m = cablepath_app_dto::showcontrol::media_cue(&target.payload).ok()?;
            serde_json::json!({ "op": "run", "id": id, "cue": m.player_cue("") })
        }
        ControlOp::Stop => {
            serde_json::json!({ "op": "stop", "id": id, "fade": control.fade_ms as f64 / 1000.0 })
        }
        ControlOp::Pause => serde_json::json!({ "op": "pause", "id": id }),
        ControlOp::Resume => serde_json::json!({ "op": "resume", "id": id }),
    })
}

/// What the cue acts on, in one line for the list.
pub fn target_text(c: &CueDto) -> String {
    use cablepath_app_dto::showcontrol as sc;
    match c.kind.as_str() {
        "light" => c.channels.clone(),
        "server" => match sc::server_items(&c.payload) {
            Ok(items) => items
                .iter()
                .map(|i| format!("{} {}", i.action.to_text(), i.element.label))
                .collect::<Vec<_>>()
                .join(", "),
            Err(_) => String::new(),
        },
        "goto" => sc::goto_target(&c.payload).unwrap_or_default(),
        "control" => sc::control_cue(&c.payload)
            .map(|k| format!("{} {}", control_label(k.op), k.target))
            .unwrap_or_default(),
        "media" => sc::media_cue(&c.payload)
            .map(|m| format!("{} {}", m.kind.text(), m.file))
            .unwrap_or_default(),
        "lower_third" | "still" => crate::graphics_ui::target(c),
        "slide" => crate::slides_ui::target(c),
        "text" | "timer" | "fade" | "group" => crate::stage_ui::target(c),
        "countdown" => match sc::countdown_to(&c.payload) {
            Ok(cablepath_showctl::cues::CountdownTo::At(ms)) => {
                format!("@{:02}:{:02}", ms / 3_600_000, ms / 60_000 % 60)
            }
            _ => String::new(),
        },
        _ => c.osc_address.clone(),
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

/// Hand the frames to the desktop shell, which sends them on the local
/// network. Does nothing outside the desktop build.
#[allow(unused_variables)]
pub(crate) fn send_frames(frames: &[cablepath_showctl::Frame], error: RwSignal<Option<String>>) {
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
pub(crate) fn send_osc(fired: &[Fired], error: RwSignal<Option<String>>) {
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

/// The verb a control cue shows.
pub fn control_label(op: cablepath_showctl::control::ControlOp) -> &'static str {
    use cablepath_showctl::control::ControlOp::*;
    match op {
        Start => tr("D\u{e9}marrer"),
        Stop => tr("Arr\u{ea}ter"),
        Pause => tr("Pause"),
        Resume => tr("Reprendre"),
    }
}

pub(crate) fn kind_label(k: &str) -> &'static str {
    match k {
        "memo" => tr("Note"),
        "wait" => tr("Attente"),
        "light" => tr("Lumi\u{e8}re"),
        "osc" => tr("OSC"),
        "server" => tr("Serveur"),
        "goto" => tr("Aller \u{e0}"),
        "countdown" => tr("Compte \u{e0} rebours"),
        "media" => tr("M\u{e9}dia"),
        "control" => tr("Contr\u{f4}le"),
        "lower_third" => tr("Bandeau"),
        "still" => tr("Image fixe"),
        "slide" => tr("Diapo"),
        "text" => tr("Texte"),
        "timer" => tr("Minuterie"),
        "fade" => tr("Fondu"),
        "group" => tr("Groupe"),
        _ => tr("Inconnu"),
    }
}

fn cont_label(c: &str) -> &'static str {
    match c {
        "continue" => tr("Encha\u{ee}ner"),
        "follow" => tr("Suivre"),
        "link" => tr("Li\u{e9}e"),
        _ => tr("Aucun"),
    }
}

pub fn state_label(s: RowState) -> &'static str {
    match s {
        RowState::Running => tr("En cours"),
        RowState::Next => tr("Pr\u{ea}te"),
        RowState::Over => tr("D\u{e9}passement"),
        RowState::Done => tr("Jou\u{e9}e"),
        RowState::Todo | RowState::Skipped | RowState::Section => "",
    }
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
    let run = ctl.runner;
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

    let add_cue = move |_| {
        let mut l = list.get_untracked();
        let kind = kind.get_untracked();
        // Audio, video and image are one stored kind, `media`.
        let media_kind = cablepath_showctl::media::MediaKind::parse(&kind);
        let c = add_to(&mut l, if media_kind.is_some() { "media" } else { &kind });
        c.name = name.get_untracked().trim().to_string();
        let ms = |s: &str| cablepath_timing::parse_duration(s);
        match kind.as_str() {
            SECTION => {}
            "audio" | "video" | "image" => {
                let mk = media_kind.unwrap_or(cablepath_showctl::media::MediaKind::Audio);
                let m = cablepath_showctl::media::MediaCue::new(mk, &address.get_untracked());
                if let Some(why) = m.problem() {
                    form_error.set(Some(format!("{} {why}", tr("Cue m\u{e9}dia :"))));
                    return;
                }
                match ms(&length.get_untracked())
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
                }
                if c.name.is_empty() {
                    c.name = std::path::Path::new(&m.file)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                }
                c.payload = cablepath_app_dto::showcontrol::media_payload(&m);
            }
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
            "goto" => {
                let t = address.get_untracked().trim().to_string();
                if t.is_empty() {
                    form_error.set(Some(tr("Indiquez le num\u{e9}ro de la cue cible.").into()));
                    return;
                }
                c.payload = cablepath_app_dto::showcontrol::goto_payload(&t);
            }
            "countdown" => match parse_countdown(&length.get_untracked()) {
                Some(to) => c.payload = cablepath_app_dto::showcontrol::countdown_payload(to),
                None => {
                    form_error.set(Some(
                        tr("Compte \u{e0} rebours : saisissez une dur\u{e9}e (12:30) ou une heure (@20:30).").into(),
                    ));
                    return;
                }
            },
            // Set up in the Media Server inspector; the list says what is missing.
            "text" | "timer" | "fade" | "group" => {
                c.payload = crate::stage_ui::blank_payload(&kind).unwrap_or_default();
            }
            _ => c.osc_address = address.get_untracked().trim().to_string(),
        }
        form_error.set(None);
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
            ..FixtureDto::default()
        });
        fx_name.set(String::new());
        save(l);
    };
    let rows = move || {
        let l = list.get();
        let problems = ctl.cue_problems.get();
        l.cues
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let id = c.id;
                let section = is_section(c);
                let row = Memo::new(move |_| run.live.with(|v| v.rows.get(i).copied().unwrap_or_default()));
                let probs: Vec<String> = problems.iter().filter(|p| p.cue_id == Some(id)).map(|p| p.text.clone()).collect();
                let armed = c.armed;
                let length = self::length(c);
                let cont = c.cont.clone();
                let standby = format!("{} {}", tr("Mettre en attente"), c.name);
                view! {
                    <tr class="ro-row" class:ro-title=section data-testid="cue-row" data-state=move || crate::live_ui::state_key(row.get().state)
                        style:--p=move || format!("{}%", f64::from(row.get().permille) / 10.0)>
                        <td class="num">{(!section).then(|| view! {
                            <button type="button" class="ro-num" data-testid="cue-stand-by" aria-label=standby title=tr("Mettre en attente") disabled=!armed
                                on:click=move |_| run.stand_by(id)>{c.number.clone()}</button> })}</td>
                        <td>{c.name.clone()}
                            {(!probs.is_empty()).then(|| view! { <div class="bad-text small" data-testid="cue-problem">{probs.join(" \u{b7} ")}</div> })}</td>
                        <td>{if section { tr("Section") } else { kind_label(&c.kind) }}</td>
                        <td class="mono">{(length > 0).then(|| cablepath_timing::format_length(length))}</td>
                        <td class="mono">{target_text(c)}</td>
                        <td>{(!section).then(|| view! {
                            <select class="cell-select" data-testid="cue-cont" aria-label=tr("Suite") disabled=move || ctl.busy.get()
                                on:change=move |ev| {
                                    let mut l = list.get_untracked();
                                    if let Some(c) = l.cues.get_mut(i) { c.cont = event_target_value(&ev); }
                                    save(l);
                                }>
                                {["none", "continue", "follow", "link"].map(|v| view! { <option value=v selected=cont == v>{cont_label(v)}</option> })}
                            </select> })}</td>
                        <td class="ro-state">{move || state_label(row.get().state)}</td>
                        <td>{(!section).then(|| view! { <input type="checkbox" data-testid="cue-armed" aria-label=tr("Arm\u{e9}e") prop:checked=armed disabled=move || ctl.busy.get()
                            on:change=move |ev| {
                                let mut l = list.get_untracked();
                                if let Some(c) = l.cues.get_mut(i) { c.armed = event_target_checked(&ev); }
                                save(l);
                            } /> })}</td>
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
        let levels = run.levels.get();
        if levels.is_empty() {
            return view! { <p class="muted small" data-testid="dash-empty">{tr("Aucun univers actif : lancez une cue lumi\u{e8}re.")}</p> }.into_any();
        }
        levels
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
    // The printable cue sheet (PDF), written to the project's exports.
    let sheet: RwSignal<Option<Result<cablepath_app_dto::ExportResultDto, String>>> =
        RwSignal::new(None);
    let print_sheet = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        leptos::task::spawn_local(async move {
            sheet.set(Some(crate::api::ws_export_cue_sheet().await));
        });
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        sheet.set(Some(Err(tr(
            "Disponible dans l'application de bureau seulement.",
        )
        .into())));
    };
    let is = move |k: &'static str| kind.with(|v| v == k);
    view! {
        <div class="page flush cues" data-testid="section-cues">
            <div class="page-head"><h2>{tr("Cues")}</h2>
                <button type="button" class="btn" data-testid="cue-sheet" disabled=move || list.with(|l| l.cues.is_empty()) on:click=print_sheet>{tr("Feuille de cues (PDF)")}</button></div>
            {move || sheet.get().map(|r| match r {
                Ok(o) => view! { <p class="muted small" data-testid="cue-sheet-done">{format!("{} {}", tr("Feuille \u{e9}crite :"), o.path)}</p> }.into_any(),
                Err(e) => view! { <p role="alert" class="blockers" data-testid="cue-sheet-error">{e}</p> }.into_any(),
            })}
            <crate::live_ui::Desk ctl=ctl />
            <div class="split">
                <section class="split-main" aria-label=tr("Cues")>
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
                                <option value="audio">{tr("Audio")}</option>
                                <option value="video">{tr("Vid\u{e9}o")}</option>
                                <option value="image">{tr("Image")}</option>
                                <option value="goto">{tr("Aller \u{e0}")}</option>
                                <option value="countdown">{tr("Compte \u{e0} rebours")}</option>
                                <option value="text">{tr("Texte")}</option>
                                <option value="timer">{tr("Minuterie")}</option>
                                <option value="fade">{tr("Fondu")}</option>
                                <option value="group">{tr("Groupe")}</option>
                                <option value=SECTION>{tr("Section")}</option>
                            </select></td>
                            <td><input class="field mono" type="text" data-testid="cue-len" aria-label=tr("Dur\u{e9}e ou fondu") title=tr("Dur\u{e9}e ou fondu (30 ou 12:30)") placeholder="12:30" disabled=move || is("osc") || is("goto") || is(SECTION)
                                prop:value=move || length.get() on:input=move |ev| length.set(event_target_value(&ev)) /></td>
                            // What the cue acts on: channels for light, an address for OSC.
                            <td>{move || if is("goto") {
                                view! { <input class="field mono" type="text" data-testid="cue-goto" aria-label=tr("Cue cible") placeholder=tr("N\u{b0} de la cue cible")
                                    prop:value=move || address.get() on:input=move |ev| address.set(event_target_value(&ev)) /> }.into_any()
                            } else if is("audio") || is("video") || is("image") {
                                view! { <input class="field mono" type="text" data-testid="cue-media-file" aria-label=tr("Fichier m\u{e9}dia") placeholder=tr("Chemin du fichier")
                                    prop:value=move || address.get() on:input=move |ev| address.set(event_target_value(&ev)) /> }.into_any()
                            } else if is("osc") {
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
                    <crate::servers_ui::ServersPanel ctl=ctl />
                    <crate::media_cue_ui::MediaSettings ctl=ctl />
                    <section>
                        <h3>{tr("Niveaux")}</h3>
                        <div data-testid="light-dashboard">{dashboard}</div>
                        {move || (!run.net_on.get()).then(|| view! { <p class="muted small" data-testid="cue-net-off">{tr("Sortie r\u{e9}seau coup\u{e9}e : les niveaux s'affichent seulement.")}</p> })}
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

#[cfg(test)]
mod show_control_tests {
    use super::*;
    use cablepath_showctl::cues::CountdownTo;

    #[test]
    fn countdown_text_is_a_length_or_a_time_of_day() {
        assert_eq!(parse_countdown("12:30"), Some(CountdownTo::After(750_000)));
        assert_eq!(parse_countdown("@20:30"), Some(CountdownTo::At(73_800_000)));
        assert_eq!(parse_countdown(""), None);
        assert_eq!(parse_countdown("0"), None);
        assert_eq!(parse_countdown("@25:00"), None);
    }

    #[test]
    fn a_control_cue_addresses_the_numbered_media_cue() {
        use cablepath_showctl::control::{ControlCue, ControlOp};
        use cablepath_showctl::media::{MediaCue, MediaKind};
        let mut l = CueListDto::default();
        let m = add_to(&mut l, "media");
        m.payload = cablepath_app_dto::showcontrol::media_payload(&MediaCue::new(
            MediaKind::Video,
            "a.mp4",
        ));
        let (id, num) = (m.id, m.number.clone());
        let mut k = ControlCue::new(ControlOp::Stop, &num);
        k.fade_ms = 1500;
        let msg = control_message(&l, &k).unwrap();
        assert_eq!(
            (msg["op"].as_str(), msg["id"].as_i64(), msg["fade"].as_f64()),
            (Some("stop"), Some(id), Some(1.5))
        );
        let start = control_message(&l, &ControlCue::new(ControlOp::Start, &num)).unwrap();
        assert_eq!(start["cue"]["type"], "video");
        assert_eq!(
            control_message(&l, &ControlCue::new(ControlOp::Pause, &num)).unwrap()["op"],
            "pause"
        );
        assert!(control_message(&l, &ControlCue::new(ControlOp::Stop, "99")).is_none());
    }

    #[test]
    fn only_a_changed_media_cue_that_is_playing_is_sent_as_a_live_edit() {
        use cablepath_showctl::media::{MediaCue, MediaKind};
        let mut old = CueListDto::default();
        let a = add_to(&mut old, "media").id;
        let b = add_to(&mut old, "media").id;
        let mut m = MediaCue::new(MediaKind::Audio, "a.wav");
        old.cues[0].payload = cablepath_app_dto::showcontrol::media_payload(&m);
        old.cues[1].payload = cablepath_app_dto::showcontrol::media_payload(&m);
        let mut new = old.clone();
        m.volume_db = -9.0;
        new.cues[0].payload = cablepath_app_dto::showcontrol::media_payload(&m);
        new.cues[1].payload = cablepath_app_dto::showcontrol::media_payload(&m);
        let (a, b) = (a as u32, b as u32);
        // Only the playing one goes; an unchanged playing one does not.
        let sent = live_edits(&old, &new, &[a]);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, a);
        assert!(live_edits(&old, &old, &[a, b]).is_empty());
        assert!(live_edits(&old, &new, &[]).is_empty());
        let msg = media_update_message(a, &sent[0].1);
        assert_eq!((msg["op"].as_str(), msg["cue"]["props"]["volume"].as_f64()), (Some("update"), Some(-9.0)));
    }

    #[test]
    fn a_control_cue_on_a_video_reaches_its_linked_audio_too() {
        use cablepath_showctl::control::{ControlCue, ControlOp};
        use cablepath_showctl::media::{MediaCue, MediaKind};
        let mut l = CueListDto::default();
        let v = crate::media_server_ui::insert_cue(&mut l, "video", None);
        let a = crate::media_server_ui::insert_cue(&mut l, "audio", Some(v));
        for (id, kind, file) in [(v, MediaKind::Video, "a.mp4"), (a, MediaKind::Audio, "a.m4a")] {
            let c = l.cues.iter_mut().find(|c| c.id == id).unwrap();
            c.payload = cablepath_app_dto::showcontrol::media_payload(&MediaCue::new(kind, file));
        }
        crate::media_server_ui::link_audio(&mut l, v, Some(a)).unwrap();
        let num = l.cues.iter().find(|c| c.id == v).unwrap().number.clone();
        for op in [ControlOp::Pause, ControlOp::Resume, ControlOp::Stop, ControlOp::Start] {
            let ids: Vec<_> = control_messages(&l, &ControlCue::new(op, &num))
                .iter()
                .map(|m| m["id"].as_i64().unwrap())
                .collect();
            assert_eq!(ids, vec![v, a], "{op:?}");
        }
        assert!(control_messages(&l, &ControlCue::new(ControlOp::Stop, "99")).is_empty());
    }

    #[test]
    fn goto_and_countdown_show_their_target() {
        let mut l = CueListDto::default();
        let c = add_to(&mut l, "goto");
        c.payload = cablepath_app_dto::showcontrol::goto_payload(" 3 ");
        assert_eq!(target_text(c), "3");
        let c = add_to(&mut l, "countdown");
        c.payload = cablepath_app_dto::showcontrol::countdown_payload(CountdownTo::At(73_800_000));
        assert_eq!(target_text(c), "@20:30");
    }
}
