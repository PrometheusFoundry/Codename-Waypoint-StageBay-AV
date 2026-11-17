//! StoreProject: the app reading routes from a saved project. Synthetic data,
//! temp folders only.

use cablepath_app_core::{
    AppError, ProjectSource, StoreProject, SyntheticProject, create_project, open_project,
    save_synthetic_demo, snapshot,
};
use cablepath_domain::*;
use cablepath_project_store::{ProjectStore, StoredRoute};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "cablepath-app-core-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Tmp(root)
    }
    fn project(&self) -> PathBuf {
        self.0.join("demo.cablepath")
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn saved_demo_reopens_with_identical_results() {
    let tmp = Tmp::new();
    save_synthetic_demo(&tmp.project()).unwrap();
    let stored: StoreProject = open_project(&tmp.project()).unwrap();
    let synthetic = SyntheticProject::new();

    let ids: Vec<String> = stored
        .list_routes()
        .into_iter()
        .map(|r| r.route_id)
        .collect();
    assert_eq!(ids, ["R-001", "R-002", "R-003"]);
    for id in &ids {
        assert_eq!(
            stored.calculate_route(id).unwrap(),
            synthetic.calculate_route(id).unwrap(),
            "route {id}"
        );
    }
}

#[test]
fn saved_demo_keeps_its_synthetic_flag_and_labels() {
    let tmp = Tmp::new();
    save_synthetic_demo(&tmp.project()).unwrap();
    let summaries = open_project(&tmp.project()).unwrap().list_routes();
    assert!(summaries.iter().all(|r| r.synthetic));
    assert!(summaries.iter().all(|r| r.label.starts_with("SYNTHETIC")));
}

#[test]
fn new_project_is_empty() {
    let tmp = Tmp::new();
    create_project(&tmp.project()).unwrap();
    assert!(
        open_project(&tmp.project())
            .unwrap()
            .list_routes()
            .is_empty()
    );
}

#[test]
fn unknown_route_in_a_stored_project_is_an_error() {
    let tmp = Tmp::new();
    let stored = save_synthetic_demo(&tmp.project()).unwrap();
    assert_eq!(
        stored.calculate_route("R-999").unwrap_err(),
        AppError::UnknownRoute("R-999".into())
    );
}

#[test]
fn project_paths_must_end_in_cablepath_and_nothing_is_created_otherwise() {
    let tmp = Tmp::new();
    let bad = tmp.0.join("not-a-project");
    for result in [
        create_project(&bad).map(|_| ()),
        save_synthetic_demo(&bad).map(|_| ()),
        open_project(&bad).map(|_| ()),
    ] {
        assert!(matches!(result, Err(AppError::InvalidProjectPath(_))));
    }
    assert!(!bad.exists());
}

#[test]
fn opening_a_missing_project_or_recreating_an_existing_one_fails() {
    let tmp = Tmp::new();
    assert!(matches!(
        open_project(&tmp.project()),
        Err(AppError::Store(_))
    ));
    save_synthetic_demo(&tmp.project()).unwrap();
    assert!(matches!(
        save_synthetic_demo(&tmp.project()),
        Err(AppError::Store(_))
    ));
    assert!(matches!(
        create_project(&tmp.project()),
        Err(AppError::Store(_))
    ));
    // The existing project is untouched.
    assert_eq!(open_project(&tmp.project()).unwrap().list_routes().len(), 3);
}

// --- F1: input the store keeps is flagged by the domain ---

#[test]
fn stored_duplicates_negatives_and_missing_catalog_are_flagged_not_lost() {
    let tmp = Tmp::new();
    let seg = |id: &str, um: i64| RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    };
    let rule = |id: &str, um: i64| RoutingRule {
        id: id.into(),
        name: "Slack".into(),
        kind: RuleKind::Slack,
        length: Length::from_um(um),
        approval: Approval::Approved {
            by: "TD".into(),
            date: "2026-11-17".into(),
        },
        revision: 1,
    };
    let routes = vec![
        StoredRoute {
            label: "SYNTHETIC: flagged".into(),
            route: Route {
                id: "R-X".into(),
                segments: vec![seg("S1", 1_000_000), seg("S1", -2_000_000)],
            },
            rules: vec![rule("SL1", 500_000), rule("SL1", -1)],
            catalog: Some(StockCatalog {
                revision: "CAT".into(),
                lengths: vec![Length::from_um(30_000_000)],
            }),
            synthetic: true,
        },
        StoredRoute {
            label: "SYNTHETIC: no catalog".into(),
            route: Route {
                id: "R-Y".into(),
                segments: vec![seg("S1", 1_000_000)],
            },
            rules: vec![],
            catalog: None,
            synthetic: true,
        },
    ];
    ProjectStore::create(&tmp.project())
        .unwrap()
        .save(&routes)
        .unwrap();
    let project = open_project(&tmp.project()).unwrap();
    let codes = |id: &str| -> Vec<String> {
        project
            .calculate_route(id)
            .unwrap()
            .findings
            .into_iter()
            .map(|f| f.code)
            .collect()
    };
    let x = codes("R-X");
    for code in ["SEGMENT_DUPLICATE", "RULE_DUPLICATE", "NEGATIVE_LENGTH"] {
        assert!(x.iter().any(|c| c == code), "R-X missing {code}: {x:?}");
    }
    let y = codes("R-Y");
    assert!(y.iter().any(|c| c == "STOCK_CATALOG_MISSING"), "{y:?}");
}

