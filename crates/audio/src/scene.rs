//! The strips as a document saved with the project (format 1): only what differs from a
//! fresh console, in the stable keys of [`Proc`](crate::Proc). Solo is a live state and
//! is never saved. Parsing refuses anything it does not know rather than guessing.

use crate::strip::{Bank, Kind, Strip};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct StripState {
    /// `ch`, `auxin`, `bus`, `mtx`, `main` or `dca`.
    pub kind: String,
    /// 1-based position in its kind.
    pub n: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fader: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pan: Option<f32>,
    /// Processing values that differ from the default, by key.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub format: u32,
    pub strips: Vec<StripState>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            format: FORMAT,
            strips: Vec::new(),
        }
    }
}

fn finite(v: f32) -> bool {
    v.is_finite()
}

impl Scene {
    /// Parse and check a saved document.
    pub fn parse(json: &str) -> Result<Scene, String> {
        let s: Scene = serde_json::from_str(json).map_err(|e| e.to_string())?;
        if s.format != FORMAT {
            return Err(format!("format {} non pris en charge", s.format));
        }
        let mut seen = std::collections::HashSet::new();
        for t in &s.strips {
            let kind = Kind::ALL
                .into_iter()
                .find(|k| k.code() == t.kind)
                .ok_or_else(|| format!("famille inconnue \u{ab}\u{a0}{}\u{a0}\u{bb}", t.kind))?;
            if t.n == 0 || t.n > kind.count() {
                return Err(format!("tranche {} {} inexistante", t.kind, t.n));
            }
            if !seen.insert((t.kind.clone(), t.n)) {
                return Err(format!("tranche {} {} en double", t.kind, t.n));
            }
            if [t.fader, t.pan].into_iter().flatten().any(|v| !finite(v)) {
                return Err("nombre non valide".into());
            }
            for (k, v) in &t.params {
                let mut probe = crate::Proc::default();
                if !kind.supports(k) || !probe.put(k, *v) || !finite(*v) || k == "solo" {
                    return Err(format!("r\u{e9}glage inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}"));
                }
            }
        }
        Ok(s)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.strips.is_empty()
    }
}

impl Bank {
    /// What differs from a fresh console, strip by strip.
    pub fn scene(&self) -> Scene {
        let mut strips = Vec::new();
        for s in &self.strips {
            let fresh = Strip::new(s.kind, s.n);
            let mut t = StripState {
                kind: s.kind.code().into(),
                n: s.n,
                ..StripState::default()
            };
            if s.name != fresh.name {
                t.name = Some(s.name.clone());
            }
            if s.fader != fresh.fader {
                t.fader = Some(s.fader);
            }
            if s.on != fresh.on {
                t.on = Some(s.on);
            }
            if s.pan != fresh.pan {
                t.pan = Some(s.pan);
            }
            for (k, v) in s.proc.params() {
                if k != "solo" && s.kind.supports(&k) && fresh.proc.get(&k) != Some(v) {
                    t.params.insert(k, v);
                }
            }
            if t.name.is_some()
                || t.fader.is_some()
                || t.on.is_some()
                || t.pan.is_some()
                || !t.params.is_empty()
            {
                strips.push(t);
            }
        }
        Scene {
            format: FORMAT,
            strips,
        }
    }

