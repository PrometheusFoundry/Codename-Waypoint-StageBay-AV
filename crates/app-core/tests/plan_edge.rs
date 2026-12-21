//! PlanSession edges on the SYNTHETIC demo drawing: id allocation, in-place
//! retrace, atomic multi-assign, shared-run replacement, library renames.

use cablepath_app_core::library::CableLibrary;
use cablepath_app_core::{AppError, PlanSession};
use cablepath_app_dto::CableTypeInputDto;
use cablepath_app_dto::picks::run_pick_id;
use cablepath_domain::measure::MeasurementSettings;
use cablepath_project_store::SharedRunRecord;

fn snap(s: &PlanSession, tag: &str) -> String {
    s.plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

fn two(s: &PlanSession, a: &str, b: &str) -> Vec<String> {
    vec![snap(s, a), snap(s, b)]
}

fn lib_with(names: &[&str]) -> Vec<cablepath_project_store::CableTypeRecord> {
    let mut lib = CableLibrary::new();
    for n in names {
        lib.create(
            &CableTypeInputDto {
                name: (*n).into(),
                default_quantity: 1,
                stock: "own".into(),
                lengths: "25 ft".into(),
                ..Default::default()
            },
            &MeasurementSettings::IMPERIAL,
        )
        .unwrap();
    }
    lib.types().to_vec()
}

fn run(id: &str, picks: Vec<String>) -> SharedRunRecord {
    SharedRunRecord {
        run_id: id.into(),
        name: id.into(),
        picks,
        drawing_source_id: None,
    }
}

#[test]
fn route_ids_follow_the_highest_numbered_id_including_reserved_ones() {
    let mut s = PlanSession::demo().unwrap();
    assert_eq!(s.next_route_id(&[]), "C-001");
    s.trace_as("C-007", &two(&s, "RACK-01", "SPK-L")).unwrap();
    assert_eq!(s.next_route_id(&[]), "C-008");
    // Routes that could not be restored keep their ids reserved; ids that
    // are not `C-<number>` are ignored rather than crashing the counter.
    let reserved = ["C-012".to_string(), "C-x".to_string(), "Z-99".to_string()];
    assert_eq!(s.next_route_id(&reserved), "C-013");
    // Removing the highest id does not renumber the others.
    s.remove_route("C-007").unwrap();
    assert_eq!(s.next_route_id(&[]), "C-001");
    // Numbers wider than 3 digits keep counting.
    s.trace_as("C-999", &two(&s, "RACK-01", "SPK-R")).unwrap();
    assert_eq!(s.next_route_id(&[]), "C-1000");
}

#[test]
fn an_existing_id_is_refused_and_nothing_is_added() {
    let mut s = PlanSession::demo().unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-L")).unwrap();
    let e = s
        .trace_as("C-001", &two(&s, "RACK-01", "SPK-R"))
        .unwrap_err();
    assert!(matches!(e, AppError::Plan(_)));
    assert_eq!(s.traced().len(), 1);
    assert_eq!(s.cable_types().len(), 1);
}

#[test]
fn retrace_keeps_id_slot_type_and_notes_and_a_failure_changes_nothing() {
    let mut s = PlanSession::demo().unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-L")).unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-R")).unwrap();
    s.set_library(lib_with(&["XLR"]));
    s.set_route_cable_type("C-001", Some("xlr")).unwrap();
    s.set_route_notes("C-001", "note").unwrap();

    let new_picks = two(&s, "RACK-01", "PJ-01");
    s.retrace("C-001", &new_picks).unwrap();
    assert_eq!(s.traced()[0].route.id, "C-001");
    assert_eq!(s.traced()[1].route.id, "C-002");
    assert_eq!(s.route_picks("C-001").unwrap(), new_picks.as_slice());
    assert_eq!(
        s.cable_types()[0].as_deref(),
        Some("XLR"),
        "canonical name kept"
    );

    let before = s.traced()[0].clone();
    assert!(s.retrace("C-001", &[snap(&s, "RACK-01")]).is_err());
    assert!(
        s.retrace("C-001", &["b:NOPE".into(), snap(&s, "RACK-01")])
            .is_err()
    );
    assert!(matches!(
        s.retrace("C-404", &new_picks),
        Err(AppError::UnknownRoute(_))
    ));
    assert_eq!(s.traced()[0], before);
    assert_eq!(s.route_picks("C-001").unwrap(), new_picks.as_slice());
}

