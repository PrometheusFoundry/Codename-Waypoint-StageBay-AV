//! Show control mapping (ADR-0009): cue list and lighting patch between the
//! DTOs the screen edits, the store records, and the `showctl` engine types.
//! Pure: no clock, no I/O.

use crate::AppError;
use cablepath_app_dto::{CueDto, CueListDto, CueProblemDto, FixtureDto, ServerDto};
use cablepath_project_store::{CueListRecord, CueRecord, FixtureRecord, ServerRecord};
use cablepath_showctl::{Cue, ProblemLevel};

/// How long a stored cue runs once started: a light lasts its fade, memo and
/// wait their length, an OSC message is instant.
pub fn run_ms(c: &CueRecord) -> i64 {
    match c.kind.as_str() {
        "light" => c.fade_ms.max(0),
        "memo" | "wait" | "server" | "text" => c.duration_ms.max(0),
        "timer" => match (
            c.duration_ms,
            cablepath_app_dto::showcontrol::timer_cue(&c.payload),
        ) {
            (d, _) if d > 0 => d,
            (_, Ok(t)) => t.length_ms(),
            _ => 0,
        },
        "fade" => cablepath_app_dto::showcontrol::fade_cue(&c.payload)
            .map_or(0, |f| f.duration_ms.max(0)),
        "media" => match (
            c.duration_ms,
            cablepath_app_dto::showcontrol::media_cue(&c.payload),
        ) {
            (d, _) if d > 0 => d,
            (_, Ok(m)) => m.bounded_ms(),
            _ => 0,
        },
        "countdown" => match cablepath_app_dto::showcontrol::countdown_to(&c.payload) {
            Ok(cablepath_showctl::cues::CountdownTo::After(ms)) => ms.max(0),
            _ => 0,
        },
        _ => 0,
    }
}

pub fn to_dto(r: &CueListRecord) -> CueListDto {
    CueListDto {
        start_ms: r.start_ms,
        cues: r
            .cues
            .iter()
            .map(|c| CueDto {
                id: c.id,
                number: c.number.clone(),
                name: c.name.clone(),
                kind: c.kind.clone(),
                duration_ms: c.duration_ms,
                pre_wait_ms: c.pre_wait_ms,
                post_wait_ms: c.post_wait_ms,
                cont: c.cont.clone(),
                armed: c.armed,
                protocol: c.protocol.clone(),
                universe: c.universe,
                host: c.host.clone(),
                channels: c.channels.clone(),
                fade_ms: c.fade_ms,
                osc_address: c.osc_address.clone(),
                osc_args: if c.osc_args.is_empty() {
                    Vec::new()
                } else {
                    c.osc_args.split('\n').map(String::from).collect()
                },
                payload: c.payload.clone(),
                notes: c.notes.clone(),
                color: c.color.clone(),
                triggers: c.triggers.clone(),
            })
            .collect(),
        fixtures: r
            .fixtures
            .iter()
            .map(|f| FixtureDto {
                id: f.id.clone(),
                name: f.name.clone(),
                protocol: f.protocol.clone(),
                universe: f.universe,
                host: f.host.clone(),
                address: f.address,
                attrs: f.attrs.clone(),
                group: f.group.clone(),
                plot_x_mm: f.plot_x_mm,
                plot_y_mm: f.plot_y_mm,
            })
            .collect(),
        servers: r
            .servers
            .iter()
            .map(|v| ServerDto {
                id: v.id.clone(),
                kind: v.kind.clone(),
                name: v.name.clone(),
                host: v.host.clone(),
                port: v.port,
                osc_port: v.osc_port,
                universe: v.universe,
                elements: v.elements.clone(),
            })
            .collect(),
    }
}

