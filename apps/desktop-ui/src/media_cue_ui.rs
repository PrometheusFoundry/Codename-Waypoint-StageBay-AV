//! Settings of the media cues in the Cues page (one block per audio, video or
//! image cue): volume, start, end, loops, fades, output, layer and opacity.
//! The values live in the cue's payload; they are saved when a field is left.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, showcontrol};
use cablepath_showctl::media::{MediaCue, MediaKind};
use leptos::prelude::*;

/// The settings a field can change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    File,
    Volume,
    Start,
    End,
    Loops,
    FadeIn,
    FadeOut,
    Output,
    Layer,
    Opacity,
    Fit,
}

/// Write `text` into `field` of the media cue. Returns the French reason it was
/// refused; the cue is then unchanged.
pub fn apply(c: &mut CueDto, field: Field, text: &str) -> Result<(), String> {
    let mut m = showcontrol::media_cue(&c.payload)?;
    let t = text.trim();
    let ms = |s: &str| {
        cablepath_timing::parse_duration(s)
            .ok_or_else(|| "dur\u{e9}e illisible (30, 12:30 ou 1:02:03)".to_string())
    };
    match field {
        Field::File => m.file = t.into(),
        Field::Fit => {
            m.fit = cablepath_showctl::media::Fit::parse(t)
                .ok_or_else(|| "ajustement inconnu".to_string())?
        }
        Field::Volume => {
            m.volume_db = t
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| "volume illisible (en dB)".to_string())?;
        }
        Field::Start => m.start_ms = if t.is_empty() { 0 } else { ms(t)? },
        Field::End => m.end_ms = if t.is_empty() { 0 } else { ms(t)? },
        Field::FadeIn => m.fade_in_ms = if t.is_empty() { 0 } else { ms(t)? },
        Field::FadeOut => m.fade_out_ms = if t.is_empty() { 0 } else { ms(t)? },
        Field::Loops => {
            m.loops = t
                .parse::<u32>()
                .map_err(|_| "boucles : un nombre (0 = sans fin)".to_string())?
        }
        Field::Output => {
            if t.is_empty() {
                return Err("sortie vide".into());
            }
            m.output = t.into();
        }
        Field::Layer => {
            m.layer = t
                .parse::<u32>()
                .map_err(|_| "calque : un nombre".to_string())?
        }
        Field::Opacity => {
            m.opacity = t
                .replace(',', ".")
                .parse::<f64>()
                .map_err(|_| "opacit\u{e9} illisible (0 \u{e0} 1)".to_string())?;
        }
    }
    if let Some(why) = m.problem() {
        return Err(why);
    }
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

/// The value of `field` as the form shows it.
pub fn show(m: &MediaCue, field: Field) -> String {
    let t = |ms: i64| {
        if ms == 0 {
            String::new()
        } else {
            cablepath_timing::format_length(ms)
        }
    };
    match field {
        Field::File => m.file.clone(),
        Field::Fit => m.fit.text().to_string(),
        Field::Volume => format!("{}", m.volume_db),
        Field::Start => t(m.start_ms),
        Field::End => t(m.end_ms),
        Field::FadeIn => t(m.fade_in_ms),
        Field::FadeOut => t(m.fade_out_ms),
        Field::Loops => m.loops.to_string(),
        Field::Output => m.output.clone(),
        Field::Layer => m.layer.to_string(),
        Field::Opacity => format!("{}", m.opacity),
    }
}

/// The video outputs the player reports (id, name); empty while it is not running.
#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
pub fn output_choices() -> Vec<(String, String)> {
    let Ok(v) = js_sys::Reflect::get(
        &js_sys::global(),
        &wasm_bindgen::JsValue::from_str("stagebayOutputs"),
    ) else {
        return Vec::new();
    };
    let Some(list) = wasm_bindgen::JsCast::dyn_ref::<js_sys::Array>(&v) else {
        return Vec::new();
    };
    let get = |o: &wasm_bindgen::JsValue, k: &str| {
        js_sys::Reflect::get(o, &wasm_bindgen::JsValue::from_str(k))
            .ok()
            .and_then(|v| v.as_string())
    };
    list.iter()
        .filter_map(|o| {
            let id = get(&o, "id")?;
            let name = get(&o, "name").unwrap_or_else(|| id.clone());
            Some((id, name))
        })
        .collect()
}

#[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
pub fn output_choices() -> Vec<(String, String)> {
    Vec::new()
}

/// The size in pixels of a picture file as it shows (the player measured it, see `cue-link.js`), or `None`
/// while that is not known: the player is not running, or the file is not measured yet.
#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
pub fn media_size(file: &str) -> Option<(f64, f64)> {
    let info = js_sys::Reflect::get(&js_sys::global(), &wasm_bindgen::JsValue::from_str("stagebayMediaInfo")).ok()?;
    let one = js_sys::Reflect::get(&info, &wasm_bindgen::JsValue::from_str(file)).ok()?;
    let n = |k: &str| js_sys::Reflect::get(&one, &wasm_bindgen::JsValue::from_str(k)).ok()?.as_f64();
    let (w, h) = (n("width")?, n("height")?);
    (w > 0.0 && h > 0.0).then_some((w, h))
}

