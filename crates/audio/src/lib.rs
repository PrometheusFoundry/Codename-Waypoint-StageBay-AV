//! Console control core (Audio workspace, slice 1). Pure: no clock, no I/O,
//! no sockets. The caller sends the datagrams this crate builds and feeds the
//! datagrams it receives back in.
//!
//! Protocol: the OSC dialect of the Behringer X32/M32 and X Air families as
//! published in the community protocol notes. UNVERIFIED against a real
//! console until a manual acceptance on hardware is recorded.

pub mod fader;
pub mod osc;
pub mod proc;
#[cfg(feature = "serde")]
pub mod scene;
pub mod strip;

pub use fader::{db_to_level, level_to_db};
pub use osc::{Arg, Message};
pub use proc::{Band, BandKind, Dyn, Gate, Proc};
pub use strip::{Bank, Kind, Strip};
