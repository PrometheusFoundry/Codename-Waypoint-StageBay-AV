//! Smode through its HTTP API, which Mubeen's bridge script imitates inside
//! Smode Community (port 8081; Ultimate and Studio use 8080).
//!
//! Routes and answers are read from the bridge note ("Pont Smode", bridge
//! version 16), which is his own code: `GET /api/live/contents`,
//! `POST /api/live/animations/{uuid}/trigger?state=play|pause|reset|finalize`,
//! `PATCH /api/live/objects/{uuid}[?variablePath=activation]` with `{"value":..}`.
//! Whether Smode Ultimate's own server accepts the same calls is UNVERIFIED.
//! Nothing here was run against Smode or the bridge.

use super::{Action, Browse, Element, ElementKind, HttpRequest, Method, Order};
use serde_json::Value;

/// The empty uuid the bridge uses for "none".
pub const ZERO: &str = "00000000-0000-0000-0000-000000000000";

pub fn browse_request() -> HttpRequest {
    HttpRequest {
        method: Method::Get,
        path: "/api/live/contents".into(),
        body: None,
    }
}

/// Answers `online` to a successful call to this route.
pub fn version_request() -> HttpRequest {
    HttpRequest {
        method: Method::Get,
        path: "/api/live/softwareVersion".into(),
        body: None,
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Read `GET /api/live/contents`.
///
/// A scene or timeline entry gives a `Scene` (when it has a uuid) and a
/// `Timeline` (when it has an animation uuid); its markers and parameter
/// states become `Marker` and `State` elements; each Parameter Bank's
/// parameters become `Parameter` elements. Entries with no uuid are skipped.
pub fn parse_contents(json: &str) -> Result<Browse, String> {
    let v: Value =
        serde_json::from_str(json).map_err(|e| format!("r\u{e9}ponse Smode illisible : {e}"))?;
    let entries = v
        .as_array()
        .ok_or("r\u{e9}ponse Smode inattendue : une liste est attendue")?;
    let mut out = Vec::new();
    for entry in entries {
        let label = s(entry, "label");
        let uuid = s(entry, "uuid");
        let anim = s(entry, "animationUuid");
        let has = |x: &str| !x.is_empty() && x != ZERO;
        if has(&uuid) {
            out.push(Element::new(ElementKind::Scene, &uuid, &label));
        }
        if has(&anim) {
            out.push(Element::new(ElementKind::Timeline, &anim, &label));
        }
        for a in entry
            .get("actions")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let id = s(a, "uuid");
            if !has(&id) {
                continue;
            }
            let kind = match s(a, "class").as_str() {
                "TimeMarker" => ElementKind::Marker,
                "ParametersState" => ElementKind::State,
                _ => continue,
            };
            let mut e = Element::new(kind, &id, &s(a, "label"));
            let parent = s(a, "parentLabel");
            e.parent = if parent.is_empty() {
                label.clone()
            } else {
                parent
            };
            e.parent_uuid = s(a, "parentUuid");
            out.push(e);
        }
        for bank in entry
            .get("parameterBanks")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let bank_label = s(bank, "label");
            for p in bank
                .get("parameters")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let id = s(p, "uuid");
                if !has(&id) {
                    continue;
                }
                let mut e = Element::new(ElementKind::Parameter, &id, &s(p, "label"));
                e.parent = bank_label.clone();
                e.parent_uuid = s(bank, "uuid");
                e.duration_s = p
                    .get("length")
                    .and_then(Value::as_f64)
                    .filter(|d| d.is_finite() && *d > 0.0);
                out.push(e);
            }
        }
    }
    Ok(Browse { elements: out })
}

fn trigger(uuid: &str, state: Option<&str>) -> Order {
    let q = state.map(|s| format!("?state={s}")).unwrap_or_default();
    Order::Http(HttpRequest {
        method: Method::Post,
        path: format!("/api/live/animations/{uuid}/trigger{q}"),
        body: None,
    })
}

fn patch(uuid: &str, variable: Option<&str>, value: &str) -> Order {
    let q = variable
        .map(|v| format!("?variablePath={v}"))
        .unwrap_or_default();
    Order::Http(HttpRequest {
        method: Method::Patch,
        path: format!("/api/live/objects/{uuid}{q}"),
        body: Some(format!("{{\"value\":{value}}}")),
    })
}