#[test]
fn assigning_a_type_to_many_routes_is_all_or_nothing() {
    let mut s = PlanSession::demo().unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-L")).unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-R")).unwrap();
    s.set_library(lib_with(&["XLR", "BNC"]));
    let ids = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();

    assert!(matches!(
        s.set_cable_type_many(&ids(&["C-001", "C-404"]), Some("XLR")),
        Err(AppError::UnknownRoute(_))
    ));
    assert!(
        s.set_cable_type_many(&ids(&["C-001", "C-002"]), Some("Nope"))
            .is_err()
    );
    assert_eq!(s.cable_types(), [None, None], "nothing changed");

    s.set_cable_type_many(&ids(&["C-002", "C-001"]), Some(" bnc "))
        .unwrap();
    assert_eq!(
        s.cable_types(),
        [Some("BNC".to_string()), Some("BNC".to_string())]
    );
    // `None` clears; an empty id list is a no-op, not an error.
    s.set_cable_type_many(&ids(&["C-001"]), None).unwrap();
    s.set_cable_type_many(&[], Some("XLR")).unwrap();
    assert_eq!(s.cable_types(), [None, Some("BNC".to_string())]);
    assert!(s.set_route_cable_type("C-404", None).is_err());
}

#[test]
fn an_archived_type_is_refused_for_new_assignments_but_kept_on_old_ones() {
    let mut s = PlanSession::demo().unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-L")).unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-R")).unwrap();
    let mut types = lib_with(&["XLR"]);
    s.set_library(types.clone());
    s.set_route_cable_type("C-001", Some("XLR")).unwrap();
    types[0].archived = true;
    s.set_library(types);
    assert!(s.set_route_cable_type("C-002", Some("XLR")).is_err());
    assert_eq!(s.cable_types()[0].as_deref(), Some("XLR"));
}

#[test]
fn a_library_rename_follows_routes_whatever_the_accents_and_case() {
    let mut s = PlanSession::demo().unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-L")).unwrap();
    s.trace(&two(&s, "RACK-01", "SPK-R")).unwrap();
    s.set_library(lib_with(&["Câble Équilibré", "BNC"]));
    s.set_route_cable_type("C-001", Some("Câble Équilibré"))
        .unwrap();
    s.set_route_cable_type("C-002", Some("BNC")).unwrap();
    s.rename_cable_type("câble équilibré", "Câble symétrique");
    assert_eq!(
        s.cable_types(),
        [
            Some("Câble symétrique".to_string()),
            Some("BNC".to_string())
        ]
    );
}

#[test]
fn replacing_runs_is_all_or_nothing() {
    let mut s = PlanSession::demo().unwrap();
    let trunk = two(&s, "RACK-01", "SPK-L");
    s.replace_runs(vec![run("PC-01", trunk.clone())]).unwrap();
    s.trace(&[run_pick_id("PC-01", false), snap(&s, "SPK-R")])
        .unwrap();
    assert_eq!(s.routes_using("PC-01"), ["C-001"]);
    let before = (s.traced().to_vec(), s.runs().to_vec());

    // A run holding a run is refused, naming it.
    let e = s
        .replace_runs(vec![run(
            "PC-01",
            vec![run_pick_id("PC-02", false), snap(&s, "SPK-L")],
        )])
        .unwrap_err();
    assert!(e.to_string().contains("PC-01"), "{e}");
    // A run that does not trace, or one a cable depends on that vanished,
    // refuses the whole replacement.
    assert!(
        s.replace_runs(vec![run("PC-01", vec![snap(&s, "RACK-01")])])
            .is_err()
    );
    assert!(s.replace_runs(vec![run("PC-09", trunk.clone())]).is_err());
    assert_eq!((s.traced().to_vec(), s.runs().to_vec()), before);

    // A good replacement re-measures the cable on it.
    let other = two(&s, "RACK-01", "PJ-01");
    s.replace_runs(vec![run("PC-01", other.clone())]).unwrap();
    assert_ne!(s.traced()[0], before.0[0]);
    assert_eq!(s.runs()[0].picks, other);
}

#[test]
fn inlining_a_run_keeps_the_geometry_and_unknown_runs_are_ignored() {
    let mut s = PlanSession::demo().unwrap();
    let trunk = two(&s, "RACK-01", "SPK-L");
    s.replace_runs(vec![run("PC-01", trunk.clone())]).unwrap();
    s.trace(&[run_pick_id("PC-01", false), snap(&s, "SPK-R")])
        .unwrap();
    s.trace(&[snap(&s, "SPK-R"), run_pick_id("PC-01", true)])
        .unwrap();
    let before = s.traced().to_vec();
    s.inline_run("PC-09"); // unknown: no change
    assert_eq!(s.routes_using("PC-01"), ["C-001", "C-002"]);

    s.inline_run("PC-01");
    assert!(s.routes_using("PC-01").is_empty());
    let fwd = [trunk[0].clone(), trunk[1].clone(), snap(&s, "SPK-R")];
    let back = [snap(&s, "SPK-R"), trunk[1].clone(), trunk[0].clone()];
    assert_eq!(s.route_picks("C-001").unwrap(), fwd);
    assert_eq!(
        s.route_picks("C-002").unwrap(),
        back,
        "reversed use is reversed"
    );
    assert_eq!(s.traced(), before.as_slice(), "same geometry, same lengths");
}
