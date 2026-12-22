//! ADR-0011 stage B: several drawings in one project, on SYNTHETIC files.
//! Routes stay on their drawing; switching never retraces or deletes them.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

const VENUE: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const BALLROOM: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-multi-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn snap(ws: &ProjectWorkspace, tag: &str) -> String {
    ws.plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

fn setup() -> (PathBuf, PathBuf, PathBuf, ProjectWorkspace) {
    let root = tmp("flow");
    let venue = root.join("venue.dxf");
    let ball = root.join("ballroom.dxf");
    std::fs::write(&venue, VENUE).unwrap();
    std::fs::write(&ball, BALLROOM).unwrap();
    let project = root.join("p.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&venue, true).unwrap();
    let picks = vec![snap(&ws, "RACK-01"), snap(&ws, "SPK-L")];
    ws.trace(&picks).unwrap();
    (project, venue, ball, ws)
}

#[test]
fn a_second_drawing_parks_the_first_ones_routes_unresolved() {
    let (project, _venue, ball, mut ws) = setup();
    let before = ws.state().unwrap();
    let venue_id = before.drawing_source_id.clone().unwrap();
    assert_eq!(before.drawings.len(), 1);
    assert_eq!(before.drawings[0].route_count, 1);
    let length_before = before.cable_list.results[0].clone();

    let st = ws.add_drawing(&ball, true).unwrap();
    assert_eq!(st.drawings.len(), 2);
    assert!(st.drawings[1].active && !st.drawings[0].active);
    assert_ne!(st.drawing_source_id.as_deref(), Some(venue_id.as_str()));
    // C-001 stays in the project, parked and unresolved: never retraced.
    assert_eq!(st.unrestored.len(), 1);
    assert_eq!(st.unrestored[0].route_id, "C-001");
    assert_eq!(
        st.unrestored[0].drawing_source_id.as_deref(),
        Some(venue_id.as_str())
    );
    assert!(st.unrestored[0].reason.contains("venue.dxf"));
    assert_eq!(st.drawings[0].route_count, 1);
    assert_eq!(st.drawings[1].route_count, 0);
    // Saved: reopening keeps both drawings, the second one open.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.drawings.len(), 2);
    assert_eq!(st.unrestored.len(), 1);
    // Back to the first drawing: the route traces again with the same length.
    let st = ws.activate_drawing(&venue_id).unwrap();
    assert!(st.unrestored.is_empty());
    assert_eq!(st.cable_list.results[0], length_before);
    assert_eq!(st.drawings[0].route_count, 1);
}

#[test]
fn removing_a_drawing_is_refused_while_it_owns_routes_or_is_open() {
    let (_p, _v, ball, mut ws) = setup();
    let venue_id = ws.state().unwrap().drawing_source_id.unwrap();
    ws.add_drawing(&ball, true).unwrap();
    // The venue drawing owns C-001 and is parked.
    assert!(ws.remove_drawing(&venue_id).is_err());
    // The open drawing cannot be removed either.
    let ball_id = ws.state().unwrap().drawing_source_id.unwrap();
    assert!(ws.remove_drawing(&ball_id).is_err());
    assert!(ws.remove_drawing("nope").is_err());
    assert!(ws.activate_drawing("nope").is_err());
    // An empty, closed drawing can go; the routes are untouched.
    ws.remove_route("C-001").unwrap();
    ws.activate_drawing(&ball_id).unwrap();
    let st = ws.remove_drawing(&venue_id).unwrap();
    assert_eq!(st.drawings.len(), 1);
    assert!(st.unrestored.is_empty());
}
