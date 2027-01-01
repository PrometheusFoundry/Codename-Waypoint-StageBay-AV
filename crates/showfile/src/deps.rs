//! Dependencies between departments (ADR-0010 phase 4).
//!
//! A **dependency rule** says: "a change to a record of kind K (optionally to
//! field F of its payload) owned by department A may affect department B".
//! Rules are data: users create their own and can switch any rule off. A
//! **reference** says: this record depends on that record. The rules only
//! flag *possible* impact; nothing here claims a department has or has not
//! accounted for a change.

use crate::{WriteError, check_id, check_kind_syntax};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: String,
    pub from_dept: String,
    pub from_kind: String,
    /// A top-level payload field, or `None` for any change to the record.
    pub field: Option<String>,
    pub to_dept: String,
    pub note: String,
    pub active: bool,
}

pub fn check_field(f: &str) -> Result<(), WriteError> {
    let ok = !f.is_empty()
        && f.len() <= 48
        && f.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(WriteError::BadKind(f.to_string()))
    }
}

/// Role of a reference (`uses`, `mounted_on`, ...): same shape as a kind.
pub fn check_role(r: &str) -> Result<(), WriteError> {
    check_kind_syntax(r)
}

pub fn check_rule(r: &Rule) -> Result<(), WriteError> {
    check_id(&r.id)?;
    check_kind_syntax(&r.from_kind)?;
    if let Some(f) = &r.field {
        check_field(f)?;
    }
    if r.from_dept == r.to_dept {
        return Err(WriteError::BadId(format!(
            "{}: a department cannot depend on itself",
            r.id
        )));
    }
    Ok(())
}

/// JSON text of one top-level field of a payload, `None` when the payload is
/// not a JSON object or has no such field.
pub fn field_json(payload: &str, field: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(payload)
        .ok()
        .and_then(|v| v.get(field).map(|x| x.to_string()))
}

/// Top-level payload fields whose value differs between two JSON objects
/// (added, removed or changed), sorted. Anything that is not a JSON object
/// counts as empty, so a malformed side shows every field of the other.
pub fn changed_fields(old: Option<&str>, new: Option<&str>) -> Vec<String> {
    use serde_json::Value;
    let obj = |t: Option<&str>| -> serde_json::Map<String, Value> {
        t.and_then(|t| serde_json::from_str::<Value>(t).ok())
            .and_then(|v| {
                if let Value::Object(m) = v {
                    Some(m)
                } else {
                    None
                }
            })
            .unwrap_or_default()
    };
    let (a, b) = (obj(old), obj(new));
    let mut out: Vec<String> = a
        .iter()
        .filter(|(k, v)| b.get(*k) != Some(*v))
        .map(|(k, _)| k.clone())
        .chain(b.keys().filter(|k| !a.contains_key(*k)).cloned())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// What changed in one revision.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    /// First revision, a tombstone or a restore: the whole record changed.
    Whole,
    Fields(Vec<String>),
}

/// Does `rule` fire for a change to a record of `kind` owned by `owner`?
pub fn rule_matches(rule: &Rule, owner: &str, kind: &str, change: &Change) -> bool {
    if !rule.active || rule.from_dept != owner || rule.from_kind != kind {
        return false;
    }
    match (&rule.field, change) {
        (None, _) | (_, Change::Whole) => true,
        (Some(f), Change::Fields(fs)) => fs.contains(f),
    }
}

/// A starter rule, by department keys. Copied into ordinary rows; users can
/// switch it off or add their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleTemplate {
    pub n: u32,
    pub from_key: &'static str,
    pub from_kind: &'static str,
    pub field: Option<&'static str>,
    pub to_key: &'static str,
    pub note: &'static str,
}

const fn t(
    n: u32,
    from_key: &'static str,
    from_kind: &'static str,
    to_key: &'static str,
    note: &'static str,
) -> RuleTemplate {
    RuleTemplate {
        n,
        from_key,
        from_kind,
        field: None,
        to_key,
        note,
    }
}

/// The pairs named in the production brief, as editable starting rules.
const RULES: &[RuleTemplate] = &[
    t(
        1,
        "video",
        "led_wall",
        "lighting",
        "LED wall position or size may change lighting plot and interference",
    ),
    t(
        2,
        "video",
        "led_wall",
        "staging_rigging",
        "LED wall may change staging and rigging requirements",
    ),
    t(
        3,
        "video",
        "led_wall",
        "power",
        "LED wall may change power requirements",
    ),
    t(
        4,
        "video",
        "led_wall",
        "audio",
        "LED wall may change speaker positions and sight lines",
    ),
    t(
        5,
        "video",
        "projector",
        "lighting",
        "Projector throw and screen may be affected by lighting",
    ),
    t(
        6,
        "video",
        "camera",
        "lighting",
        "Camera exposure may be affected by lighting",
    ),
    t(
        7,
        "video",
        "playback",
        "audio",
        "Playback system may change audio routing and sync",
    ),
    t(
        8,
        "audio",
        "equipment",
        "staging_rigging",
        "Speaker positions may change rigging and structural loads",
    ),
    t(
        9,
        "audio",
        "equipment",
        "power",
        "Audio equipment may change power requirements",
    ),
    t(
        10,
        "lighting",
        "fixture",
        "power",
        "Fixtures may change power requirements",
    ),
    t(
        11,
        "lighting",
        "fixture",
        "staging_rigging",
        "Fixtures may change rigging and weight loads",
    ),
    t(
        12,
        "staging_rigging",
        "stage_config",
        "power",
        "Stage infrastructure may change power requirements",
    ),
    t(
        13,
        "staging_rigging",
        "stage_config",
        "audio",
        "Stage configuration may change speaker positions and cable paths",
    ),
    t(
        14,
        "staging_rigging",
        "stage_config",
        "video",
        "Stage configuration may change screen and LED wall placement",
    ),
];

pub fn rule_templates() -> &'static [RuleTemplate] {
    RULES
}
