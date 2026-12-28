//! Media Server page: one QLab-style cue workspace.
//!
//! Top to bottom: the desk (GO, pause, time, next cue), the cue list with its
//! add/delete/move bar, and the inspector of the selected cue (Basics, Media,
//! Levels, Display). The list is the project's own cue list, run by the same
//! `ShowRunner` as the Cues page; media cues play through the player engine.
//! The second pane, "Player", is the full player (ADR-0012): outputs, carts,
//! effects and tools, until each of them has its own panel here.
//! `media-server-slot.js` lays the one long-lived player frame over the slot,
//! so a running show survives page changes.

use crate::cue_ui::{
    add_to, control_label, is_section, kind_label, length, move_cue, state_label, target_text,
};
use crate::i18n::tr;
use crate::icons;
use crate::media_cue_ui::{Field, apply, show};
use crate::media_props_ui as props_ui;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, showcontrol};
use cablepath_showctl::control::{ControlCue, ControlOp};
use cablepath_showctl::media::{MediaCue, MediaKind, Slice};
use cablepath_showctl::media_props::{self, Group, Kind};
use cablepath_showctl::trigger::{self, Trigger};
use crate::keymap::Chord;
use crate::stage_ui::StageFields;
use crate::workspace_state::Workspace;
use serde_json::Value;
use leptos::prelude::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pane {
    Cues,
    Player,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    Basics,
    Media,
    Levels,
    Display,
    AudioFx,
    VideoFx,
    Details,
    Triggers,
}

thread_local! {
    /// The chosen pane, cue and tab survive the page being rebuilt (a project
    /// save or a language change rebuilds every page).
    static STATE: std::cell::Cell<(Option<Pane>, Option<i64>, Tab)> =
        const { std::cell::Cell::new((None, None, Tab::Basics)) };
}

fn remembered() -> (Option<Pane>, Option<i64>, Tab) {
    STATE.with(std::cell::Cell::get)
}

fn remember(f: impl FnOnce(&mut (Option<Pane>, Option<i64>, Tab))) {
    STATE.with(|s| {
        let mut v = s.get();
        f(&mut v);
        s.set(v);
    });
}

/// The tabs the inspector offers for a cue of this kind, in order.
pub fn tabs_for(c: &CueDto) -> Vec<Tab> {
    let mut t = vec![Tab::Basics];
    match c.kind.as_str() {
        "media" => {
            let kind = showcontrol::media_cue(&c.payload).map_or(MediaKind::Audio, |m| m.kind);
            t.push(Tab::Media);
            t.push(Tab::Levels);
            if kind != MediaKind::Image {
                t.push(Tab::AudioFx);
            }
            if kind != MediaKind::Audio {
                t.push(Tab::Display);
                t.push(Tab::VideoFx);
            }
        }
        "light" | "osc" | "goto" | "countdown" | "control" | "lower_third" | "still" | "slide"
        | "text" | "timer" | "fade" | "group" => {
            t.push(Tab::Details)
        }
        _ => {}
    }
    t.push(Tab::Triggers);
    t
}

/// Insert a new cue of `kind` (`audio`, `video`, `image` or a plain kind) under
/// cue `after` (at the end when `None`), like QLab does. Returns its id.
pub fn insert_cue(l: &mut CueListDto, kind: &str, after: Option<i64>) -> i64 {
    // A video and the audio linked under it stay together: a new cue goes below both.
    let after = after.map(|a| linked_audio(l, a).unwrap_or(a));
    let media = MediaKind::parse(kind);
    let id = {
        let c = add_to(
            l,
            if media.is_some() {
                "media"
            } else if kind.starts_with("control:") {
                "control"
            } else {
                kind
            },
        );
        if let Some(mk) = media {
            c.payload = showcontrol::media_payload(&MediaCue::new(mk, ""));
            c.name = media_label(mk).to_string();
        } else if let Some(op) = kind.strip_prefix("control:").and_then(ControlOp::parse) {
            c.name = control_label(op).to_string();
            c.payload = showcontrol::control_payload(&ControlCue::new(op, ""));
        } else if let Some(p) = crate::stage_ui::blank_payload(kind) {
            c.name = crate::stage_ui::new_name(kind).unwrap_or_default().to_string();
            c.payload = p;
        } else if kind == "lower_third" || kind == "still" {
            c.name = if kind == "still" { tr("Image fixe") } else { tr("Bandeau") }.to_string();
            c.payload = crate::graphics_ui::blank_payload(kind);
        } else if kind == "goto" {
            c.name = tr("Aller \u{e0}").to_string();
            c.payload = showcontrol::goto_payload("");
        } else if kind == "wait" {
            c.name = tr("Attente").to_string();
        } else if kind == "memo" {
            c.name = tr("Note").to_string();
        }
        c.id
    };
    if let Some(pos) = after.and_then(|a| l.cues.iter().position(|c| c.id == a)) {
        let last = l.cues.len() - 1;
        let cue = l.cues.remove(last);
        l.cues.insert(pos + 1, cue);
    }
    id
}

fn media_kind_of(c: &CueDto) -> Option<MediaKind> {
    (c.kind == "media")
        .then(|| showcontrol::media_cue(&c.payload).ok().map(|m| m.kind))
        .flatten()
}

/// The audio cue linked to video cue `video`: the audio cue right under it
/// when the video starts the next cue together with itself (continue, no wait).
pub fn linked_audio(l: &CueListDto, video: i64) -> Option<i64> {
    let i = l.cues.iter().position(|c| c.id == video)?;
    let v = &l.cues[i];
    if media_kind_of(v) != Some(MediaKind::Video) || v.cont != "continue" || v.post_wait_ms != 0 {
        return None;
    }
    let a = l.cues.get(i + 1)?;
    (media_kind_of(a) == Some(MediaKind::Audio)).then_some(a.id)
}

/// Link audio cue `audio` to video cue `video` (or unlink with `None`): the
/// audio cue moves right under the video and one GO starts both together.
pub fn link_audio(l: &mut CueListDto, video: i64, audio: Option<i64>) -> Result<(), String> {
    let vi = l
        .cues
        .iter()
        .position(|c| c.id == video)
        .ok_or("cue vid\u{e9}o introuvable")?;
    if media_kind_of(&l.cues[vi]) != Some(MediaKind::Video) {
        return Err("seule une cue vid\u{e9}o peut recevoir une piste audio".into());
    }
    if linked_audio(l, video).is_some() || audio.is_none() {
        l.cues[vi].cont = "none".into();
    }
    let Some(audio) = audio else { return Ok(()) };
    let ai = l
        .cues
        .iter()
        .position(|c| c.id == audio)
        .ok_or("cue audio introuvable")?;
    if media_kind_of(&l.cues[ai]) != Some(MediaKind::Audio) {
        return Err("la cue li\u{e9}e doit \u{ea}tre une cue audio".into());
    }
    let a = l.cues.remove(ai);
    let vi = l.cues.iter().position(|c| c.id == video).unwrap_or(0);
    l.cues.insert(vi + 1, a);
    l.cues[vi].cont = "continue".into();
    l.cues[vi].post_wait_ms = 0;
    Ok(())
}

