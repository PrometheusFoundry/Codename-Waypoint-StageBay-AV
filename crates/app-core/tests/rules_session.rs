//! Slack policies per cable type in the drawing session (ADR-0003).
//! SYNTHETIC demo drawing and inventory fixture only (C-003 is 7 m).

use cablepath_app_core::{AppError, InventoryState, PlanSession, ProjectSource};
use cablepath_app_dto::SlackPolicyInputDto;
use cablepath_inventory::UM_PER_FOOT as FT;

const FIXTURE: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn session() -> PlanSession {
    let mut inv = InventoryState::new();
    inv.preview_bytes(FIXTURE).unwrap();
    inv.apply().unwrap();
    let mut s = PlanSession::demo().unwrap();
    s.set_inventory(inv.applied().cloned());
    let snap = |s: &PlanSession, tag: &str| {
        s.plan()
            .equipment
            .iter()
            .find(|b| b.tag.as_deref() == Some(tag))
            .unwrap()
            .snap_id()
    };
    for to in ["SPK-L", "SPK-R", "PJ-01"] {
        let picks = vec![snap(&s, "RACK-01"), snap(&s, to)];
        s.trace(&picks).unwrap();
    }
    s
}

fn input(
    family: Option<&str>,
    bp: u32,
    min_ft: i64,
    max_ft: i64,
    approved: bool,
) -> SlackPolicyInputDto {
    SlackPolicyInputDto {
        family: family.map(str::to_string),
        percent_bp: bp,
        min_um: min_ft * FT,
        max_um: max_ft * FT,
        approved_by: approved.then(|| "TD".to_string()),
        approved_date: approved.then(|| "2026-11-20".to_string()),
    }
}

#[test]
fn no_policy_means_no_slack() {
    let s = session();
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, r.measured_path_um);
}

#[test]
fn default_policy_applies_to_every_route_and_family_policy_wins() {
    let mut s = session();
    // Default 10 %, min 3', max 15'. 7 m * 10 % = 0.7 m < 3' -> 3'.
    s.set_slack(&input(None, 1_000, 3, 15, true)).unwrap();
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, Some(7_000_000 + 3 * FT));
    // SDI has its own 20 %, min 0, max 50': 7 m * 20 % = 1.4 m.
    s.set_route_cable_type("C-003", Some("SDI")).unwrap();
    s.set_slack(&input(Some("SDI"), 2_000, 0, 50, true))
        .unwrap();
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, Some(8_400_000));
    // Removing the SDI policy falls back to the default one.
    s.remove_slack(Some("SDI"));
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, Some(7_000_000 + 3 * FT));
}

#[test]
fn an_unapproved_policy_is_listed_but_excluded_with_a_warning() {
    let mut s = session();
    let p = s.set_slack(&input(None, 1_000, 3, 15, false)).unwrap();
    assert_eq!(p.approved_by, None);
    let r = s.calculate_route("C-003").unwrap();
    assert_eq!(r.required_length_um, r.measured_path_um);
    assert!(r.findings.iter().any(|f| f.code == "RULE_NOT_APPROVED"));
    assert_eq!(s.slack_policies().len(), 1);
}

#[test]
fn each_change_bumps_the_revision_and_bad_bounds_are_refused() {
    let mut s = session();
    assert_eq!(
        s.set_slack(&input(None, 1_000, 3, 15, true))
            .unwrap()
            .revision,
        1
    );
    assert_eq!(
        s.set_slack(&input(None, 1_500, 3, 15, true))
            .unwrap()
            .revision,
        2
    );
    assert!(matches!(
        s.set_slack(&input(None, 1_000, 20, 15, true)),
        Err(AppError::Rules(_))
    ));
    assert!(matches!(
        s.set_slack(&input(None, 10_001, 0, 15, true)),
        Err(AppError::Rules(_))
    ));
    // A refused change leaves the policy as it was.
    assert_eq!(s.slack_policies()[0].percent_bp, 1_500);
}
