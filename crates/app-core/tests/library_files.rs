//! Revamp stage 7b: the cable library as a file (spec §8). Export, staged
//! import reviewed through a diff (all or nothing), company templates
//! (a library file reused by another project), and a type's slack rule
//! following a rename. SYNTHETIC data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_core::library_csv;
use cablepath_app_dto::{CableTypeInputDto, SlackPolicyInputDto};
use std::path::{Path, PathBuf};

const FT: i64 = 304_800;
const AT: &str = "2026-11-25T19:00:00";

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-libfile-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn input(name: &str, lengths: &str) -> CableTypeInputDto {
    CableTypeInputDto {
        name: name.into(),
        category: "Vidéo".into(),
        manufacturer: "Belden".into(),
        part_number: "4794R".into(),
        description: "SDI, 12G".into(),
        connector: "BNC".into(),
        color: "#22d3ee".into(),
        default_quantity: 2,
        notes: String::new(),
        stock: "own".into(),
        lengths: lengths.into(),
    }
}

fn project(root: &Path, name: &str) -> ProjectWorkspace {
    ProjectWorkspace::create(&root.join(format!("{name}.cablepath"))).unwrap()
}

/// A project with two types (one archived) exported to `<root>/tpl.csv`.
fn template(root: &Path) -> (ProjectWorkspace, PathBuf) {
    let mut ws = project(root, "Source");
    ws.create_cable_type(&input("SDI 12G", "25'; 50'; 100'"))
        .unwrap();
    let mut odd = input("=HYPERLINK(1)", "3 m");
    odd.stock = "own".into();
    ws.create_cable_type(&odd).unwrap();
    ws.archive_cable_type("CT-002", true).unwrap();
    let dest = root.join("tpl.csv");
    let out = ws.export_library(Some(&dest), AT).unwrap();
    assert_eq!(out.type_count, 2);
    (ws, dest)
}

#[test]
fn export_writes_both_length_columns_and_guards_formulas() {
    let root = tmp("export");
    let (ws, dest) = template(&root);
    let text = std::fs::read_to_string(&dest).unwrap();
    assert!(text.starts_with('\u{feff}'));
    assert!(text.contains("\r\n"));
    let first = text.lines().next().unwrap();
    assert_eq!(
        first.trim_start_matches('\u{feff}'),
        library_csv::HEADERS.join(",")
    );
    // Exact µm next to the project's display text.
    assert!(
        text.contains(&format!("\"{};{};{}\"", 25 * FT, 50 * FT, 100 * FT)),
        "{text}"
    );
    assert!(text.contains("25'"), "{text}");
    // A text cell that looks like a formula is never evaluated.
    assert!(text.contains("'=HYPERLINK(1)"), "{text}");
    assert!(text.contains(",oui,"), "archived flag: {text}");
    // Never replaces a file; the default goes to <project>/exports/.
    let again = ws.export_library(Some(&dest), AT).unwrap_err().to_string();
    assert!(again.contains("existe déjà"), "{again}");
    let a = ws.export_library(None, AT).unwrap();
    let b = ws.export_library(None, AT).unwrap();
    assert!(a.path.contains("exports") && a.path.ends_with(".csv"));
    assert_ne!(a.path, b.path);
    assert!(ws.export_library(Some(Path::new("rel.csv")), AT).is_err());
}