/// Which cue the arrow keys reach from `sel` (the first one when nothing is selected).
pub fn step_selection(l: &CueListDto, sel: Option<i64>, delta: isize) -> Option<i64> {
    if l.cues.is_empty() {
        return None;
    }
    let at = sel.and_then(|s| l.cues.iter().position(|c| c.id == s));
    let to = match at {
        Some(i) => (i as isize + delta).clamp(0, l.cues.len() as isize - 1) as usize,
        None => 0,
    };
    Some(l.cues[to].id)
}

/// A time typed in a wait field: empty is none, otherwise 30, 12:30 or 1:02:03.
pub fn parse_wait(text: &str) -> Result<i64, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(0);
    }
    cablepath_timing::parse_duration(t)
        .ok_or_else(|| "dur\u{e9}e illisible (30, 12:30 ou 1:02:03)".to_string())
}

/// The triggers of a cue, as saved.
pub fn triggers_of(c: &CueDto) -> Vec<Trigger> {
    trigger::parse_list(&c.triggers).unwrap_or_default()
}

/// Add a trigger to a cue. The same trigger twice is kept once.
pub fn add_trigger(c: &mut CueDto, t: Trigger) -> Result<(), String> {
    let mut list = trigger::parse_list(&c.triggers)?;
    if !list.contains(&t) {
        list.push(t);
    }
    c.triggers = trigger::to_text(&list);
    Ok(())
}

pub fn remove_trigger(c: &mut CueDto, i: usize) -> Result<(), String> {
    let mut list = trigger::parse_list(&c.triggers)?;
    if i < list.len() {
        list.remove(i);
    }
    c.triggers = trigger::to_text(&list);
    Ok(())
}

/// A hotkey for a cue, from the chord's canonical text. Refuses what the
/// keyboard registry keeps for itself, and a key the registry already uses.
/// `taken` names the registry action that has this chord, if one does.
pub fn hotkey_trigger(text: &str, taken: Option<String>) -> Result<Trigger, String> {
    let chord = Chord::parse(text).ok_or_else(|| tr("Appuyez sur la touche voulue.").to_string())?;
    if let Some(why) = chord.refusal() {
        return Err(why);
    }
    if let Some(action) = taken {
        return Err(format!(
            "{} {} \u{ab}\u{a0}{action}\u{a0}\u{bb}.",
            chord.display(),
            tr("est d\u{e9}j\u{e0} un raccourci de")
        ));
    }
    Ok(Trigger::Hotkey { key: chord.to_text() })
}

/// The registry action that already has this key, by its label. Without the
/// workspace (no live key map) the default keys are checked.
fn key_owner(ws: Option<Workspace>, text: &str) -> Option<String> {
    let chord = Chord::parse(text)?;
    let action = match ws {
        Some(w) => w.keymap.with_untracked(|km| km.resolve(&chord)),
        None => crate::keymap::Keymap::default().resolve(&chord),
    };
    action.map(|a| a.label().to_string())
}

/// What a trigger row shows.
fn trigger_label(t: &Trigger) -> String {
    match t {
        Trigger::Hotkey { key } => format!(
            "{} {}",
            tr("Touche"),
            Chord::parse(key).map_or_else(|| key.clone(), |c| c.display())
        ),
        Trigger::Clock { at_ms } => format!("{} {}", tr("Horloge"), trigger::time_text(*at_ms)),
    }
}

/// Add a slice to an audio cue (after the last one, from the end of the last).
pub fn add_slice(c: &mut CueDto) -> Result<(), String> {
    let mut m = showcontrol::media_cue(&c.payload)?;
    if m.kind != MediaKind::Audio {
        return Err("les tranches ne concernent que l\u{2019}audio".into());
    }
    if let Some(last) = m.slices.last_mut()
        && last.loops == 0
    {
        last.loops = 1; // only the last slice may repeat forever
    }
    let start = m.slices.last().map_or(0, |s| s.end_ms);
    m.slices.push(Slice { start_ms: start, end_ms: 0, loops: 1 });
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

pub fn remove_slice(c: &mut CueDto, i: usize) -> Result<(), String> {
    let mut m = showcontrol::media_cue(&c.payload)?;
    if i < m.slices.len() {
        m.slices.remove(i);
    }
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

/// Set one field (`start`, `end` or `loops`) of slice `i` from form text.
pub fn set_slice(c: &mut CueDto, i: usize, field: &str, text: &str) -> Result<(), String> {
    let mut m = showcontrol::media_cue(&c.payload)?;
    let mut s = m.slices.get(i).cloned().ok_or("tranche introuvable")?;
    match field {
        "start" => s.start_ms = parse_wait(text)?,
        "end" => s.end_ms = parse_wait(text)?,
        _ => {
            s.loops = text
                .trim()
                .parse::<u32>()
                .map_err(|_| "r\u{e9}p\u{e9}titions : un entier (0 = sans fin)".to_string())?
        }
    }
    let mut trial = m.clone();
    trial.slices[i] = s.clone();
    if let Some(p) = trial.slices_problem() {
        return Err(p);
    }
    m.slices[i] = s;
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

fn wait_text(ms: i64) -> String {
    if ms == 0 {
        String::new()
    } else {
        cablepath_timing::format_length(ms)
    }
}

fn tab_label(t: Tab) -> &'static str {
    match t {
        Tab::Basics => tr("Base"),
        Tab::Media => tr("M\u{e9}dia"),
        Tab::Levels => tr("Niveaux et fondus"),
        Tab::Display => tr("Sortie"),
        Tab::AudioFx => tr("Effets audio"),
        Tab::VideoFx => tr("Effets vid\u{e9}o"),
        Tab::Details => tr("R\u{e9}glages"),
        Tab::Triggers => tr("D\u{e9}clencheurs"),
    }
}

fn tab_key(t: Tab) -> &'static str {
    match t {
        Tab::Basics => "basics",
        Tab::Media => "media",
        Tab::Levels => "levels",
        Tab::Display => "display",
        Tab::AudioFx => "audiofx",
        Tab::VideoFx => "videofx",
        Tab::Details => "details",
        Tab::Triggers => "triggers",
    }
}

/// What the Target column shows: a media cue's file name without its folder.
fn target_name(c: &CueDto) -> String {
    match (c.kind.as_str(), showcontrol::media_cue(&c.payload)) {
        ("media", Ok(m)) => m.file.rsplit(['/', '\\']).next().unwrap_or("").to_string(),
        ("lower_third" | "still", _) => crate::graphics_ui::target(c),
        ("slide", _) => crate::slides_ui::target(c),
        ("text" | "timer" | "fade" | "group", _) => crate::stage_ui::target(c),
        _ => target_text(c),
    }
}

fn media_label(k: MediaKind) -> &'static str {
    match k {
        MediaKind::Audio => tr("Audio"),
        MediaKind::Video => tr("Vid\u{e9}o"),
        MediaKind::Image => tr("Image"),
    }
}

fn type_label(c: &CueDto) -> &'static str {
    if is_section(c) {
        return tr("Section");
    }
    if c.kind == "media" {
        return showcontrol::media_cue(&c.payload)
            .map_or(tr("M\u{e9}dia"), |m| media_label(m.kind));
    }
    kind_label(&c.kind)
}

