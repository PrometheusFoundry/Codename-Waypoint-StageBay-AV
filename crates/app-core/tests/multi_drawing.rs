//! ADR-0011 stage B: several drawings in one project, on SYNTHETIC files.
//! Routes stay on their drawing; switching never deletes them, and the cables
//! of a closed drawing keep their lengths in totals and exports.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_core::workspace::LARGE_DRAWING_BYTES;
use cablepath_app_dto::{
    CableTypeInputDto, CalculationResultDto, ExportFormatDto, RouteSummary, SlackPolicyInputDto,
    WorkspaceStateDto,
};
use cablepath_project_store::ProjectStore;
use std::path::{Path, PathBuf};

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

fn result<'a>(st: &'a WorkspaceStateDto, id: &str) -> &'a CalculationResultDto {
    st.cable_list
        .results
        .iter()
        .find(|r| r.route_id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn line<'a>(st: &'a WorkspaceStateDto, id: &str) -> &'a RouteSummary {
    st.cable_list
        .routes
        .iter()
        .find(|r| r.route_id == id)
        .unwrap_or_else(|| panic!("{id}"))
}

fn reel(name: &str, lengths: &str) -> CableTypeInputDto {
    CableTypeInputDto {
        name: name.into(),
        color: "#22c3ee".into(),
        default_quantity: 1,
        stock: "own".into(),
        lengths: lengths.into(),
        ..Default::default()
    }
}

/// A second cable, on the ballroom drawing; both cables get a type.
fn two_drawings() -> (PathBuf, String, String, ProjectWorkspace) {
    let (project, _venue, ball, mut ws) = setup();
    let venue_id = ws.state().unwrap().drawing_source_id.unwrap();
    ws.create_cable_type(&reel("SYN Cat6", "200 ft")).unwrap();
    let st = ws.add_drawing(&ball, true).unwrap();
    let ball_id = st.drawing_source_id.unwrap();
    let tags: Vec<String> = ws
        .plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .filter(|b| b.tag.is_some())
        .take(2)
        .map(|b| b.snap_id())
        .collect();
    ws.trace(&tags).unwrap();
    ws.set_cable_type_many(&["C-001".into(), "C-002".into()], Some("SYN Cat6"))
        .unwrap();
    (project, venue_id, ball_id, ws)
}

/// The registered file of a drawing.
fn registered(project: &Path, id: &str) -> PathBuf {
    ProjectStore::open(project)
        .unwrap()
        .source_with_path(id)
        .unwrap()
        .1
}

fn break_file(path: &Path) {
    let mut p = std::fs::metadata(path).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    p.set_readonly(false);
    std::fs::set_permissions(path, p).unwrap();
    std::fs::write(path, b"changed").unwrap();
}

#[test]
fn a_closed_drawing_keeps_its_cables_measured() {
    let (project, _venue, ball, mut ws) = setup();
    let before = ws.state().unwrap();
    let venue_id = before.drawing_source_id.clone().unwrap();
    assert_eq!(before.drawings.len(), 1);
    assert_eq!(before.drawings[0].route_count, 1);
    assert_eq!(line(&before, "C-001").drawing, None, "one drawing: no name");
    let on_plan = result(&before, "C-001").clone();
    assert!(on_plan.measured_path_um.is_some());

    let st = ws.add_drawing(&ball, true).unwrap();
    assert_eq!(st.drawings.len(), 2);
    assert!(st.drawings[1].active && !st.drawings[0].active);
    assert_ne!(st.drawing_source_id.as_deref(), Some(venue_id.as_str()));
    assert_eq!(st.drawings[0].route_count, 1);
    assert_eq!(st.drawings[1].route_count, 0);
    // The very same result, ends and sources included, with its drawing.
    assert_eq!(*result(&st, "C-001"), on_plan);
    let l = line(&st, "C-001");
    assert!(l.traced);
    assert_eq!(
        (l.from.as_deref(), l.to.as_deref()),
        (Some("RACK-01"), Some("SPK-L"))
    );
    let d = l.drawing.as_ref().unwrap();
    assert_eq!((d.name.as_str(), d.open), ("venue.dxf", false));
    assert!(st.unrestored.is_empty());
    // It is not drawn on the drawing that is open.
    assert!(st.plan.as_ref().unwrap().traced.is_empty());
    // Reopening the project measures it again.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.drawings.len(), 2);
    assert_eq!(*result(&st, "C-001"), on_plan);
    // So does going back to its drawing.
    let st = ws.activate_drawing(&venue_id).unwrap();
    assert_eq!(*result(&st, "C-001"), on_plan);
    assert_eq!(st.drawings[0].route_count, 1);
    assert_eq!(st.plan.unwrap().traced.len(), 1);
}

