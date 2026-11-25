//! Revamp stage 6b: edit a traced route (move, insert or delete points).
//! The route keeps its id, order, cable type and notes, is re-measured from
//! the new picks, survives a reopen, and a bad edit changes nothing.
//! SYNTHETIC files only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::picks::free_pick_id;
use std::path::PathBuf;

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-edit-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn measured(st: &cablepath_app_dto::WorkspaceStateDto, id: &str) -> Option<i64> {
    st.cable_list
        .results
        .iter()
        .find(|r| r.route_id == id)
        .unwrap_or_else(|| panic!("{id}"))
        .measured_path_um
}

#[test]
fn editing_a_route_retraces_it_in_place() {
    let root = tmp("edit");
    let originals = root.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let dxf = originals.join("plan.dxf");
    let csv = originals.join("ProductList.csv");
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    let path = root.join("Edit.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();

    let start = ws.plan().unwrap().plan().snap_points()[0].clone();
    let f = |dx: f64, dy: f64| free_pick_id(start.at.x + dx, start.at.y + dy).unwrap();
    // Two cables, so the edited one must keep its place in the list.
    ws.trace(&[start.id.clone(), f(3000.0, 0.0)]).unwrap();
    let st = ws.trace(&[start.id.clone(), f(0.0, 2000.0)]).unwrap();
    assert_eq!(measured(&st, "C-001"), Some(3_000_000));
    ws.set_route_cable_type("C-001", Some("XLR3")).unwrap();
    ws.set_route_notes("C-001", "via passerelle").unwrap();

    // The picks come back with the plan so the UI can edit them.
    let plan = ws.state().unwrap().plan.unwrap();
    assert_eq!(plan.traced[0].picks, vec![start.id.clone(), f(3000.0, 0.0)]);

    // Insert a point (3-4-5 detour) and move the end: 3000 + 4000 mm.
    let edited = vec![start.id.clone(), f(3000.0, 0.0), f(3000.0, 4000.0)];
    let st = ws.edit_route("C-001", &edited).unwrap();
    assert_eq!(measured(&st, "C-001"), Some(7_000_000));
    assert_eq!(measured(&st, "C-002"), Some(2_000_000));
    let ids: Vec<_> = st.cable_list.results.iter().map(|r| &r.route_id).collect();
    assert_eq!(ids[..2], ["C-001", "C-002"]);
    let row = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == "C-001")
        .unwrap();
    assert_eq!(row.cable_type.as_deref(), Some("XLR3"));
    assert_eq!(row.notes, "via passerelle");
    assert_eq!(st.plan.as_ref().unwrap().traced[0].picks, edited);

    // A bad edit (unknown snap, one point, unknown route) changes nothing.
    assert!(
        ws.edit_route("C-001", &[start.id.clone(), "v:nope:0".into()])
            .is_err()
    );
    assert!(
        ws.edit_route("C-001", std::slice::from_ref(&start.id))
            .is_err()
    );
    assert!(ws.edit_route("C-404", &edited).is_err());
    assert_eq!(measured(&ws.state().unwrap(), "C-001"), Some(7_000_000));

    // Delete the middle point: straight 5000 mm diagonal. Then reopen.
    let st = ws
        .edit_route("C-001", &[start.id.clone(), f(3000.0, 4000.0)])
        .unwrap();
    assert_eq!(measured(&st, "C-001"), Some(5_000_000));
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert!(st.unrestored.is_empty(), "{:?}", st.unrestored);
    assert_eq!(measured(&st, "C-001"), Some(5_000_000));
    let row = st
        .cable_list
        .routes
        .iter()
        .find(|r| r.route_id == "C-001")
        .unwrap();
    assert_eq!(row.cable_type.as_deref(), Some("XLR3"));
}
