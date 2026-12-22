//! Media server control for the Cues page (ADR-0014, slice S): Resolume Arena
//! and Smode, plus manual OSC and Art-Net elements and a simulation server.
//!
//! Pure: this module builds requests and reads answers. It never opens a socket
//! and never reads a clock. The caller owns the network, behind a switch that is
//! OFF at every start, and sends the [`Order`]s returned here.
//!
//! A cue keeps an [`ElementRef`], the server's own stable id for an element plus
//! the last label it was seen under. [`resolve`] looks that id up in a fresh
//! [`Browse`]: a rename or a move is followed, a deletion is `NotFound` and
//! starts nothing. It never guesses by name.
//!
//! Source of the wire formats: Resolume's published REST description
//! (`/docs/restapi/swagger.yaml`) and the Smode bridge note. Neither was run
//! against real software here: every order is UNVERIFIED on a real server.

pub mod resolume;
pub mod sim;
pub mod smode;

use serde::{Deserialize, Serialize};

/// What a server is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServerKind {
    /// Smode through the bridge script (8081) or the Ultimate HTTP server (8080).
    Smode,
    /// Smode over OSC (9000), timelines only.
    SmodeOsc,
    /// Resolume Arena: REST (8080) with OSC (7000) as backup.
    Resolume,
    /// DMX over Art-Net (6454). The frame itself leaves through the one lighting sender.
    ArtNet,
    /// Any software that receives OSC (8000).
    Osc,
    /// No network: answers from a list, for rehearsal and tests.
    Simulation,
}

impl ServerKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Smode => "smode",
            Self::SmodeOsc => "smode_osc",
            Self::Resolume => "resolume",
            Self::ArtNet => "artnet",
            Self::Osc => "osc",
            Self::Simulation => "simulation",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        Some(match s {
            "smode" => Self::Smode,
            "smode_osc" => Self::SmodeOsc,
            "resolume" => Self::Resolume,
            "artnet" => Self::ArtNet,
            "osc" => Self::Osc,
            "simulation" => Self::Simulation,
            _ => return None,
        })
    }

    /// The port the manual proposes. HTTP and OSC use different ones.
    pub fn default_port(self) -> u16 {
        match self {
            Self::Smode => 8081,
            Self::SmodeOsc => 9000,
            Self::Resolume => 8080,
            Self::ArtNet => 6454,
            Self::Osc => 8000,
            Self::Simulation => 0,
        }
    }

    /// Resolume's OSC backup port.
    pub const RESOLUME_OSC_PORT: u16 = 7000;

    /// Whether the server can be asked what it holds.
    pub fn browsable(self) -> bool {
        matches!(self, Self::Smode | Self::Resolume | Self::Simulation)
    }
}

/// Kinds of thing a cue can drive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ElementKind {
    Clip,
    Column,
    Layer,
    Timeline,
    Marker,
    State,
    Parameter,
    Scene,
    /// An Art-Net channel that starts something (`uuid` is the channel).
    Trigger,
    /// A manual OSC command (`uuid` is its address).
    Command,
}

/// What the cue wants done to the element.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    On,
    Off,
    Value(f64),
    Pause,
    Reset,
}

impl Action {
    /// Stored form: `on`, `off`, `pause`, `reset` or `value:0.5`.
    pub fn to_text(&self) -> String {
        match self {
            Self::On => "on".into(),
            Self::Off => "off".into(),
            Self::Pause => "pause".into(),
            Self::Reset => "reset".into(),
            Self::Value(v) => format!("value:{v}"),
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "on" => Some(Self::On),
            "off" => Some(Self::Off),
            "pause" => Some(Self::Pause),
            "reset" => Some(Self::Reset),
            t => {
                let v: f64 = t.strip_prefix("value:")?.trim().parse().ok()?;
                v.is_finite().then_some(Self::Value(v))
            }
        }
    }
}

/// An element as a cue keeps it: the server's own id and the label last seen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElementRef {
    pub kind: ElementKind,
    pub uuid: String,
    pub label: String,
    /// Layer, bank or timeline the element sat in when it was last seen.
    #[serde(default)]
    pub parent: String,
}

/// One thing a cue does: an action on an element of one server.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Id of the server in the project's server list.
    pub server: String,
    pub element: ElementRef,
    pub action: Action,
}

