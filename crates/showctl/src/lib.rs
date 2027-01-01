//! Show control core (ADR-0009, slice 1). Pure: no clock, no I/O, no network,
//! except [`wire`], the lighting output, which the screens do not contain.
//! The caller passes `now_ms` and sends the frames and actions this crate
//! returns. Lighting logic is ported from Flashback Player (Mubeen's own
//! code); packet layouts come from the public Art-Net and E1.31 specifications
//! and are UNVERIFIED against real lighting equipment.
//!
//! Messages are French, like the other core crates.

pub mod channels;
pub mod command;
pub mod control;
pub mod cue_meta;
pub mod cues;
pub mod dmx;
pub mod dmxin;
pub mod graphics;
pub mod slides;
pub mod stage;
pub mod lights;
pub mod live;
pub mod media;
pub mod media_props;
pub mod osc;
pub mod oscin;
pub mod patch;
pub mod servers;
pub mod trigger;
#[cfg(not(target_arch = "wasm32"))]
pub mod wire;

pub use channels::{Levels, parse_channels};
pub use cues::{Continue, Cue, CueKind, Engine, Fired, Played, RunView, Segment};
pub use lights::{Frame, Lights};
pub use patch::{Fixture, Group, Problem, ProblemLevel, Protocol, UniverseSpec, resolve, validate};

/// Why a channel or patch expression was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShowError {
    NoChannels,
    BadToken(String),
    ChannelRange(String),
    BadLevel(String),
    OpenQuote,
    NoFixture(String),
    BadFixture(String),
    NoAttr {
        fixture: String,
        attr: String,
        have: String,
    },
}

impl std::fmt::Display for ShowError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoChannels => write!(f, "Aucun canal"),
            Self::BadToken(t) => write!(
                f,
                "\u{ab}\u{a0}{t}\u{a0}\u{bb} n\u{2019}est pas canal=niveau (par exemple 1=255, 2-4=50%, 10=full)"
            ),
            Self::ChannelRange(t) => write!(
                f,
                "Les canaux vont de 1 \u{e0} 512 (\u{ab}\u{a0}{t}\u{a0}\u{bb})"
            ),
            Self::BadLevel(t) => write!(
                f,
                "Niveau hors limites (\u{ab}\u{a0}{t}\u{a0}\u{bb}) : 0 \u{e0} 255, un pourcentage jusqu\u{2019}\u{e0} 100%, full ou off"
            ),
            Self::OpenQuote => write!(f, "Un guillemet n\u{2019}est pas ferm\u{e9}"),
            Self::NoFixture(n) => write!(
                f,
                "Aucun projecteur nomm\u{e9} \u{ab}\u{a0}{n}\u{a0}\u{bb} dans le patch"
            ),
            Self::BadFixture(n) => write!(
                f,
                "Le projecteur \u{ab}\u{a0}{n}\u{a0}\u{bb} a un probl\u{e8}me dans le patch"
            ),
            Self::NoAttr {
                fixture,
                attr,
                have,
            } => write!(
                f,
                "Le projecteur \u{ab}\u{a0}{fixture}\u{a0}\u{bb} n\u{2019}a pas \u{ab}\u{a0}{attr}\u{a0}\u{bb} (il a {have})"
            ),
        }
    }
}

impl std::error::Error for ShowError {}
