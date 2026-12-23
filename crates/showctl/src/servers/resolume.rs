//! Resolume Arena: read the composition, build REST orders and OSC backups.
//!
//! REST paths come from Resolume's published description
//! (`https://resolume.com/docs/restapi/swagger.yaml`, read 2026-12-22):
//! `GET /api/v1/composition`, `POST /composition/clips/by-id/{id}/connect`,
//! `POST /composition/columns/by-id/{id}/connect`,
//! `POST /composition/layers/by-id/{id}/clear`, `POST /composition/disconnect-all`.
//! A connect call with no body is a short click (connect, then release).
//! Reading the composition lists the layers, clips and columns of the deck in
//! front. NOT RUN against Arena.

use super::{Action, Browse, Element, ElementKind, HttpRequest, Method, Order};
use serde_json::Value;

/// Base of every REST path.
pub const API: &str = "/api/v1";

/// Prefix of the uuid of an element typed in for OSC-only use:
/// `osc:clip:LAYER:CLIP` or `osc:column:N` (1-based), or `osc:layer:N`.
pub const OSC_PREFIX: &str = "osc:";

/// Request that lists layers, clips and columns.
pub fn browse_request() -> HttpRequest {
    HttpRequest {
        method: Method::Get,
        path: format!("{API}/composition"),
        body: None,
    }
}

fn text(v: &Value) -> String {
    // Parameters read as `{ "value": "..." }`.
    v.get("value")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn id_of(v: &Value) -> Option<String> {
    v.get("id").and_then(Value::as_i64).map(|n| n.to_string())
}

/// Read `GET /composition`. Layers become `Layer` elements, their clips `Clip`
/// elements (parent: the layer), columns `Column` elements. Entries without an
/// id are skipped: they could not be followed later.
pub fn parse_composition(json: &str) -> Result<Browse, String> {
    let v: Value =
        serde_json::from_str(json).map_err(|e| format!("r\u{e9}ponse Resolume illisible : {e}"))?;
    if !v.is_object() || v.get("layers").is_none() && v.get("columns").is_none() {
        return Err("r\u{e9}ponse Resolume sans calques ni colonnes".into());
    }
    let mut out = Vec::new();
    for (i, col) in v
        .get("columns")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(id) = id_of(col) else { continue };
        let mut name = text(col.get("name").unwrap_or(&Value::Null));
        if name.is_empty() {
            name = format!("Colonne {}", i + 1);
        }
        out.push(Element::new(ElementKind::Column, &id, &name));
    }
    for (li, layer) in v
        .get("layers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(layer_id) = id_of(layer) else {
            continue;
        };
        let mut layer_name = text(layer.get("name").unwrap_or(&Value::Null));
        if layer_name.is_empty() {
            layer_name = format!("Calque {}", li + 1);
        }
        out.push(Element::new(ElementKind::Layer, &layer_id, &layer_name));
        for clip in layer
            .get("clips")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let Some(clip_id) = id_of(clip) else { continue };
            let name = text(clip.get("name").unwrap_or(&Value::Null));
            // An empty slot has no name and no media: not an element.
            if name.is_empty() {
                continue;
            }
            let mut e = Element::new(ElementKind::Clip, &clip_id, &name);
            e.parent = layer_name.clone();
            e.parent_uuid = layer_id.clone();
            out.push(e);
        }
    }
    Ok(Browse { elements: out })
}

fn post(path: String) -> Order {
    Order::Http(HttpRequest {
        method: Method::Post,
        path,
        body: None,
    })
}

/// Orders for an element found in the composition.
///
/// ON starts a clip or column. OFF on a clip clears its layer ("OFF clears its
/// layer"); OFF on a column disconnects every clip. Values and Pause do not
/// exist for Resolume elements here and are refused.
pub fn orders(e: &Element, a: &Action, browse: &Browse) -> Result<Vec<Order>, String> {
    let _ = browse;
    let (id, kind) = (&e.uuid, e.kind);
    match (kind, a) {
        (ElementKind::Clip, Action::On) => Ok(vec![post(format!(
            "{API}/composition/clips/by-id/{id}/connect"
        ))]),
        (ElementKind::Column, Action::On) => Ok(vec![post(format!(
            "{API}/composition/columns/by-id/{id}/connect"
        ))]),
        (ElementKind::Layer, Action::Off) | (ElementKind::Layer, Action::Reset) => Ok(vec![post(
            format!("{API}/composition/layers/by-id/{id}/clear"),
        )]),
        (ElementKind::Clip, Action::Off | Action::Reset) => {
            if e.parent_uuid.is_empty() {
                return Err(format!(
                    "le calque de \u{ab}\u{a0}{}\u{a0}\u{bb} est inconnu : impossible de l\u{2019}arr\u{ea}ter",
                    e.label
                ));
            }
            Ok(vec![post(format!(
                "{API}/composition/layers/by-id/{}/clear",
                e.parent_uuid
            ))])
        }
        (ElementKind::Column, Action::Off | Action::Reset) => {
            Ok(vec![post(format!("{API}/composition/disconnect-all"))])
        }
        (_, Action::On) => Err(format!(
            "ON n\u{2019}a pas de sens pour \u{ab}\u{a0}{}\u{a0}\u{bb} dans Resolume",
            e.label
        )),
        (_, Action::Value(_) | Action::Pause) => {
            Err("Resolume n\u{2019}accepte ici que ON et OFF (pas de valeur ni de pause)".into())
        }
        _ => Err(format!(
            "action impossible sur \u{ab}\u{a0}{}\u{a0}\u{bb}",
            e.label
        )),
    }
}