/// An element a server reports, or one the user typed in by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Element {
    pub kind: ElementKind,
    pub uuid: String,
    pub label: String,
    #[serde(default)]
    pub parent: String,
    /// Id of the parent when the server gives one (Resolume layer of a clip).
    #[serde(default)]
    pub parent_uuid: String,
    /// Known length in seconds, for the remaining time and for Link.
    #[serde(default)]
    pub duration_s: Option<f64>,
    /// Manual OSC command: arguments for ON, and for OFF when it has one.
    #[serde(default)]
    pub on_args: Vec<String>,
    #[serde(default)]
    pub off_args: Option<Vec<String>>,
}

/// The elements typed in by hand for one server, from its stored JSON.
pub fn parse_elements(json: &str) -> Result<Vec<Element>, String> {
    if json.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str(json)
        .map_err(|e| format!("\u{e9}l\u{e9}ments du serveur illisibles : {e}"))
}

pub fn elements_json(elements: &[Element]) -> String {
    serde_json::to_string(elements).unwrap_or_else(|_| "[]".into())
}

impl Element {
    pub fn new(kind: ElementKind, uuid: &str, label: &str) -> Self {
        Self {
            kind,
            uuid: uuid.into(),
            label: label.into(),
            parent: String::new(),
            parent_uuid: String::new(),
            duration_s: None,
            on_args: Vec::new(),
            off_args: None,
        }
    }

    pub fn to_ref(&self) -> ElementRef {
        ElementRef {
            kind: self.kind,
            uuid: self.uuid.clone(),
            label: self.label.clone(),
            parent: self.parent.clone(),
        }
    }
}

/// What a server held when last read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browse {
    pub elements: Vec<Element>,
}

/// How a saved reference fared against a fresh read.
#[derive(Clone, Debug, PartialEq)]
pub enum Resolution {
    Found {
        element: Element,
        /// The label differs from the one the cue kept.
        renamed: bool,
        /// The parent differs from the one the cue kept.
        moved: bool,
    },
    /// Gone from the server (or in another deck). Nothing starts in its place.
    NotFound,
}

/// Look an element up by its server id and kind. Never by name.
pub fn resolve(r: &ElementRef, b: &Browse) -> Resolution {
    match b
        .elements
        .iter()
        .find(|e| e.kind == r.kind && e.uuid == r.uuid)
    {
        Some(e) => Resolution::Found {
            renamed: e.label != r.label,
            moved: e.parent != r.parent,
            element: e.clone(),
        },
        None => Resolution::NotFound,
    }
}

/// Elements of the same kind and label as a lost one, offered to the operator
/// to pick from. Never applied by itself.
pub fn candidates<'a>(r: &ElementRef, b: &'a Browse) -> Vec<&'a Element> {
    b.elements
        .iter()
        .filter(|e| e.kind == r.kind && e.label == r.label)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Patch,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Patch => "PATCH",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HttpRequest {
    pub method: Method,
    /// Path and query, starting with `/`.
    pub path: String,
    /// JSON text, when the call has a body.
    pub body: Option<String>,
}

/// One wire action for the caller to perform.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Http(HttpRequest),
    Osc {
        address: String,
        args: Vec<String>,
    },
    /// Set one Art-Net channel through the one lighting sender.
    Dmx {
        channel: u16,
        value: u8,
    },
}

/// Orders for one item against what the server holds now.
///
/// `NotFound` and refused actions come back as a French reason, so the cue shows
/// why nothing happened. An action that does nothing by design (OFF on a
/// trigger) returns no order.
pub fn orders(kind: ServerKind, item: &Item, browse: &Browse) -> Result<Vec<Order>, String> {
    // An Art-Net trigger is its channel, and an OSC-only Resolume element is its
    // own address: neither is looked up. A manual OSC command is looked up in the
    // server's own list, where its values live.
    let direct = || Element::new(item.element.kind, &item.element.uuid, &item.element.label);
    if item.element.kind == ElementKind::Trigger {
        return artnet_trigger(&direct(), &item.action);
    }
    if item.element.uuid.starts_with(resolume::OSC_PREFIX) {
        return resolume::osc_orders(&direct(), &item.action);
    }
    let found = match resolve(&item.element, browse) {
        Resolution::Found { element, .. } => element,
        Resolution::NotFound => {
            return Err(format!(
                "INTROUVABLE : \u{ab}\u{a0}{}\u{a0}\u{bb} n\u{2019}est plus sur le serveur (rien n\u{2019}est d\u{e9}marr\u{e9} \u{e0} sa place)",
                item.element.label
            ));
        }
    };
    match kind {
        ServerKind::Resolume => resolume::orders(&found, &item.action, browse),
        ServerKind::Smode => smode::orders(&found, &item.action),
        ServerKind::Osc if found.kind == ElementKind::Command => {
            manual_command(&found, &item.action)
        }
        ServerKind::SmodeOsc if found.kind == ElementKind::Command => {
            smode::osc_orders(&found.uuid, &item.action)
        }
        ServerKind::Simulation => Ok(vec![Order::Osc {
            address: format!("/sim/{}", found.uuid),
            args: vec![item.action.to_text()],
        }]),
        _ => Err("ce type de serveur n\u{2019}a pas d\u{2019}\u{e9}l\u{e9}ments navigables".into()),
    }
}