pub fn to_record(l: &CueListDto) -> Result<CueListRecord, AppError> {
    if let Some(c) = l
        .cues
        .iter()
        .find(|c| c.osc_args.iter().any(|a| a.contains('\n')))
    {
        return Err(AppError::Rules(format!(
            "cue {} : un argument OSC ne peut pas contenir de saut de ligne",
            c.id
        )));
    }
    Ok(CueListRecord {
        start_ms: l.start_ms,
        cues: l
            .cues
            .iter()
            .map(|c| CueRecord {
                id: c.id,
                number: c.number.clone(),
                name: c.name.clone(),
                kind: c.kind.clone(),
                duration_ms: c.duration_ms,
                pre_wait_ms: c.pre_wait_ms,
                post_wait_ms: c.post_wait_ms,
                cont: c.cont.clone(),
                armed: c.armed,
                protocol: c.protocol.clone(),
                universe: c.universe,
                host: c.host.clone(),
                channels: c.channels.clone(),
                fade_ms: c.fade_ms,
                osc_address: c.osc_address.clone(),
                osc_args: c.osc_args.join("\n"),
                payload: c.payload.clone(),
                notes: c.notes.clone(),
                color: c.color.clone(),
                triggers: c.triggers.clone(),
            })
            .collect(),
        fixtures: l
            .fixtures
            .iter()
            .map(|f| FixtureRecord {
                id: f.id.clone(),
                name: f.name.clone(),
                protocol: f.protocol.clone(),
                universe: f.universe,
                host: f.host.clone(),
                address: f.address,
                attrs: f.attrs.clone(),
                group: f.group.clone(),
                plot_x_mm: f.plot_x_mm,
                plot_y_mm: f.plot_y_mm,
            })
            .collect(),
        servers: l
            .servers
            .iter()
            .map(|v| ServerRecord {
                id: v.id.clone(),
                kind: v.kind.clone(),
                name: v.name.clone(),
                host: v.host.clone(),
                port: v.port,
                osc_port: v.osc_port,
                universe: v.universe,
                elements: if v.elements.trim().is_empty() {
                    "[]".into()
                } else {
                    v.elements.clone()
                },
            })
            .collect(),
    })
}

/// What must hold before saving. Patch and channel problems do not block a
/// save (they are listed and the cue is refused when it runs, like Flashback).
pub fn check_saveable(l: &CueListDto) -> Result<(), AppError> {
    for c in &l.cues {
        if c.kind == "light" && !matches!(c.protocol.as_str(), "sacn" | "artnet") {
            return Err(AppError::Rules(format!(
                "cue {} : choisissez sACN ou Art-Net pour une cue lumi\u{e8}re",
                c.id
            )));
        }
    }
    Ok(())
}

pub use cablepath_app_dto::showcontrol::fixtures;
use cablepath_app_dto::showcontrol::spec;

/// Cues for the `showctl` engine. Unknown kinds or protocols are refused.
pub fn engine_cues(l: &CueListDto) -> Result<Vec<Cue>, AppError> {
    cablepath_app_dto::showcontrol::engine_cues(l).map_err(AppError::Rules)
}

/// Why group `id` cannot run as set up.
fn group_problems(l: &CueListDto, id: i64, g: &cablepath_showctl::stage::Group) -> Vec<String> {
    let members: Vec<&CueDto> = l
        .cues
        .iter()
        .filter(|o| o.id != id && g.children.iter().any(|m| i64::from(*m) == o.id))
        .collect();
    if members.is_empty() {
        return vec!["le groupe ne contient aucune cue".into()];
    }
    let mut out = Vec::new();
    for m in &members {
        if m.kind == "group" {
            out.push(format!(
                "cue {} : un groupe ne peut pas contenir un groupe",
                m.number
            ));
        }
        let elsewhere = l.cues.iter().any(|o| {
            o.kind == "group"
                && o.id != id
                && cablepath_app_dto::showcontrol::group_cue(&o.payload)
                    .is_ok_and(|x| x.children.iter().any(|c| i64::from(*c) == m.id))
        });
        if elsewhere {
            out.push(format!("cue {} : d\u{e9}j\u{e0} dans un autre groupe", m.number));
        }
    }
    // One after the other needs to know when each one ends: the player does not report it.
    if g.mode == cablepath_showctl::stage::GroupMode::Sequence {
        let open = ["media", "lower_third", "still", "text", "timer"];
        for m in members.iter().take(members.len() - 1) {
            let known = match cablepath_app_dto::showcontrol::engine_cues(&CueListDto {
                cues: vec![(*m).clone()],
                ..CueListDto::default()
            }) {
                Ok(c) => c.first().is_some_and(|c| c.run_ms() > 0),
                Err(_) => true,
            };
            if open.contains(&m.kind.as_str()) && !known {
                out.push(format!(
                    "cue {} : dur\u{e9}e inconnue, donnez-lui une fin pour encha\u{ee}ner",
                    m.number
                ));
            }
        }
    }
    out
}