#[test]
fn a_template_loads_into_another_project_after_review() {
    let root = tmp("template");
    let (src, dest) = template(&root);
    let mut other = project(&root, "Autre");
    other.create_cable_type(&input("XLR3", "10'")).unwrap();
    let preview = other.preview_library(&dest).unwrap();
    assert!(preview.errors.is_empty(), "{:?}", preview.errors);
    assert!(preview.can_apply());
    let changes: Vec<_> = preview
        .rows
        .iter()
        .map(|r| (r.name.as_str(), r.change.as_str(), r.type_id.as_str()))
        .collect();
    assert_eq!(
        changes,
        [
            ("SDI 12G", "added", "CT-002"),
            ("=HYPERLINK(1)", "added", "CT-003")
        ]
    );
    assert_eq!(preview.kept, ["CT-001 XLR3"]);
    // Nothing applied yet.
    assert_eq!(other.state().unwrap().library.len(), 1);
    let st = other.apply_library().unwrap();
    let names: Vec<_> = st
        .library
        .iter()
        .map(|t| (t.name.as_str(), t.archived, t.lengths_um.clone()))
        .collect();
    assert_eq!(
        names,
        [
            ("XLR3", false, vec![10 * FT]),
            ("SDI 12G", false, vec![25 * FT, 50 * FT, 100 * FT]),
            ("=HYPERLINK(1)", true, vec![3_000_000]),
        ]
    );
    // Same values as the source project, field for field.
    let a = &src.state().unwrap().library[0];
    let b = &st.library[1];
    assert_eq!(
        (
            &a.category,
            &a.manufacturer,
            &a.part_number,
            &a.description,
            &a.connector,
            &a.color,
            a.default_quantity
        ),
        (
            &b.category,
            &b.manufacturer,
            &b.part_number,
            &b.description,
            &b.connector,
            &b.color,
            b.default_quantity
        )
    );
    // Applying twice is refused; loading it again changes nothing.
    assert!(other.apply_library().is_err());
    let again = other.preview_library(&dest).unwrap();
    assert!(again.rows.iter().all(|r| r.change == "unchanged"));
    assert!(!again.can_apply());
    // Saved: reopening the project gives the same library.
    let dir = root.join("Autre.cablepath");
    drop(other);
    let reopened = ProjectWorkspace::open(&dir).unwrap();
    assert_eq!(reopened.state().unwrap().library, st.library);
}

#[test]
fn edited_lengths_update_the_type_and_conflicts_are_refused() {
    let root = tmp("edit");
    let (mut ws, dest) = template(&root);
    let text = std::fs::read_to_string(&dest).unwrap();
    let um = format!("\"{};{};{}\"", 25 * FT, 50 * FT, 100 * FT);
    // Text edited, µm left as it was: two different answers, refused.
    let conflict = root.join("conflict.csv");
    std::fs::write(&conflict, text.replacen("25' 0\"\"", "30' 0\"\"", 1)).unwrap();
    let p = ws.preview_library(&conflict).unwrap();
    assert_eq!(p.errors.len(), 1, "{:?}", p.errors);
    assert!(
        p.errors[0].starts_with("ligne 2 : ") && p.errors[0].contains("longueurs_um"),
        "{:?}",
        p.errors
    );
    assert!(!p.can_apply());
    assert!(ws.apply_library().is_err());
    // µm cleared: the text is parsed with the project's settings.
    let edited = root.join("edited.csv");
    std::fs::write(
        &edited,
        text.replacen("25' 0\"\"", "30' 0\"\"", 1)
            .replacen(&um, "", 1),
    )
    .unwrap();
    let p = ws.preview_library(&edited).unwrap();
    assert!(p.errors.is_empty(), "{:?}", p.errors);
    assert_eq!(p.rows[0].change, "changed");
    assert_eq!(p.rows[0].fields, ["longueurs"]);
    assert_eq!(p.rows[1].change, "unchanged");
    let st = ws.apply_library().unwrap();
    assert_eq!(st.library[0].lengths_um, [30 * FT, 50 * FT, 100 * FT]);
    assert_eq!(st.library[0].revision, 2);
    assert_eq!(
        st.library[0].catalog_revision.as_deref(),
        Some("LIB-CT-001-r2")
    );
}

