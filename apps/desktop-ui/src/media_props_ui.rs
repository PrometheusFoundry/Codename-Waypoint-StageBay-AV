//! Labels of the extra media properties (`showctl::media_props`) and how the inspector edits them.

use crate::i18n::{fr, tr};
use cablepath_app_dto::CueDto;
use cablepath_app_dto::showcontrol;
use cablepath_showctl::media_props::{self, Kind};
use serde_json::Value;

/// (key, French label) of every property.
const LABELS: &[(&str, &str)] = &[
    ("endAction", fr!("Fin de lecture")),
    ("rate", fr!("Vitesse")),
    ("soundTrack", fr!("Piste son du film")),
    ("holdPitch", fr!("Garder la hauteur")),
    ("xfadeNext", fr!("Fondu encha\u{ee}n\u{e9} vers la suivante")),
    ("xfadeTime", fr!("Dur\u{e9}e du fondu encha\u{ee}n\u{e9} (s)")),
    ("ftbNext", fr!("Fondu au noir vers la suivante")),
    ("ftbTime", fr!("Dur\u{e9}e du fondu au noir (s)")),
    ("pan", fr!("Panoramique")),
    ("mute", fr!("Muet")),
    ("solo", fr!("Solo")),
    ("trimDb", fr!("Gain d'entr\u{e9}e (dB)")),
    ("channelMode", fr!("Routage des canaux")),
    ("invertL", fr!("Inverser la phase G")),
    ("invertR", fr!("Inverser la phase D")),
    ("device", fr!("Carte son (vide = d\u{e9}faut)")),
    ("afxBypass", fr!("Contourner tous les effets")),
    ("denoiseOn", fr!("D\u{e9}bruitage")),
    ("denoise", fr!("D\u{e9}bruitage : quantit\u{e9} (%)")),
    ("hpfOn", fr!("Filtre passe-haut")),
    ("hpf", fr!("Passe-haut (Hz)")),
    ("lpfOn", fr!("Filtre passe-bas")),
    ("lpf", fr!("Passe-bas (Hz)")),
    ("eqOn", fr!("\u{c9}galiseur")),
    ("eqLowFreq", fr!("EQ grave : fr\u{e9}quence (Hz)")),
    ("eqLow", fr!("EQ grave (dB)")),
    ("eqMidFreq", fr!("EQ m\u{e9}dium : fr\u{e9}quence (Hz)")),
    ("eqMid", fr!("EQ m\u{e9}dium (dB)")),
    ("eqMidQ", fr!("EQ m\u{e9}dium : Q")),
    ("eqHighFreq", fr!("EQ aigu : fr\u{e9}quence (Hz)")),
    ("eqHigh", fr!("EQ aigu (dB)")),
    ("compOn", fr!("Compresseur")),
    ("compThreshold", fr!("Compresseur : seuil (dB)")),
    ("compRatio", fr!("Compresseur : ratio")),
    ("compAttack", fr!("Compresseur : attaque (s)")),
    ("compRelease", fr!("Compresseur : rel\u{e2}chement (s)")),
    ("compMakeup", fr!("Compresseur : gain de sortie (dB)")),
    ("deessOn", fr!("De-esser")),
    ("deessThresh", fr!("De-esser : seuil (dB)")),
    ("deessFreq", fr!("De-esser : fr\u{e9}quence (Hz)")),
    ("deessQ", fr!("De-esser : Q")),
    ("fxType", fr!("Effet suppl\u{e9}mentaire")),
    ("fxTime", fr!("Effet : d\u{e9}lai d\u{2019}\u{e9}cho (s)")),
    ("fxFeedback", fr!("Effet : r\u{e9}injection (%)")),
    ("fxMix", fr!("Effet : mixage \u{e9}cho (%)")),
    ("fxFreq", fr!("Effet : fr\u{e9}quence du filtre coupe-bande (Hz)")),
    ("fxQ", fr!("Effet : Q du filtre coupe-bande")),
    ("posX", fr!("Position X (%)")),
    ("posY", fr!("Position Y (%)")),
    ("rotation", fr!("Rotation (\u{b0})")),
    ("rotationX", fr!("Rotation X : bascule (\u{b0})")),
    ("rotationY", fr!("Rotation Y : pivot (\u{b0})")),
    ("anchorX", fr!("Point d\u{2019}ancrage X (%)")),
    ("anchorY", fr!("Point d\u{2019}ancrage Y (%)")),
    ("scaleX", fr!("\u{c9}chelle")),
    ("lockScale", fr!("Garder les proportions")),
    ("scaleY", fr!("\u{c9}chelle Y")),
    ("blend", fr!("Mode de fusion")),
    ("scaling", fr!("Mise \u{e0} l\u{2019}\u{e9}chelle")),
    ("replaceLayer", fr!("Remplacer le calque")),
    ("cropL", fr!("Rognage gauche (%)")),
    ("cropR", fr!("Rognage droite (%)")),
    ("cropT", fr!("Rognage haut (%)")),
    ("cropB", fr!("Rognage bas (%)")),
    ("feather", fr!("Bord adouci (%)")),
    ("flipH", fr!("Miroir")),
    ("flipV", fr!("Retourner")),
    ("brightness", fr!("Luminosit\u{e9} (%)")),
    ("contrast", fr!("Contraste (%)")),
    ("saturate", fr!("Saturation (%)")),
    ("hue", fr!("Teinte (\u{b0})")),
    ("blur", fr!("Flou (px)")),
    ("grayscale", fr!("Niveaux de gris (%)")),
    ("sepia", fr!("S\u{e9}pia (%)")),
    ("invert", fr!("Inversion (%)")),
];

