//! Output plan (ADR-0019 slice 6): which routed source may be sent to which
//! computer monitor, and why not when it may not.
//!
//! Pure. It does not open a window or receive a frame; the full-rate output
//! itself is a later slice. A plan is `Ready` only when the route, the source
//! announcement and the monitor assignment all agree. Nothing is guessed: a
//! destination with no monitor assigned gets no monitor picked for it.

use crate::mdns::NdiSource;
use crate::routes::{Destination, DestinationKind, Route};

/// A monitor the computer reports. `id` is stable enough to be saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Monitor {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
}

/// The operator's choice: this destination is shown on this monitor.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Assignment {
    pub destination: String,
    pub monitor: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutputState {
    /// Route, announced source and monitor all present: may be sent.
    Ready { source: String, monitor: String },
    /// The destination has no route.
    NoRoute,
    /// The destination is not a kind a computer monitor can stand for
    /// (LED processor, recorder, audio input).
    NotAScreen,
    /// The routed source was not announced on the network.
    SourceNotSeen { source: String },
    /// No monitor was assigned to the destination.
    NoMonitor,
    /// The assigned monitor is not connected now.
    MonitorMissing { monitor: String },
    /// Another destination already uses this monitor.
    MonitorTaken { monitor: String, other: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutputPlan {
    pub destination: String,
    pub state: OutputState,
}

fn sendable(kind: DestinationKind) -> bool {
    matches!(
        kind,
        DestinationKind::Screen | DestinationKind::ConfidenceMonitor | DestinationKind::Projector
    )
}

/// One plan per destination, in the order of `destinations`.
pub fn plan_outputs(
    destinations: &[Destination],
    routes: &[Route],
    assignments: &[Assignment],
    monitors: &[Monitor],
    seen: &[NdiSource],
) -> Vec<OutputPlan> {
    let mut claimed: Vec<(&str, &str)> = Vec::new(); // (monitor, destination)
    let mut out = Vec::with_capacity(destinations.len());
    for d in destinations {
        let state = if !sendable(d.kind) {
            OutputState::NotAScreen
        } else if let Some(r) = routes.iter().find(|r| r.destination == d.id) {
            if !seen.iter().any(|s| s.name == r.source) {
                OutputState::SourceNotSeen {
                    source: r.source.clone(),
                }
            } else if let Some(a) = assignments.iter().find(|a| a.destination == d.id) {
                if !monitors.iter().any(|m| m.id == a.monitor) {
                    OutputState::MonitorMissing {
                        monitor: a.monitor.clone(),
                    }
                } else if let Some((_, other)) =
                    claimed.iter().find(|(m, _)| *m == a.monitor.as_str())
                {
                    OutputState::MonitorTaken {
                        monitor: a.monitor.clone(),
                        other: (*other).to_owned(),
                    }
                } else {
                    claimed.push((a.monitor.as_str(), d.id.as_str()));
                    OutputState::Ready {
                        source: r.source.clone(),
                        monitor: a.monitor.clone(),
                    }
                }
            } else {
                OutputState::NoMonitor
            }
        } else {
            OutputState::NoRoute
        };
        out.push(OutputPlan {
            destination: d.id.clone(),
            state,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(id: &str, kind: DestinationKind) -> Destination {
        Destination {
            id: id.into(),
            name: id.into(),
            kind,
        }
    }
    fn src(name: &str) -> NdiSource {
        NdiSource {
            name: name.into(),
            host: "h.local".into(),
            port: 5961,
            addresses: vec![],
            txt: Default::default(),
        }
    }
    fn mon(id: &str) -> Monitor {
        Monitor {
            id: id.into(),
            name: id.into(),
            width: 1920,
            height: 1080,
        }
    }
    fn route(s: &str, d: &str) -> Route {
        Route {
            source: s.into(),
            destination: d.into(),
        }
    }
    fn assign(d: &str, m: &str) -> Assignment {
        Assignment {
            destination: d.into(),
            monitor: m.into(),
        }
    }
    fn state(p: &[OutputPlan], d: &str) -> OutputState {
        p.iter().find(|x| x.destination == d).unwrap().state.clone()
    }

    #[test]
    fn ready_only_when_all_three_agree() {
        let p = plan_outputs(
            &[dest("s", DestinationKind::Screen)],
            &[route("CAM1", "s")],
            &[assign("s", "m1")],
            &[mon("m1")],
            &[src("CAM1")],
        );
        assert_eq!(
            state(&p, "s"),
            OutputState::Ready {
                source: "CAM1".into(),
                monitor: "m1".into()
            }
        );
    }

    #[test]
    fn each_missing_piece_has_its_own_reason() {
        let d = [
            dest("a", DestinationKind::Screen),
            dest("b", DestinationKind::Screen),
            dest("c", DestinationKind::Screen),
            dest("d", DestinationKind::Screen),
            dest("led", DestinationKind::LedProcessor),
        ];
        let p = plan_outputs(
            &d,
            &[route("X", "a"), route("CAM1", "b"), route("CAM1", "c")],
            &[assign("b", "gone"), assign("a", "m1")],
            &[mon("m1")],
            &[src("CAM1")],
        );
        assert_eq!(
            state(&p, "a"),
            OutputState::SourceNotSeen { source: "X".into() }
        );
        assert_eq!(
            state(&p, "b"),
            OutputState::MonitorMissing {
                monitor: "gone".into()
            }
        );
        assert_eq!(state(&p, "c"), OutputState::NoMonitor);
        assert_eq!(state(&p, "d"), OutputState::NoRoute);
        assert_eq!(state(&p, "led"), OutputState::NotAScreen);
    }

    #[test]
    fn one_monitor_serves_one_destination() {
        let d = [
            dest("a", DestinationKind::Screen),
            dest("b", DestinationKind::Projector),
        ];
        let p = plan_outputs(
            &d,
            &[route("S", "a"), route("S", "b")],
            &[assign("a", "m1"), assign("b", "m1")],
            &[mon("m1")],
            &[src("S")],
        );
        assert!(matches!(state(&p, "a"), OutputState::Ready { .. }));
        assert_eq!(
            state(&p, "b"),
            OutputState::MonitorTaken {
                monitor: "m1".into(),
                other: "a".into()
            }
        );
    }
}
