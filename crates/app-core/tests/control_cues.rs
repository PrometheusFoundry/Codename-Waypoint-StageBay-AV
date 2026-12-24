//! Control cues (start, stop, pause, resume another media cue) in the stored cue list.

use cablepath_app_core::showcontrol::problems;
use cablepath_app_dto::showcontrol::{control_payload, media_payload};
use cablepath_app_dto::{CueDto, CueListDto};
use cablepath_showctl::control::{ControlCue, ControlOp};
use cablepath_showctl::media::{MediaCue, MediaKind};

fn media(id: i64, number: &str) -> CueDto {
    CueDto {
        id,
        number: number.into(),
        kind: "media".into(),
        payload: media_payload(&MediaCue::new(MediaKind::Video, "a.mp4")),
        ..CueDto::default()
    }
}

fn control(id: i64, op: ControlOp, target: &str) -> CueDto {
    CueDto {
        id,
        number: id.to_string(),
        kind: "control".into(),
        payload: control_payload(&ControlCue::new(op, target)),
        ..CueDto::default()
    }
}

fn list(cues: Vec<CueDto>) -> CueListDto {
    CueListDto {
        cues,
        ..CueListDto::default()
    }
}

#[test]
fn a_control_cue_must_name_a_numbered_media_cue() {
    let ok = list(vec![media(1, "A"), control(2, ControlOp::Stop, "a")]);
    assert!(
        problems(&ok).iter().all(|p| p.cue_id != Some(2)),
        "{:?}",
        problems(&ok)
    );
    let none = list(vec![media(1, "A"), control(2, ControlOp::Stop, "")]);
    assert!(problems(&none).iter().any(|p| p.cue_id == Some(2)));
    let missing = list(vec![media(1, "A"), control(2, ControlOp::Start, "9")]);
    assert!(problems(&missing).iter().any(|p| p.cue_id == Some(2)));
}

#[test]
fn a_control_cue_reaches_the_engine_as_an_instant_cue() {
    let l = list(vec![media(1, "A"), control(2, ControlOp::Pause, "A")]);
    let cues = cablepath_app_dto::showcontrol::engine_cues(&l).unwrap();
    assert!(matches!(
        cues[1].kind,
        cablepath_showctl::CueKind::Control { .. }
    ));
    assert_eq!(cues[1].run_ms(), 0);
}
