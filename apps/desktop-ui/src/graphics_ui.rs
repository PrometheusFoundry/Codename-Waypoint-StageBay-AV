//! Lower third and PNG still cues (ADR-0018 phase 3): the inspector fields of the
//! two kinds and the Stills panel of Live Operations. The rules are
//! `cablepath_showctl::graphics`; this file only reads and writes the cue's JSON
//! payload and says what is wrong. Nothing here fires a cue.

use crate::i18n::tr;
use crate::project_ui::ProjectCtl;
use cablepath_app_dto::{CueDto, CueListDto, showcontrol};
use cablepath_showctl::graphics::{Anchor, LowerThird, Still};
use leptos::prelude::*;

/// One editable setting of a graphic cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Line1,
    Line2,
    File,
    Anchor,
    Size,
    TextColour,
    PlateColour,
    PlateOpacity,
    Scale,
    Opacity,
    FadeIn,
    FadeOut,
    Output,
    Layer,
}

fn num(v: f64) -> String {
    let t = format!("{v:.2}");
    t.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn secs(ms: i64) -> String {
    num(ms as f64 / 1000.0)
}

fn parse_f(text: &str) -> Result<f64, String> {
    text.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "nombre illisible".to_string())
}

/// A fade typed in seconds (`0.3`), stored in ms.
fn parse_secs(text: &str) -> Result<i64, String> {
    let v = parse_f(text)?;
    if v < 0.0 {
        return Err("fondu n\u{e9}gatif".into());
    }
    Ok((v * 1000.0).round() as i64)
}

/// The text a field of cue `c` shows (empty when the payload cannot be read).
pub fn get(c: &CueDto, f: Field) -> String {
    if c.kind == "lower_third" {
        let Ok(l) = showcontrol::lower_third_cue(&c.payload) else {
            return String::new();
        };
        return match f {
            Field::Line1 => l.line1,
            Field::Line2 => l.line2,
            Field::Anchor => l.anchor.text().into(),
            Field::Size => num(l.size_pct),
            Field::TextColour => l.text_colour,
            Field::PlateColour => l.plate_colour,
            Field::PlateOpacity => num(l.plate_opacity),
            Field::FadeIn => secs(l.fade_in_ms),
            Field::FadeOut => secs(l.fade_out_ms),
            Field::Output => l.output,
            Field::Layer => l.layer.to_string(),
            _ => String::new(),
        };
    }
    let Ok(s) = showcontrol::still_cue(&c.payload) else {
        return String::new();
    };
    match f {
        Field::File => s.file,
        Field::Anchor => s.anchor.text().into(),
        Field::Scale => num(s.scale_pct),
        Field::Opacity => num(s.opacity),
        Field::FadeIn => secs(s.fade_in_ms),
        Field::FadeOut => secs(s.fade_out_ms),
        Field::Output => s.output,
        Field::Layer => s.layer.to_string(),
        _ => String::new(),
    }
}

