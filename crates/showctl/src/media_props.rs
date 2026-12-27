//! The player's per-cue properties that the media cue exposes beyond its typed
//! fields (rate, pan, trim, routing, effects, geometry, crop, colour). One
//! table says which exist, for which kind of media, their range and default;
//! `MediaCue::props` holds only the values that differ and the player gets them
//! under the same names (`crates/showplayer/web/model.js`).

use crate::media::MediaKind;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Speed, end action and transitions (Time and loops tab).
    Time,
    /// Pan, trim, routing, mute (Audio tab).
    Audio,
    /// Filters, EQ, de-esser, compressor (Audio effects tab).
    AudioFx,
    /// Geometry, crop, blend (Display tab).
    Display,
    /// Colour and picture effects (Video effects tab).
    VideoFx,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Num { min: f64, max: f64, step: f64 },
    Bool,
    Choice(&'static [&'static str]),
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Def {
    N(f64),
    B(bool),
    S(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub key: &'static str,
    pub group: Group,
    pub kind: Kind,
    pub def: Def,
    /// Which media it applies to: audio, video, image.
    pub on: [bool; 3],
}

const V: [bool; 3] = [false, true, false];
const AV: [bool; 3] = [true, true, false];
const VI: [bool; 3] = [false, true, true];
const AVI: [bool; 3] = [true, true, true];

const fn n(
    key: &'static str,
    group: Group,
    min: f64,
    max: f64,
    step: f64,
    def: f64,
    on: [bool; 3],
) -> Prop {
    Prop {
        key,
        group,
        kind: Kind::Num { min, max, step },
        def: Def::N(def),
        on,
    }
}
const fn b(key: &'static str, group: Group, def: bool, on: [bool; 3]) -> Prop {
    Prop {
        key,
        group,
        kind: Kind::Bool,
        def: Def::B(def),
        on,
    }
}
const fn c(
    key: &'static str,
    group: Group,
    opts: &'static [&'static str],
    def: &'static str,
    on: [bool; 3],
) -> Prop {
    Prop {
        key,
        group,
        kind: Kind::Choice(opts),
        def: Def::S(def),
        on,
    }
}

use Group::{Audio, AudioFx, Display, Time, VideoFx};

pub const BLENDS: &[&str] = &[
    "normal",
    "screen",
    "plus-lighter",
    "multiply",
    "overlay",
    "lighten",
    "darken",
    "difference",
];
pub const SCALING: &[&str] = &["smooth", "sharp"];
pub const ROUTING: &[&str] = &["stereo", "swap", "mono", "left", "right"];

