//! Revamp stage 6a: free route points (`p:x,y`) anywhere on the drawing,
//! measured as straight legs in drawing units, saved and re-traced on reopen.
//! SYNTHETIC files only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::picks::free_pick_id;
use std::path::PathBuf;

const VENUE_MM: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-free-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn free_points_are_measured_saved_and_retraced() {
    let root = tmp("free");
    let originals = root.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let file = originals.join("plan.dxf");
    std::fs::write(&file, VENUE_MM).unwrap();
    let path = root.join("Free.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.import_drawing(&file, true).unwrap();
    let start = ws.plan().unwrap().plan().snap_points()[0].clone();
    // A 3-4-5 triangle off the tray: 3000 mm across, then 4000 mm up.
    let p1 = free_pick_id(start.at.x + 3000.0, start.at.y).unwrap();
    let p2 = free_pick_id(start.at.x + 3000.0, start.at.y + 4000.0).unwrap();
    let st = ws
        .trace(&[start.id.clone(), p1.clone(), p2.clone()])
        .unwrap();
    let r = st.cable_list.results.last().unwrap().clone();
    assert_eq!(r.measured_path_um, Some(7_000_000));
    assert!(r.unresolved_segments.is_empty());

    // Unknown or malformed ids are still refused, nothing is traced.
    let before = st.cable_list.results.len();
    assert!(ws.trace(&[start.id.clone(), "p:1,NaN".into()]).is_err());
    assert!(ws.trace(&[start.id.clone(), "v:nope:0".into()]).is_err());
    assert_eq!(ws.state().unwrap().cable_list.results.len(), before);

    // Reopen: the free points survive and re-measure to the same length.
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert!(st.unrestored.is_empty(), "{:?}", st.unrestored);
    assert_eq!(
        st.cable_list.results.last().unwrap().measured_path_um,
        Some(7_000_000)
    );
}