/// Change one field of cue `c` from typed text. Nothing changes when the
/// result would be refused.
pub fn set(c: &mut CueDto, f: Field, text: &str) -> Result<(), String> {
    let t = text.trim();
    if c.kind == "lower_third" {
        let mut l = showcontrol::lower_third_cue(&c.payload)?;
        match f {
            Field::Line1 => l.line1 = t.into(),
            Field::Line2 => l.line2 = t.into(),
            Field::Anchor => l.anchor = Anchor::parse(t).ok_or("place inconnue")?,
            Field::Size => l.size_pct = parse_f(t)?,
            Field::TextColour => l.text_colour = t.into(),
            Field::PlateColour => l.plate_colour = t.into(),
            Field::PlateOpacity => l.plate_opacity = parse_f(t)?,
            Field::FadeIn => l.fade_in_ms = parse_secs(t)?,
            Field::FadeOut => l.fade_out_ms = parse_secs(t)?,
            Field::Output => l.output = t.into(),
            Field::Layer => l.layer = t.parse().map_err(|_| "num\u{e9}ro de couche illisible")?,
            _ => return Err("r\u{e9}glage inconnu pour un bandeau".into()),
        }
        // A new bandeau starts empty on purpose (like a new media cue): the
        // list shows what is missing, so a typed name line is never refused for it.
        if !matches!(f, Field::Line1 | Field::Line2)
            && let Some(p) = l.problem()
            && !p.contains("premi\u{e8}re ligne")
        {
            return Err(p);
        }
        if f == Field::Line1 && (c.name.is_empty() || c.name == tr("Bandeau")) {
            c.name = if l.line1.is_empty() {
                tr("Bandeau").to_string()
            } else {
                l.line1.clone()
            };
        }
        c.payload = showcontrol::lower_third_payload(&l);
        return Ok(());
    }
    let mut s = showcontrol::still_cue(&c.payload)?;
    match f {
        Field::File => s.file = t.into(),
        Field::Anchor => s.anchor = Anchor::parse(t).ok_or("place inconnue")?,
        Field::Scale => s.scale_pct = parse_f(t)?,
        Field::Opacity => s.opacity = parse_f(t)?,
        Field::FadeIn => s.fade_in_ms = parse_secs(t)?,
        Field::FadeOut => s.fade_out_ms = parse_secs(t)?,
        Field::Output => s.output = t.into(),
        Field::Layer => s.layer = t.parse().map_err(|_| "num\u{e9}ro de couche illisible")?,
        _ => return Err("r\u{e9}glage inconnu pour une image fixe".into()),
    }
    if f != Field::File
        && let Some(p) = s.problem()
        && !p.contains("fichier")
    {
        return Err(p);
    }
    c.payload = showcontrol::still_payload(&s);
    Ok(())
}

pub fn anchor_label(a: Anchor) -> &'static str {
    match a {
        Anchor::BottomLeft => tr("Bas gauche"),
        Anchor::BottomCenter => tr("Bas centre"),
        Anchor::BottomRight => tr("Bas droite"),
        Anchor::TopLeft => tr("Haut gauche"),
        Anchor::TopCenter => tr("Haut centre"),
        Anchor::TopRight => tr("Haut droite"),
        Anchor::Center => tr("Centre"),
    }
}

/// A blank cue of `kind` (`lower_third` or `still`) at the end of the list.
/// Like a new media cue it starts empty, and the list says what is missing.
pub fn blank_payload(kind: &str) -> String {
    if kind == "still" {
        showcontrol::still_payload(&Still::default())
    } else {
        showcontrol::lower_third_payload(&LowerThird::default())
    }
}

/// What the list's Target column shows.
pub fn target(c: &CueDto) -> String {
    match c.kind.as_str() {
        "lower_third" => showcontrol::lower_third_cue(&c.payload)
            .map(|l| {
                if l.line2.trim().is_empty() {
                    l.line1
                } else {
                    format!("{} / {}", l.line1, l.line2)
                }
            })
            .unwrap_or_default(),
        "still" => showcontrol::still_cue(&c.payload)
            .map(|s| s.file.rsplit(['/', '\\']).next().unwrap_or("").to_string())
            .unwrap_or_default(),
        _ => String::new(),
    }
}

/// The messages that start a graphic cue in the media player (`cue-link.js`).
pub fn player_message(c: &CueDto, id: u32) -> Option<serde_json::Value> {
    let cue = match c.kind.as_str() {
        "lower_third" => showcontrol::lower_third_cue(&c.payload)
            .ok()?
            .player_cue(&c.name, c.duration_ms),
        "still" => showcontrol::still_cue(&c.payload)
            .ok()?
            .player_cue(&c.name, c.duration_ms),
        _ => return None,
    };
    Some(serde_json::json!({ "op": "run", "id": id, "cue": cue }))
}

/// The graphic cues of the list, in order: what the Stills panel lists.
pub fn graphic_cues(l: &CueListDto) -> Vec<CueDto> {
    l.cues
        .iter()
        .filter(|c| matches!(c.kind.as_str(), "lower_third" | "still"))
        .cloned()
        .collect()
}