pub const PROPS: &[Prop] = &[
    // Time and loops
    c("endAction", Time, &["stop", "hold"], "stop", V),
    n("rate", Time, 0.25, 4.0, 0.05, 1.0, AV),
    b("holdPitch", Time, true, AV),
    b("xfadeNext", Time, false, AVI),
    n("xfadeTime", Time, 0.0, 60.0, 0.1, 1.0, AVI),
    b("ftbNext", Time, false, VI),
    n("ftbTime", Time, 0.0, 60.0, 0.1, 1.0, VI),
    // Audio
    // Which sound track of a film with several plays (0 is the first); the player makes a copy for any other.
    n("soundTrack", Audio, 0.0, 63.0, 1.0, 0.0, V),
    n("pan", Audio, -1.0, 1.0, 0.01, 0.0, AV),
    b("mute", Audio, false, AV),
    b("solo", Audio, false, AV),
    n("trimDb", Audio, -24.0, 24.0, 0.5, -3.0, AV),
    c("channelMode", Audio, ROUTING, "stereo", AV),
    b("invertL", Audio, false, AV),
    b("invertR", Audio, false, AV),
    Prop {
        key: "device",
        group: Audio,
        kind: Kind::Text,
        def: Def::S(""),
        on: AV,
    },
    // Audio effects
    b("afxBypass", AudioFx, false, AV),
    b("denoiseOn", AudioFx, false, AV),
    n("denoise", AudioFx, 0.0, 100.0, 1.0, 50.0, AV),
    b("hpfOn", AudioFx, false, AV),
    n("hpf", AudioFx, 20.0, 2000.0, 1.0, 80.0, AV),
    b("lpfOn", AudioFx, false, AV),
    n("lpf", AudioFx, 500.0, 20000.0, 10.0, 12000.0, AV),
    b("eqOn", AudioFx, false, AV),
    n("eqLowFreq", AudioFx, 40.0, 500.0, 1.0, 200.0, AV),
    n("eqLow", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    n("eqMidFreq", AudioFx, 200.0, 8000.0, 10.0, 1000.0, AV),
    n("eqMid", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    n("eqMidQ", AudioFx, 0.2, 8.0, 0.01, 0.9, AV),
    n("eqHighFreq", AudioFx, 2000.0, 16000.0, 10.0, 6000.0, AV),
    n("eqHigh", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    // A second equaliser, placed before the first one (plain shelves and bell, without the console voicing).
    b("eq2On", AudioFx, false, AV),
    n("eq2LowFreq", AudioFx, 40.0, 500.0, 1.0, 200.0, AV),
    n("eq2Low", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    n("eq2MidFreq", AudioFx, 200.0, 8000.0, 10.0, 1000.0, AV),
    n("eq2Mid", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    n("eq2MidQ", AudioFx, 0.2, 8.0, 0.01, 0.9, AV),
    n("eq2HighFreq", AudioFx, 2000.0, 16000.0, 10.0, 6000.0, AV),
    n("eq2High", AudioFx, -15.0, 15.0, 0.5, 0.0, AV),
    b("compOn", AudioFx, false, AV),
    n("compThreshold", AudioFx, -60.0, 0.0, 0.5, -24.0, AV),
    n("compRatio", AudioFx, 1.0, 20.0, 0.1, 4.0, AV),
    n("compAttack", AudioFx, 0.001, 1.0, 0.001, 0.003, AV),
    n("compRelease", AudioFx, 0.01, 1.0, 0.01, 0.25, AV),
    n("compMakeup", AudioFx, 0.0, 24.0, 0.5, 0.0, AV),
    b("deessOn", AudioFx, false, AV),
    n("deessThresh", AudioFx, -60.0, 0.0, 0.5, -30.0, AV),
    n("deessFreq", AudioFx, 20.0, 20000.0, 10.0, 6500.0, AV),
    n("deessQ", AudioFx, 0.3, 10.0, 0.01, 2.0, AV),
    // Display
    n("posX", Display, -100.0, 100.0, 0.5, 0.0, VI),
    n("posY", Display, -100.0, 100.0, 0.5, 0.0, VI),
    n("rotation", Display, -180.0, 180.0, 0.5, 0.0, VI),
    n("rotationX", Display, -180.0, 180.0, 0.5, 0.0, VI),
    n("rotationY", Display, -180.0, 180.0, 0.5, 0.0, VI),
    n("anchorX", Display, -100.0, 100.0, 1.0, 0.0, VI),
    n("anchorY", Display, -100.0, 100.0, 1.0, 0.0, VI),
    n("scaleX", Display, 0.0, 4.0, 0.01, 1.0, VI),
    b("lockScale", Display, true, VI),
    n("scaleY", Display, 0.0, 4.0, 0.01, 1.0, VI),
    c("blend", Display, BLENDS, "normal", VI),
    c("scaling", Display, SCALING, "smooth", VI),
    b("replaceLayer", Display, false, VI),
    n("cropL", Display, 0.0, 99.0, 1.0, 0.0, VI),
    n("cropR", Display, 0.0, 99.0, 1.0, 0.0, VI),
    n("cropT", Display, 0.0, 99.0, 1.0, 0.0, VI),
    n("cropB", Display, 0.0, 99.0, 1.0, 0.0, VI),
    n("feather", Display, 0.0, 50.0, 1.0, 0.0, VI),
    b("flipH", Display, false, VI),
    b("flipV", Display, false, VI),
    // Video effects
    n("brightness", VideoFx, 0.0, 200.0, 1.0, 100.0, VI),
    n("contrast", VideoFx, 0.0, 200.0, 1.0, 100.0, VI),
    n("saturate", VideoFx, 0.0, 300.0, 1.0, 100.0, VI),
    n("hue", VideoFx, -180.0, 180.0, 1.0, 0.0, VI),
    n("blur", VideoFx, 0.0, 50.0, 0.5, 0.0, VI),
    n("grayscale", VideoFx, 0.0, 100.0, 1.0, 0.0, VI),
    n("sepia", VideoFx, 0.0, 100.0, 1.0, 0.0, VI),
    n("invert", VideoFx, 0.0, 100.0, 1.0, 0.0, VI),
];

pub fn find(key: &str) -> Option<&'static Prop> {
    PROPS.iter().find(|p| p.key == key)
}

fn slot(k: MediaKind) -> usize {
    match k {
        MediaKind::Audio => 0,
        MediaKind::Video => 1,
        MediaKind::Image => 2,
    }
}

impl Prop {
    pub fn applies_to(&self, k: MediaKind) -> bool {
        self.on[slot(k)]
    }

    pub fn default_value(&self) -> Value {
        match self.def {
            Def::N(v) => Value::from(v),
            Def::B(v) => Value::from(v),
            Def::S(v) => Value::from(v),
        }
    }

    /// Why `v` is not a valid value, in French.
    pub fn check(&self, v: &Value) -> Result<(), String> {
        match (&self.kind, v) {
            (Kind::Num { min, max, .. }, Value::Number(x)) => {
                let x = x.as_f64().unwrap_or(f64::NAN);
                if x.is_finite() && (*min..=*max).contains(&x) {
                    Ok(())
                } else {
                    Err(format!("{} : entre {min} et {max}", self.key))
                }
            }
            (Kind::Bool, Value::Bool(_)) => Ok(()),
            (Kind::Choice(opts), Value::String(s)) if opts.contains(&s.as_str()) => Ok(()),
            (Kind::Text, Value::String(_)) => Ok(()),
            _ => Err(format!("{} : valeur inattendue", self.key)),
        }
    }
}

/// The properties of `kind` in one group, in table order.
pub fn of_group(kind: MediaKind, g: Group) -> impl Iterator<Item = &'static Prop> {
    PROPS
        .iter()
        .filter(move |p| p.group == g && p.applies_to(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_is_valid_and_keys_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for p in PROPS {
            assert!(seen.insert(p.key), "{} twice", p.key);
            assert_eq!(p.check(&p.default_value()), Ok(()), "{}", p.key);
        }
    }

    #[test]
    fn values_are_checked_against_range_and_type() {
        let rate = find("rate").unwrap();
        assert!(rate.check(&Value::from(2.0)).is_ok());
        assert!(rate.check(&Value::from(9.0)).is_err());
        assert!(rate.check(&Value::from("fast")).is_err());
        assert!(find("blend").unwrap().check(&Value::from("screen")).is_ok());
        assert!(find("blend").unwrap().check(&Value::from("glow")).is_err());
        assert!(find("mute").unwrap().check(&Value::from(true)).is_ok());
    }

    #[test]
    fn a_property_applies_only_to_the_media_it_belongs_to() {
        assert!(!find("rotation").unwrap().applies_to(MediaKind::Audio));
        assert!(find("rotation").unwrap().applies_to(MediaKind::Image));
        assert!(find("pan").unwrap().applies_to(MediaKind::Video));
        assert!(!find("pan").unwrap().applies_to(MediaKind::Image));
        assert_eq!(of_group(MediaKind::Audio, Group::VideoFx).count(), 0);
        assert!(of_group(MediaKind::Video, Group::VideoFx).count() >= 8);
    }
}
