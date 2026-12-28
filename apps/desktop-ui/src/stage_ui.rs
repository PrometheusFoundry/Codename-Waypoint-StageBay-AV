//! Text, timer, fade and group cues of the one cue list: what they send to the
//! media player and their inspector fields.

use crate::i18n::tr;
use crate::media_server_ui::{commit, parse_wait};
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, showcontrol};
use cablepath_showctl::stage::{FadeCue, Group, GroupMode, TextCue, TimerCue, TimerEnd, TimerMode};
use leptos::prelude::*;
use serde_json::{Value, json};

/// A blank payload for a new cue of `kind`; `None` for other kinds.
pub fn blank_payload(kind: &str) -> Option<String> {
    Some(match kind {
        "text" => showcontrol::text_payload(&TextCue::default()),
        "timer" => showcontrol::timer_payload(&TimerCue::default()),
        "fade" => showcontrol::fade_payload(&FadeCue::default()),
        "group" => showcontrol::group_payload(&Group::default()),
        _ => return None,
    })
}

/// The default name of a new cue of `kind`.
pub fn new_name(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "text" => tr("Texte"),
        "timer" => tr("Minuterie"),
        "fade" => tr("Fondu"),
        "group" => tr("Groupe"),
        _ => return None,
    })
}

/// The members of a group cue, in list order.
pub fn members<'a>(l: &'a CueListDto, group: &CueDto) -> Vec<&'a CueDto> {
    let ids = showcontrol::group_cue(&group.payload)
        .map(|g| g.children)
        .unwrap_or_default();
    l.cues
        .iter()
        .filter(|c| c.id != group.id && ids.iter().any(|i| i64::from(*i) == c.id))
        .collect()
}

/// Whether cue `id` sits inside a group.
pub fn in_group(l: &CueListDto, id: i64) -> bool {
    l.cues
        .iter()
        .any(|g| g.kind == "group" && members(l, g).iter().any(|c| c.id == id))
}

