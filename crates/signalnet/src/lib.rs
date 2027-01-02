//! Signal and Control Engine core (ADR-0019), slice 1: NDI source discovery
//! and the map from sources to destinations.
//!
//! Pure and offline: no sockets, no clock, no vendor SDK. The caller sends the
//! mDNS query (`ndi_query`) and hands the reply bytes to `parse_ndi_sources`.
//! Discovery here only says what a source *announced*. A source is never
//! "connected" or "live" until a transport (a later slice) proves it.

pub mod audiomap;
pub mod mdns;
pub mod output;
pub mod present;
pub mod routes;

pub use mdns::{NDI_SERVICE, NdiSource, ndi_query, parse_ndi_sources};
pub use audiomap::{AudioMap, OutputChannel};
pub use output::{Assignment, Monitor, OutputPlan, OutputState, plan_outputs};
pub use routes::{Destination, DestinationKind, Finding, Route, RouteBook, check_routes};