fn artnet_trigger(e: &Element, a: &Action) -> Result<Vec<Order>, String> {
    let channel: u16 = e
        .uuid
        .parse()
        .ok()
        .filter(|c| (1..=512).contains(c))
        .ok_or_else(|| {
            format!(
                "canal Art-Net \u{ab}\u{a0}{}\u{a0}\u{bb} hors 1 \u{e0} 512",
                e.uuid
            )
        })?;
    match a {
        Action::On => Ok(vec![Order::Dmx {
            channel,
            value: 255,
        }]),
        Action::Off | Action::Reset => Ok(vec![Order::Dmx { channel, value: 0 }]),
        Action::Value(v) if (0.0..=255.0).contains(v) => Ok(vec![Order::Dmx {
            channel,
            value: v.round() as u8,
        }]),
        Action::Value(v) => Err(format!("niveau DMX {v} hors 0 \u{e0} 255")),
        Action::Pause => Err("Pause n\u{2019}a pas de sens pour un canal Art-Net".into()),
    }
}

fn manual_command(e: &Element, a: &Action) -> Result<Vec<Order>, String> {
    if !e.uuid.starts_with('/') {
        return Err(format!(
            "adresse OSC \u{ab}\u{a0}{}\u{a0}\u{bb} invalide : elle doit commencer par /",
            e.uuid
        ));
    }
    match a {
        Action::On => Ok(vec![Order::Osc {
            address: e.uuid.clone(),
            args: e.on_args.clone(),
        }]),
        // With a message for OFF the command is a state; without, a trigger.
        Action::Off | Action::Reset => Ok(e
            .off_args
            .as_ref()
            .map(|args| Order::Osc {
                address: e.uuid.clone(),
                args: args.clone(),
            })
            .into_iter()
            .collect()),
        Action::Value(v) => Ok(vec![Order::Osc {
            address: e.uuid.clone(),
            args: vec![format!("{v}")],
        }]),
        Action::Pause => Err("Pause n\u{2019}existe pas pour une commande OSC".into()),
    }
}

