//! Mapping of the show control DTOs to `cablepath-showctl` types. Pure and
//! wasm-friendly: the backend and the screen both use it (ADR-0009).

use crate::{CueListDto, FixtureDto, FrameDto};
use cablepath_showctl::cues::CountdownTo;
use cablepath_showctl::patch::{Protocol, UniverseSpec};
use cablepath_showctl::servers::Item;
use cablepath_showctl::{Continue, Cue, CueKind, Fixture};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct ServerPayload {
    items: Vec<Item>,
}

#[derive(Serialize, Deserialize)]
struct GotoPayload {
    target: String,
}

#[derive(Serialize, Deserialize)]
struct CountdownPayload {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    after_ms: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at_ms: Option<i64>,
}

/// Payload of a `server` cue.
pub fn server_payload(items: &[Item]) -> String {
    serde_json::to_string(&ServerPayload {
        items: items.to_vec(),
    })
    .unwrap_or_default()
}

/// The items of a `server` cue's payload, or the French reason it is unreadable.
pub fn server_items(payload: &str) -> Result<Vec<Item>, String> {
    serde_json::from_str::<ServerPayload>(payload)
        .map(|p| p.items)
        .map_err(|e| format!("actions serveur illisibles : {e}"))
}

/// Payload of a `media` cue.
pub fn media_payload(m: &cablepath_showctl::media::MediaCue) -> String {
    serde_json::to_string(m).unwrap_or_default()
}

/// The media of a `media` cue's payload, or the French reason it is unreadable.
pub fn media_cue(payload: &str) -> Result<cablepath_showctl::media::MediaCue, String> {
    serde_json::from_str(payload).map_err(|e| format!("cue m\u{e9}dia illisible : {e}"))
}

/// Payload of a `control` cue.
pub fn control_payload(c: &cablepath_showctl::control::ControlCue) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// The control of a `control` cue's payload, or the French reason it is unreadable.
pub fn control_cue(payload: &str) -> Result<cablepath_showctl::control::ControlCue, String> {
    serde_json::from_str(payload).map_err(|e| format!("cue de contr\u{f4}le illisible : {e}"))
}

/// Payload of a `lower_third` cue.
pub fn lower_third_payload(l: &cablepath_showctl::graphics::LowerThird) -> String {
    serde_json::to_string(l).unwrap_or_default()
}

/// The lower third of a `lower_third` cue's payload, or the French reason it is unreadable.
pub fn lower_third_cue(payload: &str) -> Result<cablepath_showctl::graphics::LowerThird, String> {
    serde_json::from_str(payload).map_err(|e| format!("bandeau illisible : {e}"))
}

/// Payload of a `still` cue.
pub fn still_payload(s: &cablepath_showctl::graphics::Still) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// The still of a `still` cue's payload, or the French reason it is unreadable.
pub fn still_cue(payload: &str) -> Result<cablepath_showctl::graphics::Still, String> {
    serde_json::from_str(payload).map_err(|e| format!("image fixe illisible : {e}"))
}

/// Payload of a `slide` cue.
pub fn slide_payload(s: &cablepath_showctl::slides::Slide) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// The slide of a `slide` cue's payload, or the French reason it is unreadable.
pub fn slide_cue(payload: &str) -> Result<cablepath_showctl::slides::Slide, String> {
    serde_json::from_str(payload).map_err(|e| format!("diapo illisible : {e}"))
}

/// Payload of a `text` cue.
pub fn text_payload(c: &cablepath_showctl::stage::TextCue) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// The content of a `text` cue's payload, or the French reason it is unreadable.
pub fn text_cue(payload: &str) -> Result<cablepath_showctl::stage::TextCue, String> {
    serde_json::from_str(payload).map_err(|e| format!("texte illisible : {e}"))
}

/// Payload of a `timer` cue.
pub fn timer_payload(c: &cablepath_showctl::stage::TimerCue) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// The content of a `timer` cue's payload, or the French reason it is unreadable.
pub fn timer_cue(payload: &str) -> Result<cablepath_showctl::stage::TimerCue, String> {
    serde_json::from_str(payload).map_err(|e| format!("minuterie illisible : {e}"))
}

/// Payload of a `fade` cue.
pub fn fade_payload(c: &cablepath_showctl::stage::FadeCue) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// The content of a `fade` cue's payload, or the French reason it is unreadable.
pub fn fade_cue(payload: &str) -> Result<cablepath_showctl::stage::FadeCue, String> {
    serde_json::from_str(payload).map_err(|e| format!("fondu illisible : {e}"))
}

