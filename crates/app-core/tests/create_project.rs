//! Creating a named project from the path the system's save window returns.
//! Synthetic data, temp folders only.

use cablepath_app_core::{AppError, ProjectWorkspace};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Self {
        static N: AtomicU32 = AtomicU32::new(0);
        let root = std::env::temp_dir().join(format!(
            "stagebay-create-test-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        Tmp(root)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn created(path: &Path) -> Result<String, AppError> {
    ProjectWorkspace::create(path)?
        .state()
        .map(|s| s.project_path)
}

#[test]
fn a_typed_name_without_the_extension_still_creates_a_cablepath_project() {
    let tmp = Tmp::new();
    // What the Windows save window returns when the operator types `Spectacle`.
    let typed = tmp.0.join("Spectacle");
    let shown = created(&typed).expect("a name without extension is completed");
    let want = tmp.0.join("Spectacle.cablepath");
    assert_eq!(
        PathBuf::from(&shown),
        want,
        "the state names the real folder"
    );
    assert!(want.join("data").is_dir() && want.is_dir());
    assert!(!typed.exists(), "no folder without the extension");
}

#[test]
fn a_name_with_a_dot_gets_the_extension_added_not_swapped() {
    let tmp = Tmp::new();
    let shown = created(&tmp.0.join("Show.v2")).unwrap();
    assert_eq!(PathBuf::from(shown), tmp.0.join("Show.v2.cablepath"));
}

#[test]
fn an_extension_in_any_letter_case_stays_as_typed() {
    let tmp = Tmp::new();
    let typed = tmp.0.join("Gala.CablePath");
    assert_eq!(PathBuf::from(created(&typed).unwrap()), typed);
}

#[test]
fn spaces_and_accents_in_the_name_are_kept() {
    let tmp = Tmp::new();
    let typed = tmp.0.join("Soirée d'été – Théâtre");
    let shown = created(&typed).unwrap();
    assert_eq!(
        PathBuf::from(shown),
        tmp.0.join("Soirée d'été – Théâtre.cablepath")
    );
}

#[test]
fn an_existing_destination_is_refused_and_left_untouched() {
    let tmp = Tmp::new();
    let existing = tmp.0.join("Gala.cablepath");
    ProjectWorkspace::create(&existing).unwrap();
    let mark = existing.join("data").join("mark.txt");
    std::fs::write(&mark, "keep").unwrap();
    // Typed with and without the extension: both name the same folder.
    for typed in [existing.clone(), tmp.0.join("Gala")] {
        let err = created(&typed).expect_err("must not reuse a destination");
        assert!(matches!(err, AppError::Store(_)), "{err}");
        assert!(err.to_string().contains("Gala.cablepath"), "{err}");
    }
    assert_eq!(std::fs::read_to_string(&mark).unwrap(), "keep");
}

#[test]
fn a_missing_parent_folder_is_refused_and_nothing_is_created() {
    let tmp = Tmp::new();
    let typed = tmp.0.join("absent").join("Gala");
    let err = created(&typed).expect_err("parent must exist");
    assert!(matches!(err, AppError::Store(_)), "{err}");
    assert!(!tmp.0.join("absent").exists());
}

#[test]
fn relative_and_hopping_paths_are_still_refused() {
    let tmp = Tmp::new();
    for bad in [
        PathBuf::from("Gala"),
        PathBuf::from("Gala.cablepath"),
        tmp.0.join("..").join("Gala"),
    ] {
        assert!(
            matches!(created(&bad), Err(AppError::InvalidProjectPath(_))),
            "{}",
            bad.display()
        );
    }
}