#[test]
fn totals_and_exports_hold_the_cables_of_every_drawing() {
    let (_project, venue_id, _ball_id, mut ws) = two_drawings();
    let st = ws.state().unwrap();
    let need = |id: &str| result(&st, id).required_length_um.unwrap();
    let (a, b) = (need("C-001"), need("C-002"));
    let sum = &st.cable_list.summary;
    assert_eq!(sum.total_required_resolved_um, Some(a + b));
    assert_eq!(sum.resolved_count, 2);
    assert_eq!(sum.stock.iter().map(|s| s.count).sum::<u32>(), 2);

    let csv = |ws: &ProjectWorkspace, at: &str| {
        let r = ws.export(ExportFormatDto::Csv, at).unwrap();
        assert_eq!((r.route_count, r.unresolved_count), (2, 0));
        std::fs::read_to_string(r.path).unwrap()
    };
    let text = csv(&ws, "2026-12-22T10:00:00Z");
    let rows: Vec<&str> = text.lines().collect();
    assert!(rows[0].ends_with(",Plan"), "{}", rows[0]);
    assert!(rows[1].starts_with("C-001,RACK-01,SPK-L,") && rows[1].ends_with(",venue.dxf"));
    assert!(rows[1].contains(&a.to_string()));
    assert!(rows[2].starts_with("C-002,") && rows[2].ends_with(",ballroom.dxf"));
    assert!(rows[2].contains(&b.to_string()));
    // The file does not depend on which drawing is open.
    ws.activate_drawing(&venue_id).unwrap();
    assert_eq!(csv(&ws, "2026-12-22T11:00:00Z"), text);
}

#[test]
fn each_cable_is_measured_at_the_scale_of_its_own_drawing() {
    let (project, venue_id, ball_id, mut ws) = two_drawings();
    let measured = |st: &WorkspaceStateDto, id: &str| result(st, id).measured_path_um.unwrap();
    let st = ws.state().unwrap();
    let (a, b) = (measured(&st, "C-001"), measured(&st, "C-002"));
    // The ballroom is drawn in millimetres; read it in inches: only its own
    // cable changes, by 25.4.
    let st = ws.confirm_drawing_units("in").unwrap();
    assert_eq!(measured(&st, "C-001"), a);
    let c = measured(&st, "C-002");
    assert!((c - b * 254 / 10).abs() <= 1_000, "{c} for {b}");
    let st = ws.activate_drawing(&venue_id).unwrap();
    assert_eq!((measured(&st, "C-001"), measured(&st, "C-002")), (a, c));
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!((measured(&st, "C-001"), measured(&st, "C-002")), (a, c));
    // With no unit the closed drawing's cable has no length again.
    ws.activate_drawing(&ball_id).unwrap();
    ws.clear_drawing_scale().unwrap();
    let st = ws.activate_drawing(&venue_id).unwrap();
    assert_eq!(measured(&st, "C-002"), b, "back to the file's millimetres");
}

#[test]
fn project_changes_reach_the_cables_of_a_closed_drawing() {
    let (project, _venue_id, _ball_id, mut ws) = two_drawings();
    let st = ws.state().unwrap();
    let before = result(&st, "C-001").clone();
    let type_id = st.library[0].type_id.clone();
    // New standard lengths and a new name, from the library.
    let st = ws
        .update_cable_type(&type_id, &reel("SYN Cat6A", "300 ft"))
        .unwrap();
    assert_eq!(line(&st, "C-001").cable_type.as_deref(), Some("SYN Cat6A"));
    assert_eq!(result(&st, "C-001").stock.pieces_um(), vec![91_440_000]);
    // Slack, for every cable.
    ws.set_slack(&SlackPolicyInputDto {
        family: None,
        percent_bp: 1_000,
        min_um: 0,
        max_um: 100_000_000,
        approved_by: Some("SYNTHETIC".into()),
        approved_date: Some("2026-12-22".into()),
    })
    .unwrap();
    let st = ws.state().unwrap();
    let more = result(&st, "C-001");
    assert_eq!(more.measured_path_um, before.measured_path_um);
    assert!(more.required_length_um > before.required_length_um);
    // Its own type and note, saved without opening its drawing.
    ws.set_route_notes("C-001", " derrière la scène ").unwrap();
    assert!(ws.set_route_notes("C-001", &"x".repeat(501)).is_err());
    assert!(ws.set_route_cable_type("C-001", Some("inconnu")).is_err());
    ws.set_route_cable_type("C-001", None).unwrap();
    let st = ProjectWorkspace::open(&project).unwrap().state().unwrap();
    let l = line(&st, "C-001");
    assert_eq!(
        (l.cable_type.as_deref(), l.notes.as_str()),
        (None, "derrière la scène")
    );
    assert!(!result(&st, "C-001").resolved, "no type, no stock length");
    assert!(result(&st, "C-002").resolved);
}

