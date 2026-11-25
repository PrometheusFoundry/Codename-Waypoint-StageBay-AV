//! Revamp stage 7a: the project's cable library (spec §8). A route's cable
//! type picks its standard lengths from the library (own list) or from the
//! inventory; results record the library revision; edits, renames and
//! archives are saved and re-applied on reopen. SYNTHETIC files only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::picks::free_pick_id;
use cablepath_app_dto::{CableTypeInputDto, StockSelectionDto, WorkspaceStateDto};
use std::path::PathBuf;

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");
const FT: i64 = 304_800;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-lib-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn input(name: &str, lengths: &str) -> CableTypeInputDto {
    CableTypeInputDto {
        name: name.into(),
        category: "Audio".into(),
        manufacturer: "Mogami".into(),
        part_number: "2534".into(),
        description: "Micro".into(),
        connector: "XLR3".into(),
        color: "#22C3EE".into(),
        default_quantity: 1,
        notes: String::new(),
        stock: "own".into(),
        lengths: lengths.into(),
    }
}

fn result(st: &WorkspaceStateDto, id: &str) -> cablepath_app_dto::CalculationResultDto {
    st.cable_list
        .results
        .iter()
        .find(|r| r.route_id == id)
        .unwrap()
        .clone()
}

fn single(r: &cablepath_app_dto::CalculationResultDto) -> (i64, String) {
    match &r.stock {
        StockSelectionDto::Selected {
            length_um,
            catalog_revision,
        } => (*length_um, catalog_revision.clone()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn routes_take_their_standard_lengths_from_the_library() {
    let root = tmp("lib");
    let originals = root.join("originals");
    std::fs::create_dir_all(&originals).unwrap();
    let dxf = originals.join("plan.dxf");
    let csv = originals.join("ProductList.csv");
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    let path = root.join("Lib.cablepath");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    let start = ws.plan().unwrap().plan().snap_points()[0].clone();
    // A 6 m (19' 8.2") straight run.
    let end = free_pick_id(start.at.x + 6000.0, start.at.y).unwrap();
    ws.trace(&[start.id.clone(), end]).unwrap();

    // Bad inputs are refused with nothing saved.
    assert!(ws.create_cable_type(&input("", "25'")).is_err());
    assert!(ws.create_cable_type(&input("Micro", "")).is_err());
    assert!(ws.create_cable_type(&input("Micro", "25'; abc")).is_err());
    assert!(
        ws.create_cable_type(&input("Micro", "1/32\"")).is_err(),
        "not exact"
    );
    let mut bad = input("Micro", "25'");
    bad.color = "red".into();
    assert!(ws.create_cable_type(&bad).is_err());
    assert!(ws.state().unwrap().library.is_empty());

    // Own lengths, typed in any order and unit; sorted, duplicates dropped.
    let st = ws
        .create_cable_type(&input("Micro Mogami", "50'; 10'; 25'; 7,62 m"))
        .unwrap();
    let t = &st.library[0];
    assert_eq!(t.type_id, "CT-001");
    assert_eq!(t.color, "#22c3ee");
    assert_eq!(t.lengths_um, [10 * FT, 25 * FT, 50 * FT]);
    assert_eq!(t.catalog_revision.as_deref(), Some("LIB-CT-001-r1"));
    assert!(
        ws.create_cable_type(&input("micro mogami", "10'")).is_err(),
        "same name"
    );

    // Assign it (any case): the route stores the library name, picks 25'
    // and records the library revision.
    let st = ws
        .set_route_cable_type("C-001", Some("MICRO mogami"))
        .unwrap();
    assert_eq!(
        st.cable_list.routes[0].cable_type.as_deref(),
        Some("Micro Mogami")
    );
    assert_eq!(st.cable_list.routes[0].connector.as_deref(), Some("XLR3"));
    assert_eq!(
        single(&result(&st, "C-001")),
        (25 * FT, "LIB-CT-001-r1".into())
    );
    assert_eq!(st.library[0].routes, 1);

    // Edit the lengths and rename: the route follows, revision 2.
    let st = ws
        .update_cable_type("CT-001", &input("Micro M", "20'; 30'"))
        .unwrap();
    assert_eq!(
        st.cable_list.routes[0].cable_type.as_deref(),
        Some("Micro M")
    );
    assert_eq!(
        single(&result(&st, "C-001")),
        (20 * FT, "LIB-CT-001-r2".into())
    );

    // An inventory-backed type uses the applied inventory's family.
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();
    let mut inv = input("XLR3", "");
    inv.stock = "inventory".into();
    let st = ws.create_cable_type(&inv).unwrap();
    let xlr = st.library.iter().find(|t| t.name == "XLR3").unwrap();
    assert!(xlr.catalog_revision.as_deref().unwrap().starts_with("INV-"));
    assert!(!xlr.lengths_um.is_empty());

    // Duplicate and archive: an archived type can't be assigned to more
    // routes, but routes that have it keep it.
    let st = ws.duplicate_cable_type("CT-001").unwrap();
    let copy = st
        .library
        .iter()
        .find(|t| t.name == "Micro M (copie)")
        .unwrap();
    assert_eq!(copy.type_id, "CT-003");
    assert_eq!(copy.revision, 1);
    let st = ws.archive_cable_type("CT-001", true).unwrap();
    assert!(st.library[0].archived);
    assert_eq!(single(&result(&st, "C-001")).0, 20 * FT);
    assert!(ws.set_route_cable_type("C-001", Some("Micro M")).is_err());

    // Reopen: library, assignment and result come back the same.
    drop(ws);
    let ws = ProjectWorkspace::open(&path).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(st.library.len(), 3);
    assert!(st.library[0].archived);
    assert_eq!(st.library[0].revision, 3);
    assert_eq!(
        single(&result(&st, "C-001")),
        (20 * FT, "LIB-CT-001-r3".into())
    );
}
