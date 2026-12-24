//! Media cues (audio, video, image) of the one cue list. Pure data: the engine
//! only times them and returns them in `Fired`; the desktop shell hands them to
//! the media player. Fields follow the player's own cue properties
//! (`crates/showplayer/web/model.js`: MEDIA, DISPLAY, LEVELS).

use serde::{Deserialize, Serialize};

/// How a picture that is not the shape of the output fills it (the player's `fit`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Whole picture, black bars where the shapes differ.
    #[default]
    Contain,
    /// Fills the output, crops the edges.
    Cover,
    /// Stretches to the output.
    Fill,
    /// Native size, no scaling.
    None,
}

impl Fit {
    pub fn text(self) -> &'static str {
        match self {
            Self::Contain => "contain",
            Self::Cover => "cover",
            Self::Fill => "fill",
            Self::None => "none",
        }
    }

    pub fn parse(t: &str) -> Option<Self> {
        match t {
            "contain" => Some(Self::Contain),
            "cover" => Some(Self::Cover),
            "fill" => Some(Self::Fill),
            "none" => Some(Self::None),
            _ => Option::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MediaKind {
    Audio,
    Video,
    Image,
}

impl MediaKind {
    pub fn text(self) -> &'static str {
        match self {
            Self::Audio => "audio",
            Self::Video => "video",
            Self::Image => "image",
        }
    }

    pub fn parse(t: &str) -> Option<Self> {
        match t {
            "audio" => Some(Self::Audio),
            "video" => Some(Self::Video),
            "image" => Some(Self::Image),
            _ => None,
        }
    }

    /// Extensions the player accepts (same lists as its model.js).
    pub fn for_extension(ext: &str) -> Option<Self> {
        const VIDEO: &[&str] = &[
            "mp4", "m4v", "mov", "webm", "mkv", "ogv", "avi", "mxf", "wmv", "mts", "m2ts", "ts",
            "mpg", "mpeg", "flv", "3gp", "hevc", "h264", "h265", "264", "265", "qt", "divx",
            "xvid", "asf", "vob", "m1v", "m2v", "mpe", "mpv", "m2p", "m2t", "mod", "tod", "trp",
            "tp", "dv", "dif", "f4v", "3g2", "mjpg", "mjpeg", "ivf", "obu", "gxf", "lxf", "nut",
            "y4m", "rm", "rmvb", "wtv", "dvr-ms", "mk3d",
        ];
        const AUDIO: &[&str] = &[
            "mp3", "wav", "wave", "bwf", "aac", "m4a", "ogg", "oga", "flac", "opus", "aif", "aiff",
            "aifc", "wma", "caf", "ac3", "alac", "m4b", "m4r", "mp1", "mp2", "mpa", "mka", "weba",
            "rf64", "w64", "eac3", "ec3", "dts", "ape", "wv", "tta", "au", "snd", "amr", "dsf",
            "dff",
        ];
        const IMAGE: &[&str] = &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "avif", "jpe", "jfif", "tif",
            "tiff", "tga", "psd", "jp2", "dpx", "exr", "heic", "heif",
        ];
        let e = ext.trim_start_matches('.').to_ascii_lowercase();
        if VIDEO.contains(&e.as_str()) {
            Some(Self::Video)
        } else if AUDIO.contains(&e.as_str()) {
            Some(Self::Audio)
        } else if IMAGE.contains(&e.as_str()) {
            Some(Self::Image)
        } else {
            None
        }
    }
}

/// One part of an audio file, played in order with the others (QLab slices).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slice {
    pub start_ms: i64,
    /// 0 = to the end of the file.
    pub end_ms: i64,
    /// 0 = forever (only the last slice may repeat forever), 1 = once.
    pub loops: u32,
}

/// What a media cue plays and how. Times are milliseconds, levels are dB.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MediaCue {
    pub kind: MediaKind,
    /// File path as typed or picked. Never read by this crate.
    pub file: String,
    pub start_ms: i64,
    /// 0 = to the end of the file.
    pub end_ms: i64,
    /// 0 = loop forever, 1 = play once.
    pub loops: u32,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
    pub volume_db: f64,
    pub output: String,
    pub layer: u32,
    pub opacity: f64,
    /// Picture fit on the output; the default fits the whole picture.
    pub fit: Fit,
    /// Other player properties that differ from their default (see `media_props`).
    pub props: std::collections::BTreeMap<String, serde_json::Value>,
    /// Audio only: parts of the file played in order instead of start/end/loops.
    pub slices: Vec<Slice>,
}

