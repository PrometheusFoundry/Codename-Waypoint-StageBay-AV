//! Mapping of the show control DTOs to `cablepath-showctl` types. Pure and
//! wasm-friendly: the backend and the screen both use it (ADR-0009).

use crate::{CueListDto, FixtureDto};
use cablepath_showctl::patch::{Protocol, UniverseSpec};
use cablepath_showctl::{Continue, Cue, CueKind, Fixture};

fn protocol(s: &str) -> Option<Protocol> {
    match s {
        "sacn" => Some(Protocol::Sacn),
        "artnet" => Some(Protocol::ArtNet),
        _ => None,
    }
}

/// A destination universe; `None` when the protocol or number cannot be read.
pub fn spec(protocol_s: &str, universe: i64, host: &str) -> Option<UniverseSpec> {
    Some(UniverseSpec {
        protocol: protocol(protocol_s)?,
        universe: u16::try_from(universe).ok()?,
        host: host.trim().into(),
    })
}

fn fixture(f: &FixtureDto) -> Fixture {
    Fixture {
        id: f.id.clone(),
        name: f.name.clone(),
        spec: spec(&f.protocol, f.universe, &f.host).unwrap_or(UniverseSpec {
            protocol: protocol(&f.protocol).unwrap_or(Protocol::Sacn),
            universe: u16::MAX,
            host: f.host.clone(),
        }),
        address: u16::try_from(f.address).unwrap_or(0),
        attrs: f.attrs.clone(),
    }
}

/// The patch as `showctl` fixtures. A fixture whose protocol or numbers cannot
/// be read becomes an out-of-range fixture, which `validate` then reports.
pub fn fixtures(l: &CueListDto) -> Vec<Fixture> {
    l.fixtures.iter().map(fixture).collect()
}

/// Cues for the `showctl` engine. Unknown kinds, protocols or ids are refused
/// with a French reason.
pub fn engine_cues(l: &CueListDto) -> Result<Vec<Cue>, String> {
    l.cues
        .iter()
        .map(|c| {
            let kind = match c.kind.as_str() {
                "memo" => CueKind::Memo,
                "wait" => CueKind::Wait,
                "light" => CueKind::Light {
                    spec: spec(&c.protocol, c.universe, &c.host)
                        .ok_or_else(|| format!("cue {} : univers ou protocole illisible", c.id))?,
                    channels: c.channels.clone(),
                    fade_ms: c.fade_ms,
                },
                "osc" => CueKind::Osc {
                    address: c.osc_address.clone(),
                    args: c.osc_args.clone(),
                },
                k => {
                    return Err(format!(
                        "cue {} : type inconnu \u{ab}\u{a0}{k}\u{a0}\u{bb}",
                        c.id
                    ));
                }
            };
            let cont = match c.cont.as_str() {
                "continue" => Continue::AutoContinue,
                "follow" => Continue::AutoFollow,
                _ => Continue::None,
            };
            Ok(Cue {
                id: u32::try_from(c.id)
                    .map_err(|_| format!("cue {} : identifiant illisible", c.id))?,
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