/// Orders for an element found on the server.
///
/// - Timeline: ON plays, PAUSE pauses, RESET goes back to the start, OFF pauses
///   then resets.
/// - Scene: ON and OFF set its activation.
/// - Marker and parameter state: ON triggers; OFF does nothing (what is not
///   written keeps going).
/// - Parameter: ON plays its clip, OFF pauses it, a value is written.
pub fn orders(e: &Element, a: &Action) -> Result<Vec<Order>, String> {
    let id = &e.uuid;
    match (e.kind, a) {
        (ElementKind::Timeline, Action::On) => Ok(vec![trigger(id, Some("play"))]),
        (ElementKind::Timeline, Action::Pause) => Ok(vec![trigger(id, Some("pause"))]),
        (ElementKind::Timeline, Action::Reset) => Ok(vec![trigger(id, Some("reset"))]),
        (ElementKind::Timeline, Action::Off) => {
            Ok(vec![trigger(id, Some("pause")), trigger(id, Some("reset"))])
        }
        (ElementKind::Scene, Action::On) => Ok(vec![patch(id, Some("activation"), "true")]),
        (ElementKind::Scene, Action::Off) => Ok(vec![patch(id, Some("activation"), "false")]),
        (ElementKind::Marker | ElementKind::State, Action::On) => Ok(vec![trigger(id, None)]),
        (ElementKind::Marker | ElementKind::State, Action::Off | Action::Reset) => Ok(Vec::new()),
        (ElementKind::Parameter, Action::On) => Ok(vec![trigger(id, Some("play"))]),
        (ElementKind::Parameter, Action::Off | Action::Pause) => {
            Ok(vec![trigger(id, Some("pause"))])
        }
        (ElementKind::Parameter, Action::Reset) => Ok(vec![trigger(id, Some("reset"))]),
        (ElementKind::Parameter, Action::Value(v)) if v.is_finite() => {
            Ok(vec![patch(id, None, &format!("{v}"))])
        }
        _ => Err(format!(
            "cette action n\u{2019}existe pas pour \u{ab}\u{a0}{}\u{a0}\u{bb} dans Smode",
            e.label
        )),
    }
}