#[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
pub fn media_size(_file: &str) -> Option<(f64, f64)> {
    None
}

/// The sound tracks of a film as the player listed them ("1: eng (2 ch)"), empty while unknown.
#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
pub fn media_tracks(file: &str) -> Vec<String> {
    let get = |o: &wasm_bindgen::JsValue, k: &str| js_sys::Reflect::get(o, &wasm_bindgen::JsValue::from_str(k)).ok();
    let list = get(&js_sys::global(), "stagebayMediaInfo")
        .and_then(|i| get(&i, file))
        .and_then(|o| get(&o, "tracks"))
        .map(|v| js_sys::Array::from(&v));
    list.map(|a| a.iter().filter_map(|t| t.as_string()).collect()).unwrap_or_default()
}

#[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
pub fn media_tracks(_file: &str) -> Vec<String> {
    Vec::new()
}

/// The last line the player said about a cue it started (empty when it has nothing to say).
#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
pub fn media_note() -> String {
    js_sys::Reflect::get(&js_sys::global(), &wasm_bindgen::JsValue::from_str("stagebayMediaNote"))
        .ok()
        .and_then(|v| v.as_string())
        .unwrap_or_default()
}

#[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
pub fn media_note() -> String {
    String::new()
}

/// Ask the player to measure `file`; the answer arrives later (`stagebay-media-info` on the window).
#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
pub fn ask_size(file: &str) {
    let _ = crate::api::media_send(&serde_json::json!({ "op": "probe", "file": file }));
}

#[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
pub fn ask_size(_file: &str) {}

/// A picture cue whose output the player does not have: it would play to nothing.
/// Quiet while the player has not told its outputs (`choices` empty) and for sound.
pub fn output_missing(choices: &[(String, String)], m: &MediaCue) -> bool {
    m.kind != MediaKind::Audio
        && !choices.is_empty()
        && !choices.iter().any(|(id, _)| *id == m.output)
}

/// The options of the output list: the player's outputs, plus the cue's own output when
/// the player does not have it (an old project, an output removed): it is never dropped.
pub fn output_options(choices: &[(String, String)], current: &str) -> Vec<(String, String)> {
    let mut v = choices.to_vec();
    if !current.is_empty() && !v.iter().any(|(id, _)| id == current) {
        v.push((
            current.to_string(),
            format!("{current} ({})", tr("introuvable dans le lecteur")),
        ));
    }
    v
}

/// The output of one media: a list of the player's video outputs when the player
/// has told which it has, the typed id otherwise (same stored value in both cases).
#[component]
pub fn OutputPick(
    value: Signal<String>,
    on_pick: Callback<String>,
    testid: &'static str,
) -> impl IntoView {
    let choices = RwSignal::new(output_choices());
    view! {
        {move || {
            let list = choices.get();
            if list.is_empty() {
                view! {
                    <input class="field mono" type="text" data-testid=testid
                        prop:value=move || value.get()
                        on:change=move |ev| on_pick.run(event_target_value(&ev))
                        on:focus=move |_| choices.set(output_choices()) />
                }.into_any()
            } else {
                view! {
                    <select class="field" data-testid=testid
                        on:mousedown=move |_| choices.set(output_choices())
                        on:change=move |ev| on_pick.run(event_target_value(&ev))>
                        {move || {
                            let now = value.get();
                            output_options(&choices.get(), &now)
                                .into_iter()
                                .map(|(id, name)| {
                                    let sel = id == now;
                                    view! { <option value=id selected=sel>{name}</option> }
                                })
                                .collect_view()
                        }}
                    </select>
                }.into_any()
            }
        }}
    }
}