/// Problems with the patch and with each cue, in list order.
pub fn problems(l: &CueListDto) -> Vec<CueProblemDto> {
    let patch = fixtures(l);
    let mut out: Vec<CueProblemDto> = cablepath_showctl::validate(&patch)
        .into_iter()
        .map(|p| CueProblemDto {
            cue_id: None,
            fixture_id: Some(p.fixture_id),
            level: if p.level == ProblemLevel::Bad {
                "bad"
            } else {
                "warn"
            }
            .into(),
            text: p.text,
        })
        .collect();
    for c in &l.cues {
        let mut bad = |text: String| {
            out.push(CueProblemDto {
                cue_id: Some(c.id),
                fixture_id: None,
                level: "bad".into(),
                text,
            })
        };
        if let Err(e) = cablepath_showctl::trigger::parse_list(&c.triggers) {
            bad(e);
        }
        match c.kind.as_str() {
            "light" => match spec(&c.protocol, c.universe, &c.host) {
                None => bad("protocole ou univers illisible".into()),
                Some(s) if !s.valid() => {
                    bad(format!("l\u{2019}univers {} est hors limites", c.universe))
                }
                Some(s) => {
                    if let Err(e) = cablepath_showctl::resolve(&c.channels, &patch, &s) {
                        bad(e.to_string());
                    }
                }
            },
            "osc" if !c.osc_address.starts_with('/') => {
                bad("l\u{2019}adresse OSC doit commencer par /".into())
            }
            "memo" | "wait" | "osc" => {}
            "server" => match cablepath_app_dto::showcontrol::server_items(&c.payload) {
                Err(e) => bad(e),
                Ok(items) if items.is_empty() => bad("aucune action serveur".into()),
                Ok(items) => {
                    for it in items {
                        if !l.servers.iter().any(|v| v.id == it.server) {
                            bad(format!(
                                "le serveur de \u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}existe plus",
                                it.element.label
                            ));
                        }
                    }
                }
            },
            "goto" => match cablepath_app_dto::showcontrol::goto_target(&c.payload) {
                Err(e) => bad(e),
                Ok(t)
                    if !l
                        .cues
                        .iter()
                        .any(|o| o.number.trim().eq_ignore_ascii_case(t.trim())) =>
                {
                    bad(format!(
                        "GO TO : aucune cue num\u{e9}rot\u{e9}e \u{ab}\u{a0}{t}\u{a0}\u{bb}"
                    ))
                }
                Ok(_) => {}
            },
            "media" => match cablepath_app_dto::showcontrol::media_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(m) => {
                    if let Some(p) = m.problem() {
                        bad(p);
                    } else if !std::path::Path::new(m.file.trim()).is_file() {
                        // Like QLab's "missing file": the cue cannot play until it is found again.
                        bad(format!(
                            "fichier m\u{e9}dia introuvable : {}",
                            m.file.trim()
                        ));
                    }
                }
            },
            "control" => match cablepath_app_dto::showcontrol::control_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(k) => {
                    if let Some(p) = k.problem() {
                        bad(p);
                    } else if k.op == cablepath_showctl::control::ControlOp::Start
                        && l.cues.iter().any(|o| {
                            o.kind == "group"
                                && o.number.trim().eq_ignore_ascii_case(k.target.trim())
                        })
                    {
                        bad("D\u{e9}marrer ne vise pas un groupe : utilisez Aller \u{e0}".into());
                    } else if !l.cues.iter().any(|o| {
                        o.id != c.id
                            && matches!(o.kind.as_str(), "media" | "lower_third" | "still" | "text" | "timer" | "group")
                            && o.number.trim().eq_ignore_ascii_case(k.target.trim())
                    }) {
                        bad(format!(
                            "aucune cue m\u{e9}dia ou graphique num\u{e9}rot\u{e9}e \u{ab}\u{a0}{}\u{a0}\u{bb}",
                            k.target
                        ));
                    }
                }
            },
            "lower_third" => match cablepath_app_dto::showcontrol::lower_third_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(l) => {
                    if let Some(p) = l.problem() {
                        bad(p);
                    }
                }
            },
            "still" => match cablepath_app_dto::showcontrol::still_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(st) => {
                    if let Some(p) = st.problem() {
                        bad(p);
                    } else if let Some(p) = still_file_problem(st.file.trim()) {
                        bad(p);
                    }
                }
            },
            "slide" => match cablepath_app_dto::showcontrol::slide_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(s) => {
                    if let Some(p) = s.problem() {
                        bad(p);
                    } else if !std::path::Path::new(s.file.trim()).is_file() {
                        bad(format!("image de diapo introuvable : {}", s.file.trim()));
                    }
                }
            },
            "text" => match cablepath_app_dto::showcontrol::text_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(t) => {
                    if let Some(p) = t.problem() {
                        bad(p);
                    }
                }
            },
            "timer" => match cablepath_app_dto::showcontrol::timer_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(t) => {
                    if let Some(p) = t.problem() {
                        bad(p);
                    }
                }
            },
            "fade" => match cablepath_app_dto::showcontrol::fade_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(f) => {
                    if let Some(p) = f.problem() {
                        bad(p);
                    } else if !l.cues.iter().any(|o| {
                        o.id != c.id
                            && matches!(
                                o.kind.as_str(),
                                "media" | "lower_third" | "still" | "text" | "timer" | "group"
                            )
                            && o.number.trim().eq_ignore_ascii_case(f.target.trim())
                    }) {
                        bad(format!(
                            "aucune cue m\u{e9}dia ou graphique num\u{e9}rot\u{e9}e \u{ab}\u{a0}{}\u{a0}\u{bb}",
                            f.target
                        ));
                    }
                }
            },
            "group" => match cablepath_app_dto::showcontrol::group_cue(&c.payload) {
                Err(e) => bad(e),
                Ok(g) => {
                    for text in group_problems(l, c.id, &g) {
                        bad(text);
                    }
                }
            },
            "countdown" => {
                if let Err(e) = cablepath_app_dto::showcontrol::countdown_to(&c.payload) {
                    bad(e);
                }
            }
            k => bad(format!("type inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}")),
        }
    }
    out
}

/// What a still's PNG looks like: size and transparency, read from the start of
/// the file, or the French reason it cannot be read (missing, not a PNG).
pub fn still_file_info(path: &str) -> Result<cablepath_showctl::graphics::PngInfo, String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path)
        .map_err(|_| format!("fichier PNG introuvable : {path}"))?;
    // Chunk headers up to the pixels sit at the start; 64 KiB is plenty.
    let mut head = Vec::new();
    f.by_ref()
        .take(65_536)
        .read_to_end(&mut head)
        .map_err(|_| format!("fichier PNG illisible : {path}"))?;
    cablepath_showctl::graphics::png_info(&head).map_err(|e| format!("{path} : {e}"))
}

/// What blocks a still: its file is missing or is not a PNG. A PNG without
/// transparency is allowed (the Stills page says so).
pub fn still_file_problem(path: &str) -> Option<String> {
    still_file_info(path).err()
}
