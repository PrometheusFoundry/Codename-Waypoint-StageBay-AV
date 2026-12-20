//! Show control mapping (ADR-0009): cue list and lighting patch between the
//! DTOs the screen edits, the store records, and the `showctl` engine types.
//! Pure: no clock, no I/O.

use crate::AppError;
use cablepath_app_dto::{CueDto, CueListDto, CueProblemDto, FixtureDto};
use cablepath_project_store::{CueListRecord, CueRecord, FixtureRecord};
use cablepath_showctl::patch::{Protocol, UniverseSpec};
use cablepath_showctl::{Continue, Cue, CueKind, Fixture, ProblemLevel};

/// How long a stored cue runs once started: a light lasts its fade, memo and
/// wait their length, an OSC message is instant.
pub fn run_ms(c: &CueRecord) -> i64 {
    match c.kind.as_str() {
        "light" => c.fade_ms.max(0),
        "memo" | "wait" => c.duration_ms.max(0),
        _ => 0,
    }
}

pub fn to_dto(r: &CueListRecord) -> CueListDto {
    CueListDto {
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

fn protocol(s: &str) -> Option<Protocol> {
    match s {
        "sacn" => Some(Protocol::Sacn),
        "artnet" => Some(Protocol::ArtNet),
        _ => None,
    }
}

fn spec(protocol_s: &str, universe: i64, host: &str) -> Option<UniverseSpec> {
    Some(UniverseSpec {
        protocol: protocol(protocol_s)?,
        universe: u16::try_from(universe).ok()?,
        host: host.trim().into(),
    })
}

/// The patch as `showctl` fixtures. A fixture whose protocol or numbers cannot
/// be read becomes an out-of-range fixture, which `validate` then reports.
pub fn fixtures(l: &CueListDto) -> Vec<Fixture> {
    l.fixtures
        .iter()
        .map(|f| Fixture {
            id: f.id.clone(),
            name: f.name.clone(),
            spec: spec(&f.protocol, f.universe, &f.host).unwrap_or(UniverseSpec {
                protocol: protocol(&f.protocol).unwrap_or(Protocol::Sacn),
                universe: u16::MAX,
                host: f.host.clone(),
            }),
            address: u16::try_from(f.address).unwrap_or(0),
            attrs: f.attrs.clone(),
        })
        .collect()
}

/// Cues for the `showctl` engine. Unknown kinds or protocols are refused.
pub fn engine_cues(l: &CueListDto) -> Result<Vec<Cue>, AppError> {
    l.cues
        .iter()
        .map(|c| {
            let kind = match c.kind.as_str() {
                "memo" => CueKind::Memo,
                "wait" => CueKind::Wait,
                "light" => CueKind::Light {
                    spec: spec(&c.protocol, c.universe, &c.host).ok_or_else(|| {
                        AppError::Rules(format!("cue {} : univers ou protocole illisible", c.id))
                    })?,
                    channels: c.channels.clone(),
                    fade_ms: c.fade_ms,
                },
                "osc" => CueKind::Osc {
                    address: c.osc_address.clone(),
                    args: c.osc_args.clone(),
                },
                k => {
                    return Err(AppError::Rules(format!(
                        "cue {} : type inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}",
                        c.id
                    )));
                }
            };
            let cont = match c.cont.as_str() {
                "continue" => Continue::AutoContinue,
                "follow" => Continue::AutoFollow,
                _ => Continue::None,
            };
            Ok(Cue {
                id: u32::try_from(c.id).map_err(|_| {
                    AppError::Rules(format!("cue {} : identifiant illisible", c.id))
                })?,
                number: c.number.clone(),
                name: c.name.clone(),
                kind,
                duration_ms: c.duration_ms,
                pre_wait_ms: c.pre_wait_ms,
                post_wait_ms: c.post_wait_ms,
                cont,
                armed: c.armed,
            })
        })
        .collect()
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
            k => bad(format!("type inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}")),
        }
    }
    out
}
