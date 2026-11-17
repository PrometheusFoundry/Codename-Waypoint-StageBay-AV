//! SyntheticProject tests. All data is synthetic.
use cablepath_app_core::{AppError, ProjectSource, RouteSummary, SyntheticProject};
use cablepath_app_dto::CalculationResultDto;

fn fixture(name: &str) -> CalculationResultDto {
    let path = format!(
        "{}/../../apps/desktop-ui/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    );
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

#[test]
fn list_routes_is_in_stable_order() {
    let ids: Vec<String> = SyntheticProject::new()
        .list_routes()
        .into_iter()
        .map(|r: RouteSummary| r.route_id)
        .collect();
    assert_eq!(ids, ["R-001", "R-002", "R-003"]);
}

#[test]
fn every_synthetic_label_says_synthetic() {
    assert!(
        SyntheticProject::new()
            .list_routes()
            .iter()
            .all(|r| r.label.starts_with("SYNTHETIC"))
    );
}

#[test]
fn unknown_route_id_is_an_error_not_a_guess() {
    let err = SyntheticProject::new()
        .calculate_route("R-999")
        .unwrap_err();
    assert_eq!(err, AppError::UnknownRoute("R-999".into()));
    assert_eq!(
        serde_json::to_string(&err).unwrap(),
        "\"unknown route id: R-999\""
    );
}

#[test]
fn results_equal_committed_fixtures() {
    let p = SyntheticProject::new();
    assert_eq!(
        p.calculate_route("R-001").unwrap(),
        fixture("resolved.json")
    );
    assert_eq!(
        p.calculate_route("R-002").unwrap(),
        fixture("unresolved.json")
    );
    assert_eq!(
        p.calculate_route("R-003").unwrap(),
        fixture("stock-invalid.json")
    );
}

#[test]
fn every_synthetic_route_is_flagged_synthetic() {
    let routes = SyntheticProject::new().list_routes();
    assert!(!routes.is_empty() && routes.iter().all(|r| r.synthetic));
}

/// The demo build's whole-project fixture, generated from the core.
/// Regenerate with `UPDATE_FIXTURES=1 cargo test -p cablepath-app-core`.
#[test]
fn snapshot_equals_committed_fixture() {
    let snap = cablepath_app_core::snapshot(&SyntheticProject::new()).unwrap();
    let path = format!(
        "{}/../../apps/desktop-ui/fixtures/snapshot.json",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("UPDATE_FIXTURES").is_some() {
        let mut s = serde_json::to_string_pretty(&snap).unwrap();
        s.push('\n');
        std::fs::write(&path, s).unwrap();
    }
    let committed: cablepath_app_dto::ProjectSnapshotDto =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(snap, committed);
}

#[test]
fn synthetic_summary_counts_only_the_resolved_route() {
    let s = cablepath_app_core::snapshot(&SyntheticProject::new())
        .unwrap()
        .summary;
    assert_eq!((s.route_count, s.resolved_count), (3, 1));
    assert_eq!(s.unresolved_route_ids, ["R-002", "R-003"]);
    assert_eq!(s.total_required_resolved_um, Some(25_900_000));
    assert_eq!(s.margins.len(), 1);
    assert_eq!(s.margins[0].margin_um, 4_100_000);
    assert_eq!(s.stock.len(), 1);
    assert_eq!((s.stock[0].length_um, s.stock[0].count), (30_000_000, 1));
}