/// Inspector fields of a graphic cue (the Details tab of the cue workspace).
#[component]
pub fn GraphicFields(
    ctl: ProjectCtl,
    current: Memo<Option<CueDto>>,
    error: RwSignal<Option<String>>,
) -> impl IntoView {
    let id = move || current.with(|c| c.as_ref().map(|c| c.id));
    let kind = move || current.with(|c| c.as_ref().map(|c| c.kind.clone()).unwrap_or_default());
    let field = move |label: &'static str, testid: &'static str, f: Field| {
        view! {
            <label>{label}<input class="field mono" type="text" data-testid=testid
                prop:value=move || current.with(|c| c.as_ref().map(|c| get(c, f)).unwrap_or_default())
                on:change=move |ev| {
                    let text = event_target_value(&ev);
                    if let Some(id) = id() {
                        crate::media_server_ui::commit(ctl, id, error, |c| set(c, f, &text));
                    }
                } /></label>
        }
    };
    let anchor = move || {
        view! {
            <label>{tr("Place")}
                <select class="field" data-testid="gfx-anchor" on:change=move |ev| {
                    let v = event_target_value(&ev);
                    if let Some(id) = id() {
                        crate::media_server_ui::commit(ctl, id, error, |c| set(c, Field::Anchor, &v));
                    }
                }>
                    {move || {
                        let now = current.with(|c| c.as_ref().map(|c| get(c, Field::Anchor)).unwrap_or_default());
                        Anchor::ALL.map(|a| view! { <option value=a.text() selected=now == a.text()>{anchor_label(a)}</option> }).collect_view()
                    }}
                </select></label>
        }
    };
    view! {
        <div class="side-form qw-form" data-testid="gfx-fields">
            {move || (kind() == "lower_third").then(|| view! {
                {field(tr("Ligne 1 (nom)"), "gfx-line1", Field::Line1)}
                {field(tr("Ligne 2 (titre)"), "gfx-line2", Field::Line2)}
                {anchor()}
                {field(tr("Taille du texte (% de la hauteur)"), "gfx-size", Field::Size)}
                {field(tr("Couleur du texte"), "gfx-text-colour", Field::TextColour)}
                {field(tr("Couleur du fond"), "gfx-plate-colour", Field::PlateColour)}
                {field(tr("Opacit\u{e9} du fond (0 \u{e0} 1)"), "gfx-plate-opacity", Field::PlateOpacity)}
            })}
            {move || (kind() == "still").then(|| view! {
                {field(tr("Fichier PNG"), "gfx-file", Field::File)}
                {anchor()}
                {field(tr("Taille (%)"), "gfx-scale", Field::Scale)}
                {field(tr("Opacit\u{e9} (0 \u{e0} 1)"), "gfx-opacity", Field::Opacity)}
            })}
            {field(tr("Fondu d\u{2019}entr\u{e9}e (s)"), "gfx-fade-in", Field::FadeIn)}
            {field(tr("Fondu de sortie (s)"), "gfx-fade-out", Field::FadeOut)}
            {field(tr("Sortie"), "gfx-output", Field::Output)}
            {field(tr("Calque"), "gfx-layer", Field::Layer)}
            <p class="muted">{tr("La dur\u{e9}e de la cue est le temps d\u{2019}affichage ; 0 laisse le graphique jusqu\u{2019}\u{e0} une cue Arr\u{ea}ter.")}</p>
        </div>
    }
}

