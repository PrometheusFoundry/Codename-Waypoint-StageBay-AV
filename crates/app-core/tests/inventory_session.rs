//! Stock inventory in the app session: preview, apply, cable type per
//! route, and the engine's result with the family catalog. SYNTHETIC
//! fixture only; the routes are the demo drawing (C-001 and C-002 are
//! 40 m, C-003 is 7 m).

use cablepath_app_core::{AppError, InventoryState, PlanSession, ProjectSource};
use cablepath_app_dto::{FamilyChangeDto, StockSelectionDto};
use cablepath_inventory::UM_PER_FOOT as FT;

const FIXTURE: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn block(s: &PlanSession, tag: &str) -> String {
    s.plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

fn traced_session(inv: &InventoryState) -> PlanSession {
    let mut s = PlanSession::demo().unwrap();
    s.set_inventory(inv.applied().cloned());
    for to in ["SPK-L", "SPK-R", "PJ-01"] {
        let picks = vec![block(&s, "RACK-01"), block(&s, to)];
        s.trace(&picks).unwrap();
    }
    s
}

fn applied(bytes: &[u8]) -> InventoryState {
    let mut inv = InventoryState::new();
    inv.preview_bytes(bytes).unwrap();
    inv.apply().unwrap();
    inv
}

#[test]
fn preview_changes_nothing_until_apply() {
    let mut inv = InventoryState::new();
    let p = inv.preview_bytes(FIXTURE).unwrap();
    assert!(inv.applied().is_none() && inv.status().is_none());
    assert_eq!(p.families.len(), 24);
    assert!(p.families.iter().all(|f| f.change == FamilyChangeDto::New));
    assert!(!p.unchanged);
    // Cancel drops the preview: there is nothing left to apply.
    inv.cancel();
    assert!(matches!(inv.apply(), Err(AppError::Inventory(_))));
    inv.preview_bytes(FIXTURE).unwrap();
    let status = inv.apply().unwrap();
    assert_eq!(status.family_count, 24);
    assert_eq!(inv.status().unwrap().revision, p.revision);
}

#[test]
fn a_failed_preview_leaves_no_stale_pending_import() {
    let mut inv = InventoryState::new();
    inv.preview_bytes(FIXTURE).unwrap();
    assert!(inv.preview_bytes(b"\"Nope\"\n").is_err());
    assert!(matches!(inv.apply(), Err(AppError::Inventory(_))));
}

#[test]
fn re_importing_the_same_file_is_a_no_op() {
    let mut inv = applied(FIXTURE);
    let before = inv.status().unwrap();
    let p = inv.preview_bytes(FIXTURE).unwrap();
    assert!(p.unchanged);
    assert_eq!(p.revision, before.revision);
    assert!(
        p.families
            .iter()
            .all(|f| f.change == FamilyChangeDto::Unchanged
                && f.removed_lengths_um.is_empty()
                && f.lengths.iter().all(|l| !l.added))
    );
    assert!(p.removed_families.is_empty());
    assert_eq!(inv.apply().unwrap(), before);
}

#[test]
fn the_diff_against_the_applied_inventory_lists_added_and_removed() {
    let old = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"XLR3 25'\",\"1\"\n\"2\",\"DVI 15'\",\"1\"\n";
    let new = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"XLR3 25'\",\"1\"\n\"2\",\"XLR3 50'\",\"1\"\n";
    let mut inv = applied(old);
    let p = inv.preview_bytes(new).unwrap();
    assert!(!p.unchanged);
    let x = &p.families[0];
    assert_eq!(
        (x.name.as_str(), x.change),
        ("XLR3", FamilyChangeDto::Changed)
    );
    assert_eq!(
        x.lengths
            .iter()
            .map(|l| (l.length_um, l.added))
            .collect::<Vec<_>>(),
        vec![(25 * FT, false), (50 * FT, true)]
    );
    assert_eq!(p.removed_families[0].name, "DVI");
    assert_eq!(p.removed_families[0].lengths_um, vec![15 * FT]);
}

#[test]
fn sdi_route_picks_the_shortest_fixture_length_at_least_the_route() {
    let inv = applied(FIXTURE);
    let mut s = traced_session(&inv);
    // C-003 is 7 m: the default catalog gives 10 m.
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(
        r.stock,
        StockSelectionDto::Selected {
            length_um: 10_000_000,
            catalog_revision: "CAT-2026-01".into()
        }
    );
    s.set_route_cable_type("C-003", Some("SDI")).unwrap();
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, Some(7_000_000));
    // SDI stock is 10', 25', 50', 100': 25' = 7.62 m is the first >= 7 m.
    assert_eq!(
        r.stock,
        StockSelectionDto::Selected {
            length_um: 25 * FT,
            catalog_revision: format!("{}/SDI", inv.status().unwrap().revision)
        }
    );
    let routes = s.list_routes();
    assert_eq!(routes[2].cable_type.as_deref(), Some("SDI"));
    assert_eq!(routes[2].connector.as_deref(), Some("BNC"));
    assert_eq!(routes[0].cable_type, None);
    // Clearing the type returns to the default catalog.
    s.set_route_cable_type("C-003", None).unwrap();
    assert_eq!(s.list_routes()[2].cable_type, None);
}