    /// A fresh console with the scene applied. Values are clamped like any edit.
    pub fn from_scene(scene: &Scene) -> Bank {
        let mut b = Bank::x32();
        for t in &scene.strips {
            let Some(kind) = Kind::ALL.into_iter().find(|k| k.code() == t.kind) else {
                continue;
            };
            let Some(s) = b.find_mut(kind, t.n) else {
                continue;
            };
            if let Some(n) = &t.name {
                s.name = n.clone();
            }
            if let Some(f) = t.fader.filter(|f| f.is_finite()) {
                s.fader = f.clamp(0.0, 1.0);
            }
            if let Some(o) = t.on {
                s.on = o;
            }
            if let Some(p) = t.pan.filter(|p| p.is_finite()) {
                s.pan = p.clamp(0.0, 1.0);
            }
            for (k, v) in &t.params {
                if kind.supports(k) && k != "solo" {
                    s.proc.put(k, *v);
                }
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fresh_console_saves_nothing() {
        assert!(Bank::x32().scene().is_empty());
    }

    #[test]
    fn edits_round_trip_through_the_document() {
        let mut b = Bank::x32();
        b.set_fader(Kind::Ch, 1, 0.6);
        b.set_muted(Kind::Ch, 2, true);
        b.set_pan(Kind::Bus, 3, 0.25);
        b.find_mut(Kind::Ch, 3).unwrap().name = "Kick".into();
        b.set_param(Kind::Ch, 1, "gain", 6.0).unwrap();
        b.set_param(Kind::Ch, 1, "phantom", 1.0).unwrap();
        b.set_param(Kind::Ch, 1, "eq.2.g", -3.5).unwrap();
        b.set_param(Kind::Ch, 1, "send.4", 0.5).unwrap();
        b.set_param(Kind::Main, 1, "dyn_on", 1.0).unwrap();
        // Solo is a live state: not saved.
        b.set_param(Kind::Ch, 5, "solo", 1.0).unwrap();
        let json = b.scene().to_json();
        assert!(!json.contains("solo"), "{json}");
        let back = Bank::from_scene(&Scene::parse(&json).unwrap());
        let mut want = b.clone();
        want.set_param(Kind::Ch, 5, "solo", 0.0).unwrap();
        assert_eq!(back, want);
        // Only the strips that changed are written.
        assert_eq!(b.scene().strips.len(), 5);
    }

    #[test]
    fn a_document_is_stable_when_saved_again() {
        let mut b = Bank::x32();
        b.set_fader(Kind::Ch, 7, 0.1);
        b.set_param(Kind::Ch, 7, "eq.1.f", 123.4).unwrap();
        let once = b.scene().to_json();
        let twice = Bank::from_scene(&Scene::parse(&once).unwrap())
            .scene()
            .to_json();
        assert_eq!(once, twice);
    }

    #[test]
    fn bad_documents_are_refused() {
        for (doc, why) in [
            (r#"{"format":2,"strips":[]}"#, "format"),
            (r#"{"format":1,"strips":[{"kind":"zz","n":1}]}"#, "famille"),
            (
                r#"{"format":1,"strips":[{"kind":"ch","n":33}]}"#,
                "inexistante",
            ),
            (
                r#"{"format":1,"strips":[{"kind":"ch","n":0}]}"#,
                "inexistante",
            ),
            (
                r#"{"format":1,"strips":[{"kind":"ch","n":1},{"kind":"ch","n":1}]}"#,
                "double",
            ),
            (
                r#"{"format":1,"strips":[{"kind":"bus","n":1,"params":{"gain":3}}]}"#,
                "r\u{e9}glage",
            ),
            (
                r#"{"format":1,"strips":[{"kind":"ch","n":1,"params":{"solo":1}}]}"#,
                "r\u{e9}glage",
            ),
            (
                r#"{"format":1,"strips":[{"kind":"ch","n":1,"params":{"nope":1}}]}"#,
                "r\u{e9}glage",
            ),
            ("not json", ""),
        ] {
            let e = Scene::parse(doc).expect_err(doc);
            assert!(e.contains(why), "{doc}: {e}");
        }
    }

    #[test]
    fn loading_clamps_what_it_cannot_refuse() {
        let s = Scene {
            format: FORMAT,
            strips: vec![StripState {
                kind: "ch".into(),
                n: 1,
                fader: Some(9.0),
                params: [("gain".to_string(), 99.0)].into(),
                ..StripState::default()
            }],
        };
        let b = Bank::from_scene(&s);
        let c = b.of(Kind::Ch).next().unwrap();
        assert_eq!((c.fader, c.proc.gain_db), (1.0, 18.0));
    }
}
