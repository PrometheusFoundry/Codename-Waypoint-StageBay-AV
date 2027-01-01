//! Cable ID rule (ADR-0022) on SYNTHETIC files: `AUD-XLR-001`, counters per
//! prefix, no reuse after a delete, old ids untouched.

use cablepath_app_core::ProjectWorkspace;
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-idrule-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn snap(ws: &ProjectWorkspace, tag: &str) -> String {
    ws.plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

fn build(root: &Path) -> (PathBuf, ProjectWorkspace) {
    let dir = root.join("originals");
    std::fs::create_dir_all(&dir).unwrap();
    let (dxf, csv) = (dir.join("venue.dxf"), dir.join("ProductList.csv"));
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    let project = root.join("Ids.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();
    (project, ws)
}

fn ids(ws: &ProjectWorkspace) -> Vec<String> {
    ws.state()
        .unwrap()
        .cable_list
        .routes
        .into_iter()
        .map(|r| r.route_id)
        .collect()
}

#[test]
fn ids_follow_the_pattern_and_are_never_reused() {
    let root = tmp("rule");
    let (project, mut ws) = build(&root);
    let picks = |ws: &ProjectWorkspace, to: &str| vec![snap(ws, "RACK-01"), snap(ws, to)];
    let ty = ws
        .state()
        .unwrap()
        .inventory
        .as_ref()
        .map(|i| i.families[0].name.clone());
    let ty = ty.expect("synthetic inventory has a family");

    // No pattern: old behaviour, the type is still applied.
    let p = picks(&ws, "SPK-L");
    ws.trace_with_rule(&p, Some("audio"), Some(&ty)).unwrap();
    assert_eq!(ids(&ws), ["C-001"]);

    // Bad patterns are refused.
    assert!(ws.set_cable_id_pattern("{DEPT}-{TYPE}").is_err());
    assert_eq!(
        ws.set_cable_id_pattern("{DEPT}-{TYPE}-{nnn}").unwrap(),
        "{DEPT}-{TYPE}-{nnn}"
    );

    let code: String = ty
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(6)
        .collect::<String>()
        .to_uppercase();
    let p = picks(&ws, "SPK-R");
    ws.trace_with_rule(&p, Some("audio"), Some(&ty)).unwrap();
    ws.trace_with_rule(&p, Some("audio"), Some(&ty)).unwrap();
    let want1 = format!("AUD-{code}-001");
    let want2 = format!("AUD-{code}-002");
    let got = ids(&ws);
    assert!(got.contains(&want1) && got.contains(&want2), "{got:?}");

    // Video is a separate counter.
    ws.trace_with_rule(&p, Some("video"), Some(&ty)).unwrap();
    assert!(ids(&ws).contains(&format!("VID-{code}-001")));

    // Without a department the pattern cannot apply: C-nnn, nothing refused.
    ws.trace_with_rule(&p, None, Some(&ty)).unwrap();
    assert!(ids(&ws).iter().any(|i| i.starts_with("C-")));

    // Delete the newest audio cable: its number is not reused.
    ws.remove_route(&want2).unwrap();
    ws.trace_with_rule(&p, Some("audio"), Some(&ty)).unwrap();
    let got = ids(&ws);
    assert!(!got.contains(&want2), "{got:?}");
    assert!(got.contains(&format!("AUD-{code}-003")), "{got:?}");

    // Changing the pattern never rewrites issued ids; it survives reopening.
    ws.set_cable_id_pattern("").unwrap();
    assert!(ids(&ws).contains(&want1));
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(ws.cable_id_pattern().unwrap(), "");
    assert!(ids(&ws).contains(&want1));

    // Unknown department or type is refused before anything is traced.
    let mut ws = ws;
    let n = ids(&ws).len();
    assert!(ws.trace_with_rule(&p, Some("pyro"), Some(&ty)).is_err());
    assert!(ws.trace_with_rule(&p, Some("audio"), Some("NOPE")).is_err());
    assert_eq!(ids(&ws).len(), n);
}

#[test]
fn label_template_is_checked_saved_and_survives_reopening() {
    let root = tmp("label");
    let (project, mut ws) = build(&root);
    assert_eq!(
        ws.label_template().unwrap(),
        ["{cable}", "{from} > {to}", "{length}  {type}"]
    );
    let lines = |a: &str, b: &str, c: &str| vec![a.to_string(), b.to_string(), c.to_string()];
    // Unknown field, wrong line count, empty or too long line: refused, nothing changes.
    assert!(
        ws.set_label_template(&lines("{cable}", "{oops}", "{to}"))
            .is_err()
    );
    assert!(ws.set_label_template(&["{cable}".to_string()]).is_err());
    assert!(
        ws.set_label_template(&lines("{cable}", "", "{to}"))
            .is_err()
    );
    assert!(
        ws.set_label_template(&lines("{cable}", &"x".repeat(81), "{to}"))
            .is_err()
    );
    assert_eq!(ws.label_template().unwrap()[1], "{from} > {to}");
    ws.set_label_template(&lines("{cable}", "{department} / {route_type}", "{to}"))
        .unwrap();
    drop(ws);
    let ws = ProjectWorkspace::open(&project).unwrap();
    assert_eq!(
        ws.label_template().unwrap()[1],
        "{department} / {route_type}"
    );
}