#[test]
fn a_route_longer_than_the_longest_stock_joins_cables() {
    // ADR-0003 (was STOCK_EXCEEDS_MAX before joining): 40 m = 131' 2 13/16"
    // exceeds the longest fixture XLR3 (100'), so 100' + 50' (150' >= 131.2')
    // are joined and the route stays resolved.
    let inv = applied(FIXTURE);
    let mut s = traced_session(&inv);
    s.set_route_cable_type("C-001", Some("XLR3")).unwrap();
    let r = s.calculate_route("C-001").unwrap();
    assert!(r.resolved);
    assert_eq!(
        r.stock,
        StockSelectionDto::Joined {
            pieces_um: vec![100 * FT, 50 * FT],
            catalog_revision: format!("{}/XLR3", inv.status().unwrap().revision)
        }
    );
    let f = r
        .findings
        .iter()
        .find(|f| f.code == "STOCK_JOINED")
        .expect("STOCK_JOINED");
    assert_eq!(
        f.subject,
        format!("{}/XLR3", inv.status().unwrap().revision)
    );
    assert!(!r.findings.iter().any(|f| f.code == "STOCK_EXCEEDS_MAX"));
    // The core totals follow: all three routes resolved, margin from the core.
    let snap = s.state().unwrap().snapshot;
    assert_eq!(snap.summary.resolved_count, 3);
    assert!(snap.summary.unresolved_route_ids.is_empty());
    let m = snap
        .summary
        .margins
        .iter()
        .find(|m| m.route_id == "C-001")
        .expect("margin");
    assert_eq!(m.margin_um, 150 * FT - 40_000_000);
}

#[test]
fn a_40_m_route_picks_the_next_family_length() {
    let csv = b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"XLR3 50'\",\"1\"\n\"2\",\"XLR3 150'\",\"1\"\n";
    let inv = applied(csv);
    let mut s = traced_session(&inv);
    s.set_route_cable_type("C-001", Some("XLR3")).unwrap();
    let r = s.calculate_route("C-001").unwrap();
    // 40 m > 50' (15.24 m), so 150' (45.72 m).
    assert_eq!(
        r.stock,
        StockSelectionDto::Selected {
            length_um: 150 * FT,
            catalog_revision: format!("{}/XLR3", inv.status().unwrap().revision)
        }
    );
}

#[test]
fn unknown_family_or_route_is_refused() {
    let none = InventoryState::new();
    let mut s = traced_session(&none);
    // No inventory applied: no family can be set.
    assert!(matches!(
        s.set_route_cable_type("C-001", Some("SDI")),
        Err(AppError::Inventory(_))
    ));
    let inv = applied(FIXTURE);
    s.set_inventory(inv.applied().cloned());
    assert!(matches!(
        s.set_route_cable_type("C-001", Some("Inconnu")),
        Err(AppError::Inventory(_))
    ));
    assert!(matches!(
        s.set_route_cable_type("C-999", Some("SDI")),
        Err(AppError::UnknownRoute(_))
    ));
}

#[test]
fn a_family_dropped_by_a_new_inventory_leaves_the_route_unresolved() {
    let mut inv = applied(FIXTURE);
    let mut s = traced_session(&inv);
    s.set_route_cable_type("C-003", Some("SDI")).unwrap();
    inv.preview_bytes(b"\"Product Id\",\"Product Name\",\"Owned\"\n\"1\",\"XLR3 25'\",\"1\"\n")
        .unwrap();
    inv.apply().unwrap();
    s.set_inventory(inv.applied().cloned());
    let r = s.calculate_route("C-003").unwrap();
    assert!(!r.resolved);
    assert!(r.findings.iter().any(|f| f.code == "STOCK_CATALOG_MISSING"));
    // The family stays named on the route; it is not moved silently.
    assert_eq!(s.list_routes()[2].cable_type.as_deref(), Some("SDI"));
    assert_eq!(s.list_routes()[2].connector, None);
}

#[test]
fn undo_drops_the_cable_type_with_the_route() {
    let inv = applied(FIXTURE);
    let mut s = traced_session(&inv);
    s.set_route_cable_type("C-003", Some("SDI")).unwrap();
    s.undo_last();
    let picks = vec![block(&s, "RACK-01"), block(&s, "PJ-01")];
    s.trace(&picks).unwrap();
    assert_eq!(s.list_routes()[2].cable_type, None);
}

#[test]
fn preview_path_refuses_bad_paths() {
    let mut inv = InventoryState::new();
    for p in [
        "inventory.csv",
        "/tmp/inventory.txt",
        "/nonexistent/cablepath/p.csv",
        "//host/share/p.csv",
    ] {
        let e = inv.preview_path(std::path::Path::new(p));
        assert!(matches!(e, Err(AppError::Inventory(_))), "{p}");
    }
}

#[test]
fn preview_path_reads_a_csv_without_changing_it() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../inventory/tests/fixtures/synthetic-inventory.csv")
        .canonicalize()
        .unwrap();
    let before = std::fs::read(&path).unwrap();
    let mut inv = InventoryState::new();
    let p = inv.preview_path(&path).unwrap();
    assert_eq!(p.families.len(), 24);
    assert_eq!(std::fs::read(&path).unwrap(), before);
}