#[test]
fn bad_rows_are_all_listed_and_nothing_is_staged() {
    let root = tmp("bad");
    let mut ws = project(&root, "P");
    let bad = root.join("bad.csv");
    std::fs::write(
        &bad,
        "Name;Lengths;Source;Archived\nA;10';own;non\nB;abc;own;\n;5';own;\nA;20';own;\nC;;stock-x;\nD;1 m;own;peut-être\n",
    )
    .unwrap();
    let p = ws.preview_library(&bad).unwrap();
    let lines: Vec<_> = p
        .errors
        .iter()
        .map(|e| e.split(" : ").next().unwrap().to_string())
        .collect();
    assert_eq!(
        lines,
        ["ligne 3", "ligne 4", "ligne 5", "ligne 6", "ligne 7"],
        "{:?}",
        p.errors
    );
    assert!(p.rows.is_empty() && !p.can_apply());
    assert!(
        ws.apply_library()
            .unwrap_err()
            .to_string()
            .contains("aucun aperçu")
    );
    // Row errors from the merge (bad length, duplicate name) are listed too.
    std::fs::write(&bad, "nom,longueurs\nA,10'\nB,abc\na,20'\n").unwrap();
    let p = ws.preview_library(&bad).unwrap();
    assert_eq!(p.errors.len(), 2, "{:?}", p.errors);
    assert!(
        p.errors[0].starts_with("ligne 3 : longueur « abc »"),
        "{:?}",
        p.errors
    );
    assert!(p.errors[1].contains("ligne 2"), "{:?}", p.errors);
    assert!(ws.state().unwrap().library.is_empty());
    // No name column at all.
    std::fs::write(&bad, "foo,bar\n1,2\n").unwrap();
    assert!(ws.preview_library(&bad).unwrap().errors[0].contains("« nom »"));
}

#[test]
fn a_file_changed_after_the_preview_is_not_applied() {
    let root = tmp("stale");
    let mut ws = project(&root, "P");
    let f = root.join("lib.csv");
    std::fs::write(&f, "nom,longueurs\nSDI,25'\n").unwrap();
    assert!(ws.preview_library(&f).unwrap().can_apply());
    std::fs::write(&f, "nom,longueurs\nSDI,50'\n").unwrap();
    let e = ws.apply_library().unwrap_err().to_string();
    assert!(e.contains("a changé"), "{e}");
    assert!(ws.state().unwrap().library.is_empty());
    // The library changed in between: refused too.
    assert!(ws.preview_library(&f).unwrap().can_apply());
    ws.create_cable_type(&input("Autre", "1'")).unwrap();
    assert!(
        ws.apply_library()
            .unwrap_err()
            .to_string()
            .contains("bibliothèque a changé")
    );
}

#[test]
fn a_renamed_type_keeps_its_slack_rule() {
    let root = tmp("slack");
    let mut ws = project(&root, "P");
    ws.create_cable_type(&input("SDI", "25'")).unwrap();
    ws.create_cable_type(&input("XLR", "25'")).unwrap();
    let rule = |family: &str| SlackPolicyInputDto {
        family: Some(family.into()),
        percent_bp: 1_000,
        min_um: FT,
        max_um: 10 * FT,
        approved_by: Some("TD".into()),
        approved_date: Some("2026-11-25".into()),
    };
    ws.set_slack(&rule("SDI")).unwrap();
    let st = ws
        .update_cable_type("CT-001", &input("SDI 12G", "25'"))
        .unwrap();
    let fams: Vec<_> = st.slack.iter().map(|p| p.family.clone()).collect();
    assert_eq!(fams, [Some("SDI 12G".to_string())]);
    // A rename onto a name that already has its own rule is refused, and
    // nothing changes.
    ws.set_slack(&rule("XLR")).unwrap();
    ws.set_slack(&rule("XLR 2")).unwrap();
    let e = ws
        .update_cable_type("CT-002", &input("XLR 2", "25'"))
        .unwrap_err();
    assert!(e.to_string().contains("règle de mou"), "{e}");
    let st = ws.state().unwrap();
    assert_eq!(st.library[1].name, "XLR");
    ws.remove_slack(Some("XLR 2")).unwrap();
    let st = ws
        .update_cable_type("CT-002", &input("XLR 2", "25'"))
        .unwrap();
    let fams: Vec<_> = st.slack.iter().filter_map(|p| p.family.clone()).collect();
    assert_eq!(fams, ["SDI 12G", "XLR 2"]);
}
