//! Staged GDTF import through the workspace (synthetic files only).

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn project_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-eqi-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(format!(
        "{}/../gdtf/tests/fixtures/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
}

#[test]
fn stage_review_apply_and_restage() {
    let mut ws = ProjectWorkspace::create(&project_dir("flow")).unwrap();
    assert!(ws.equipment_library().unwrap().is_empty());

    let staged = ws
        .stage_gdtf(&fixture("synthetic-led-par.gdtf"), "2026-12-22T18:00:00Z")
        .unwrap();
    assert_eq!(staged.status, "staged");
    assert_eq!(staged.rows.len(), 1);
    assert_eq!(staged.rows[0].op, "add");
    assert_eq!(staged.rows[0].decision, "pending");
    assert!(
        ws.equipment_library().unwrap().is_empty(),
        "staging writes nothing"
    );
    // The same batch is found again after a "restart".
    let pending = ws.pending_equipment_import().unwrap().unwrap();
    assert_eq!(pending.batch_id, staged.batch_id);

    // Applying before deciding is refused, in French.
    let e = ws
        .apply_equipment_import(&staged.batch_id, "2026-12-22T18:01:00Z")
        .unwrap_err()
        .to_string();
    assert!(e.contains("attendent encore une décision"), "{e}");

    let decided = ws.decide_equipment_all(&staged.batch_id, true).unwrap();
    assert_eq!(decided.rows[0].decision, "accept");
    let sum = ws
        .apply_equipment_import(&staged.batch_id, "2026-12-22T18:02:00Z")
        .unwrap();
    assert_eq!((sum.added, sum.revised, sum.skipped), (1, 0, 0));
    let lib = ws.equipment_library().unwrap();
    assert_eq!(lib.len(), 1);
    assert_eq!(lib[0].revision, 1);
    // The slot names of each mode come from the file, not from Ch1..ChN.
    let slots = &lib[0].mode_slots;
    assert_eq!(slots.len(), lib[0].modes.len());
    assert!(
        slots
            .iter()
            .any(|(_, names)| !names.is_empty() && names.iter().any(|n| !n.starts_with("Ch"))),
        "{slots:?}"
    );
    assert!(ws.pending_equipment_import().unwrap().is_none());

    // Importing the same file again: unchanged, nothing to accept.
    let again = ws
        .stage_gdtf(&fixture("synthetic-led-par.gdtf"), "2026-12-22T18:03:00Z")
        .unwrap();
    assert_eq!(again.rows[0].op, "unchanged");
    assert_eq!(again.rows[0].decision, "skip");
    ws.discard_equipment_import(&again.batch_id, "2026-12-22T18:04:00Z")
        .unwrap();
    assert!(ws.pending_equipment_import().unwrap().is_none());
    assert_eq!(ws.equipment_library().unwrap().len(), 1);
    assert_eq!(ws.equipment_history(&lib[0].id).unwrap().len(), 1);
}

#[test]
fn wrong_extension_and_garbage_are_refused() {
    let mut ws = ProjectWorkspace::create(&project_dir("bad")).unwrap();
    let e = ws
        .stage_gdtf(&fixture("README.md"), "2026-12-22T18:00:00Z")
        .unwrap_err()
        .to_string();
    assert!(e.contains(".gdtf"), "{e}");
    let junk = project_dir("junk").with_file_name("junk.gdtf");
    std::fs::write(&junk, b"not a zip").unwrap();
    let e = ws
        .stage_gdtf(&junk, "2026-12-22T18:00:00Z")
        .unwrap_err()
        .to_string();
    assert!(e.contains("refusé"), "{e}");
    assert!(ws.pending_equipment_import().unwrap().is_none());
}

#[test]
fn inventory_csv_stages_and_applies_with_department() {
    let dir = project_dir("inventory");
    let mut ws = ProjectWorkspace::create(&dir).unwrap();
    let csv = dir.parent().unwrap().join("synthetic-inventory.csv");
    std::fs::write(
        &csv,
        "\"Product Id\",\"Product Name\",\"Manufacturer\",\"Part #\",\"Owned\",\"Weight (Kg)\",\"Is Package\"\n\
         \"1\",\"Synthetic XLR cable\",\"\",\"SYN-1\",\"4\",\"0.3\",\"No\"\n\
         \"2\",\"Synthetic HDMI hub\",\"Acme\",\"\",\"1\",\"0\",\"No\"\n",
    )
    .unwrap();
    let staged = ws.stage_gdtf(&csv, "2027-01-02T10:00:00Z").unwrap();
    assert_eq!(staged.rows.len(), 2);
    ws.decide_equipment_all(&staged.batch_id, true).unwrap();
    ws.apply_equipment_import(&staged.batch_id, "2027-01-02T10:01:00Z")
        .unwrap();
    let lib = ws.equipment_library().unwrap();
    let dept = |n: &str| lib.iter().find(|t| t.name == n).unwrap().department.clone();
    assert_eq!(dept("Synthetic XLR cable"), "audio");
    assert_eq!(dept("Synthetic HDMI hub"), "video");
    assert_eq!(
        lib.iter()
            .find(|t| t.name == "Synthetic HDMI hub")
            .unwrap()
            .weight_g,
        None
    );
}
