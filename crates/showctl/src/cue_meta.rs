//! Optional descriptive fields of a cue (ideas 41-42). Metadata only: nothing
//! here changes what is sent to equipment. Execution state and history are NOT
//! stored on the cue; they come from the command ledger and the activity log.

use serde::{Deserialize, Serialize};

/// Every field is optional and empty by default, so older shows load unchanged.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CueMeta {
    /// Id of a show-file department. Empty = none.
    pub department: String,
    /// What the cue is for. May appear in documents.
    pub description: String,
    /// Operator notes. Kept apart from the description; never printed in
    /// audience-facing output.
    pub notes: String,
    /// Media ids (never paths).
    pub related_media: Vec<String>,
    /// Gear item ids.
    pub related_equipment: Vec<String>,
    /// Cue ids this cue depends on. Not the same as `Continue`.
    pub depends_on: Vec<u32>,
}

impl CueMeta {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Removes blanks and repeated entries, keeping first-seen order.
    pub fn normalised(mut self) -> Self {
        fn dedup<T: PartialEq + Clone>(v: &mut Vec<T>, keep: impl Fn(&T) -> bool) {
            let mut out: Vec<T> = Vec::new();
            for x in v.drain(..) {
                if keep(&x) && !out.contains(&x) {
                    out.push(x);
                }
            }
            *v = out;
        }
        self.department = self.department.trim().to_string();
        dedup(&mut self.related_media, |s| !s.trim().is_empty());
        dedup(&mut self.related_equipment, |s| !s.trim().is_empty());
        dedup(&mut self.depends_on, |_| true);
        self
    }
}

/// A reference that points at nothing. Reported, never repaired or guessed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unresolved {
    Media(String),
    Equipment(String),
    /// A dependency on a cue id that does not exist.
    Cue(u32),
    /// A cue that depends on itself.
    SelfDependency,
}

/// Checks one cue's references against the ids that exist.
pub fn unresolved(
    cue_id: u32,
    meta: &CueMeta,
    has_media: impl Fn(&str) -> bool,
    has_equipment: impl Fn(&str) -> bool,
    has_cue: impl Fn(u32) -> bool,
) -> Vec<Unresolved> {
    let mut out = Vec::new();
    for m in &meta.related_media {
        if !has_media(m) {
            out.push(Unresolved::Media(m.clone()));
        }
    }
    for e in &meta.related_equipment {
        if !has_equipment(e) {
            out.push(Unresolved::Equipment(e.clone()));
        }
    }
    for d in &meta.depends_on {
        if *d == cue_id {
            out.push(Unresolved::SelfDependency);
        } else if !has_cue(*d) {
            out.push(Unresolved::Cue(*d));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_json_without_fields_loads_empty() {
        let m: CueMeta = serde_json::from_str("{}").unwrap();
        assert!(m.is_empty());
    }

    #[test]
    fn partial_json_keeps_other_fields_default() {
        let m: CueMeta = serde_json::from_str(r#"{"notes":"hold for applause"}"#).unwrap();
        assert_eq!(m.notes, "hold for applause");
        assert!(m.related_media.is_empty() && m.depends_on.is_empty());
    }

    #[test]
    fn round_trip() {
        let m = CueMeta {
            department: "video".into(),
            description: "Opening loop".into(),
            notes: "n".into(),
            related_media: vec!["m1".into()],
            related_equipment: vec!["g1".into()],
            depends_on: vec![3],
        };
        let back: CueMeta = serde_json::from_str(&serde_json::to_string(&m).unwrap()).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn normalise_drops_blanks_and_repeats() {
        let m = CueMeta {
            department: " video ".into(),
            related_media: vec!["a".into(), " ".into(), "a".into()],
            depends_on: vec![2, 2, 5],
            ..CueMeta::default()
        }
        .normalised();
        assert_eq!(m.department, "video");
        assert_eq!(m.related_media, vec!["a".to_string()]);
        assert_eq!(m.depends_on, vec![2, 5]);
    }

    #[test]
    fn unresolved_reports_each_dangling_ref_and_self_dependency() {
        let m = CueMeta {
            related_media: vec!["m1".into(), "gone".into()],
            related_equipment: vec!["dead".into()],
            depends_on: vec![1, 2, 9],
            ..CueMeta::default()
        };
        let r = unresolved(
            2,
            &m,
            |s| s == "m1",
            |_| false,
            |id| id == 1,
        );
        assert_eq!(
            r,
            vec![
                Unresolved::Media("gone".into()),
                Unresolved::Equipment("dead".into()),
                Unresolved::SelfDependency,
                Unresolved::Cue(9),
            ]
        );
    }

    #[test]
    fn nothing_unresolved_when_empty() {
        assert!(unresolved(1, &CueMeta::default(), |_| false, |_| false, |_| false).is_empty());
    }
}