/// Payload of a `group` cue.
pub fn group_payload(c: &cablepath_showctl::stage::Group) -> String {
    serde_json::to_string(c).unwrap_or_default()
}

/// The content of a `group` cue's payload, or the French reason it is unreadable.
pub fn group_cue(payload: &str) -> Result<cablepath_showctl::stage::Group, String> {
    serde_json::from_str(payload).map_err(|e| format!("groupe illisible : {e}"))
}

pub fn goto_payload(target: &str) -> String {
    serde_json::to_string(&GotoPayload {
        target: target.trim().into(),
    })
    .unwrap_or_default()
}

pub fn goto_target(payload: &str) -> Result<String, String> {
    serde_json::from_str::<GotoPayload>(payload)
        .map(|p| p.target)
        .map_err(|e| format!("cible GO TO illisible : {e}"))
}

pub fn countdown_payload(to: CountdownTo) -> String {
    let p = match to {
        CountdownTo::After(ms) => CountdownPayload {
            after_ms: Some(ms),
            at_ms: None,
        },
        CountdownTo::At(ms) => CountdownPayload {
            after_ms: None,
            at_ms: Some(ms),
        },
    };
    serde_json::to_string(&p).unwrap_or_default()
}

pub fn countdown_to(payload: &str) -> Result<CountdownTo, String> {
    let p: CountdownPayload = serde_json::from_str(payload)
        .map_err(|e| format!("compte \u{e0} rebours illisible : {e}"))?;
    match (p.after_ms, p.at_ms) {
        (Some(ms), None) if ms >= 0 => Ok(CountdownTo::After(ms)),
        (None, Some(ms)) if (0..86_400_000).contains(&ms) => Ok(CountdownTo::At(ms)),
        _ => Err(
            "compte \u{e0} rebours : une dur\u{e9}e ou une heure du jour valide est attendue"
                .into(),
        ),
    }
}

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