#[component]
pub fn MediaServerWorkspace(ctl: Option<ProjectCtl>) -> impl IntoView {
    let open = move || ctl.is_some_and(|c| c.open.get());
    let pane =
        RwSignal::new(
            remembered()
                .0
                .unwrap_or(if open() { Pane::Cues } else { Pane::Player }),
        );
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| remember(|s| s.0 = Some(pane.get())));
    let pick = move |p: Pane, label: &'static str, testid: &'static str| {
        view! {
            <button type="button" role="tab" data-testid=testid aria-selected=move || (pane.get() == p).to_string()
                on:click=move |_| pane.set(p)>{label}</button>
        }
    };
    view! {
        <div class="page flush qw" data-testid="section-mediaserver">
            <div class="tabs qw-panes" role="tablist" aria-label=tr("Serveur m\u{e9}dia")>
                {pick(Pane::Cues, tr("Cues"), "ms-pane-cues")}
                {pick(Pane::Player, tr("Lecteur"), "ms-pane-player")}
            </div>
            {move || match (pane.get(), ctl) {
                (Pane::Cues, Some(c)) if open() => view! { <CueWorkspace ctl=c /> }.into_any(),
                (Pane::Cues, _) => view! {
                    <crate::components::NeedProject text=tr("Ouvrez un projet pour g\u{e9}rer ses cues.") testid="ms-no-project" />
                }.into_any(),
                (Pane::Player, _) => player_slot().into_any(),
            }}
        </div>
    }
}

fn player_slot() -> impl IntoView {
    if cfg!(feature = "tauri") {
        view! { <stagebay-media-slot data-testid="media-player-slot" data-loading=tr("Chargement du serveur m\u{e9}dia...")></stagebay-media-slot> }.into_any()
    } else {
        view! {
            <section class="cw-pane cw-centre" data-testid="media-player-slot" aria-label=tr("Serveur m\u{e9}dia")>
                <div class="cw-canvas"><p class="muted">{tr("Le serveur m\u{e9}dia fonctionne dans l'application StageBay, pas dans la d\u{e9}mo du navigateur.")}</p></div>
            </section>
        }
        .into_any()
    }
}

/// Save a change to cue `id`; a refusal is shown and nothing is saved.
pub(crate) fn commit(
    ctl: ProjectCtl,
    id: i64,
    error: RwSignal<Option<String>>,
    change: impl FnOnce(&mut CueDto) -> Result<(), String>,
) {
    let mut l = ctl.cue_list.get_untracked();
    let Some(c) = l.cues.iter_mut().find(|c| c.id == id) else {
        return;
    };
    match change(c) {
        Ok(()) => {
            error.set(None);
            ctl.on_set_cue_list.run(l);
        }
        Err(e) => error.set(Some(e)),
    }
}

#[component]
fn CueWorkspace(ctl: ProjectCtl) -> impl IntoView {
    #[cfg(target_arch = "wasm32")]
    crate::live_ui::space_is_go(ctl);
    let list = ctl.cue_list;
    let run = ctl.runner;
    let selected: RwSignal<Option<i64>> = RwSignal::new(remembered().1);
    let tab = RwSignal::new(remembered().2);
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        let (s, t) = (selected.get(), tab.get());
        remember(|v| {
            v.1 = s;
            v.2 = t;
        });
    });
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let current = Memo::new(move |_| {
        let s = selected.get()?;
        list.with(|l| l.cues.iter().find(|c| c.id == s).cloned())
    });
    let add = move |kind: &'static str| {
        let mut l = list.get_untracked();
        let id = insert_cue(&mut l, kind, selected.get_untracked());
        selected.set(Some(id));
        tab.set(Tab::Basics);
        ctl.on_set_cue_list.run(l);
    };
    let add_button = move |kind: &'static str, label: &'static str| {
        view! {
            <button type="button" class="btn" data-testid=format!("ms-add-{kind}") disabled=move || ctl.busy.get()
                on:click=move |_| add(kind)>{icons::plus()}{label}</button>
        }
    };
    let remove = move |_| {
        let Some(id) = selected.get_untracked() else {
            return;
        };
        let mut l = list.get_untracked();
        let Some(i) = l.cues.iter().position(|c| c.id == id) else {
            return;
        };
        l.cues.remove(i);
        selected.set(
            l.cues
                .get(i.min(l.cues.len().saturating_sub(1)))
                .map(|c| c.id),
        );
        ctl.on_set_cue_list.run(l);
    };
    let shift = move |delta: isize| {
        let Some(id) = selected.get_untracked() else {
            return;
        };
        let mut l = list.get_untracked();
        let Some(i) = l.cues.iter().position(|c| c.id == id) else {
            return;
        };
        if move_cue(&mut l, i, delta) {
            ctl.on_set_cue_list.run(l);
        }
    };
    let keys = move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
        "ArrowDown" | "ArrowUp" => {
            ev.prevent_default();
            let d = if ev.key() == "ArrowDown" { 1 } else { -1 };
            let to = list.with_untracked(|l| step_selection(l, selected.get_untracked(), d));
            selected.set(to);
        }
        "Enter" => {
            if let Some(id) = selected.get_untracked() {
                run.stand_by(id);
            }
        }
        _ => {}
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
                let long = length(c);
                let cont = match c.cont.as_str() {
                    "continue" => "\u{2193}",
                    "follow" => "\u{21b3}",
                    "link" => "\u{21e3}",
                    _ => "",
                };
                view! {
                    <tr class="ro-row qw-row" class:ro-title=section data-testid="ms-cue-row" data-flag=c.color.clone() data-state=move || crate::live_ui::state_key(row.get().state)
                        aria-selected=move || (selected.get() == Some(id)).to_string()
                        style:--p=move || format!("{}%", f64::from(row.get().permille) / 10.0)
                        on:click=move |_| selected.set(Some(id))>
                        <td class="num mono qw-q">{(!section).then(|| c.number.clone())}</td>
                        <td>{crate::stage_ui::in_group(&l, id).then(|| view! { <span class="muted" data-testid="ms-in-group">{"\u{2937} "}</span> })}{c.name.clone()}
                            {(!probs.is_empty()).then(|| view! { <div class="bad-text small" data-testid="ms-cue-problem">{probs.join(" \u{b7} ")}</div> })}</td>
                        <td>{type_label(c)}</td>
                        <td class="mono" title=target_text(c)>{target_name(c)}</td>
                        <td class="mono num">{wait_text(c.pre_wait_ms)}</td>
                        <td class="mono num">{(long > 0).then(|| cablepath_timing::format_length(long))}</td>
                        <td class="mono num">{wait_text(c.post_wait_ms)}</td>
                        <td class="qw-cont" title=tr("Suite")>{cont}{(!c.armed && !section).then(|| view! { <span class="muted small">{format!(" {}", tr("d\u{e9}sarm\u{e9}e"))}</span> })}</td>
                        <td class="ro-state">{move || state_label(row.get().state)}</td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <crate::live_ui::Desk ctl=ctl />
        <div class="qw-bar" role="toolbar" aria-label=tr("Ajouter une cue")>
            {add_button("audio", tr("Audio"))}
            {add_button("video", tr("Vid\u{e9}o"))}
            {add_button("image", tr("Image"))}
            {add_button("memo", tr("Note"))}
            {add_button("wait", tr("Attente"))}
            {add_button("lower_third", tr("Bandeau"))}
            {add_button("still", tr("Image fixe"))}
            {add_button("text", tr("Texte"))}
            {add_button("timer", tr("Minuterie"))}
            {add_button("fade", tr("Fondu"))}
            {add_button("group", tr("Groupe"))}
            {add_button("goto", tr("Aller \u{e0}"))}
            {add_button("control:start", tr("D\u{e9}marrer"))}
            {add_button("control:stop", tr("Arr\u{ea}ter"))}
            {add_button("control:pause", tr("Pause"))}
            {add_button("control:resume", tr("Reprendre"))}
            {add_button(crate::cue_ui::SECTION, tr("Section"))}
            <span class="qw-gap"></span>
            <button type="button" class="btn" data-testid="ms-up" aria-label=tr("Monter") disabled=move || current.with(Option::is_none) on:click=move |_| shift(-1)>{icons::chevron_up()}</button>
            <button type="button" class="btn" data-testid="ms-down" aria-label=tr("Descendre") disabled=move || current.with(Option::is_none) on:click=move |_| shift(1)>{icons::chevron_down()}</button>
            <button type="button" class="btn" data-testid="ms-delete" aria-label=tr("Supprimer") disabled=move || current.with(Option::is_none) on:click=remove>{icons::close()}</button>
        </div>
        <div class="qw-list" tabindex="0" data-testid="ms-cue-list" aria-label=tr("Cues") on:keydown=keys>
            <table class="table cue-table qw-table">
                <thead><tr>
                    <th class="num">{tr("Q")}</th><th>{tr("Nom")}</th><th>{tr("Type")}</th><th>{tr("Cible")}</th>
                    <th class="num">{tr("Pr\u{e9}-attente")}</th><th class="num">{tr("Dur\u{e9}e")}</th><th class="num">{tr("Post-attente")}</th>
                    <th>{tr("Suite")}</th><th>{tr("\u{c9}tat")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
            {move || list.with(|l| l.cues.is_empty()).then(|| view! { <p class="muted qw-empty" data-testid="ms-empty">{tr("Aucune cue : ajoutez-en une avec la barre ci-dessus.")}</p> })}
        </div>
        <Inspector ctl=ctl current=current tab=tab error=error />
    }
}