// --- F6: project paths are local, absolute, .cablepath (any case) ---

#[test]
fn the_extension_check_ignores_case() {
    let tmp = Tmp::new();
    let p = tmp.0.join("Venue.CablePath");
    create_project(&p).unwrap();
    assert!(open_project(&p).unwrap().list_routes().is_empty());
}

#[test]
fn relative_unc_verbatim_and_dotdot_paths_are_refused_before_touching_disk() {
    let tmp = Tmp::new();
    let dotdot = tmp.0.join("sub").join("..").join("up.cablepath");
    let bad: Vec<std::path::PathBuf> = vec![
        "relative.cablepath".into(),
        r"\\server\share\remote.cablepath".into(),
        r"\\?\C:\verbatim.cablepath".into(),
        "//server/share/remote.cablepath".into(),
        dotdot,
    ];
    for p in &bad {
        assert!(
            matches!(create_project(p), Err(AppError::InvalidProjectPath(_))),
            "{p:?}"
        );
        assert!(
            matches!(open_project(p), Err(AppError::InvalidProjectPath(_))),
            "{p:?}"
        );
    }
    assert!(!std::path::Path::new("relative.cablepath").exists());
    assert!(!tmp.0.join("up.cablepath").exists());
}

// --- F4: a failed demo save leaves nothing behind ---

#[test]
fn saving_the_demo_into_a_missing_folder_creates_nothing() {
    let tmp = Tmp::new();
    let parent = tmp.0.join("missing");
    let p = parent.join("demo.cablepath");
    assert!(matches!(save_synthetic_demo(&p), Err(AppError::Store(_))));
    assert!(!parent.exists());
}

// --- F2: one call returns every route with its result ---

#[test]
fn snapshot_pairs_every_route_with_its_result_in_order() {
    let tmp = Tmp::new();
    let stored = save_synthetic_demo(&tmp.project()).unwrap();
    let synthetic = SyntheticProject::new();
    for project in [&stored as &dyn ProjectSource, &synthetic] {
        let snap = snapshot(project).unwrap();
        assert_eq!(snap.routes, project.list_routes());
        assert_eq!(snap.routes.len(), snap.results.len());
        for (route, result) in snap.routes.iter().zip(&snap.results) {
            assert_eq!(route.route_id, result.route_id);
            assert_eq!(result, &project.calculate_route(&route.route_id).unwrap());
        }
    }
}

/// F9: the messages shown in the French UI are French, and serialized as-is.
#[test]
fn errors_shown_in_the_ui_are_french() {
    let tmp = Tmp::new();
    let bad = open_project(&tmp.0.join("notes.txt")).unwrap_err();
    let text = serde_json::to_string(&bad).unwrap();
    assert!(text.starts_with("\"chemin de projet refusé"), "{text}");
    assert!(text.contains(".cablepath"), "{text}");

    let missing = open_project(&tmp.project()).unwrap_err().to_string();
    assert!(missing.starts_with("aucun projet à "), "{missing}");
    assert!(missing.contains("demo.cablepath"), "{missing}");

    save_synthetic_demo(&tmp.project()).unwrap();
    let exists = create_project(&tmp.project()).unwrap_err().to_string();
    assert!(exists.ends_with("existe déjà"), "{exists}");
    for english in ["not a project", "already exists", "no project at"] {
        assert!(!text.contains(english) && !missing.contains(english) && !exists.contains(english));
    }
}

/// M1.3 through the app layer: register, list, refuse, French errors.
#[test]
fn sources_register_through_the_app_layer() {
    use cablepath_app_core::{list_sources, register_source};
    let tmp = Tmp::new();
    save_synthetic_demo(&tmp.project()).unwrap();
    let original = tmp.0.join("plan.dxf");
    std::fs::write(&original, b"SYNTHETIC SOURCE FILE\nnot client data\n").unwrap();

    let s = register_source(&tmp.project(), &original, true).unwrap();
    assert!(s.newly_registered);
    assert_eq!(
        s.sha256,
        "2ea8d882a9eeb7b876caf6c31e80a7097ca442bf9be4e3b838dd218152aed092"
    );
    assert_eq!(s.policy, "copy");
    assert_eq!(
        s.stored_path.as_deref(),
        Some(format!("sources/originals/{}/plan.dxf", s.id).as_str())
    );
    let again = register_source(&tmp.project(), &original, false).unwrap();
    assert!(!again.newly_registered);
    assert_eq!(again.policy, "copy", "the first registration stands");

    let listed = list_sources(&tmp.project()).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, s.id);
    // Registering a source does not touch the routes.
    assert_eq!(open_project(&tmp.project()).unwrap().list_routes().len(), 3);

    let err = register_source(&tmp.project(), &tmp.0.join("nope.dxf"), true).unwrap_err();
    assert!(
        err.to_string().starts_with("fichier source introuvable"),
        "{err}"
    );
    assert!(matches!(
        register_source(&tmp.0.join("x.txt"), &original, true),
        Err(AppError::InvalidProjectPath(_))
    ));
}