/// A lighting frame as the DTO the network output takes.
pub fn frame_dto(f: &cablepath_showctl::Frame) -> FrameDto {
    FrameDto {
        protocol: match f.spec.protocol {
            Protocol::Sacn => "sacn",
            Protocol::ArtNet => "artnet",
        }
        .into(),
        universe: i64::from(f.spec.universe),
        host: f.spec.host.clone(),
        data: f.data.clone(),
    }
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
                "server" => CueKind::Server {
                    items: server_items(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "media" => CueKind::Media {
                    media: media_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "control" => CueKind::Control {
                    control: control_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "lower_third" => CueKind::LowerThird {
                    lower_third: lower_third_cue(&c.payload)
                        .map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "still" => CueKind::Still {
                    still: still_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "slide" => CueKind::Slide {
                    slide: slide_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "goto" => CueKind::GoTo {
                    target: goto_target(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "countdown" => CueKind::Countdown {
                    to: countdown_to(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "text" => CueKind::Text {
                    text: text_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "timer" => CueKind::Timer {
                    timer: timer_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "fade" => CueKind::Fade {
                    fade: fade_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
                },
                "group" => CueKind::Group {
                    group: group_cue(&c.payload).map_err(|e| format!("cue {} : {e}", c.id))?,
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
                "link" => Continue::Link,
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
                meta: Default::default(),
            })
        })
        .collect()
}

#[cfg(test)]
mod payload_tests {
    use super::*;
    use cablepath_showctl::servers::{Action, ElementKind, ElementRef};

    fn item() -> Item {
        Item {
            server: "srv-a".into(),
            element: ElementRef {
                kind: ElementKind::Clip,
                uuid: "3001".into(),
                label: "Ocean".into(),
                parent: "Fond".into(),
            },
            action: Action::Value(0.5),
        }
    }

    #[test]
    fn payloads_round_trip() {
        assert_eq!(
            server_items(&server_payload(&[item()])).unwrap(),
            vec![item()]
        );
        assert_eq!(goto_target(&goto_payload(" 12A ")).unwrap(), "12A");
        for to in [CountdownTo::After(5000), CountdownTo::At(72_000_000)] {
            assert_eq!(countdown_to(&countdown_payload(to)).unwrap(), to);
        }
    }

    #[test]
    fn bad_payloads_say_why() {
        assert!(server_items("").is_err());
        assert!(goto_target("{}").is_err());
        assert!(countdown_to("{}").is_err());
        assert!(countdown_to(r#"{"after_ms":-1}"#).is_err());
        assert!(countdown_to(r#"{"at_ms":86400000}"#).is_err());
        assert!(countdown_to(r#"{"after_ms":1,"at_ms":2}"#).is_err());
    }

    #[test]
    fn graphics_cues_reach_the_engine_and_their_run_time_is_the_hold() {
        use cablepath_showctl::graphics::{LowerThird, Still};
        let l = CueListDto {
            cues: vec![
                crate::CueDto {
                    id: 1,
                    kind: "lower_third".into(),
                    duration_ms: 4000,
                    payload: lower_third_payload(&LowerThird::new("Ana Roy", "Directrice")),
                    armed: true,
                    ..crate::CueDto::default()
                },
                crate::CueDto {
                    id: 2,
                    kind: "still".into(),
                    payload: still_payload(&Still::new("logo.png")),
                    armed: true,
                    ..crate::CueDto::default()
                },
            ],
            ..CueListDto::default()
        };
        let cues = engine_cues(&l).unwrap();
        assert!(matches!(&cues[0].kind, CueKind::LowerThird { lower_third } if lower_third.line1 == "Ana Roy"));
        assert_eq!(cues[0].run_ms(), 4000);
        assert!(matches!(&cues[1].kind, CueKind::Still { still } if still.file == "logo.png"));
        assert_eq!(cues[1].run_ms(), 0, "no hold: stays until stopped");
        assert!(lower_third_cue("{").is_err());
        assert!(still_cue(r#"{"anchor":"nowhere"}"#).is_err());
    }

    #[test]
    fn media_cues_reach_the_engine_with_their_length() {
        use cablepath_showctl::media::{MediaCue, MediaKind};
        let mut m = MediaCue::new(MediaKind::Video, "intro.mp4");
        m.start_ms = 1000;
        m.end_ms = 6000;
        let l = CueListDto {
            cues: vec![crate::CueDto {
                id: 1,
                kind: "media".into(),
                payload: media_payload(&m),
                armed: true,
                ..crate::CueDto::default()
            }],
            ..CueListDto::default()
        };
        let cues = engine_cues(&l).unwrap();
        assert_eq!(cues[0].run_ms(), 5000);
        assert!(matches!(&cues[0].kind, CueKind::Media { media } if media.file == "intro.mp4"));
        let mut bad = l.clone();
        bad.cues[0].payload = "{\"kind\":\"gif\"}".into();
        assert!(engine_cues(&bad).unwrap_err().starts_with("cue 1"));
    }

    #[test]
    fn the_new_kinds_reach_the_engine() {
        let cue = |id, kind: &str, payload: String| crate::CueDto {
            id,
            kind: kind.into(),
            payload,
            cont: "link".into(),
            armed: true,
            ..crate::CueDto::default()
        };
        let l = CueListDto {
            cues: vec![
                cue(1, "server", server_payload(&[item()])),
                cue(2, "goto", goto_payload("1")),
                cue(3, "countdown", countdown_payload(CountdownTo::After(10))),
            ],
            ..CueListDto::default()
        };
        let cues = engine_cues(&l).unwrap();
        assert!(matches!(cues[0].kind, CueKind::Server { .. }));
        assert!(matches!(cues[1].kind, CueKind::GoTo { .. }));
        assert!(matches!(cues[2].kind, CueKind::Countdown { .. }));
        assert_eq!(cues[0].cont, Continue::Link);
        let mut bad = l.clone();
        bad.cues[1].payload = "x".into();
        assert!(engine_cues(&bad).unwrap_err().starts_with("cue 2"));
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    #[test]
    fn frame_dto_round_trips_through_spec() {
        let spec = spec("artnet", 4, " 10.0.0.5 ").unwrap();
        let d = frame_dto(&cablepath_showctl::Frame {
            spec: spec.clone(),
            data: vec![1, 2],
        });
        assert_eq!(
            (d.protocol.as_str(), d.universe, d.host.as_str()),
            ("artnet", 4, "10.0.0.5")
        );
        assert_eq!(super::spec(&d.protocol, d.universe, &d.host), Some(spec));
    }
}

/// One command sent to a server or output and how far it got (ADR-0020).
/// `Sent` is never confirmed; only `acknowledged` is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandRecordDto {
    pub id: u32,
    /// 0 when the command did not come from a cue.
    pub cue_id: u32,
    pub adapter: String,
    /// `planned`, `ready`, `triggered`, `sent`, `acknowledged`, `failed` or `unknown`.
    pub state: String,
    /// True only for `acknowledged`.
    pub confirmed: bool,
    /// Whether this adapter can ever prove delivery.
    pub can_acknowledge: bool,
    pub reason: Option<String>,
    pub at_ms: i64,
}
