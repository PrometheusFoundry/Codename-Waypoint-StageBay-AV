//! Lower third and still cues in the stored cue list: what blocks them.

use cablepath_app_core::showcontrol::{problems, still_file_info};
use cablepath_app_dto::showcontrol::{control_payload, lower_third_payload, still_payload};
use cablepath_app_dto::{CueDto, CueListDto};
use cablepath_showctl::control::{ControlCue, ControlOp};
use cablepath_showctl::graphics::{LowerThird, Still};

fn list(cues: Vec<CueDto>) -> CueListDto {
    CueListDto {
        cues,
        ..CueListDto::default()
    }
}

fn lt(id: i64, number: &str, l: &LowerThird) -> CueDto {
    CueDto {
        id,
        number: number.into(),
        kind: "lower_third".into(),
        payload: lower_third_payload(l),
        ..CueDto::default()
    }
}

fn still(id: i64, st: &Still) -> CueDto {
    CueDto {
        id,
        number: id.to_string(),
        kind: "still".into(),
        payload: still_payload(st),
        ..CueDto::default()
    }
}

/// A 1x1 RGBA PNG header (pixels are never read).
fn png_bytes(colour: u8) -> Vec<u8> {
    let mut v = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = 1u32.to_be_bytes().to_vec();
    ihdr.extend_from_slice(&1u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
    v.extend_from_slice(&13u32.to_be_bytes());
    v.extend_from_slice(b"IHDR");
    v.extend_from_slice(&ihdr);
    v.extend_from_slice(&[0, 0, 0, 0]);
    v.extend_from_slice(&0u32.to_be_bytes());
    v.extend_from_slice(b"IEND");
    v.extend_from_slice(&[0, 0, 0, 0]);
    v
}

fn tmp() -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sb-gfx-{}-{}", std::process::id(), line!()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_lower_third_needs_its_first_line() {
    let ok = list(vec![lt(1, "1", &LowerThird::new("Ana Roy", "Directrice"))]);
    assert!(problems(&ok).is_empty(), "{:?}", problems(&ok));
    let empty = list(vec![lt(1, "1", &LowerThird::new("", "x"))]);
    assert!(problems(&empty).iter().any(|p| p.cue_id == Some(1)));
}

#[test]
fn a_still_blocks_when_its_file_is_missing_or_not_a_png_but_not_when_flat() {
    let d = tmp();
    let rgba = d.join("logo.png");
    let flat = d.join("flat.png");
    let fake = d.join("fake.png");
    std::fs::write(&rgba, png_bytes(6)).unwrap();
    std::fs::write(&flat, png_bytes(2)).unwrap();
    std::fs::write(&fake, b"not a png").unwrap();
    let ok = |p: &std::path::Path| list(vec![still(1, &Still::new(p.to_str().unwrap()))]);
    assert!(problems(&ok(&rgba)).is_empty());
    assert!(problems(&ok(&flat)).is_empty(), "a flat PNG is allowed");
    assert!(problems(&ok(&fake)).iter().any(|p| p.cue_id == Some(1)));
    assert!(
        problems(&ok(&d.join("gone.png")))
            .iter()
            .any(|p| p.cue_id == Some(1))
    );
    assert!(still_file_info(rgba.to_str().unwrap()).unwrap().has_alpha);
    assert!(!still_file_info(flat.to_str().unwrap()).unwrap().has_alpha);
    let _ = std::fs::remove_dir_all(d);
}

#[test]
fn a_control_cue_can_stop_a_lower_third_by_number() {
    let c = CueDto {
        id: 2,
        number: "2".into(),
        kind: "control".into(),
        payload: control_payload(&ControlCue::new(ControlOp::Stop, "LT1")),
        ..CueDto::default()
    };
    let ok = list(vec![
        lt(1, "LT1", &LowerThird::new("Ana Roy", "")),
        c.clone(),
    ]);
    assert!(
        problems(&ok).iter().all(|p| p.cue_id != Some(2)),
        "{:?}",
        problems(&ok)
    );
    let gone = list(vec![c]);
    assert!(problems(&gone).iter().any(|p| p.cue_id == Some(2)));
}
