//! Staged stock catalogue import through the workspace. Synthetic CSV only.
use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "cpav-stk-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn csv(rows: &[(&str, &str, &str)]) -> String {
    let mut s = String::from("\u{feff}\"Product Id\",\"Product Name\",\"Owned\",\"Weight (Kg)\"");
    for (id, name, owned) in rows {
        s.push_str(&format!("\r\n\"{id}\",\"{name}\",\"{owned}\",\"0\""));
    }
    s
}

#[test]
fn stage_decide_apply_then_a_newer_file_changes_adds_and_keeps_absent() {
    let root = dir("flow");
    let mut ws = ProjectWorkspace::create(&root.join("p.cablepath")).unwrap();
    let f1 = root.join("a.csv");
    std::fs::write(
        &f1,
        csv(&[("1", "Synthetic Par", "4"), ("2", "Synthetic Head", "-1")]),
    )
    .unwrap();
    let s = ws.stage_stock_csv(&f1, "2026-12-23T10:00:00Z").unwrap();
    assert_eq!(
        (s.added, s.changed, s.unchanged, s.negative, s.pending),
        (2, 0, 0, 1, 2)
    );
    assert!(
        ws.stock_catalogue().unwrap().is_empty(),
        "staging writes nothing"
    );
    assert!(
        ws.apply_stock_import(&s.batch_id, "t")
            .unwrap_err()
            .to_string()
            .contains("décision")
    );
    ws.decide_stock_all(&s.batch_id, true).unwrap();
    let sum = ws
        .apply_stock_import(&s.batch_id, "2026-12-23T10:01:00Z")
        .unwrap();
    assert_eq!(sum.added, 2);
    let cat = ws.stock_catalogue().unwrap();
    assert_eq!(cat.len(), 2);
    assert_eq!(cat.iter().find(|i| i.product_id == "2").unwrap().owned, -1);

    let f2 = root.join("b.csv");
    std::fs::write(
        &f2,
        csv(&[("1", "Synthetic Par", "9"), ("3", "New Item", "1")]),
    )
    .unwrap();
    let s2 = ws.stage_stock_csv(&f2, "2026-12-23T10:05:00Z").unwrap();
    assert_eq!((s2.added, s2.changed, s2.absent), (1, 1, 1));
    assert!(ws.pending_stock_import().unwrap().is_some());
    ws.decide_stock_all(&s2.batch_id, true).unwrap();
    ws.apply_stock_import(&s2.batch_id, "2026-12-23T10:06:00Z")
        .unwrap();
    let cat = ws.stock_catalogue().unwrap();
    assert_eq!(cat.len(), 3, "the absent item is kept");
    let one = cat.iter().find(|i| i.product_id == "1").unwrap();
    assert_eq!((one.owned, one.revision), (9, 2));
    assert!(ws.pending_stock_import().unwrap().is_none());
    // The equipment screen's pending lookup never sees a stock batch.
    assert!(ws.pending_equipment_import().unwrap().is_none());
}

#[test]
fn a_non_csv_or_headerless_file_is_refused() {
    let root = dir("bad");
    let mut ws = ProjectWorkspace::create(&root.join("p.cablepath")).unwrap();
    let t = root.join("x.txt");
    std::fs::write(&t, "x").unwrap();
    assert!(
        ws.stage_stock_csv(&t, "2026-12-23T10:00:00Z")
            .unwrap_err()
            .to_string()
            .contains(".csv")
    );
    let c = root.join("x.csv");
    std::fs::write(&c, "\"Foo\",\"Bar\"\r\n\"1\",\"2\"").unwrap();
    assert!(
        ws.stage_stock_csv(&c, "2026-12-23T10:00:01Z")
            .unwrap_err()
            .to_string()
            .contains("refusé")
    );
    assert!(ws.pending_stock_import().unwrap().is_none());
}
