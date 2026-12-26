//! Which library model a written product name is. A match needs the model's own words in
//! order, plus the brand unless those words are unmistakable.

use crate::figures::diagonal_inches;
use crate::identify::Kind;
use cablepath_library::{Category, gear_link};
use cablepath_pullsheet::normalize;
use std::sync::OnceLock;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModelMatch {
    /// This library model.
    Exact(String),
    /// Library models near the written name: shown to the operator, never applied alone.
    Close(Vec<String>),
    /// A neutral template (projector, camera, display size).
    Generic(&'static str),
    None,
}

struct Entry {
    id: String,
    category: Category,
    brand: Vec<String>,
    /// The model's words without its brand, one list per spelling.
    keys: Vec<Vec<String>>,
}

/// Words after a model name that make it another model.
const VARIANT: &[&str] = &[
    "pro", "plus", "extreme", "iso", "mini", "max", "ultra", "light", "compact", "full", "mk2",
    "mkii", "mk3", "mkiii", "ii", "iii", "g2", "g3", "v2", "v3", "gen", "half", "studio", "xl",
    "jr", "se", "lite", "12g", "sdi", "hdmi", "ndi", "8k",
];

fn words(text: &str) -> Vec<String> {
    normalize(&text.replace('+', " plus "))
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// Other ways a brand is written on a sheet or in the catalogue.
fn brand_alias(word: &str) -> &str {
    match word {
        "bm" | "bmd" => "blackmagic",
        "hippotizer" => "hippo",
        w => w,
    }
}

fn index() -> &'static [Entry] {
    static INDEX: OnceLock<Vec<Entry>> = OnceLock::new();
    INDEX.get_or_init(|| {
        gear_link::models()
            .into_iter()
            .filter(|m| {
                m.source.is_empty() || !m.id.ends_with("generique") && m.id != "generic-device"
            })
            .map(|m| {
                let brand: Vec<String> = words(&m.manufacturer)
                    .into_iter()
                    .filter(|w| {
                        !matches!(w.as_str(), "generique" | "generic" | "custom" | "stagebay")
                    })
                    .collect();
                let strip = |t: &str| -> Vec<String> {
                    words(t)
                        .into_iter()
                        .filter(|w| !brand.iter().any(|b| b == brand_alias(w)) && w != "matrice")
                        .collect()
                };
                let mut keys = vec![strip(&m.name)];
                // The catalogue's id often carries the maker's own model code.
                if let Some(b) = brand.first()
                    && m.id.starts_with(&format!("{b}-"))
                {
                    keys.push(strip(&m.id));
                }
                keys.retain(|k| !k.is_empty());
                Entry {
                    id: m.id,
                    category: m.category,
                    brand,
                    keys,
                }
            })
            .collect()
    })
}

fn fits(kind: Kind, c: &Category) -> bool {
    use Category as C;
    match kind {
        Kind::Unknown => true,
        Kind::Projector => matches!(c, C::Projector),
        Kind::ProjectionScreen => matches!(c, C::Screen),
        Kind::Display => matches!(c, C::Display),
        Kind::Camera => matches!(c, C::Camera),
        Kind::Switcher => matches!(c, C::Switcher | C::Processor),
        Kind::Converter => matches!(
            c,
            C::Converter | C::Distribution | C::Extender | C::FrameSync | C::Sync | C::Processor
        ),
        Kind::Matrix => matches!(c, C::Matrix),
        Kind::MediaServer => matches!(c, C::MediaServer | C::Source),
        Kind::Recorder => matches!(c, C::Recorder),
        Kind::Computer => matches!(c, C::Source | C::MediaServer),
        Kind::LedTile => matches!(c, C::LedPanel),
        Kind::LedProcessor => matches!(c, C::LedProcessor | C::LedIntegration | C::Processor),
        Kind::NetworkSwitch => matches!(c, C::Network),
        Kind::LightingConsole => matches!(c, C::Lighting | C::Control),
        Kind::PowerDistro => matches!(c, C::Power),
        Kind::AudioConsole | Kind::StageBox | Kind::AudioDevice => matches!(c, C::Audio),
        _ => false,
    }
}

/// The kind a library category stands for, when a name alone did not say.
pub(crate) fn kind_of_model(id: &str) -> Option<Kind> {
    use Category as C;
    let e = index().iter().find(|e| e.id == id)?;
    Some(match e.category {
        C::Camera => Kind::Camera,
        C::Switcher => Kind::Switcher,
        C::MediaServer => Kind::MediaServer,
        C::Display => Kind::Display,
        C::Projector => Kind::Projector,
        C::LedProcessor => Kind::LedProcessor,
        C::LedPanel => Kind::LedTile,
        C::Network => Kind::NetworkSwitch,
        C::Converter | C::Extender | C::FrameSync | C::Sync | C::Distribution => Kind::Converter,
        C::Recorder => Kind::Recorder,
        C::Matrix => Kind::Matrix,
        C::Audio => Kind::AudioDevice,
        C::Screen => Kind::ProjectionScreen,
        C::Power => Kind::PowerDistro,
        C::Source => Kind::Computer,
        _ => return None,
    })
}

/// Where `key` is written in `text`, as word indexes (start, end). The words may be joined or
/// split differently ("HDX-W20", "HDX W20", "HDXW20"), but both ends fall on word limits.
fn find(text: &[String], key: &str) -> Option<(usize, usize)> {
    (0..text.len()).find_map(|i| {
        let mut joined = String::new();
        for (j, w) in text.iter().enumerate().skip(i) {
            joined.push_str(w);
            if joined == key {
                return Some((i, j + 1));
            }
            if !key.starts_with(&joined) {
                return None;
            }
        }
        None
    })
}

/// The name without what it is for: "Télécommande pour ATEM Mini / Exemple R1" keeps
/// "Télécommande" and "Exemple R1".
fn own_name(name: &str) -> String {
    let (what, brand) = name.split_once(" / ").unwrap_or((name, ""));
    let lower = what.to_lowercase();
    let cut = [" pour ", " for "]
        .iter()
        .filter_map(|w| lower.find(w))
        .min();
    // Same byte offsets only when lower-casing kept the length.
    let what = match cut {
        Some(i) if lower.len() == what.len() && what.is_char_boundary(i) => &what[..i],
        _ => what,
    };
    format!("{what} / {brand}")
}

pub fn match_model(name: &str, kind: Kind) -> ModelMatch {
    let text = words(&own_name(name));
    // (key length, id, another variant follows)
    let mut hits: Vec<(usize, &str, bool)> = Vec::new();
    for e in index().iter().filter(|e| fits(kind, &e.category)) {
        let branded = !e.brand.is_empty()
            && e.brand
                .iter()
                .all(|b| text.iter().any(|w| brand_alias(w) == b));
        let best = e
            .keys
            .iter()
            .filter_map(|k| {
                let key = k.concat();
                let (from, to) = find(&text, &key)?;
                let after_brand = from > 0
                    && e.brand
                        .last()
                        .is_some_and(|b| brand_alias(&text[from - 1]) == b);
                let digit = key.chars().any(|c| c.is_ascii_digit());
                let ok = if branded {
                    key.len() >= 3 || after_brand
                } else {
                    key.len() >= 5 && digit || key.len() >= 8 && k.len() >= 2
                };
                let variant = text.get(to).is_some_and(|w| VARIANT.contains(&w.as_str()));
                ok.then_some((key.len(), variant))
            })
            .max();
        if let Some((len, variant)) = best {
            hits.push((len, &e.id, variant));
        }
    }
    let longest = hits.iter().map(|h| h.0).max().unwrap_or(0);
    let top: Vec<_> = hits.iter().filter(|h| h.0 == longest).collect();
    match top.as_slice() {
        [] => generic(name, kind),
        [(_, id, false)] => ModelMatch::Exact(id.to_string()),
        many => ModelMatch::Close(many.iter().map(|h| h.1.to_string()).collect()),
    }
}

fn generic(name: &str, kind: Kind) -> ModelMatch {
    match kind {
        Kind::Projector => ModelMatch::Generic("proj-generique"),
        Kind::Camera => ModelMatch::Generic("cam-generique"),
        Kind::Display => diagonal_inches(name)
            .and_then(|d| {
                let id = format!("tv-{d}");
                index().iter().find(|e| e.id == id)
            })
            .map_or(ModelMatch::None, |e| ModelMatch::Generic(&e.id)),
        _ => ModelMatch::None,
    }
}