impl Default for MediaCue {
    fn default() -> Self {
        Self {
            kind: MediaKind::Audio,
            file: String::new(),
            start_ms: 0,
            end_ms: 0,
            loops: 1,
            fade_in_ms: 0,
            fade_out_ms: 0,
            volume_db: 0.0,
            output: "main".into(),
            layer: 1,
            opacity: 1.0,
            fit: Fit::Contain,
            props: std::collections::BTreeMap::new(),
            slices: Vec::new(),
        }
    }
}

impl MediaCue {
    pub fn new(kind: MediaKind, file: &str) -> Self {
        Self {
            kind,
            file: file.trim().into(),
            ..Self::default()
        }
    }

    /// The French reason this cue cannot run, if any.
    pub fn problem(&self) -> Option<String> {
        if self.file.trim().is_empty() {
            return Some("aucun fichier m\u{e9}dia".into());
        }
        if self.start_ms < 0 || self.end_ms < 0 || self.fade_in_ms < 0 || self.fade_out_ms < 0 {
            return Some("temps n\u{e9}gatif".into());
        }
        if self.end_ms != 0 && self.end_ms <= self.start_ms {
            return Some("la fin doit suivre le d\u{e9}but".into());
        }
        if !(0.0..=1.0).contains(&self.opacity) {
            return Some("opacit\u{e9} hors de 0 \u{e0} 1".into());
        }
        for (k, v) in &self.props {
            match crate::media_props::find(k) {
                None => return Some(format!("r\u{e9}glage inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}")),
                Some(p) if !p.applies_to(self.kind) => {
                    return Some(format!(
                        "{k} : ne s\u{2019}applique pas \u{e0} ce m\u{e9}dia"
                    ));
                }
                Some(p) => {
                    if let Err(e) = p.check(v) {
                        return Some(e);
                    }
                }
            }
        }
        if let Some(p) = self.slices_problem() {
            return Some(p);
        }
        if !self.volume_db.is_finite() || self.volume_db > 24.0 {
            return Some("volume hors limites (24 dB au plus)".into());
        }
        None
    }

    /// What is wrong with the slices alone, in French.
    pub fn slices_problem(&self) -> Option<String> {
        if !self.slices.is_empty() && self.kind != MediaKind::Audio {
            return Some("les tranches ne concernent que l\u{2019}audio".into());
        }
        for (i, s) in self.slices.iter().enumerate() {
            if s.start_ms < 0 || s.end_ms < 0 {
                return Some(format!("tranche {} : temps n\u{e9}gatif", i + 1));
            }
            if s.end_ms != 0 && s.end_ms <= s.start_ms {
                return Some(format!("tranche {} : la fin doit suivre le d\u{e9}but", i + 1));
            }
            if s.loops > 999 {
                return Some(format!("tranche {} : 999 r\u{e9}p\u{e9}titions au plus", i + 1));
            }
            if s.loops == 0 && i + 1 < self.slices.len() {
                return Some(format!(
                    "tranche {} : seule la derni\u{e8}re peut se r\u{e9}p\u{e9}ter sans fin",
                    i + 1
                ));
            }
        }
        None
    }

    /// The cue as the media player's own list holds it (`model.js` property names;
    /// its times are seconds). `props` are merged over the player's defaults.
    pub fn player_cue(&self, name: &str) -> serde_json::Value {
        let secs = |ms: i64| ms as f64 / 1000.0;
        let mut props = serde_json::json!({
            "name": name,
            "file": self.file,
            "start": secs(self.start_ms),
            "end": secs(self.end_ms),
            "loops": self.loops,
            "fadeIn": secs(self.fade_in_ms),
            "fadeOut": secs(self.fade_out_ms),
        });
        let extra = props.as_object_mut().expect("object");
        if self.kind != MediaKind::Image {
            extra.insert("volume".into(), self.volume_db.into());
        }
        if self.kind != MediaKind::Audio {
            extra.insert("output".into(), self.output.clone().into());
            extra.insert("layer".into(), self.layer.into());
            extra.insert("opacity".into(), self.opacity.into());
            extra.insert("fit".into(), self.fit.text().into());
        }
        if self.kind == MediaKind::Audio && !self.slices.is_empty() {
            let parts: Vec<_> = self
                .slices
                .iter()
                .map(|s| serde_json::json!({ "start": secs(s.start_ms), "end": secs(s.end_ms), "loops": s.loops }))
                .collect();
            extra.insert("slices".into(), parts.into());
        }
        for (k, v) in &self.props {
            let ok = crate::media_props::find(k)
                .is_some_and(|p| p.applies_to(self.kind) && p.check(v).is_ok());
            if ok {
                extra.insert(k.clone(), v.clone());
            }
        }
        serde_json::json!({ "type": self.kind.text(), "props": props })
    }

