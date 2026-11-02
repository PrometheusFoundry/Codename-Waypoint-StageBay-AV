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
