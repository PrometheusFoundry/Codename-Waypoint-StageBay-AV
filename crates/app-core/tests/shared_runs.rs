//! Revamp stage 6c: shared runs. A stretch of route saved once (FOH to the
//! stage box) and used by several cables: each cable is measured over the
//! whole path, editing the run re-measures every cable on it, and removing
//! it keeps the cables' geometry. SYNTHETIC files only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::WorkspaceStateDto;
use cablepath_app_dto::picks::{free_pick_id, run_pick_id};
use std::path::PathBuf;

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-runs-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn measured(st: &WorkspaceStateDto, id: &str) -> Option<i64> {
    st.cable_list
        .results
        .iter()
        .find(|r| r.route_id == id)
        .unwrap_or_else(|| panic!("{id}"))
        .measured_path_um
}

#[test]
fn cables_share_a_run_and_follow_its_edits() {
    let root = tmp("runs");
    let originals = root.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let dxf = originals.join("plan.dxf");
    std::fs::write(&dxf, DXF).unwrap();
    let path = root.join("Runs.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    let start = ws.plan().unwrap().plan().snap_points()[0].clone();
    let f = |dx: f64, dy: f64| free_pick_id(start.at.x + dx, start.at.y + dy).unwrap();

    ws.trace(&[start.id.clone(), f(3000.0, 0.0), f(3000.0, 4000.0)])
        .unwrap();
    ws.set_route_notes("C-001", "FOH vers PJ").unwrap();
    // The first leg becomes shared run PC-01; C-001 keeps its length.
    let st = ws
        .create_run_from_route("C-001", 1, "FOH \u{2192} sc\u{e8}ne")
        .unwrap();
    assert_eq!(measured(&st, "C-001"), Some(7_000_000));
    let plan = st.plan.as_ref().unwrap();
    assert_eq!(
        plan.traced[0].picks,
        [run_pick_id("PC-01", false), f(3000.0, 4000.0)]
    );
    let run = &plan.shared_runs[0];
    assert_eq!(run.run_id, "PC-01");
    assert_eq!(run.name, "FOH \u{2192} sc\u{e8}ne");
    assert_eq!(run.measured_um, Some(3_000_000));
    assert_eq!(run.used_by, ["C-001"]);

    // A second cable starts with the run, then branches off.
    let st = ws
        .trace(&[run_pick_id("PC-01", false), f(3000.0, -4000.0)])
        .unwrap();
    assert_eq!(measured(&st, "C-002"), Some(7_000_000));
    // A third walks it backwards, ending at FOH.
    let st = ws
        .trace(&[
            f(6000.0, 3000.0),
            f(3000.0, 3000.0),
            run_pick_id("PC-01", true),
        ])
        .unwrap();
    assert_eq!(measured(&st, "C-003"), Some(9_000_000));
    assert_eq!(
        st.plan.as_ref().unwrap().shared_runs[0].used_by,
        ["C-001", "C-002", "C-003"]
    );

    // Edit the run once: every cable on it is re-measured.
    let st = ws
        .edit_run("PC-01", &[start.id.clone(), f(6000.0, 0.0)])
        .unwrap();
    assert_eq!(
        st.plan.as_ref().unwrap().shared_runs[0].measured_um,
        Some(6_000_000)
    );
    assert_eq!(measured(&st, "C-001"), Some(11_000_000));
    assert_eq!(measured(&st, "C-002"), Some(11_000_000));
    // (3000, 3000) to the new run end (6000, 0) is not a whole number of
    // millimetres: only check it changed with the run.
    assert!(measured(&st, "C-003").unwrap() > 9_000_000);

    // A bad edit, an unknown run or a nested run changes nothing.
    assert!(
        ws.edit_run("PC-01", &[start.id.clone(), "v:nope:0".into()])
            .is_err()
    );
    assert!(
        ws.edit_run("PC-01", std::slice::from_ref(&start.id))
            .is_err()
    );
    assert!(
        ws.edit_run("PC-09", &[start.id.clone(), f(1.0, 0.0)])
            .is_err()
    );
    assert!(
        ws.edit_run("PC-01", &[start.id.clone(), run_pick_id("PC-01", false)])
            .is_err()
    );
    assert!(
        ws.trace(&[run_pick_id("PC-09", false), f(1.0, 1.0)])
            .is_err()
    );
    assert!(
        ws.create_run_from_route("C-002", 1, "x").is_err(),
        "already on a run"
    );
    let st = ws.state().unwrap();
    assert_eq!(measured(&st, "C-001"), Some(11_000_000));
    assert_eq!(st.cable_list.results.len(), 3);

    // Reopen: the run and every cable on it come back the same.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert!(st.unrestored.is_empty(), "{:?}", st.unrestored);
    assert_eq!(measured(&st, "C-001"), Some(11_000_000));
    assert_eq!(measured(&st, "C-002"), Some(11_000_000));
    let c003 = measured(&st, "C-003");
    assert_eq!(st.plan.as_ref().unwrap().shared_runs[0].used_by.len(), 3);
    assert_eq!(
        st.cable_list
            .routes
            .iter()
            .find(|r| r.route_id == "C-001")
            .unwrap()
            .notes,
        "FOH vers PJ"
    );

    // Remove the run: cables keep its points as their own, same lengths.
    let st = ws.remove_run("PC-01").unwrap();
    let plan = st.plan.as_ref().unwrap();
    assert!(plan.shared_runs.is_empty());
    assert_eq!(
        plan.traced[0].picks,
        [start.id.clone(), f(6000.0, 0.0), f(3000.0, 4000.0)]
    );
    assert_eq!(measured(&st, "C-001"), Some(11_000_000));
    assert_eq!(measured(&st, "C-003"), c003);
    // Run ids are never reused.
    let st = ws.create_run_from_route("C-002", 1, "").unwrap();
    assert_eq!(st.plan.as_ref().unwrap().shared_runs[0].run_id, "PC-02");
    assert_eq!(st.plan.as_ref().unwrap().shared_runs[0].name, "PC-02");
    assert!(ws.rename_run("PC-02", "  ").is_err());
    let st = ws.rename_run("PC-02", "Tronc nord").unwrap();
    assert_eq!(st.plan.as_ref().unwrap().shared_runs[0].name, "Tronc nord");
}