/// Smode over OSC (port 9000): a timeline typed in by hand with an address such
/// as `/bg/ocean`. The app sends `address/play 1`, `/stop 1` and `/pause 1`.
/// There is no browse and no feedback.
pub fn osc_orders(address: &str, a: &Action) -> Result<Vec<Order>, String> {
    if !address.starts_with('/') || address.len() < 2 || address.contains(char::is_whitespace) {
        return Err(format!(
            "adresse OSC \u{ab}\u{a0}{address}\u{a0}\u{bb} invalide : elle doit commencer par /"
        ));
    }
    let word = match a {
        Action::On => "play",
        Action::Off | Action::Reset => "stop",
        Action::Pause => "pause",
        Action::Value(_) => {
            return Err("Smode en OSC n\u{2019}a que play, stop et pause".into());
        }
    };
    Ok(vec![Order::Osc {
        address: format!("{}/{word}", address.trim_end_matches('/')),
        args: vec!["1".into()],
    }])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servers::{ElementRef, Item, ServerKind, orders as route};

    // Shape of the bridge's /api/live/contents (bridge note, route "contents").
    const CONTENTS: &str = r#"[
      {"uuid": "sc-1", "label": "Scene A", "animationUuid": "tl-1", "activation": true,
       "actions": [
         {"uuid": "mk-1~0", "label": "Drop", "class": "TimeMarker", "parentUuid": "tl-1"}
       ], "timecode": false},
      {"uuid": "00000000-0000-0000-0000-000000000000", "label": "Loose", "animationUuid": "tl-2",
       "actions": []},
      {"uuid": "00000000-0000-0000-0000-000000000000", "label": "Bank 1",
       "animationUuid": "00000000-0000-0000-0000-000000000000",
       "actions": [
         {"uuid": "st-1", "label": "Day", "class": "ParametersState",
          "parentUuid": "pb-1", "parentLabel": "Bank 1"}
       ],
       "parameterBanks": [{"uuid": "pb-1", "label": "Bank 1", "parameters": [
         {"uuid": "pp-1", "label": "Ocean", "length": 62.5},
         {"uuid": "pp-2", "label": "Level"}
       ]}]}
    ]"#;

    fn el(kind: ElementKind, uuid: &str) -> Element {
        Element::new(kind, uuid, "x")
    }

    fn http(o: &Order) -> (&'static str, &str, Option<&str>) {
        match o {
            Order::Http(r) => (r.method.as_str(), r.path.as_str(), r.body.as_deref()),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn contents_become_scenes_timelines_markers_states_and_parameters() {
        let b = parse_contents(CONTENTS).unwrap();
        let got: Vec<_> = b
            .elements
            .iter()
            .map(|e| (e.kind, e.uuid.as_str(), e.label.as_str(), e.parent.as_str()))
            .collect();
        assert_eq!(
            got,
            vec![
                (ElementKind::Scene, "sc-1", "Scene A", ""),
                (ElementKind::Timeline, "tl-1", "Scene A", ""),
                (ElementKind::Marker, "mk-1~0", "Drop", "Scene A"),
                (ElementKind::Timeline, "tl-2", "Loose", ""),
                (ElementKind::State, "st-1", "Day", "Bank 1"),
                (ElementKind::Parameter, "pp-1", "Ocean", "Bank 1"),
                (ElementKind::Parameter, "pp-2", "Level", "Bank 1"),
            ]
        );
        assert_eq!(b.elements[5].duration_s, Some(62.5));
        assert_eq!(b.elements[6].duration_s, None);
    }

    #[test]
    fn unreadable_answers_are_refused() {
        assert!(parse_contents("{").is_err());
        assert!(parse_contents("{}").is_err());
        assert!(parse_contents("[]").unwrap().elements.is_empty());
    }

    #[test]
    fn timeline_orders() {
        let t = el(ElementKind::Timeline, "tl-1");
        assert_eq!(
            http(&orders(&t, &Action::On).unwrap()[0]),
            ("POST", "/api/live/animations/tl-1/trigger?state=play", None)
        );
        let off = orders(&t, &Action::Off).unwrap();
        assert_eq!(off.len(), 2);
        assert_eq!(
            http(&off[0]).1,
            "/api/live/animations/tl-1/trigger?state=pause"
        );
        assert_eq!(
            http(&off[1]).1,
            "/api/live/animations/tl-1/trigger?state=reset"
        );
        assert!(orders(&t, &Action::Value(1.0)).is_err());
    }

    #[test]
    fn scene_marker_state_and_parameter_orders() {
        assert_eq!(
            http(&orders(&el(ElementKind::Scene, "sc-1"), &Action::On).unwrap()[0]),
            (
                "PATCH",
                "/api/live/objects/sc-1?variablePath=activation",
                Some("{\"value\":true}")
            )
        );
        assert_eq!(
            http(&orders(&el(ElementKind::Marker, "mk-1~0"), &Action::On).unwrap()[0]),
            ("POST", "/api/live/animations/mk-1~0/trigger", None)
        );
        assert!(
            orders(&el(ElementKind::State, "st-1"), &Action::Off)
                .unwrap()
                .is_empty(),
            "what is not written keeps going"
        );
        assert_eq!(
            http(&orders(&el(ElementKind::Parameter, "pp-2"), &Action::Value(0.5)).unwrap()[0]),
            ("PATCH", "/api/live/objects/pp-2", Some("{\"value\":0.5}"))
        );
        assert!(
            orders(
                &el(ElementKind::Parameter, "pp-2"),
                &Action::Value(f64::NAN)
            )
            .is_err()
        );
    }

    #[test]
    fn routing_goes_through_the_lookup() {
        let b = parse_contents(CONTENTS).unwrap();
        let it = |uuid: &str| Item {
            server: "s".into(),
            element: ElementRef {
                kind: ElementKind::Timeline,
                uuid: uuid.into(),
                label: "Scene A".into(),
                parent: String::new(),
            },
            action: Action::On,
        };
        assert!(route(ServerKind::Smode, &it("tl-1"), &b).is_ok());
        assert!(
            route(ServerKind::Smode, &it("tl-9"), &b)
                .unwrap_err()
                .starts_with("INTROUVABLE")
        );
    }

    #[test]
    fn osc_timelines() {
        assert_eq!(
            osc_orders("/bg/ocean", &Action::On).unwrap(),
            vec![Order::Osc {
                address: "/bg/ocean/play".into(),
                args: vec!["1".into()]
            }]
        );
        assert!(
            matches!(&osc_orders("/bg/ocean/", &Action::Off).unwrap()[0],
            Order::Osc { address, .. } if address == "/bg/ocean/stop")
        );
        assert!(osc_orders("bg", &Action::On).is_err());
        assert!(osc_orders("/", &Action::On).is_err());
        assert!(osc_orders("/a b", &Action::On).is_err());
        assert!(osc_orders("/a", &Action::Value(1.0)).is_err());
    }
}

/// The Python script I MISS CUE users paste into a Smode "Python Script" element: an HTTP
/// bridge on port 8081 that imitates the HTTP API of Smode editions that have no server. It is
/// the author's own script (version 16), copied unchanged; StageBay never runs it.
pub const BRIDGE_SCRIPT: &str = include_str!("../../data/smode-bridge.py");

#[cfg(test)]
mod bridge_tests {
    use super::BRIDGE_SCRIPT;

    #[test]
    fn bridge_script_is_the_shipped_text() {
        assert!(BRIDGE_SCRIPT.starts_with("# I MISS CUE - PONT HTTP POUR SMODE"));
        assert!(BRIDGE_SCRIPT.contains("BRIDGE_VERSION = 16"));
        assert!(BRIDGE_SCRIPT.contains("PORT = 8081"));
    }
}
