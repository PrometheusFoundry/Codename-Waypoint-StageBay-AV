//! Live Operations core (ADR-0018, phase 1). Pure: it reads the cue list it is
//! given and says what is wrong before the doors open. It never touches a
//! file or the network, so a missing file on disk is the caller's check.
//! Messages are French, like the other core crates.

pub mod remote;

use cablepath_showctl::graphics::{LowerThird, Still};
use cablepath_showctl::media::MediaCue;
use cablepath_showctl::slides::Slide;
use std::collections::BTreeMap;

/// One cue as the page holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CueInput {
    pub id: i64,
    pub number: String,
    pub name: String,
    /// Cue kind code (`media`, `lights`, ...).
    pub kind: String,
    pub armed: bool,
    /// JSON payload of the kind; read for `media` only.
    pub payload: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    /// Fine, shown so the operator sees it was checked.
    Info,
    /// May cause a problem; the show can still run.
    Warning,
    /// A cue cannot do its job.
    Error,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// Stable code, never translated.
    pub code: &'static str,
    pub level: Level,
    pub text: String,
    pub cue_id: Option<i64>,
}

fn label(c: &CueInput) -> String {
    match (c.number.trim(), c.name.trim()) {
        ("", "") => format!("cue {}", c.id),
        (n, "") => format!("cue {n}"),
        ("", name) => format!("\u{ab}\u{a0}{name}\u{a0}\u{bb}"),
        (n, name) => format!("cue {n} \u{ab}\u{a0}{name}\u{a0}\u{bb}"),
    }
}