#[test]
fn a_closed_drawing_that_cannot_be_read_leaves_its_cables_unresolved() {
    let (project, venue_id, _ball_id, ws) = two_drawings();
    drop(ws);
    break_file(&registered(&project, &venue_id));
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.measure_drawings().unwrap();
    let r = result(&st, "C-001");
    assert!(!r.resolved && r.measured_path_um.is_none() && r.required_length_um.is_none());
    assert_eq!(st.unrestored.len(), 1);
    assert!(!st.unrestored[0].unmeasured, "it failed, it is not waiting");
    assert!(
        st.unrestored[0].reason.contains("a changé"),
        "{}",
        st.unrestored[0].reason
    );
    // The total holds the other cable only.
    assert_eq!(
        st.cable_list.summary.total_required_resolved_um,
        result(&st, "C-002").required_length_um
    );
    assert_eq!(st.cable_list.summary.unresolved_route_ids, vec!["C-001"]);
}

#[test]
fn a_shared_run_is_edited_on_its_own_drawing_only() {
    let (_p, _v, ball, mut ws) = setup();
    let picks = vec![
        snap(&ws, "RACK-01"),
        snap(&ws, "SPK-L"),
        snap(&ws, "RACK-01"),
    ];
    ws.trace(&picks).unwrap();
    ws.create_run_from_route("C-002", 1, "tronc").unwrap();
    let before = result(&ws.state().unwrap(), "C-002").clone();
    let st = ws.add_drawing(&ball, true).unwrap();
    assert_eq!(*result(&st, "C-002"), before);
    assert!(ws.edit_run("PC-01", &picks[..2]).is_err());
    assert!(ws.remove_run("PC-01").is_err());
    assert_eq!(*result(&ws.state().unwrap(), "C-002"), before);
}

#[test]
fn removing_a_drawing_is_refused_while_it_owns_routes_or_is_open() {
    let (_p, _v, ball, mut ws) = setup();
    let venue_id = ws.state().unwrap().drawing_source_id.unwrap();
    ws.add_drawing(&ball, true).unwrap();
    // The venue drawing owns C-001.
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

#[test]
fn a_large_closed_drawing_is_measured_on_demand() {
    let (project, venue, ball, _ws) = setup();
    // The same drawing with a comment that takes it over the limit.
    let big = venue.with_file_name("big.dxf");
    let mut bytes = b"999\n".to_vec();
    bytes.resize(LARGE_DRAWING_BYTES as usize + 8, b'x');
    bytes.push(b'\n');
    bytes.extend_from_slice(VENUE);
    std::fs::write(&big, bytes).unwrap();
    let project = project.with_file_name("big.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&big, true).unwrap();
    ws.trace(&[snap(&ws, "RACK-01"), snap(&ws, "SPK-L")])
        .unwrap();
    let measured = result(&ws.state().unwrap(), "C-001").measured_path_um;
    assert!(measured.is_some());
    // Closing it costs nothing: it was measured while open.
    let st = ws.add_drawing(&ball, true).unwrap();
    assert_eq!(result(&st, "C-001").measured_path_um, measured);
    // Opening the project does not read it, and says so.
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert!(st.unrestored[0].unmeasured && !result(&st, "C-001").resolved);
    assert_eq!(result(&st, "C-001").measured_path_um, None);
    let st = ws.measure_drawings().unwrap();
    assert!(st.unrestored.is_empty());
    assert_eq!(result(&st, "C-001").measured_path_um, measured);
}
