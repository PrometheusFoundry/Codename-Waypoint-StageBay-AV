//! StoreProject: the app reading routes from a saved project. Synthetic data,
//! temp folders only.

use cablepath_app_core::{
    AppError, ProjectSource, StoreProject, SyntheticProject, create_project, open_project,
    save_synthetic_demo,
};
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