/// OSC ranges: `/scene/#/go` with a count makes `/scene/1/go` to `/scene/N/go`.
pub fn expand_range(pattern: &str, count: u32) -> Result<Vec<String>, String> {
    if count == 0 || count > 512 {
        return Err("le nombre de commandes va de 1 \u{e0} 512".into());
    }
    if !pattern.starts_with('/') {
        return Err("l\u{2019}adresse OSC doit commencer par /".into());
    }
    if !pattern.contains('#') {
        return if count == 1 {
            Ok(vec![pattern.into()])
        } else {
            Err("pour plusieurs commandes, mettez # dans l\u{2019}adresse (ex. /scene/#/go)".into())
        };
    }
    Ok((1..=count)
        .map(|n| pattern.replacen('#', &n.to_string(), 1))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(kind: ElementKind, uuid: &str, action: Action) -> Item {
        Item {
            server: "s1".into(),
            element: ElementRef {
                kind,
                uuid: uuid.into(),
                label: "x".into(),
                parent: String::new(),
            },
            action,
        }
    }

    #[test]
    fn action_text_round_trips() {
        for a in [
            Action::On,
            Action::Off,
            Action::Pause,
            Action::Reset,
            Action::Value(0.25),
        ] {
            assert_eq!(Action::parse(&a.to_text()), Some(a));
        }
        assert_eq!(Action::parse("value:abc"), None);
        assert_eq!(Action::parse("value:NaN"), None);
        assert_eq!(Action::parse("go"), None);
    }

    #[test]
    fn server_kind_ids_round_trip() {
        for k in [
            ServerKind::Smode,
            ServerKind::SmodeOsc,
            ServerKind::Resolume,
            ServerKind::ArtNet,
            ServerKind::Osc,
            ServerKind::Simulation,
        ] {
            assert_eq!(ServerKind::from_id(k.id()), Some(k));
        }
        assert_eq!(ServerKind::from_id("qlab"), None);
        assert_eq!(ServerKind::Smode.default_port(), 8081);
        assert_eq!(ServerKind::ArtNet.default_port(), 6454);
    }

    #[test]
    fn rename_and_move_are_followed_deletion_is_not_found() {
        let mut e = Element::new(ElementKind::Clip, "42", "Intro v2");
        e.parent = "Layer 3".into();
        let b = Browse { elements: vec![e] };
        let saved = ElementRef {
            kind: ElementKind::Clip,
            uuid: "42".into(),
            label: "Intro".into(),
            parent: "Layer 1".into(),
        };
        match resolve(&saved, &b) {
            Resolution::Found { renamed, moved, .. } => assert!(renamed && moved),
            Resolution::NotFound => panic!("must follow"),
        }
        let gone = ElementRef {
            uuid: "43".into(),
            ..saved.clone()
        };
        assert_eq!(resolve(&gone, &b), Resolution::NotFound);
        // Same label, other id: offered, never applied.
        let twin = ElementRef {
            uuid: "99".into(),
            label: "Intro v2".into(),
            ..saved
        };
        assert_eq!(resolve(&twin, &b), Resolution::NotFound);
        assert_eq!(candidates(&twin, &b).len(), 1);
    }

    #[test]
    fn not_found_starts_nothing_and_says_why() {
        let r = orders(
            ServerKind::Resolume,
            &item(ElementKind::Clip, "7", Action::On),
            &Browse::default(),
        );
        assert!(r.unwrap_err().starts_with("INTROUVABLE"));
    }

    #[test]
    fn artnet_triggers_use_one_channel() {
        let on = orders(
            ServerKind::ArtNet,
            &item(ElementKind::Trigger, "5", Action::On),
            &Browse::default(),
        )
        .unwrap();
        assert_eq!(
            on,
            vec![Order::Dmx {
                channel: 5,
                value: 255
            }]
        );
        let off = orders(
            ServerKind::ArtNet,
            &item(ElementKind::Trigger, "5", Action::Off),
            &Browse::default(),
        )
        .unwrap();
        assert_eq!(
            off,
            vec![Order::Dmx {
                channel: 5,
                value: 0
            }]
        );
        for bad in ["0", "513", "x"] {
            assert!(
                orders(
                    ServerKind::ArtNet,
                    &item(ElementKind::Trigger, bad, Action::On),
                    &Browse::default()
                )
                .is_err()
            );
        }
        assert!(
            orders(
                ServerKind::ArtNet,
                &item(ElementKind::Trigger, "5", Action::Value(300.0)),
                &Browse::default()
            )
            .is_err()
        );
    }

    #[test]
    fn osc_command_is_a_state_only_with_an_off_message() {
        let mut e = Element::new(ElementKind::Command, "/scene/1/go", "Scene 1");
        e.on_args = vec!["1".into()];
        assert_eq!(
            manual_command(&e, &Action::On).unwrap(),
            vec![Order::Osc {
                address: "/scene/1/go".into(),
                args: vec!["1".into()]
            }]
        );
        assert!(manual_command(&e, &Action::Off).unwrap().is_empty());
        e.off_args = Some(vec!["0".into()]);
        assert_eq!(manual_command(&e, &Action::Off).unwrap().len(), 1);
        e.uuid = "go".into();
        assert!(manual_command(&e, &Action::On).is_err());
    }

    #[test]
    fn osc_ranges_expand() {
        assert_eq!(
            expand_range("/scene/#/go", 3).unwrap(),
            vec!["/scene/1/go", "/scene/2/go", "/scene/3/go"]
        );
        assert_eq!(expand_range("/go", 1).unwrap(), vec!["/go"]);
        assert!(expand_range("/go", 2).is_err());
        assert!(expand_range("go", 1).is_err());
        assert!(expand_range("/x/#", 0).is_err());
        assert!(expand_range("/x/#", 513).is_err());
    }
}

#[cfg(test)]
mod element_json_tests {
    use super::*;

    #[test]
    fn typed_in_elements_round_trip_and_bad_json_is_refused() {
        let mut e = Element::new(ElementKind::Command, "/scene/1/go", "Scene 1");
        e.on_args = vec!["1".into()];
        e.off_args = Some(vec!["0".into()]);
        let back = parse_elements(&elements_json(std::slice::from_ref(&e))).unwrap();
        assert_eq!(back, vec![e]);
        assert!(parse_elements("").unwrap().is_empty());
        assert!(parse_elements("{").is_err());
        // Only the three required keys are needed.
        let min = parse_elements(r#"[{"kind":"trigger","uuid":"5","label":"Col 1"}]"#).unwrap();
        assert_eq!(min[0].kind, ElementKind::Trigger);
    }
}