/// Parts of an OSC-only uuid: `("clip", [layer, clip])`, `("column", [n])`,
/// `("layer", [n])`. Numbers are 1-based, as in Arena.
fn osc_parts(uuid: &str) -> Option<(&str, Vec<u32>)> {
    let rest = uuid.strip_prefix(OSC_PREFIX)?;
    let mut it = rest.split(':');
    let kind = it.next()?;
    let nums: Vec<u32> = it
        .map(|n| n.parse().ok().filter(|&n| n >= 1))
        .collect::<Option<_>>()?;
    match (kind, nums.len()) {
        ("clip", 2) | ("column" | "layer", 1) => Some((kind, nums)),
        _ => None,
    }
}

/// The uuid of an element typed in for OSC-only use.
pub fn osc_uuid_clip(layer: u32, clip: u32) -> String {
    format!("{OSC_PREFIX}clip:{layer}:{clip}")
}

pub fn osc_uuid_column(n: u32) -> String {
    format!("{OSC_PREFIX}column:{n}")
}

pub fn osc_uuid_layer(n: u32) -> String {
    format!("{OSC_PREFIX}layer:{n}")
}

/// OSC orders for Resolume without its webserver: addresses follow the REST
/// paths (`/composition/layers/L/clips/C/connect`) and send 1. UNVERIFIED on
/// Arena. There is no way to follow a rename or a move this way.
pub fn osc_orders(e: &Element, a: &Action) -> Result<Vec<Order>, String> {
    let (kind, n) = osc_parts(&e.uuid).ok_or_else(|| {
        format!(
            "adresse Resolume OSC \u{ab}\u{a0}{}\u{a0}\u{bb} illisible",
            e.uuid
        )
    })?;
    let one = || vec!["1".to_string()];
    let osc = |address: String| Order::Osc {
        address,
        args: one(),
    };
    match (kind, a) {
        ("clip", Action::On) => Ok(vec![osc(format!(
            "/composition/layers/{}/clips/{}/connect",
            n[0], n[1]
        ))]),
        ("clip", Action::Off | Action::Reset) => {
            Ok(vec![osc(format!("/composition/layers/{}/clear", n[0]))])
        }
        ("column", Action::On) => Ok(vec![osc(format!("/composition/columns/{}/connect", n[0]))]),
        ("column", Action::Off | Action::Reset) => {
            Ok(vec![osc("/composition/disconnect-all".to_string())])
        }
        ("layer", Action::Off | Action::Reset) => {
            Ok(vec![osc(format!("/composition/layers/{}/clear", n[0]))])
        }
        _ => Err(
            "Resolume en OSC n\u{2019}accepte que ON et OFF sur un clip, une colonne ou un calque"
                .into(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::servers::{ElementRef, Item, ServerKind, orders as route, resolve};

    const COMP: &str = r#"{
      "name": {"value": "Show"},
      "columns": [
        {"id": 1001, "name": {"value": "Intro"}},
        {"id": 1002, "name": {"value": ""}}
      ],
      "layers": [
        {"id": 2001, "name": {"value": "Fond"}, "clips": [
          {"id": 3001, "name": {"value": "Ocean"}, "connected": {"value": "Connected"}},
          {"id": 3002, "name": {"value": ""}}
        ]},
        {"id": 2002, "name": {"value": ""}, "clips": [
          {"id": 3003, "name": {"value": "Logo"}, "connected": {"value": "Disconnected"}}
        ]},
        {"name": {"value": "no id"}, "clips": []}
      ]
    }"#;

    fn browse() -> Browse {
        parse_composition(COMP).unwrap()
    }

    #[test]
    fn composition_lists_columns_layers_and_named_clips() {
        let b = browse();
        let kinds: Vec<_> = b
            .elements
            .iter()
            .map(|e| (e.kind, e.uuid.as_str(), e.label.as_str(), e.parent.as_str()))
            .collect();
        assert_eq!(
            kinds,
            vec![
                (ElementKind::Column, "1001", "Intro", ""),
                (ElementKind::Column, "1002", "Colonne 2", ""),
                (ElementKind::Layer, "2001", "Fond", ""),
                (ElementKind::Clip, "3001", "Ocean", "Fond"),
                (ElementKind::Layer, "2002", "Calque 2", ""),
                (ElementKind::Clip, "3003", "Logo", "Calque 2"),
            ],
            "empty slots and entries without id are not elements"
        );
    }

    #[test]
    fn unreadable_answers_are_refused() {
        assert!(parse_composition("not json").is_err());
        assert!(parse_composition("[]").is_err());
        assert!(parse_composition("{\"name\":{}}").is_err());
    }

    #[test]
    fn clip_on_connects_by_id_and_off_clears_its_layer() {
        let b = browse();
        let it = |a| Item {
            server: "r".into(),
            element: ElementRef {
                kind: ElementKind::Clip,
                uuid: "3001".into(),
                label: "Ocean".into(),
                parent: "Fond".into(),
            },
            action: a,
        };
        let on = route(ServerKind::Resolume, &it(Action::On), &b).unwrap();
        assert_eq!(
            on,
            vec![Order::Http(HttpRequest {
                method: Method::Post,
                path: "/api/v1/composition/clips/by-id/3001/connect".into(),
                body: None
            })]
        );
        let off = route(ServerKind::Resolume, &it(Action::Off), &b).unwrap();
        assert!(
            matches!(&off[0], Order::Http(r) if r.path == "/api/v1/composition/layers/by-id/2001/clear")
        );
        assert!(route(ServerKind::Resolume, &it(Action::Value(1.0)), &b).is_err());
        assert!(route(ServerKind::Resolume, &it(Action::Pause), &b).is_err());
    }

    #[test]
    fn column_on_connects_and_off_disconnects_all() {
        let b = browse();
        let mk = |a| Item {
            server: "r".into(),
            element: ElementRef {
                kind: ElementKind::Column,
                uuid: "1001".into(),
                label: "Intro".into(),
                parent: String::new(),
            },
            action: a,
        };
        assert!(matches!(
            &route(ServerKind::Resolume, &mk(Action::On), &b).unwrap()[0],
            Order::Http(r) if r.path == "/api/v1/composition/columns/by-id/1001/connect"
        ));
        assert!(matches!(
            &route(ServerKind::Resolume, &mk(Action::Off), &b).unwrap()[0],
            Order::Http(r) if r.path == "/api/v1/composition/disconnect-all"
        ));
    }

    #[test]
    fn a_renamed_and_moved_clip_still_starts_and_a_deleted_one_does_not() {
        // Cue saved when "Ocean" sat in layer "Old"; Arena now shows it in "Fond".
        let saved = ElementRef {
            kind: ElementKind::Clip,
            uuid: "3001".into(),
            label: "Ocean old".into(),
            parent: "Old".into(),
        };
        match resolve(&saved, &browse()) {
            crate::servers::Resolution::Found {
                renamed,
                moved,
                element,
            } => {
                assert!(renamed && moved);
                assert_eq!(element.parent_uuid, "2001");
            }
            other => panic!("{other:?}"),
        }
        let gone = ElementRef {
            uuid: "9999".into(),
            ..saved
        };
        let err = route(
            ServerKind::Resolume,
            &Item {
                server: "r".into(),
                element: gone,
                action: Action::On,
            },
            &browse(),
        )
        .unwrap_err();
        assert!(err.starts_with("INTROUVABLE"));
    }

    #[test]
    fn osc_only_elements_send_connect_addresses() {
        let mk =
            |uuid: String, a| osc_orders(&Element::new(ElementKind::Clip, &uuid, "x"), &a).unwrap();
        assert_eq!(
            mk(osc_uuid_clip(2, 3), Action::On),
            vec![Order::Osc {
                address: "/composition/layers/2/clips/3/connect".into(),
                args: vec!["1".into()]
            }]
        );
        assert_eq!(
            mk(osc_uuid_clip(2, 3), Action::Off)[0],
            Order::Osc {
                address: "/composition/layers/2/clear".into(),
                args: vec!["1".into()]
            }
        );
        assert_eq!(
            mk(osc_uuid_column(4), Action::On)[0],
            Order::Osc {
                address: "/composition/columns/4/connect".into(),
                args: vec!["1".into()]
            }
        );
        for bad in [
            "osc:clip:0:1",
            "osc:clip:1",
            "osc:foo:1",
            "osc:column:x",
            "plain",
        ] {
            assert!(osc_orders(&Element::new(ElementKind::Clip, bad, "x"), &Action::On).is_err());
        }
    }

    #[test]
    fn osc_prefix_is_routed_without_a_lookup() {
        let it = Item {
            server: "r".into(),
            element: ElementRef {
                kind: ElementKind::Column,
                uuid: osc_uuid_column(1),
                label: "Col 1".into(),
                parent: String::new(),
            },
            action: Action::On,
        };
        assert!(route(ServerKind::Resolume, &it, &Browse::default()).is_ok());
    }
}