/// The Stills section of Live Operations: every lower third and PNG still of the
/// cue list with what is wrong, and two forms to add one. Adding writes cues
/// into the one cue list; nothing here plays anything.
#[component]
pub fn StillsPanel(ctl: ProjectCtl) -> impl IntoView {
    let list = ctl.cue_list;
    let file = RwSignal::new(String::new());
    let line1 = RwSignal::new(String::new());
    let line2 = RwSignal::new(String::new());
    let error: RwSignal<Option<String>> = RwSignal::new(None);
    let add = move |kind: &'static str, setup: Box<dyn Fn(&mut CueDto) -> Result<(), String>>| {
        let mut l = list.get_untracked();
        let id = crate::media_server_ui::insert_cue(&mut l, kind, None);
        let Some(c) = l.cues.iter_mut().find(|c| c.id == id) else {
            return;
        };
        match setup(c) {
            Ok(()) => {
                error.set(None);
                ctl.on_set_cue_list.run(l);
            }
            Err(e) => error.set(Some(e)),
        }
    };
    let add_still = move |_| {
        let f = file.get_untracked();
        add(
            "still",
            Box::new(move |c| {
                let st = Still::new(&f);
                if let Some(p) = st.problem() {
                    return Err(p);
                }
                c.name = st.file.rsplit(['/', '\\']).next().unwrap_or("").to_string();
                c.payload = showcontrol::still_payload(&st);
                Ok(())
            }),
        );
        if error.get_untracked().is_none() {
            file.set(String::new());
        }
    };
    let add_lt = move |_| {
        let (a, b) = (line1.get_untracked(), line2.get_untracked());
        add(
            "lower_third",
            Box::new(move |c| {
                let l = LowerThird::new(&a, &b);
                if let Some(p) = l.problem() {
                    return Err(p);
                }
                c.name = l.line1.clone();
                c.duration_ms = 5000;
                c.payload = showcontrol::lower_third_payload(&l);
                Ok(())
            }),
        );
        if error.get_untracked().is_none() {
            line1.set(String::new());
            line2.set(String::new());
        }
    };
    let rows = move || {
        let l = list.get();
        let problems = ctl.cue_problems.get();
        graphic_cues(&l)
            .into_iter()
            .map(|c| {
                let probs: Vec<String> = problems
                    .iter()
                    .filter(|p| p.cue_id == Some(c.id))
                    .map(|p| p.text.clone())
                    .collect();
                let ok = probs.is_empty();
                let hold = if c.duration_ms > 0 {
                    cablepath_timing::format_length(c.duration_ms)
                } else {
                    tr("jusqu\u{2019}\u{e0} Arr\u{ea}ter").to_string()
                };
                view! {
                    <tr data-testid="gfx-row" data-kind=c.kind.clone()>
                        <td class="num mono">{c.number.clone()}</td>
                        <td>{if c.kind == "still" { tr("Image fixe") } else { tr("Bandeau") }}</td>
                        <td>{c.name.clone()}</td>
                        <td class="mono">{target(&c)}</td>
                        <td class="mono">{hold}</td>
                        <td class=if ok { "" } else { "bad-text" } data-testid="gfx-status">
                            {if ok { tr("Pr\u{ea}t").to_string() } else { probs.join(" \u{b7} ") }}
                        </td>
                    </tr>
                }
            })
            .collect_view()
    };
    view! {
        <section class="lo-stills" data-testid="liveops-stills" aria-label=tr("Images fixes et bandeaux")>
            <div class="pane-head"><h2>{tr("Images fixes et bandeaux")}</h2></div>
            <p class="muted">{tr("Ces graphiques sont des cues de la liste unique : ils passent par le lecteur m\u{e9}dia, sur un calque au-dessus de la vid\u{e9}o, avec la transparence du PNG.")}</p>
            <div class="side-form">
                <label>{tr("Fichier PNG")}<input class="field mono" type="text" data-testid="gfx-add-file"
                    prop:value=move || file.get() on:input=move |ev| file.set(event_target_value(&ev)) /></label>
                <button type="button" class="btn" data-testid="gfx-add-still" on:click=add_still>{tr("Ajouter l\u{2019}image fixe")}</button>
                <label>{tr("Ligne 1 (nom)")}<input class="field" type="text" data-testid="gfx-add-line1"
                    prop:value=move || line1.get() on:input=move |ev| line1.set(event_target_value(&ev)) /></label>
                <label>{tr("Ligne 2 (titre)")}<input class="field" type="text" data-testid="gfx-add-line2"
                    prop:value=move || line2.get() on:input=move |ev| line2.set(event_target_value(&ev)) /></label>
                <button type="button" class="btn" data-testid="gfx-add-lt" on:click=add_lt>{tr("Ajouter le bandeau")}</button>
            </div>
            {move || error.get().map(|e| view! { <p role="alert" class="blockers" data-testid="gfx-error">{e}</p> })}
            {move || list.with(|l| graphic_cues(l).is_empty()).then(|| view! { <p class="muted" data-testid="gfx-empty">{tr("Aucune image fixe ni bandeau dans ce spectacle.")}</p> })}
            <table class="table" data-testid="gfx-table">
                <thead><tr>
                    <th class="num">{tr("Q")}</th><th>{tr("Type")}</th><th>{tr("Nom")}</th><th>{tr("Cible")}</th>
                    <th>{tr("Dur\u{e9}e")}</th><th>{tr("\u{c9}tat")}</th>
                </tr></thead>
                <tbody>{rows}</tbody>
            </table>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lt() -> CueDto {
        CueDto {
            id: 1,
            kind: "lower_third".into(),
            payload: blank_payload("lower_third"),
            name: tr("Bandeau").to_string(),
            ..CueDto::default()
        }
    }

    #[test]
    fn typing_the_name_line_fills_the_cue_name_and_the_target() {
        let mut c = lt();
        set(&mut c, Field::Line1, " Ana Roy ").unwrap();
        set(&mut c, Field::Line2, "Directrice").unwrap();
        assert_eq!(c.name, "Ana Roy");
        assert_eq!(target(&c), "Ana Roy / Directrice");
        // A name the operator chose is kept.
        c.name = "Intro LT".into();
        set(&mut c, Field::Line1, "Bo Li").unwrap();
        assert_eq!(c.name, "Intro LT");
    }

    #[test]
    fn a_bad_value_is_refused_and_leaves_the_cue_alone() {
        let mut c = lt();
        set(&mut c, Field::Line1, "Ana Roy").unwrap();
        let before = c.payload.clone();
        assert!(set(&mut c, Field::PlateColour, "rouge").is_err());
        assert!(set(&mut c, Field::PlateOpacity, "2").is_err());
        assert!(set(&mut c, Field::FadeIn, "-1").is_err());
        assert!(set(&mut c, Field::Anchor, "nowhere").is_err());
        assert!(set(&mut c, Field::Layer, "x").is_err());
        assert_eq!(c.payload, before);
        set(&mut c, Field::FadeIn, "0,5").unwrap();
        assert_eq!(get(&c, Field::FadeIn), "0.5");
    }

    #[test]
    fn a_still_takes_a_png_path_and_keeps_its_place() {
        let mut c = CueDto {
            id: 2,
            kind: "still".into(),
            payload: blank_payload("still"),
            ..CueDto::default()
        };
        set(&mut c, Field::File, "C:\\gfx\\logo.png").unwrap();
        set(&mut c, Field::Anchor, "top_right").unwrap();
        set(&mut c, Field::Scale, "50").unwrap();
        assert_eq!(target(&c), "logo.png");
        let m = player_message(&c, 2).unwrap();
        assert_eq!(m["op"], "run");
        assert_eq!(m["cue"]["type"], "image");
        assert_eq!(m["cue"]["props"]["alpha"], "keep");
        assert_eq!(m["cue"]["props"]["scaleX"], 0.5);
        assert!(set(&mut c, Field::Scale, "0").is_err());
    }

    #[test]
    fn the_player_gets_the_hold_of_the_cue() {
        let mut c = lt();
        set(&mut c, Field::Line1, "Ana Roy").unwrap();
        c.duration_ms = 4000;
        let m = player_message(&c, 1).unwrap();
        assert_eq!(m["cue"]["type"], "text");
        assert_eq!(m["cue"]["props"]["duration"], 4.0);
        assert!(
            player_message(
                &CueDto {
                    kind: "memo".into(),
                    ..CueDto::default()
                },
                3
            )
            .is_none()
        );
    }

    #[test]
    fn only_graphics_are_listed() {
        let l = CueListDto {
            cues: vec![
                lt(),
                CueDto {
                    id: 5,
                    kind: "memo".into(),
                    ..CueDto::default()
                },
            ],
            ..CueListDto::default()
        };
        assert_eq!(graphic_cues(&l).len(), 1);
    }
}