/// The file of a video or image cue (a picture the player can measure), or `None`.
fn picture_file(c: &CueDto) -> Option<String> {
    let m = showcontrol::media_cue(&c.payload).ok()?;
    (m.kind != MediaKind::Audio && !m.file.is_empty()).then_some(m.file)
}

#[component]
fn Inspector(
    ctl: ProjectCtl,
    current: Memo<Option<CueDto>>,
    tab: RwSignal<Tab>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let list = ctl.cue_list;
    let ws = use_context::<Workspace>();
    // The player measures a picture when asked (`media_cue_ui::ask_size`): the pixel boxes of the crop wait for it.
    let info_tick = RwSignal::new(0u32);
    #[cfg(target_arch = "wasm32")]
    {
        let handle = leptos::prelude::window_event_listener_untyped("stagebay-media-info", move |_| {
            info_tick.update(|n| *n += 1);
        });
        let note = leptos::prelude::window_event_listener_untyped("stagebay-media-note", move |_| {
            let text = crate::media_cue_ui::media_note();
            error.set((!text.is_empty()).then_some(text));
        });
        on_cleanup(move || { handle.remove(); note.remove(); });
        Effect::new(move |_| {
            if let Some(file) = current.with(|c| c.as_ref().and_then(|c| picture_file(c))) {
                crate::media_cue_ui::ask_size(&file);
            }
        });
    }
    let tabs = move || current.get().map(|c| tabs_for(&c)).unwrap_or_default();
    // A tab the cue does not have falls back to Basics.
    let shown = move || {
        let t = tab.get();
        if tabs().contains(&t) { t } else { Tab::Basics }
    };
    let id = move || current.with(|c| c.as_ref().map(|c| c.id));
    let text_field = move |label: &'static str,
                           testid: &'static str,
                           get: fn(&CueDto) -> String,
                           set: fn(&mut CueDto, &str) -> Result<(), String>| {
        view! {
            <label>{label}<input class="field mono" type="text" data-testid=testid
                prop:value=move || current.with(|c| c.as_ref().map(get).unwrap_or_default())
                on:change=move |ev| {
                    let text = event_target_value(&ev);
                    if let Some(id) = id() { commit(ctl, id, error, |c| set(c, &text)); }
                } /></label>
        }
    };
    let media_field = move |f: Field, label: &'static str, testid: &'static str| {
        view! {
            <label>{label}<input class="field mono" type="text" data-testid=testid
                prop:value=move || current.with(|c| c.as_ref().and_then(|c| showcontrol::media_cue(&c.payload).ok()).map(|m| show(&m, f)).unwrap_or_default())
                on:change=move |ev| {
                    let text = event_target_value(&ev);
                    if let Some(id) = id() { commit(ctl, id, error, |c| apply(c, f, &text)); }
                } /></label>
        }
    };
    // Every property of one group the player has for this media, with a reset.
    let group_form = move |group: Group, cue: &CueDto| {
        let Some(kind) = showcontrol::media_cue(&cue.payload).ok().map(|m| m.kind) else {
            return ().into_any();
        };
        let fields = media_props::of_group(kind, group)
            .map(|p| {
                let key = p.key;
                let now = move || current.with(|c| c.as_ref().and_then(|c| props_ui::current(c, key)));
                let text = move || now().map(|v| props_ui::shown(&v)).unwrap_or_default();
                let on_change = move |input: String| {
                    if let Some(id) = id() {
                        commit(ctl, id, error, |c| props_ui::set(c, key, &input));
                    }
                };
                match p.kind {
                    Kind::Bool => view! {
                        <label class="qw-check"><input type="checkbox" data-testid=format!("mp-{key}") prop:checked=move || now() == Some(Value::Bool(true))
                            on:change=move |ev| on_change(event_target_checked(&ev).to_string()) />{props_ui::label(key)}</label>
                    }.into_any(),
                    Kind::Choice(opts) => view! {
                        <label>{props_ui::label(key)}
                            <select class="field" data-testid=format!("mp-{key}") on:change=move |ev| on_change(event_target_value(&ev))>
                                {opts.iter().map(|o| { let o: &'static str = o; view! { <option value=o selected=move || text() == o>{props_ui::choice_label(o)}</option> } }).collect_view()}
                            </select></label>
                    }.into_any(),
                    Kind::Num { .. } if key == "soundTrack" => {
                        // A film with several sound tracks: pick one. Unknown until the player has listed them.
                        let tracks = move || {
                            info_tick.get();
                            current.with(|c| c.as_ref().and_then(picture_file)).map(|f| crate::media_cue_ui::media_tracks(&f)).unwrap_or_default()
                        };
                        view! {
                            <label>{props_ui::label(key)}
                                <select class="field" data-testid=format!("mp-{key}") on:change=move |ev| on_change(event_target_value(&ev))>
                                    {move || {
                                        let mut list = tracks();
                                        let cur = text().parse::<usize>().unwrap_or(0);
                                        while list.len() <= cur.max(0) { list.push(format!("{}", list.len() + 1)); }
                                        list.into_iter().enumerate().map(|(i, t)| view! { <option value=i.to_string() selected=move || cur == i>{t}</option> }).collect_view()
                                    }}
                                </select></label>
                        }.into_any()
                    }
                    Kind::Num { min, max, step } if props_ui::is_crop(key) => {
                        // A crop edge is kept in percent; the pixel box beside it counts on the picture's own size.
                        let size = move || {
                            info_tick.get();
                            current.with(|c| c.as_ref().and_then(picture_file)).and_then(|f| crate::media_cue_ui::media_size(&f))
                        };
                        let px_text = move || match (size(), now().and_then(|v| v.as_f64())) {
                            (Some(sz), Some(p)) => props_ui::crop_px(key, p, sz).to_string(),
                            _ => String::new(),
                        };
                        view! {
                            <label title=format!("{min} \u{2013} {max}")>{props_ui::label(key)}<small class="muted qw-range">{format!(" {min}\u{2013}{max}")}</small>
                                <input class="field mono" type="number" min=min max=max step=step data-testid=format!("mp-{key}")
                                    prop:value=text on:change=move |ev| on_change(event_target_value(&ev)) /></label>
                            <label class="qw-px">{tr("en pixels de l\u{2019}image")}
                                <input class="field mono" type="text" data-testid=format!("mp-px-{key}")
                                    placeholder=move || if size().is_some() { "px".to_string() } else { tr("lecteur arr\u{ea}t\u{e9}").to_string() }
                                    prop:value=px_text
                                    on:change=move |ev| {
                                        let input = event_target_value(&ev);
                                        let sz = size();
                                        if let Some(id) = id() {
                                            commit(ctl, id, error, |c| props_ui::set_crop_px(c, key, &input, sz));
                                        }
                                    } /></label>
                        }.into_any()
                    }
                    Kind::Num { min, max, step } => view! {
                        <label title=format!("{min} \u{2013} {max}")>{props_ui::label(key)}<small class="muted qw-range">{format!(" {min}\u{2013}{max}")}</small>
                            <input class="field mono" type="number" min=min max=max step=step data-testid=format!("mp-{key}")
                                prop:value=text on:change=move |ev| on_change(event_target_value(&ev)) /></label>
                    }.into_any(),
                    Kind::Text => view! {
                        <label>{props_ui::label(key)}
                            <input class="field mono" type="text" data-testid=format!("mp-{key}")
                                prop:value=text on:change=move |ev| on_change(event_target_value(&ev)) /></label>
                    }.into_any(),
                }
            })
            .collect_view();
        view! {
            {fields}
            <button type="button" class="btn qw-reset" data-testid=format!("mp-reset-{group:?}") on:click=move |_| {
                if let Some(id) = id() { commit(ctl, id, error, |c| props_ui::reset_group(c, group)); }
            }>{tr("R\u{e9}initialiser ces r\u{e9}glages")}</button>
        }.into_any()
    };
    let body = move || {
        let Some(c) = current.get() else {
            return view! { <p class="muted" data-testid="ms-no-selection">{tr("S\u{e9}lectionnez une cue pour la r\u{e9}gler.")}</p> }.into_any();
        };
        let cont = c.cont.clone();
        match shown() {
            Tab::Basics => view! {
                <div class="side-form qw-form">
                    {text_field(tr("Num\u{e9}ro"), "ms-number", |c| c.number.clone(), |c, t| {
                        let t = t.trim();
                        if t.is_empty() { return Err("le num\u{e9}ro ne peut pas \u{ea}tre vide".into()); }
                        c.number = t.into();
                        Ok(())
                    })}
                    {text_field(tr("Nom"), "ms-name", |c| c.name.clone(), |c, t| { c.name = t.trim().into(); Ok(()) })}
                    {text_field(tr("Pr\u{e9}-attente"), "ms-prewait", |c| wait_text(c.pre_wait_ms), |c, t| { c.pre_wait_ms = parse_wait(t)?; Ok(()) })}
                    {matches!(c.kind.as_str(), "wait" | "memo" | "text" | "timer").then(|| text_field(tr("Dur\u{e9}e"), "ms-duration", |c| wait_text(c.duration_ms), |c, t| { c.duration_ms = parse_wait(t)?; Ok(()) }))}
                    {text_field(tr("Post-attente"), "ms-postwait", |c| wait_text(c.post_wait_ms), |c, t| { c.post_wait_ms = parse_wait(t)?; Ok(()) })}
                    <label>{tr("Suite")}
                        <select class="field" data-testid="ms-cont" on:change=move |ev| {
                            let v = event_target_value(&ev);
                            if let Some(id) = id() { commit(ctl, id, error, |c| { c.cont = v; Ok(()) }); }
                        }>
                            {[("none", tr("Aucun")), ("continue", tr("Encha\u{ee}ner")), ("follow", tr("Suivre")), ("link", tr("Li\u{e9}e"))]
                                .map(|(v, l)| view! { <option value=v selected=cont == v>{l}</option> })}
                        </select></label>
                    <label>{tr("Couleur")}
                        <select class="field" data-testid="ms-color" on:change=move |ev| {
                            let v = event_target_value(&ev);
                            if let Some(id) = id() { commit(ctl, id, error, |c| { c.color = v; Ok(()) }); }
                        }>
                            {[("", tr("Aucune")), ("red", tr("Rouge")), ("orange", tr("Orange")), ("yellow", tr("Jaune")), ("green", tr("Vert")), ("blue", tr("Bleu")), ("purple", tr("Violet"))]
                                .map(|(v, l)| view! { <option value=v selected=c.color == v>{l}</option> })}
                        </select></label>
                    <label class="qw-check"><input type="checkbox" data-testid="ms-armed" prop:checked=c.armed on:change=move |ev| {
                        let on = event_target_checked(&ev);
                        if let Some(id) = id() { commit(ctl, id, error, |c| { c.armed = on; Ok(()) }); }
                    } />{tr("Arm\u{e9}e")}</label>
                    <label class="wide">{tr("Notes")}
                        <textarea class="field" rows="3" data-testid="ms-notes"
                            prop:value=move || current.with(|c| c.as_ref().map(|c| c.notes.clone()).unwrap_or_default())
                            on:change=move |ev| {
                                let v = event_target_value(&ev);
                                if let Some(id) = id() { commit(ctl, id, error, |c| { c.notes = v; Ok(()) }); }
                            }></textarea></label>
                </div>
            }.into_any(),
            Tab::Media => {
                let (is_video, is_audio, linked, audios, linked_from) = list.with(|l| {
                    let is_video = media_kind_of(&c) == Some(MediaKind::Video);
                    let is_audio = media_kind_of(&c) == Some(MediaKind::Audio);
                    let linked = linked_audio(l, c.id);
                    let audios: Vec<(i64, String)> = l.cues.iter()
                        .filter(|o| media_kind_of(o) == Some(MediaKind::Audio))
                        .map(|o| (o.id, format!("{} {}", o.number, o.name))).collect();
                    let linked_from = (media_kind_of(&c) == Some(MediaKind::Audio)).then(|| {
                        l.cues.iter().find(|v| linked_audio(l, v.id) == Some(c.id)).map(|v| format!("{} {}", v.number, v.name))
                    }).flatten();
                    (is_video, is_audio, linked, audios, linked_from)
                });
                view! {
                <div class="side-form qw-form">
                    <label class="wide">{tr("Fichier")}<input class="field mono" type="text" data-testid="ms-file" placeholder=tr("Chemin du fichier")
                        prop:value=move || current.with(|c| c.as_ref().and_then(|c| showcontrol::media_cue(&c.payload).ok()).map(|m| m.file).unwrap_or_default())
                        on:change=move |ev| {
                            let text = event_target_value(&ev);
                            if let Some(id) = id() { commit(ctl, id, error, |c| apply(c, Field::File, &text)); }
                        } /></label>
                    {media_field(Field::Start, tr("D\u{e9}part"), "media-start")}
                    {media_field(Field::End, tr("Fin"), "media-end")}
                    {media_field(Field::Loops, tr("Boucles"), "media-loops")}
                    {group_form(Group::Time, &c)}
                    {is_video.then(|| view! {
                        <label class="wide">{tr("Piste audio li\u{e9}e (d\u{e9}marre avec la vid\u{e9}o)")}
                            <select class="field" data-testid="ms-link-audio" on:change=move |ev| {
                                let v = event_target_value(&ev).parse::<i64>().ok();
                                if let Some(id) = id() {
                                    let mut l = list.get_untracked();
                                    match link_audio(&mut l, id, v) {
                                        Ok(()) => { error.set(None); ctl.on_set_cue_list.run(l); }
                                        Err(e) => error.set(Some(e)),
                                    }
                                }
                            }>
                                <option value="" selected=linked.is_none()>{tr("Aucune")}</option>
                                {audios.into_iter().map(|(aid, label)| view! { <option value=aid.to_string() selected=linked == Some(aid)>{label}</option> }).collect_view()}
                            </select></label>
                    })}
                    {linked_from.map(|label| view! { <p class="muted wide" data-testid="ms-linked-from">{format!("{} {label}", tr("Li\u{e9}e \u{e0} la vid\u{e9}o :"))}</p> })}
                    {is_audio.then(|| view! {
                        <div class="wide qw-slices" data-testid="ms-slices">
                            <span class="muted">{tr("Tranches : parties du fichier jou\u{e9}es dans l\u{2019}ordre (fin vide = jusqu\u{2019}\u{e0} la fin, r\u{e9}p\u{e9}titions 0 = sans fin, derni\u{e8}re tranche seulement)")}</span>
                            {move || {
                                let slices = current.with(|c| c.as_ref().and_then(|c| showcontrol::media_cue(&c.payload).ok()).map(|m| m.slices).unwrap_or_default());
                                slices.into_iter().enumerate().map(|(i, s)| view! {
                                    <div class="qw-slice">
                                        <span class="mono muted">{i + 1}</span>
                                        <input class="field mono" type="text" placeholder=tr("D\u{e9}part") data-testid=format!("ms-slice-start-{i}") prop:value=wait_text(s.start_ms)
                                            on:change=move |ev| { let t = event_target_value(&ev); if let Some(id) = id() { commit(ctl, id, error, |c| set_slice(c, i, "start", &t)); } } />
                                        <input class="field mono" type="text" placeholder=tr("Fin") data-testid=format!("ms-slice-end-{i}") prop:value=wait_text(s.end_ms)
                                            on:change=move |ev| { let t = event_target_value(&ev); if let Some(id) = id() { commit(ctl, id, error, |c| set_slice(c, i, "end", &t)); } } />
                                        <input class="field mono" type="number" min="0" max="999" title=tr("Boucles") data-testid=format!("ms-slice-loops-{i}") prop:value=s.loops.to_string()
                                            on:change=move |ev| { let t = event_target_value(&ev); if let Some(id) = id() { commit(ctl, id, error, |c| set_slice(c, i, "loops", &t)); } } />
                                        <button type="button" class="btn" data-testid=format!("ms-slice-del-{i}") on:click=move |_| { if let Some(id) = id() { commit(ctl, id, error, |c| remove_slice(c, i)); } }>{"\u{d7}"}</button>
                                    </div>
                                }).collect_view()
                            }}
                            <button type="button" class="btn" data-testid="ms-slice-add" on:click=move |_| { if let Some(id) = id() { commit(ctl, id, error, add_slice); } }>{tr("+ Tranche")}</button>
                        </div>
                    })}
                </div>
            }.into_any() }

            Tab::Levels => {
                let audible = showcontrol::media_cue(&c.payload).is_ok_and(|m| m.kind != MediaKind::Image);
                view! {
                    <div class="side-form qw-form">
                        {audible.then(|| media_field(Field::Volume, tr("Volume (dB)"), "media-volume"))}
                        {media_field(Field::FadeIn, tr("Fondu d'entr\u{e9}e"), "media-fade-in")}
                        {media_field(Field::FadeOut, tr("Fondu de sortie"), "media-fade-out")}
                        {group_form(Group::Audio, &c)}
                    </div>
                }.into_any()
            }
            Tab::Display => view! {
                <div class="side-form qw-form">
                    <label>{tr("Sortie")}<crate::media_cue_ui::OutputPick testid="media-output"
                        value=Signal::derive(move || current.with(|c| c.as_ref().and_then(|c| showcontrol::media_cue(&c.payload).ok()).map(|m| m.output).unwrap_or_default()))
                        on_pick=Callback::new(move |t: String| { if let Some(id) = id() { commit(ctl, id, error, |c| apply(c, Field::Output, &t)); } }) /></label>
                    <label>{tr("Ajustement \u{e0} l'\u{e9}cran")}
                        <select class="field" data-testid="media-fit" on:change=move |ev| {
                            let v = event_target_value(&ev);
                            if let Some(id) = id() { commit(ctl, id, error, |c| apply(c, Field::Fit, &v)); }
                        }>
                            {move || {
                                let now = current.with(|c| c.as_ref().and_then(|c| showcontrol::media_cue(&c.payload).ok()).map(|m| m.fit.text()).unwrap_or("contain"));
                                [("contain", tr("Auto : image enti\u{e8}re, bandes noires")), ("cover", tr("Remplir : bords rogn\u{e9}s")), ("fill", tr("\u{c9}tirer")), ("none", tr("Taille native"))]
                                    .map(|(v, l)| view! { <option value=v selected=now == v>{l}</option> })
                                    .collect_view()
                            }}
                        </select></label>
                    {media_field(Field::Layer, tr("Calque"), "media-layer")}
                    {media_field(Field::Opacity, tr("Opacit\u{e9}"), "media-opacity")}
                    {group_form(Group::Display, &c)}
                </div>
            }.into_any(),
            Tab::AudioFx => view! { <div class="side-form qw-form">{group_form(Group::AudioFx, &c)}</div> }.into_any(),
            Tab::VideoFx => view! { <div class="side-form qw-form">{group_form(Group::VideoFx, &c)}</div> }.into_any(),
            Tab::Triggers => {
                let key_text = RwSignal::new(String::new());
                let clock_text = RwSignal::new(String::new());
                let rows = triggers_of(&c);
                view! {
                    <div class="side-form qw-form qw-triggers">
                        <p class="muted wide" data-testid="ms-trig-note">{tr("Un d\u{e9}clencheur d\u{e9}marre la cue tout seul, tant que ce projet est ouvert dans StageBay.")}</p>
                        <div class="qw-slices wide" data-testid="ms-trig-list">
                            {rows.into_iter().enumerate().map(|(i, t)| view! {
                                <div class="qw-trig">
                                    <span data-testid=format!("ms-trig-{i}")>{trigger_label(&t)}</span>
                                    <button type="button" class="btn" data-testid=format!("ms-trig-del-{i}") on:click=move |_| { if let Some(id) = id() { commit(ctl, id, error, |c| remove_trigger(c, i)); } }>{"\u{d7}"}</button>
                                </div>
                            }).collect_view()}
                        </div>
                        <label class="wide">{tr("Touche")}
                            <span class="qw-trig">
                                <input class="field mono" type="text" readonly placeholder=tr("Appuyez sur une touche") data-testid="ms-trig-key"
                                    prop:value=move || key_text.get()
                                    on:keydown=move |ev| {
                                        #[cfg(target_arch = "wasm32")]
                                        {
                                            let k = ev.key();
                                            if (k == "Tab" || k == "Escape") && !ev.ctrl_key() { return; }
                                            if let Some(c) = Chord::from_key_event(&k, &ev.code(), ev.ctrl_key() || ev.meta_key(), ev.alt_key(), ev.shift_key()) {
                                                ev.prevent_default();
                                                ev.stop_propagation();
                                                key_text.set(c.to_text());
                                            }
                                        }
                                        #[cfg(not(target_arch = "wasm32"))]
                                        let _ = ev;
                                    } />
                                <button type="button" class="btn" data-testid="ms-trig-key-add" on:click=move |_| {
                                    let text = key_text.get_untracked();
                                    let taken = key_owner(ws, &text);
                                    match hotkey_trigger(&text, taken) {
                                        Ok(t) => { if let Some(id) = id() { commit(ctl, id, error, |c| add_trigger(c, t)); } key_text.set(String::new()); }
                                        Err(e) => error.set(Some(e)),
                                    }
                                }>{tr("+ Touche")}</button>
                            </span>
                        </label>
                        <label class="wide">{tr("Horloge")}
                            <span class="qw-trig">
                                <input class="field mono" type="text" placeholder="20:30" data-testid="ms-trig-clock"
                                    prop:value=move || clock_text.get()
                                    on:input=move |ev| clock_text.set(event_target_value(&ev)) />
                                <button type="button" class="btn" data-testid="ms-trig-clock-add" on:click=move |_| {
                                    match trigger::parse_time(&clock_text.get_untracked()) {
                                        Ok(at_ms) => { if let Some(id) = id() { commit(ctl, id, error, |c| add_trigger(c, Trigger::Clock { at_ms })); } clock_text.set(String::new()); }
                                        Err(e) => error.set(Some(e)),
                                    }
                                }>{tr("+ Heure")}</button>
                            </span>
                        </label>
                    </div>
                }.into_any()
            }
            Tab::Details => view! {
                <div class="side-form qw-form">
                    {(c.kind == "light").then(|| text_field(tr("Canaux"), "ms-channels", |c| c.channels.clone(), |c, t| { c.channels = t.trim().into(); Ok(()) }))}
                    {(c.kind == "light").then(|| text_field(tr("Fondu"), "ms-fade", |c| wait_text(c.fade_ms), |c, t| { c.fade_ms = parse_wait(t)?; Ok(()) }))}
                    {(c.kind == "osc").then(|| text_field(tr("Adresse OSC"), "ms-osc", |c| c.osc_address.clone(), |c, t| { c.osc_address = t.trim().into(); Ok(()) }))}
                    {(c.kind == "goto").then(|| text_field(tr("Cue cible"), "ms-goto", |c| showcontrol::goto_target(&c.payload).unwrap_or_default(), |c, t| {
                        if t.trim().is_empty() { return Err("indiquez le num\u{e9}ro de la cue cible".into()); }
                        c.payload = showcontrol::goto_payload(t.trim());
                        Ok(())
                    }))}
                    {(c.kind == "control").then(|| text_field(tr("Cue cible"), "ms-control-target", |c| showcontrol::control_cue(&c.payload).map(|k| k.target).unwrap_or_default(), |c, t| {
                        let mut k = showcontrol::control_cue(&c.payload)?;
                        k.target = t.trim().into();
                        if let Some(p) = k.problem() { return Err(p); }
                        c.payload = showcontrol::control_payload(&k);
                        Ok(())
                    }))}
                    {(c.kind == "control" && showcontrol::control_cue(&c.payload).is_ok_and(|k| k.op == ControlOp::Stop)).then(|| text_field(tr("Fondu de sortie"), "ms-control-fade", |c| showcontrol::control_cue(&c.payload).map(|k| wait_text(k.fade_ms)).unwrap_or_default(), |c, t| {
                        let mut k = showcontrol::control_cue(&c.payload)?;
                        k.fade_ms = parse_wait(t)?;
                        c.payload = showcontrol::control_payload(&k);
                        Ok(())
                    }))}
                    {matches!(c.kind.as_str(), "lower_third" | "still").then(|| view! { <crate::graphics_ui::GraphicFields ctl=ctl current=current error=error /> })}
                    {(c.kind == "slide").then(|| view! { <crate::slides_ui::SlideFields ctl=ctl current=current error=error /> })}
                    {matches!(c.kind.as_str(), "text" | "timer" | "fade" | "group").then(|| view! { <StageFields ctl=ctl current=current error=error /> })}
                    {(c.kind == "countdown").then(|| view! { <p class="muted">{format!("{} {}", tr("Cible :"), target_text(&c))}</p> })}
                </div>
            }.into_any(),
        }
    };
    view! {
        <section class="qw-inspector" data-testid="ms-inspector" aria-label=tr("Inspecteur")>
            <div class="tabs" role="tablist">
                {move || tabs().into_iter().map(|t| view! {
                    <button type="button" role="tab" data-testid=format!("ms-tab-{}", tab_key(t)) aria-selected=move || (shown() == t).to_string()
                        on:click=move |_| tab.set(t)>{tab_label(t)}</button>
                }).collect_view()}
                {move || current.get().map(|c| view! { <span class="muted qw-title" data-testid="ms-title">{format!("{} {}", c.number, c.name)}</span> })}
            </div>
            {body}
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="ms-error">{e}</p> })}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> CueListDto {
        let mut l = CueListDto::default();
        insert_cue(&mut l, "memo", None);
        insert_cue(&mut l, "audio", None);
        insert_cue(&mut l, "video", None);
        l
    }

    #[test]
    fn a_new_cue_goes_under_the_selected_one() {
        let mut l = list();
        let second = l.cues[1].id;
        let id = insert_cue(&mut l, "wait", Some(second));
        assert_eq!(l.cues[2].id, id);
        assert_eq!(l.cues.len(), 4);
        // Without a selection it goes last.
        let last = insert_cue(&mut l, "image", None);
        assert_eq!(l.cues.last().unwrap().id, last);
    }

    #[test]
    fn media_cues_start_empty_with_a_visible_problem_and_a_kind_name() {
        let l = list();
        let audio = &l.cues[1];
        assert_eq!(audio.kind, "media");
        assert_eq!(audio.name, "Audio");
        let m = showcontrol::media_cue(&audio.payload).unwrap();
        assert_eq!(m.kind, MediaKind::Audio);
        assert!(m.problem().is_some());
    }

    #[test]
    fn the_file_can_be_set_on_an_empty_media_cue() {
        let mut l = list();
        let c = &mut l.cues[2];
        apply(c, Field::File, " intro.mp4 ").unwrap();
        assert_eq!(
            showcontrol::media_cue(&c.payload).unwrap().file,
            "intro.mp4"
        );
    }

    #[test]
    fn arrow_keys_stay_inside_the_list() {
        let l = list();
        let ids: Vec<i64> = l.cues.iter().map(|c| c.id).collect();
        assert_eq!(step_selection(&l, None, 1), Some(ids[0]));
        assert_eq!(step_selection(&l, Some(ids[0]), -1), Some(ids[0]));
        assert_eq!(step_selection(&l, Some(ids[0]), 1), Some(ids[1]));
        assert_eq!(step_selection(&l, Some(ids[2]), 1), Some(ids[2]));
        assert_eq!(step_selection(&CueListDto::default(), None, 1), None);
    }

    #[test]
    fn the_target_column_shows_the_file_name_only() {
        let mut l = list();
        let c = &mut l.cues[1];
        apply(c, Field::File, "C:\\Show\\Walk-in music.wav").unwrap();
        assert_eq!(target_name(c), "Walk-in music.wav");
        apply(c, Field::File, "/media/a.wav").unwrap();
        assert_eq!(target_name(c), "a.wav");
    }

    #[test]
    fn an_audio_track_links_to_a_video_and_unlinks() {
        let mut l = list(); // memo, audio, video
        let (a, v) = (l.cues[1].id, l.cues[2].id);
        assert_eq!(linked_audio(&l, v), None);
        link_audio(&mut l, v, Some(a)).unwrap();
        // the audio now sits right under the video, which continues into it with no wait
        assert_eq!(l.cues[1].id, v);
        assert_eq!(l.cues[2].id, a);
        assert_eq!(
            (l.cues[1].cont.as_str(), l.cues[1].post_wait_ms),
            ("continue", 0)
        );
        assert_eq!(linked_audio(&l, v), Some(a));
        let eng = cablepath_app_dto::showcontrol::engine_cues(&l).unwrap();
        assert_eq!(eng[1].cont, cablepath_showctl::cues::Continue::AutoContinue);
        link_audio(&mut l, v, None).unwrap();
        assert_eq!(linked_audio(&l, v), None);
        assert_eq!(l.cues[1].cont, "none");
    }

    #[test]
    fn a_control_cue_is_added_with_its_verb_and_needs_a_target() {
        let mut l = list();
        let id = insert_cue(&mut l, "control:stop", None);
        let c = l.cues.iter().find(|c| c.id == id).unwrap();
        assert_eq!(c.kind, "control");
        let k = showcontrol::control_cue(&c.payload).unwrap();
        assert_eq!(k.op, ControlOp::Stop);
        assert!(k.problem().is_some());
        assert_eq!(tabs_for(c), vec![Tab::Basics, Tab::Details, Tab::Triggers]);
    }

    #[test]
    fn only_audio_links_to_video() {
        let mut l = list();
        let (memo, a, v) = (l.cues[0].id, l.cues[1].id, l.cues[2].id);
        assert!(link_audio(&mut l, v, Some(memo)).is_err());
        assert!(link_audio(&mut l, a, Some(v)).is_err());
        assert!(link_audio(&mut l, 999, None).is_err());
    }

    #[test]
    fn waits_are_empty_or_a_length() {
        assert_eq!(parse_wait(""), Ok(0));
        assert_eq!(parse_wait("0:05"), Ok(5_000));
        assert!(parse_wait("soon").is_err());
        assert_eq!(wait_text(0), "");
    }

    #[test]
    fn a_cue_added_after_a_linked_video_goes_below_the_audio() {
        let mut l = CueListDto::default();
        let v = insert_cue(&mut l, "video", None);
        let a = insert_cue(&mut l, "audio", Some(v));
        link_audio(&mut l, v, Some(a)).unwrap();
        let p = insert_cue(&mut l, "control:pause", Some(v));
        let order: Vec<i64> = l.cues.iter().map(|c| c.id).collect();
        assert_eq!(order, vec![v, a, p]);
        assert_eq!(linked_audio(&l, v), Some(a), "the link survives");
    }

    #[test]
    fn slices_are_added_edited_and_refused_when_wrong() {
        let mut l = CueListDto::default();
        let a = insert_cue(&mut l, "audio", None);
        let c = l.cues.iter_mut().find(|c| c.id == a).unwrap();
        add_slice(c).unwrap();
        set_slice(c, 0, "end", "0:02").unwrap();
        add_slice(c).unwrap();
        set_slice(c, 1, "loops", "0").unwrap();
        let m = showcontrol::media_cue(&c.payload).unwrap();
        assert_eq!((m.slices[1].start_ms, m.slices[0].end_ms, m.slices[1].loops), (2000, 2000, 0));
        let before = c.payload.clone();
        assert!(set_slice(c, 0, "loops", "0").is_err(), "only the last slice may be endless");
        assert!(set_slice(c, 1, "end", "0:01").is_err(), "the end must follow the start");
        assert!(set_slice(c, 0, "start", "abc").is_err());
        assert_eq!(c.payload, before);
        remove_slice(c, 0).unwrap();
        assert_eq!(showcontrol::media_cue(&c.payload).unwrap().slices.len(), 1);
        let v = insert_cue(&mut l, "video", None);
        assert!(add_slice(l.cues.iter_mut().find(|c| c.id == v).unwrap()).is_err());
    }

    #[test]
    fn each_kind_gets_its_own_tabs() {
        let l = list();
        assert_eq!(tabs_for(&l.cues[0]), vec![Tab::Basics, Tab::Triggers]);
        assert_eq!(
            tabs_for(&l.cues[1]),
            vec![Tab::Basics, Tab::Media, Tab::Levels, Tab::AudioFx, Tab::Triggers]
        );
        assert_eq!(
            tabs_for(&l.cues[2]),
            vec![
                Tab::Basics,
                Tab::Media,
                Tab::Levels,
                Tab::AudioFx,
                Tab::Display,
                Tab::VideoFx,
                Tab::Triggers
            ]
        );
    }

    #[test]
    fn triggers_are_added_once_removed_and_a_taken_key_is_refused() {
        let mut c = CueDto::default();
        let k = hotkey_trigger("F5", None).unwrap();
        add_trigger(&mut c, k.clone()).unwrap();
        add_trigger(&mut c, k).unwrap();
        add_trigger(&mut c, Trigger::Clock { at_ms: 73_800_000 }).unwrap();
        assert_eq!(triggers_of(&c).len(), 2);
        remove_trigger(&mut c, 0).unwrap();
        assert_eq!(triggers_of(&c), vec![Trigger::Clock { at_ms: 73_800_000 }]);
        remove_trigger(&mut c, 0).unwrap();
        assert_eq!(c.triggers, "");
        assert!(hotkey_trigger("F5", Some("Palette".into())).is_err());
        assert!(hotkey_trigger("Ctrl+C", None).is_err(), "reserved for text fields");
        assert!(hotkey_trigger("", None).is_err());
        assert!(key_owner(None, "Ctrl+K").is_some(), "the palette key is taken");
        assert!(key_owner(None, "F7").is_none());
    }
}
