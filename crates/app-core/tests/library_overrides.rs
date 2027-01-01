//! Library corrections are kept on the computer, outside any project (A40).

use cablepath_app_core::prefs::{load_library_overrides, save_library_overrides};
use cablepath_library::{gear_link, overrides};

#[test]
fn a_correction_is_saved_loaded_and_applied_and_a_broken_file_is_never_overwritten() {
    let dir = std::env::temp_dir().join(format!("cpav-lib-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.join("library-overrides.json");
    assert_eq!(load_library_overrides(&path).unwrap(), None);

    let text = r#"{"models":{"barco-e2":{"rack_units":5}}}"#;
    save_library_overrides(&path, text).unwrap();
    assert_eq!(gear_link::rack_units_of("barco-e2"), Some(5));
    overrides::set_current(Default::default());
    load_library_overrides(&path).unwrap();
    assert_eq!(gear_link::rack_units_of("barco-e2"), Some(5));

    assert!(save_library_overrides(&path, "{oops").is_err());
    std::fs::write(&path, "{broken").unwrap();
    assert!(load_library_overrides(&path).is_err());
    assert!(save_library_overrides(&path, text).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "{broken");
    let _ = std::fs::remove_dir_all(&dir);
}