/// Set the group's cues from typed numbers ("2, 3, 5"). Refuses an unknown
/// number, the group itself, another group and a cue already in one.
pub fn set_members(l: &mut CueListDto, group_id: i64, numbers: &str) -> Result<(), String> {
    let mut ids = Vec::new();
    for n in numbers.split([',', ';', ' ']).map(str::trim).filter(|n| !n.is_empty()) {
        let c = l
            .cues
            .iter()
            .find(|c| c.number.trim().eq_ignore_ascii_case(n))
            .ok_or_else(|| format!("aucune cue num\u{e9}ro {n}"))?;
        if c.id == group_id || c.kind == "group" {
            return Err(format!("cue {n} : un groupe ne peut pas contenir un groupe"));
        }
        let taken = l
            .cues
            .iter()
            .any(|g| g.kind == "group" && g.id != group_id && members(l, g).iter().any(|m| m.id == c.id));
        if taken {
            return Err(format!("cue {n} : d\u{e9}j\u{e0} dans un autre groupe"));
        }
        let id = u32::try_from(c.id).map_err(|_| format!("cue {n} : identifiant illisible"))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    let g = l
        .cues
        .iter_mut()
        .find(|c| c.id == group_id)
        .ok_or("cue de groupe introuvable")?;
    let mut group = showcontrol::group_cue(&g.payload)?;
    group.children = ids;
    g.payload = showcontrol::group_payload(&group);
    Ok(())
}

fn member_numbers(l: &CueListDto, group: &CueDto) -> String {
    members(l, group)
        .iter()
        .map(|c| c.number.clone())
        .collect::<Vec<_>>()
        .join(", ")
}

/// What the list's Target column shows.
pub fn target(c: &CueDto) -> String {
    match c.kind.as_str() {
        "text" => showcontrol::text_cue(&c.payload)
            .map(|t| t.text.replace('\n', " "))
            .unwrap_or_default(),
        "timer" => showcontrol::timer_cue(&c.payload)
            .map(|t| match t.mode {
                TimerMode::Down => cablepath_timing::format_length(t.from_ms),
                TimerMode::Until => t.until,
                TimerMode::Up => tr("Chronom\u{e8}tre").to_string(),
            })
            .unwrap_or_default(),
        "fade" => showcontrol::fade_cue(&c.payload)
            .map(|f| f.target)
            .unwrap_or_default(),
        "group" => showcontrol::group_cue(&c.payload)
            .map(|g| format!("{} {}", g.children.len(), tr("cues")))
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The messages that start a text, timer or fade cue in the media player. A
/// fade sends one per cue it acts on: a video's linked audio and the members of
/// a group fade with it.
pub fn player_messages(l: &CueListDto, c: &CueDto) -> Vec<Value> {
    let run = |id: Value, cue: Value| json!({ "op": "run", "id": id, "cue": cue });
    match c.kind.as_str() {
        "text" => showcontrol::text_cue(&c.payload)
            .map(|t| vec![run(json!(c.id), t.player_cue(&c.name, c.duration_ms))])
            .unwrap_or_default(),
        "timer" => showcontrol::timer_cue(&c.payload)
            .map(|t| vec![run(json!(c.id), t.player_cue(&c.name))])
            .unwrap_or_default(),
        "fade" => {
            let Ok(f) = showcontrol::fade_cue(&c.payload) else {
                return Vec::new();
            };
            crate::cue_ui::played_by(l, &f.target)
                .into_iter()
                .map(|t| run(json!(format!("{}-{}", c.id, t.id)), f.player_cue(&c.name, t.id)))
                .collect()
        }
        _ => Vec::new(),
    }
}

fn level_text(v: Option<f64>) -> String {
    v.map(|v| v.to_string()).unwrap_or_default()
}

/// Empty is "leave it alone".
fn parse_level(t: &str) -> Result<Option<f64>, String> {
    let t = t.trim().replace(',', ".");
    if t.is_empty() {
        return Ok(None);
    }
    t.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .map(Some)
        .ok_or_else(|| "nombre attendu".into())
}

fn number(t: &str) -> Result<f64, String> {
    parse_level(t)?.ok_or_else(|| "nombre attendu".into())
}

fn layer(t: &str) -> Result<u32, String> {
    t.trim().parse().map_err(|_| "calque : nombre entier attendu".into())
}

/// One editable value of these cues.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    Text,
    Size,
    Colour,
    Output,
    Layer,
    FadeIn,
    FadeOut,
    Mode,
    From,
    Until,
    AtEnd,
    EndText,
    FadeTarget,
    FadeTime,
    Volume,
    Opacity,
    StopWhenDone,
    GroupMode,
}

fn seconds_text(ms: i64) -> String {
    if ms == 0 { String::new() } else { cablepath_timing::format_length(ms) }
}

pub fn get(c: &CueDto, f: Field) -> String {
    use Field as F;
    match c.kind.as_str() {
        "text" => {
            let Ok(t) = showcontrol::text_cue(&c.payload) else { return String::new() };
            match f {
                F::Text => t.text,
                F::Size => t.size.to_string(),
                F::Colour => t.colour,
                F::Output => t.output,
                F::Layer => t.layer.to_string(),
                F::FadeIn => seconds_text(t.fade_in_ms),
                F::FadeOut => seconds_text(t.fade_out_ms),
                _ => String::new(),
            }
        }
        "timer" => {
            let Ok(t) = showcontrol::timer_cue(&c.payload) else { return String::new() };
            match f {
                F::Mode => match t.mode { TimerMode::Down => "down", TimerMode::Until => "until", TimerMode::Up => "up" }.into(),
                F::From => seconds_text(t.from_ms),
                F::Until => t.until,
                F::AtEnd => match t.at_end { TimerEnd::Hold => "hold", TimerEnd::Overtime => "overtime", TimerEnd::Message => "message", TimerEnd::Stop => "stop" }.into(),
                F::EndText => t.end_text,
                F::Text => t.text,
                F::Size => t.size.to_string(),
                F::Colour => t.colour,
                F::Output => t.output,
                F::Layer => t.layer.to_string(),
                _ => String::new(),
            }
        }
        "fade" => {
            let Ok(x) = showcontrol::fade_cue(&c.payload) else { return String::new() };
            match f {
                F::FadeTarget => x.target,
                F::FadeTime => seconds_text(x.duration_ms),
                F::Volume => level_text(x.volume_db),
                F::Opacity => level_text(x.opacity),
                F::StopWhenDone => x.stop_when_done.to_string(),
                _ => String::new(),
            }
        }
        "group" => match (f, showcontrol::group_cue(&c.payload)) {
            (F::GroupMode, Ok(g)) => match g.mode { GroupMode::Parallel => "parallel", GroupMode::Sequence => "sequence" }.into(),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

pub fn set(c: &mut CueDto, f: Field, text: &str) -> Result<(), String> {
    use Field as F;
    let other = || Err("r\u{e9}glage absent de cette cue".to_string());
    c.payload = match c.kind.as_str() {
        "text" => {
            let mut t = showcontrol::text_cue(&c.payload)?;
            match f {
                F::Text => t.text = text.to_string(),
                F::Size => t.size = number(text)?,
                F::Colour => t.colour = text.trim().into(),
                F::Output => t.output = text.trim().into(),
                F::Layer => t.layer = layer(text)?,
                F::FadeIn => t.fade_in_ms = parse_wait(text)?,
                F::FadeOut => t.fade_out_ms = parse_wait(text)?,
                _ => return other(),
            }
            showcontrol::text_payload(&t)
        }
        "timer" => {
            let mut t = showcontrol::timer_cue(&c.payload)?;
            match f {
                F::Mode => t.mode = match text { "until" => TimerMode::Until, "up" => TimerMode::Up, _ => TimerMode::Down },
                F::From => t.from_ms = parse_wait(text)?,
                F::Until => t.until = text.trim().into(),
                F::AtEnd => t.at_end = match text { "overtime" => TimerEnd::Overtime, "message" => TimerEnd::Message, "stop" => TimerEnd::Stop, _ => TimerEnd::Hold },
                F::EndText => t.end_text = text.to_string(),
                F::Text => t.text = text.to_string(),
                F::Size => t.size = number(text)?,
                F::Colour => t.colour = text.trim().into(),
                F::Output => t.output = text.trim().into(),
                F::Layer => t.layer = layer(text)?,
                _ => return other(),
            }
            showcontrol::timer_payload(&t)
        }
        "fade" => {
            let mut x: FadeCue = showcontrol::fade_cue(&c.payload)?;
            match f {
                F::FadeTarget => x.target = text.trim().into(),
                F::FadeTime => x.duration_ms = parse_wait(text)?,
                F::Volume => x.volume_db = parse_level(text)?,
                F::Opacity => x.opacity = parse_level(text)?,
                F::StopWhenDone => x.stop_when_done = text == "true",
                _ => return other(),
            }
            showcontrol::fade_payload(&x)
        }
        "group" => {
            let mut g = showcontrol::group_cue(&c.payload)?;
            match f {
                F::GroupMode => g.mode = if text == "sequence" { GroupMode::Sequence } else { GroupMode::Parallel },
                _ => return other(),
            }
            showcontrol::group_payload(&g)
        }
        _ => return other(),
    };
    Ok(())
}

/// Inspector fields of these cues (the Details tab of the cue workspace).
#[component]
pub fn StageFields(
    ctl: ProjectCtl,
    current: Memo<Option<CueDto>>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let id = move || current.with(|c| c.as_ref().map(|c| c.id));
    let value = move |f: Field| current.with(|c| c.as_ref().map(|c| get(c, f)).unwrap_or_default());
    let change = move |f: Field, text: String| {
        if let Some(id) = id() {
            commit(ctl, id, error, |c| set(c, f, &text));
        }
    };
    let field = move |label: &'static str, testid: &'static str, f: Field| {
        view! {
            <label>{label}<input class="field mono" type="text" data-testid=testid
                prop:value=move || value(f) on:change=move |ev| change(f, event_target_value(&ev)) /></label>
        }
    };
    let choice = move |label: &'static str, testid: &'static str, f: Field, options: Vec<(&'static str, &'static str)>| {
        view! {
            <label>{label}<select class="field" data-testid=testid on:change=move |ev| change(f, event_target_value(&ev))>
                {options.into_iter().map(|(v, l)| view! { <option value=v selected=move || value(f) == v>{l}</option> }).collect_view()}
            </select></label>
        }
    };
    let output = move || {
        view! {
            <label>{tr("Sortie")}<crate::media_cue_ui::OutputPick testid="stage-output"
                value=Signal::derive(move || value(Field::Output))
                on_pick=Callback::new(move |t: String| change(Field::Output, t)) /></label>
        }
    };
    let kind = current.with_untracked(|c| c.as_ref().map(|c| c.kind.clone()).unwrap_or_default());
    match kind.as_str() {
        "text" => view! {
            <label class="wide">{tr("Texte")}<textarea class="field" rows="3" data-testid="stage-text"
                prop:value=move || value(Field::Text) on:change=move |ev| change(Field::Text, event_target_value(&ev))></textarea></label>
            {field(tr("Taille (% de la hauteur)"), "stage-size", Field::Size)}
            {field(tr("Couleur (#rrggbb)"), "stage-colour", Field::Colour)}
            {output()}
            {field(tr("Calque"), "stage-layer", Field::Layer)}
            {field(tr("Fondu d'entr\u{e9}e"), "stage-fade-in", Field::FadeIn)}
            {field(tr("Fondu de sortie"), "stage-fade-out", Field::FadeOut)}
        }.into_any(),
        "timer" => view! {
            {choice(tr("Mode"), "stage-mode", Field::Mode, vec![("down", tr("Compte \u{e0} rebours")), ("until", tr("Jusqu\u{2019}\u{e0} une heure")), ("up", tr("Chronom\u{e8}tre"))])}
            {field(tr("Dur\u{e9}e"), "stage-from", Field::From)}
            {field(tr("Heure vis\u{e9}e"), "stage-until", Field::Until)}
            {choice(tr("\u{c0} z\u{e9}ro"), "stage-at-end", Field::AtEnd, vec![("hold", tr("Rester sur 0")), ("overtime", tr("Compter le d\u{e9}passement")), ("message", tr("Afficher un message")), ("stop", tr("Arr\u{ea}ter"))])}
            {field(tr("Message de fin"), "stage-end-text", Field::EndText)}
            {field(tr("Texte ({t} = le temps)"), "stage-text", Field::Text)}
            {field(tr("Taille (% de la hauteur)"), "stage-size", Field::Size)}
            {field(tr("Couleur (#rrggbb)"), "stage-colour", Field::Colour)}
            {output()}
            {field(tr("Calque"), "stage-layer", Field::Layer)}
        }.into_any(),
        "fade" => view! {
            {field(tr("Cue cible"), "stage-fade-target", Field::FadeTarget)}
            {field(tr("Dur\u{e9}e du fondu"), "stage-fade-time", Field::FadeTime)}
            {field(tr("Volume vis\u{e9} (dB, vide = inchang\u{e9})"), "stage-volume", Field::Volume)}
            {field(tr("Opacit\u{e9} vis\u{e9}e (0 \u{e0} 1, vide = inchang\u{e9})"), "stage-opacity", Field::Opacity)}
            <label class="qw-check"><input type="checkbox" data-testid="stage-stop" prop:checked=move || value(Field::StopWhenDone) == "true"
                on:change=move |ev| change(Field::StopWhenDone, event_target_checked(&ev).to_string()) />{tr("Arr\u{ea}ter la cible \u{e0} la fin")}</label>
        }.into_any(),
        "group" => view! {
            {choice(tr("D\u{e9}part"), "stage-group-mode", Field::GroupMode, vec![("parallel", tr("Tout en m\u{ea}me temps")), ("sequence", tr("L\u{2019}une apr\u{e8}s l\u{2019}autre"))])}
            <label class="wide">{tr("Num\u{e9}ros des cues du groupe")}<input class="field mono" type="text" data-testid="stage-members" placeholder="2, 3, 4"
                prop:value=move || ctl.cue_list.with(|l| current.with(|c| c.as_ref().map(|c| member_numbers(l, c)).unwrap_or_default()))
                on:change=move |ev| {
                    let Some(id) = id() else { return };
                    let mut l = ctl.cue_list.get_untracked();
                    match set_members(&mut l, id, &event_target_value(&ev)) {
                        Ok(()) => { error.set(None); ctl.on_set_cue_list.run(l); }
                        Err(e) => error.set(Some(e)),
                    }
                } /></label>
        }.into_any(),
        _ => ().into_any(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(kinds: &[&str]) -> CueListDto {
        let mut l = CueListDto::default();
        for k in kinds {
            crate::media_server_ui::insert_cue(&mut l, k, None);
        }
        l
    }

    #[test]
    fn new_cues_start_with_their_payload_and_name() {
        let l = list(&["text", "timer", "fade", "group"]);
        assert!(l.cues.iter().all(|c| !c.payload.is_empty() && !c.name.is_empty()));
    }

    #[test]
    fn group_members_are_typed_as_numbers() {
        let mut l = list(&["group", "memo", "memo", "group"]);
        let (g, other) = (l.cues[0].id, l.cues[3].id);
        let numbers = format!("{}, {}", l.cues[2].number, l.cues[1].number);
        set_members(&mut l, g, &numbers).unwrap();
        assert!(in_group(&l, l.cues[1].id) && in_group(&l, l.cues[2].id));
        assert_eq!(members(&l, &l.cues[0]).len(), 2);
        assert!(set_members(&mut l, g, "99").is_err());
        let nested = l.cues[3].number.clone();
        assert!(set_members(&mut l, g, &nested).is_err());
        let taken = l.cues[1].number.clone();
        assert!(set_members(&mut l, other, &taken).is_err());
    }

    #[test]
    fn a_fade_on_a_group_reaches_every_member() {
        let mut l = list(&["group", "text", "text", "fade"]);
        let (g, f) = (l.cues[0].id, l.cues[3].id);
        let numbers = format!("{},{}", l.cues[1].number, l.cues[2].number);
        set_members(&mut l, g, &numbers).unwrap();
        let group_number = l.cues[0].number.clone();
        set(&mut l.cues[3], Field::FadeTarget, &group_number).unwrap();
        let m = player_messages(&l, &l.cues[3].clone());
        assert_eq!(m.len(), 2);
        assert_eq!(m[0]["id"], format!("{f}-{}", l.cues[1].id));
        assert_eq!(m[0]["cue"]["props"]["target"], format!("sb-{}", l.cues[1].id));
    }

    #[test]
    fn fields_round_trip() {
        let mut l = list(&["text", "timer"]);
        set(&mut l.cues[0], Field::Text, "Bonjour").unwrap();
        assert_eq!(get(&l.cues[0], Field::Text), "Bonjour");
        assert_eq!(target(&l.cues[0]), "Bonjour");
        set(&mut l.cues[1], Field::Mode, "until").unwrap();
        set(&mut l.cues[1], Field::Until, " 20:30 ").unwrap();
        assert_eq!(target(&l.cues[1]), "20:30");
        assert!(set(&mut l.cues[0], Field::Volume, "1").is_err());
    }
}