const CHOICES: &[(&str, &str)] = &[
    ("stop", fr!("Arr\u{ea}ter")),
    ("hold", fr!("Garder la derni\u{e8}re image")),
    ("off", fr!("Aucun")),
    ("echo", fr!("\u{c9}cho")),
    ("notch", fr!("Coupe-bande")),
    ("stereo", fr!("St\u{e9}r\u{e9}o")),
    ("swap", fr!("Inverser G/D")),
    ("mono", fr!("Mono")),
    ("left", fr!("G vers les deux")),
    ("right", fr!("D vers les deux")),
    ("smooth", fr!("Liss\u{e9}e")),
    ("sharp", fr!("Nette (pixels visibles)")),
    ("normal", fr!("Normal")),
    ("screen", fr!("\u{c9}cran")),
    ("plus-lighter", fr!("Addition")),
    ("multiply", fr!("Multiplier")),
    ("overlay", fr!("Incrustation")),
    ("lighten", fr!("\u{c9}claircir")),
    ("darken", fr!("Assombrir")),
    ("difference", fr!("Diff\u{e9}rence")),
];

pub fn label(key: &str) -> &'static str {
    LABELS.iter().find(|l| l.0 == key).map_or("", |l| tr(l.1))
}

pub fn choice_label(value: &'static str) -> &'static str {
    CHOICES.iter().find(|l| l.0 == value).map_or(value, |l| tr(l.1))
}


/// The value of `key` the cue holds, or the player's default.
pub fn current(c: &CueDto, key: &str) -> Option<Value> {
    let p = media_props::find(key)?;
    let m = showcontrol::media_cue(&c.payload).ok()?;
    Some(m.props.get(key).cloned().unwrap_or_else(|| p.default_value()))
}

/// Set `key` from what the form gave: text for numbers, choices and text,
/// `true`/`false` for a check box. A value equal to the default is removed,
/// so the cue only holds what differs. A refused value changes nothing.
pub fn set(c: &mut CueDto, key: &str, input: &str) -> Result<(), String> {
    let p = media_props::find(key).ok_or_else(|| format!("r\u{e9}glage inconnu \u{ab}\u{a0}{key}\u{a0}\u{bb}"))?;
    let mut m = showcontrol::media_cue(&c.payload)?;
    if !p.applies_to(m.kind) {
        return Err(format!("{key} : ne s\u{2019}applique pas \u{e0} ce m\u{e9}dia"));
    }
    let t = input.trim();
    let value = match p.kind {
        Kind::Num { .. } => Value::from(
            t.replace(',', ".")
                .parse::<f64>()
                .map_err(|_| format!("{key} : un nombre"))?,
        ),
        Kind::Bool => Value::from(t == "true"),
        Kind::Choice(_) | Kind::Text => Value::from(t),
    };
    p.check(&value)?;
    if value == p.default_value() {
        m.props.remove(key);
    } else {
        m.props.insert(key.to_string(), value);
    }
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

/// A crop edge: its percent is of the picture's width (left, right) or height (top, bottom).
pub fn is_crop(key: &str) -> bool {
    matches!(key, "cropL" | "cropR" | "cropT" | "cropB")
}

/// The length a crop edge is counted on, in pixels: the picture's width or height.
fn crop_len(key: &str, size: (f64, f64)) -> f64 {
    if matches!(key, "cropL" | "cropR") { size.0 } else { size.1 }
}

/// A crop edge in pixels, as the form shows it (whole pixels), from the stored percent.
pub fn crop_px(key: &str, percent: f64, size: (f64, f64)) -> f64 {
    (percent / 100.0 * crop_len(key, size)).round()
}

/// Set a crop edge from pixels (`120` or `120px`) of a picture of `size` (width, height). The cue keeps the
/// percent it always kept, so nothing else changes. Refused when the size is not known.
pub fn set_crop_px(c: &mut CueDto, key: &str, input: &str, size: Option<(f64, f64)>) -> Result<(), String> {
    if !is_crop(key) {
        return Err(format!("{key} : pas un bord de rognage"));
    }
    let (w, h) = size.filter(|s| s.0 > 0.0 && s.1 > 0.0).ok_or_else(|| {
        tr("Taille de l\u{2019}image inconnue : d\u{e9}marrez le lecteur.").to_string()
    })?;
    let t = input.trim().trim_end_matches("px").trim_end_matches("PX").trim();
    let px = t
        .replace(',', ".")
        .parse::<f64>()
        .map_err(|_| format!("{key} : un nombre de pixels"))?;
    if px < 0.0 {
        return Err(format!("{key} : pas n\u{e9}gatif"));
    }
    let percent = px / crop_len(key, (w, h)) * 100.0;
    set(c, key, &format!("{:.4}", (percent * 10000.0).round() / 10000.0))
}

/// Put every property of `group` back to the player's default.
pub fn reset_group(c: &mut CueDto, group: media_props::Group) -> Result<(), String> {
    let mut m = showcontrol::media_cue(&c.payload)?;
    m.props
        .retain(|k, _| media_props::find(k).is_none_or(|p| p.group != group));
    c.payload = showcontrol::media_payload(&m);
    Ok(())
}

/// The value as the form shows it.
pub fn shown(v: &Value) -> String {
    match v {
        Value::Number(n) => n.as_f64().map(|x| format!("{x}")).unwrap_or_default(),
        Value::String(s) => s.clone(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_showctl::media::{MediaCue, MediaKind};
    use cablepath_showctl::media_props::Group;

    fn cue(kind: MediaKind) -> CueDto {
        CueDto {
            id: 1,
            kind: "media".into(),
            payload: showcontrol::media_payload(&MediaCue::new(kind, "a")),
            ..CueDto::default()
        }
    }

    #[test]
    fn every_property_has_a_label_and_every_choice_one() {
        for p in media_props::PROPS {
            assert!(LABELS.iter().any(|l| l.0 == p.key), "no label for {}", p.key);
            if let Kind::Choice(opts) = p.kind {
                for o in opts {
                    assert!(CHOICES.iter().any(|c| c.0 == *o), "no label for choice {o}");
                }
            }
        }
    }

    #[test]
    fn a_value_is_kept_only_when_it_differs_and_reaches_the_player() {
        let mut c = cue(MediaKind::Video);
        set(&mut c, "rate", "1,5").unwrap();
        set(&mut c, "mute", "true").unwrap();
        set(&mut c, "blend", "screen").unwrap();
        let m = showcontrol::media_cue(&c.payload).unwrap();
        assert_eq!(m.props.len(), 3);
        let props = &m.player_cue("x")["props"];
        assert_eq!((props["rate"].as_f64(), props["mute"].as_bool(), props["blend"].as_str()), (Some(1.5), Some(true), Some("screen")));
        set(&mut c, "rate", "1").unwrap();
        assert!(!showcontrol::media_cue(&c.payload).unwrap().props.contains_key("rate"));
        assert_eq!(current(&c, "rate"), Some(Value::from(1.0)));
    }

    #[test]
    fn a_refused_value_leaves_the_cue_alone() {
        let mut c = cue(MediaKind::Audio);
        let before = c.payload.clone();
        assert!(set(&mut c, "rate", "9").is_err());
        assert!(set(&mut c, "rate", "fast").is_err());
        assert!(set(&mut c, "rotation", "10").is_err(), "audio has no picture");
        assert!(set(&mut c, "nope", "1").is_err());
        assert_eq!(c.payload, before);
    }

    #[test]
    fn a_group_can_be_reset() {
        let mut c = cue(MediaKind::Video);
        set(&mut c, "hue", "40").unwrap();
        set(&mut c, "rate", "2").unwrap();
        reset_group(&mut c, Group::VideoFx).unwrap();
        let m = showcontrol::media_cue(&c.payload).unwrap();
        assert!(!m.props.contains_key("hue") && m.props.contains_key("rate"));
    }
    #[test]
    fn a_crop_in_pixels_is_kept_as_the_percent_the_cue_always_kept() {
        let mut c = cue(MediaKind::Video);
        let size = Some((1920.0, 1080.0));
        set_crop_px(&mut c, "cropL", "192px", size).unwrap();
        assert_eq!(current(&c, "cropL"), Some(Value::from(10.0)));
        set_crop_px(&mut c, "cropT", "108", size).unwrap();
        assert_eq!(current(&c, "cropT"), Some(Value::from(10.0)), "top counts on the height");
        assert_eq!(crop_px("cropL", 10.0, (1920.0, 1080.0)), 192.0);
        assert_eq!(crop_px("cropB", 10.0, (1920.0, 1080.0)), 108.0);
        // Zero is the default: the property goes away.
        set_crop_px(&mut c, "cropL", "0", size).unwrap();
        assert!(showcontrol::media_cue(&c.payload).unwrap().props.get("cropL").is_none());
    }

    #[test]
    fn a_crop_in_pixels_is_refused_without_a_known_size_or_with_nonsense() {
        let mut c = cue(MediaKind::Video);
        let before = c.payload.clone();
        assert!(set_crop_px(&mut c, "cropL", "10", None).is_err(), "size unknown");
        assert!(set_crop_px(&mut c, "cropL", "10", Some((0.0, 0.0))).is_err(), "size 0 means unknown");
        assert!(set_crop_px(&mut c, "cropL", "wide", Some((1920.0, 1080.0))).is_err());
        assert!(set_crop_px(&mut c, "cropL", "-5", Some((1920.0, 1080.0))).is_err());
        assert!(set_crop_px(&mut c, "cropL", "1920", Some((1920.0, 1080.0))).is_err(), "100 % is more than the player allows");
        assert!(set_crop_px(&mut c, "posX", "10", Some((1920.0, 1080.0))).is_err(), "only crop edges");
        assert_eq!(c.payload, before);
    }
}