/// The pre-show checks, worst first, then in cue order. An empty list says
/// nothing is wrong, which never happens for an empty cue list.
pub fn preflight(cues: &[CueInput]) -> Vec<Check> {
    let mut out = Vec::new();
    if cues.is_empty() {
        out.push(Check {
            code: "no-cues",
            level: Level::Error,
            text: "La liste de cues est vide.".into(),
            cue_id: None,
        });
        return out;
    }
    let armed: Vec<&CueInput> = cues.iter().filter(|c| c.armed).collect();
    if armed.is_empty() {
        out.push(Check {
            code: "none-armed",
            level: Level::Error,
            text: "Aucune cue n\u{2019}est armée : GO ne fera rien.".into(),
            cue_id: None,
        });
    }
    // Numbers are how an operator calls a cue: two equal ones are a trap.
    let mut seen: BTreeMap<&str, Vec<i64>> = BTreeMap::new();
    for c in cues.iter().filter(|c| !c.number.trim().is_empty()) {
        seen.entry(c.number.trim()).or_default().push(c.id);
    }
    for (n, ids) in &seen {
        if ids.len() > 1 {
            out.push(Check {
                code: "duplicate-number",
                level: Level::Warning,
                text: format!("Le numéro {n} est utilisé par {} cues.", ids.len()),
                cue_id: ids.first().copied(),
            });
        }
    }
    for c in cues {
        if c.armed && c.name.trim().is_empty() && !matches!(c.kind.as_str(), "media" | "lower_third" | "still" | "slide") {
            out.push(Check {
                code: "no-name",
                level: Level::Info,
                text: format!("{} n\u{2019}a pas de nom.", label(c)),
                cue_id: Some(c.id),
            });
        }
        if c.kind == "lower_third" && c.armed {
            match serde_json::from_str::<LowerThird>(&c.payload) {
                Err(_) => out.push(Check {
                    code: "lower-third-unreadable",
                    level: Level::Error,
                    text: format!("{} : r\u{e9}glages du bandeau illisibles.", label(c)),
                    cue_id: Some(c.id),
                }),
                Ok(l) => {
                    if let Some(p) = l.problem() {
                        out.push(Check {
                            code: "lower-third-problem",
                            level: Level::Error,
                            text: format!("{} : {p}.", label(c)),
                            cue_id: Some(c.id),
                        });
                    }
                }
            }
        }
        if c.kind == "still" && c.armed {
            match serde_json::from_str::<Still>(&c.payload) {
                Err(_) => out.push(Check {
                    code: "still-unreadable",
                    level: Level::Error,
                    text: format!("{} : r\u{e9}glages de l\u{2019}image fixe illisibles.", label(c)),
                    cue_id: Some(c.id),
                }),
                Ok(st) => {
                    if let Some(p) = st.problem() {
                        out.push(Check {
                            code: "still-problem",
                            level: Level::Error,
                            text: format!("{} : {p}.", label(c)),
                            cue_id: Some(c.id),
                        });
                    }
                }
            }
        }
        if c.kind == "slide" && c.armed {
            match serde_json::from_str::<Slide>(&c.payload) {
                Err(_) => out.push(Check {
                    code: "slide-unreadable",
                    level: Level::Error,
                    text: format!("{} : r\u{e9}glages de la diapo illisibles.", label(c)),
                    cue_id: Some(c.id),
                }),
                Ok(s) => {
                    if let Some(p) = s.problem() {
                        out.push(Check {
                            code: "slide-problem",
                            level: Level::Error,
                            text: format!("{} : {p}.", label(c)),
                            cue_id: Some(c.id),
                        });
                    }
                }
            }
        }
        if c.kind == "media" && c.armed {
            match serde_json::from_str::<MediaCue>(&c.payload) {
                Err(_) => out.push(Check {
                    code: "media-unreadable",
                    level: Level::Error,
                    text: format!("{} : réglages média illisibles.", label(c)),
                    cue_id: Some(c.id),
                }),
                Ok(m) => {
                    if m.file.trim().is_empty() {
                        out.push(Check {
                            code: "media-no-file",
                            level: Level::Error,
                            text: format!("{} : aucun fichier choisi.", label(c)),
                            cue_id: Some(c.id),
                        });
                    }
                    if m.output.trim().is_empty() {
                        out.push(Check {
                            code: "media-no-output",
                            level: Level::Warning,
                            text: format!("{} : aucune sortie choisie.", label(c)),
                            cue_id: Some(c.id),
                        });
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| b.level.cmp(&a.level));
    out
}

/// The media files the armed media cues point at: (cue id, path), in cue order. The caller
/// asks the host whether each exists and passes the answers to [`missing_checks`].
pub fn media_files(cues: &[CueInput]) -> Vec<(i64, String)> {
    cues.iter()
        .filter(|c| c.armed)
        .filter_map(|c| {
            let f = match c.kind.as_str() {
                "media" => serde_json::from_str::<MediaCue>(&c.payload).ok()?.file,
                "still" => serde_json::from_str::<Still>(&c.payload).ok()?.file,
                "slide" => serde_json::from_str::<Slide>(&c.payload).ok()?.file,
                _ => return None,
            };
            let f = f.trim();
            (!f.is_empty()).then(|| (c.id, f.to_string()))
        })
        .collect()
}

/// An error per file the host did not find. `found` holds (cue id, exists) as answered; a cue
/// that is not in `found` was not checked and is not reported.
pub fn missing_checks(cues: &[CueInput], found: &[(i64, bool)]) -> Vec<Check> {
    found
        .iter()
        .filter(|(_, ok)| !ok)
        .filter_map(|(id, _)| cues.iter().find(|c| c.id == *id))
        .map(|c| Check {
            code: "media-missing",
            level: Level::Error,
            text: format!("{} : fichier introuvable.", label(c)),
            cue_id: Some(c.id),
        })
        .collect()
}

/// Counts for the status line: (errors, warnings).
pub fn tally(checks: &[Check]) -> (usize, usize) {
    (
        checks.iter().filter(|c| c.level == Level::Error).count(),
        checks.iter().filter(|c| c.level == Level::Warning).count(),
    )
}

/// A display of the project the operator can aim a cue at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScreenRow {
    pub name: String,
    /// `led-wall` or `screen`.
    pub kind: &'static str,
    pub width_px: u64,
    pub height_px: u64,
}

/// One line for the list, in the project's own order.
pub fn screen_summary(r: &ScreenRow) -> String {
    format!("{} \u{b7} {}\u{d7}{} px", r.name, r.width_px, r.height_px)
}