    /// A length the file alone gives, when the cue is bounded by its own times.
    /// Unknown (0) when the cue plays to the end of a file whose length is not
    /// known here: the cue's `duration_ms` carries it.
    pub fn bounded_ms(&self) -> i64 {
        if self.end_ms > self.start_ms && self.loops == 1 {
            self.end_ms - self.start_ms
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_follow_the_players_lists() {
        assert_eq!(MediaKind::for_extension("MP4"), Some(MediaKind::Video));
        assert_eq!(MediaKind::for_extension(".wav"), Some(MediaKind::Audio));
        assert_eq!(MediaKind::for_extension("png"), Some(MediaKind::Image));
        assert_eq!(MediaKind::for_extension("exe"), None);
    }

    #[test]
    fn slices_reach_the_player_and_are_checked() {
        let mut m = MediaCue::new(MediaKind::Audio, "a.wav");
        m.slices = vec![
            Slice { start_ms: 0, end_ms: 2000, loops: 2 },
            Slice { start_ms: 5000, end_ms: 0, loops: 0 },
        ];
        assert_eq!(m.problem(), None);
        let p = &m.player_cue("x")["props"]["slices"];
        assert_eq!((p[0]["end"].as_f64(), p[0]["loops"].as_u64(), p[1]["start"].as_f64()), (Some(2.0), Some(2), Some(5.0)));
        m.slices[0].loops = 0;
        assert!(m.problem().unwrap().contains("derni"), "only the last may repeat forever");
        m.slices[0].loops = 1;
        m.slices[1].end_ms = 4000;
        assert!(m.problem().unwrap().contains("fin"));
        let v = MediaCue { slices: vec![Slice::default()], ..MediaCue::new(MediaKind::Video, "a.mp4") };
        assert!(v.problem().is_some());
        assert!(v.player_cue("x")["props"].get("slices").is_none());
    }

    #[test]
    fn problems_are_named() {
        assert!(MediaCue::default().problem().is_some());
        let mut m = MediaCue::new(MediaKind::Video, "a.mp4");
        assert_eq!(m.problem(), None);
        m.start_ms = 5000;
        m.end_ms = 4000;
        assert!(m.problem().is_some());
        m.end_ms = 9000;
        assert_eq!(m.problem(), None);
        assert_eq!(m.bounded_ms(), 4000);
        m.opacity = 2.0;
        assert!(m.problem().is_some());
    }

    #[test]
    fn the_player_gets_seconds_and_only_the_fields_of_its_type() {
        let mut m = MediaCue::new(MediaKind::Video, "a.mp4");
        m.start_ms = 1500;
        m.volume_db = -6.0;
        let v = m.player_cue("Intro");
        assert_eq!(v["type"], "video");
        assert_eq!(v["props"]["start"], 1.5);
        assert_eq!(v["props"]["volume"], -6.0);
        assert_eq!(v["props"]["output"], "main");
        let a = MediaCue::new(MediaKind::Audio, "a.wav").player_cue("A");
        assert!(a["props"].get("output").is_none());
        let i = MediaCue::new(MediaKind::Image, "a.png").player_cue("I");
        assert!(i["props"].get("volume").is_none());
        assert_eq!(i["props"]["layer"], 1);
    }

    #[test]
    fn json_round_trip_keeps_defaults_for_missing_fields() {
        let m: MediaCue = serde_json::from_str(r#"{"kind":"image","file":"x.png"}"#).unwrap();
        assert_eq!(m.kind, MediaKind::Image);
        assert_eq!(m.loops, 1);
        assert_eq!(m.output, "main");
        let back: MediaCue = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back, m);
    }
}
