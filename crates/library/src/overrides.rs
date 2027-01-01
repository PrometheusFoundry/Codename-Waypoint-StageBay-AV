//! The user's corrections to library models, kept on this computer and applied to every
//! project (AV OFFICE parity A40). Only what the user states is replaced: maker, name, rack
//! units, weight. Ports, cards and lenses stay the catalogue's. A corrected model says so in
//! its `source`, so a figure is never mistaken for the catalogue's.

use crate::DeviceModel;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::RwLock;

const MARK: &str = " \u{b7} corrig\u{e9} par l\u{2019}utilisateur";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Override {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manufacturer: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rack_units: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub weight_g: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Overrides {
    /// By library model id.
    #[serde(default)]
    pub models: BTreeMap<String, Override>,
}

impl Overrides {
    /// Replace the correction of one model. An empty one removes it.
    pub fn set(&mut self, model: &str, mut o: Override) -> Result<(), String> {
        let model = model.trim();
        if model.is_empty() {
            return Err("Mod\u{e8}le de biblioth\u{e8}que requis.".into());
        }
        for text in [&mut o.manufacturer, &mut o.name] {
            *text = text
                .take()
                .map(|t| t.trim().to_string())
                .filter(|t| !t.is_empty());
        }
        if o.rack_units.is_some_and(|u| u == 0 || u > 60) {
            return Err("Hauteur : 1 \u{e0} 60 U.".into());
        }
        if o == Override::default() {
            self.models.remove(model);
        } else {
            self.models.insert(model.into(), o);
        }
        Ok(())
    }

    pub fn apply(&self, mut models: Vec<DeviceModel>) -> Vec<DeviceModel> {
        for m in &mut models {
            let Some(o) = self.models.get(&m.id) else {
                continue;
            };
            if let Some(v) = &o.manufacturer {
                m.manufacturer = v.clone();
            }
            if let Some(v) = &o.name {
                m.name = v.clone();
            }
            m.rack_units = o.rack_units.or(m.rack_units);
            m.weight_g = o.weight_g.or(m.weight_g);
            m.source.push_str(MARK);
        }
        models
    }

    /// The stored file. An empty text is no correction; an unreadable one is an error, so it
    /// is never silently replaced by an empty set.
    pub fn parse(text: &str) -> Result<Overrides, String> {
        if text.trim().is_empty() {
            return Ok(Overrides::default());
        }
        serde_json::from_str(text)
            .map_err(|e| format!("Corrections de biblioth\u{e8}que illisibles : {e}"))
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

static CURRENT: RwLock<Option<Overrides>> = RwLock::new(None);

/// The corrections `gear_link::models` applies from now on.
pub fn set_current(o: Overrides) {
    if let Ok(mut c) = CURRENT.write() {
        *c = Some(o);
    }
}

pub fn current() -> Overrides {
    CURRENT
        .read()
        .ok()
        .and_then(|c| c.clone())
        .unwrap_or_default()
}
