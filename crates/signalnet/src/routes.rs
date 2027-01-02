//! Source-to-destination map. A route says *intent*: this destination should
//! show this source. `check_routes` compares intent with what discovery saw.
//! It reports; it never invents a source, and it never says "connected".

use crate::audiomap::AudioMap;
use crate::mdns::NdiSource;
use crate::output::Assignment;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DestinationKind {
    Screen,
    LedProcessor,
    Projector,
    ConfidenceMonitor,
    Recorder,
    AudioInput,
}

/// A place a source should land. Comes from the project (gear, LED wall).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Destination {
    pub id: String,
    pub name: String,
    pub kind: DestinationKind,
}

/// One routed pair. `source` is the NDI sender name as announced.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Route {
    pub source: String,
    pub destination: String,
}

/// The saved routes of a project. A destination holds at most one source.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct RouteBook {
    pub routes: Vec<Route>,
    /// Which computer monitor shows which destination (older documents have none).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub assignments: Vec<Assignment>,
    /// Sound channel map per source name (none = straight through).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub audio: BTreeMap<String, AudioMap>,
}

impl RouteBook {
    /// Parse and validate the stored JSON.
    pub fn parse(json: &str) -> Result<Self, String> {
        let book: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        for (i, r) in book.routes.iter().enumerate() {
            if r.source.trim().is_empty() || r.destination.trim().is_empty() {
                return Err("route sans source ou sans destination".into());
            }
            if book.routes[..i]
                .iter()
                .any(|o| o.destination == r.destination)
            {
                return Err(format!("deux sources pour {}", r.destination));
            }
        }
        for (i, a) in book.assignments.iter().enumerate() {
            if a.monitor.trim().is_empty() || a.destination.trim().is_empty() {
                return Err("monitor sans destination ou destination vide".into());
            }
            if book.assignments[..i]
                .iter()
                .any(|o| o.destination == a.destination)
            {
                return Err(format!("deux moniteurs pour {}", a.destination));
            }
        }
        for (source, map) in &book.audio {
            if !map.check(0).is_empty() {
                return Err(format!("carte de canaux invalide pour {source}"));
            }
        }
        Ok(book)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    /// Put `source` on `destination`; an empty source clears it.
    pub fn set(&mut self, destination: &str, source: &str) {
        self.routes.retain(|r| r.destination != destination);
        if !source.is_empty() {
            self.routes.push(Route {
                source: source.to_owned(),
                destination: destination.to_owned(),
            });
        }
    }

    /// Show `destination` on `monitor`; an empty monitor clears it.
    pub fn set_monitor(&mut self, destination: &str, monitor: &str) {
        self.assignments.retain(|a| a.destination != destination);
        if !monitor.is_empty() {
            self.assignments.push(Assignment {
                destination: destination.to_owned(),
                monitor: monitor.to_owned(),
            });
        }
    }

    /// Keep `map` for `source`; `None` goes back to straight through.
    pub fn set_audio(&mut self, source: &str, map: Option<AudioMap>) {
        match map {
            Some(m) => {
                self.audio.insert(source.to_owned(), m);
            }
            None => {
                self.audio.remove(source);
            }
        }
    }

    pub fn audio_of(&self, source: &str) -> Option<&AudioMap> {
        self.audio.get(source)
    }

    pub fn monitor_of(&self, destination: &str) -> Option<&str> {
        self.assignments
            .iter()
            .find(|a| a.destination == destination)
            .map(|a| a.monitor.as_str())
    }

    pub fn source_of(&self, destination: &str) -> Option<&str> {
        self.routes
            .iter()
            .find(|r| r.destination == destination)
            .map(|r| r.source.as_str())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The route names a destination that is not in the project.
    UnknownDestination { destination: String },
    /// The source was not announced on the network (yet).
    SourceNotSeen { source: String, destination: String },
    /// One destination has two sources: only one can be on it.
    DestinationHasTwoSources {
        destination: String,
        sources: Vec<String>,
    },
    /// A destination of the project has no route at all.
    DestinationUnrouted { destination: String },
    /// Two announced senders share one name (the route would be ambiguous).
    DuplicateSourceName { source: String },
}

/// Findings in a stable order. `seen` is the latest discovery result.
pub fn check_routes(
    destinations: &[Destination],
    routes: &[Route],
    seen: &[NdiSource],
) -> Vec<Finding> {
    let mut out = Vec::new();
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for s in seen {
        *counts.entry(s.name.as_str()).or_default() += 1;
    }
    for (name, n) in &counts {
        if *n > 1 {
            out.push(Finding::DuplicateSourceName {
                source: (*name).to_owned(),
            });
        }
    }
    let mut per_dest: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for r in routes {
        if !destinations.iter().any(|d| d.id == r.destination) {
            out.push(Finding::UnknownDestination {
                destination: r.destination.clone(),
            });
            continue;
        }
        if !counts.contains_key(r.source.as_str()) {
            out.push(Finding::SourceNotSeen {
                source: r.source.clone(),
                destination: r.destination.clone(),
            });
        }
        let v = per_dest.entry(r.destination.as_str()).or_default();
        if !v.contains(&r.source.as_str()) {
            v.push(r.source.as_str());
        }
    }
    for (dest, srcs) in &per_dest {
        if srcs.len() > 1 {
            out.push(Finding::DestinationHasTwoSources {
                destination: (*dest).to_owned(),
                sources: srcs.iter().map(|s| (*s).to_owned()).collect(),
            });
        }
    }
    for d in destinations {
        if !per_dest.contains_key(d.id.as_str()) && !routes.iter().any(|r| r.destination == d.id) {
            out.push(Finding::DestinationUnrouted {
                destination: d.id.clone(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dest(id: &str) -> Destination {
        Destination {
            id: id.into(),
            name: id.into(),
            kind: DestinationKind::Screen,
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
    fn route(s: &str, d: &str) -> Route {
        Route {
            source: s.into(),
            destination: d.into(),
        }
    }

    #[test]
    fn clean_map_has_no_findings() {
        let f = check_routes(&[dest("led")], &[route("CAM1", "led")], &[src("CAM1")]);
        assert!(f.is_empty());
    }

    #[test]
    fn missing_source_is_reported_not_invented() {
        let f = check_routes(&[dest("led")], &[route("CAM1", "led")], &[]);
        assert_eq!(
            f,
            vec![Finding::SourceNotSeen {
                source: "CAM1".into(),
                destination: "led".into()
            }]
        );
    }

    #[test]
    fn unknown_destination_and_unrouted_destination() {
        let f = check_routes(
            &[dest("a"), dest("b")],
            &[route("S", "zz"), route("S", "a")],
            &[src("S")],
        );
        assert!(f.contains(&Finding::UnknownDestination {
            destination: "zz".into()
        }));
        assert!(f.contains(&Finding::DestinationUnrouted {
            destination: "b".into()
        }));
        assert_eq!(f.len(), 2);
    }

    #[test]
    fn two_sources_on_one_destination() {
        let f = check_routes(
            &[dest("a")],
            &[route("S1", "a"), route("S2", "a"), route("S1", "a")],
            &[src("S1"), src("S2")],
        );
        assert_eq!(
            f,
            vec![Finding::DestinationHasTwoSources {
                destination: "a".into(),
                sources: vec!["S1".into(), "S2".into()]
            }]
        );
    }

    #[test]
    fn route_book_set_clear_and_round_trip() {
        let mut b = RouteBook::default();
        b.set("LED", "CAM1");
        b.set("LED", "CAM2");
        assert_eq!(b.source_of("LED"), Some("CAM2"));
        assert_eq!(RouteBook::parse(&b.to_json()).unwrap(), b);
        b.set("LED", "");
        assert!(b.routes.is_empty());
    }

    #[test]
    fn route_book_refuses_bad_documents() {
        for bad in [
            "not json",
            r#"{"routes":[{"source":"","destination":"a"}]}"#,
            r#"{"routes":[{"source":"x","destination":"a"},{"source":"y","destination":"a"}]}"#,
        ] {
            assert!(RouteBook::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn duplicate_sender_names_flagged() {
        let f = check_routes(&[], &[], &[src("X"), src("X")]);
        assert_eq!(f, vec![Finding::DuplicateSourceName { source: "X".into() }]);
    }

    #[test]
    fn monitor_assignments_round_trip_and_old_documents_still_load() {
        let mut b = RouteBook::default();
        b.set("LED", "CAM1");
        b.set_monitor("LED", "m1");
        b.set_monitor("LED", "m2");
        assert_eq!(b.monitor_of("LED"), Some("m2"));
        assert_eq!(RouteBook::parse(&b.to_json()).unwrap(), b);
        let old = RouteBook::parse(r#"{"routes":[{"source":"a","destination":"b"}]}"#).unwrap();
        assert!(old.assignments.is_empty());
        b.set_monitor("LED", "");
        assert!(b.assignments.is_empty());
        assert!(!b.to_json().contains("assignments"));
    }

    #[test]
    fn two_monitors_for_one_destination_refused() {
        let bad = r#"{"routes":[],"assignments":[{"destination":"a","monitor":"m1"},{"destination":"a","monitor":"m2"}]}"#;
        assert!(RouteBook::parse(bad).is_err());
    }

    #[test]
    fn audio_maps_round_trip_and_bad_ones_are_refused() {
        let mut b = RouteBook::default();
        b.set_audio("CAM1 (A)", Some(AudioMap::straight(2)));
        assert_eq!(RouteBook::parse(&b.to_json()).unwrap(), b);
        b.set_audio("CAM1 (A)", None);
        assert!(!b.to_json().contains("audio"));
        let bad =
            r#"{"routes":[],"audio":{"S":{"outputs":[{"name":"L","source":1,"gain_db":40.0}]}}}"#;
        assert!(RouteBook::parse(bad).is_err());
    }
}