#[component]
pub fn MediaSettings(ctl: ProjectCtl) -> impl IntoView {
    let list = ctl.cue_list;
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let ids = move || {
        list.with(|l| {
            l.cues
                .iter()
                .filter(|c| c.kind == "media")
                .map(|c| c.id)
                .collect::<Vec<_>>()
        })
    };
    let block = move |id: i64| {
        let cue = move || list.with(|l| l.cues.iter().find(|c| c.id == id).cloned());
        let media = move || cue().and_then(|c| showcontrol::media_cue(&c.payload).ok());
        let title = move || {
            cue()
                .map(|c| format!("{} {}", c.number, c.name))
                .unwrap_or_default()
        };
        let kind = move || media().map(|m| m.kind).unwrap_or(MediaKind::Audio);
        let field = move |f: Field, label: &'static str, testid: &'static str| {
            view! {
                <label>{label}<input class="field mono" type="text" data-testid=testid
                    prop:value=move || media().map(|m| show(&m, f)).unwrap_or_default()
                    on:change=move |ev| {
                        let text = event_target_value(&ev);
                        let mut l = list.get_untracked();
                        let Some(c) = l.cues.iter_mut().find(|c| c.id == id) else { return };
                        match apply(c, f, &text) {
                            Ok(()) => { error.set(None); ctl.on_set_cue_list.run(l); }
                            Err(e) => error.set(Some(e)),
                        }
                    } /></label>
            }
        };
        view! {
            <div class="side-form" data-testid="media-settings-row">
                <strong class="wide">{title}</strong>
                {field(Field::Start, tr("D\u{e9}part"), "media-start")}
                {field(Field::End, tr("Fin"), "media-end")}
                {field(Field::Loops, tr("Boucles"), "media-loops")}
                {field(Field::FadeIn, tr("Fondu d'entr\u{e9}e"), "media-fade-in")}
                {field(Field::FadeOut, tr("Fondu de sortie"), "media-fade-out")}
                {move || (kind() != MediaKind::Image).then(|| field(Field::Volume, tr("Volume (dB)"), "media-volume"))}
                {move || (kind() != MediaKind::Audio).then(|| view! {
                    <label>{tr("Sortie")}<OutputPick testid="media-output"
                        value=Signal::derive(move || media().map(|m| m.output).unwrap_or_default())
                        on_pick=Callback::new(move |t: String| {
                            let mut l = list.get_untracked();
                            let Some(c) = l.cues.iter_mut().find(|c| c.id == id) else { return };
                            match apply(c, Field::Output, &t) {
                                Ok(()) => { error.set(None); ctl.on_set_cue_list.run(l); }
                                Err(e) => error.set(Some(e)),
                            }
                        }) /></label>
                    {field(Field::Layer, tr("Calque"), "media-layer")}
                    {field(Field::Opacity, tr("Opacit\u{e9}"), "media-opacity")}
                })}
            </div>
        }
    };
    view! {
        <section data-testid="media-settings">
            <h3>{tr("R\u{e9}glages des m\u{e9}dias")}</h3>
            <For each=ids key=|id| *id let:id>{block(id)}</For>
            {move || (ids().is_empty()).then(|| view! { <p class="muted small">{tr("Aucune cue m\u{e9}dia.")}</p> })}
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="media-error">{e}</p> })}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cue() -> CueDto {
        let m = MediaCue::new(MediaKind::Video, "a.mp4");
        CueDto {
            id: 1,
            kind: "media".into(),
            payload: showcontrol::media_payload(&m),
            ..CueDto::default()
        }
    }

    #[test]
    fn an_output_the_player_lacks_stays_in_the_list() {
        let have = vec![("main".to_string(), "Main Output".to_string())];
        assert_eq!(output_options(&have, "main"), have);
        let o = output_options(&have, "wall");
        assert_eq!(o.len(), 2);
        assert_eq!(o[1].0, "wall");
        assert!(o[0].0 == "main");
    }

    #[test]
    fn a_value_is_stored_and_shown_again() {
        let mut c = cue();
        apply(&mut c, Field::Volume, "-6,5").unwrap();
        apply(&mut c, Field::Start, "0:10").unwrap();
        apply(&mut c, Field::Loops, "0").unwrap();
        let m = showcontrol::media_cue(&c.payload).unwrap();
        assert_eq!((m.volume_db, m.start_ms, m.loops), (-6.5, 10_000, 0));
        assert_eq!(show(&m, Field::Volume), "-6.5");
    }

    #[test]
    fn the_fit_is_chosen_from_the_players_four_and_sent_to_it() {
        let mut c = cue();
        assert_eq!(show(&showcontrol::media_cue(&c.payload).unwrap(), Field::Fit), "contain");
        apply(&mut c, Field::Fit, "cover").unwrap();
        let m = showcontrol::media_cue(&c.payload).unwrap();
        assert_eq!(m.player_cue("x")["props"]["fit"], "cover");
        assert!(apply(&mut c, Field::Fit, "stretchy").is_err());
        // an audio cue has no picture to fit
        let a = MediaCue::new(MediaKind::Audio, "a.wav").player_cue("a");
        assert!(a["props"].get("fit").is_none());
    }

    #[test]
    fn a_refused_value_leaves_the_cue_alone() {
        let mut c = cue();
        let before = c.payload.clone();
        assert!(apply(&mut c, Field::Opacity, "2").is_err());
        assert!(apply(&mut c, Field::Volume, "loud").is_err());
        assert!(apply(&mut c, Field::Output, " ").is_err());
        apply(&mut c, Field::End, "0:05").unwrap();
        assert!(
            apply(&mut c, Field::Start, "0:09").is_err(),
            "end before start"
        );
        assert_ne!(c.payload, before);
        assert_eq!(showcontrol::media_cue(&c.payload).unwrap().start_ms, 0);
    }

    #[test]
    fn a_picture_to_an_output_the_player_lacks_is_flagged_but_sound_and_unknown_are_not() {
        let outs = vec![("main".to_string(), "Main".to_string())];
        let mut v = MediaCue::new(MediaKind::Video, "v.mp4");
        assert!(!output_missing(&outs, &v), "main exists");
        v.output = "wall".into();
        assert!(output_missing(&outs, &v));
        assert!(!output_missing(&[], &v), "the player has not told its outputs yet");
        let mut a = MediaCue::new(MediaKind::Audio, "a.wav");
        a.output = "wall".into();
        assert!(!output_missing(&outs, &a), "sound has no picture output");
    }
}
