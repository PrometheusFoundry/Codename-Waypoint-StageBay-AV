//! The LED wall project is stored in the project folder and survives a reopen.

use cablepath_app_core::ProjectWorkspace;
use std::path::PathBuf;

fn project_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-led-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("synthetic.cablepath")
}

#[test]
fn led_project_is_validated_stored_and_reloaded() {
    let path = project_dir("roundtrip");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    assert_eq!(ws.state().unwrap().led_project, None);

    // Not a planner project: refused, nothing stored.
    assert!(ws.set_led_project(Some("{\"nope\":1}")).is_err());
    assert!(ws.set_led_project(Some("not json")).is_err());
    assert_eq!(ws.state().unwrap().led_project, None);

    let json = serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        ..Default::default()
    })
    .unwrap();
    let st = ws.set_led_project(Some(&json)).unwrap();
    assert_eq!(st.led_project.as_deref(), Some(json.as_str()));
    drop(ws);

    let ws = ProjectWorkspace::open(&path).unwrap();
    assert_eq!(
        ws.state().unwrap().led_project.as_deref(),
        Some(json.as_str())
    );
}

#[test]
fn led_exports_are_written_to_the_project_and_refused_when_empty() {
    use cablepath_ledwall::catalog::{panel_named, processor_named};
    use cablepath_ledwall::{LedProject, Processor, Wall};
    let path = project_dir("export");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    ws.set_export_lang(cablepath_app_dto::i18n_msg::ExportLang::Fr); // these checks read French file text
    // No LED data yet.
    assert!(ws.export_led("cables", "2026-12-21T00:00:00Z").is_err());

    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    let p = LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel_named("Unilumin UPAD IV 2.6").unwrap()],
        walls: vec![wall],
        processors: vec![Processor {
            id: 1,
            name: "Processor 1".into(),
            number: "1".into(),
            spec: processor_named("Tessera SX40").unwrap(),
            input_w: 4096,
            input_h: 2160,
            distros: 2,
            auto_distros: false,
            backup: false,
            port_pixels_override: 0,
            receiving_card: String::new(),
            use_fiber: false,
            fiber_backup: false,
            source: None,
            source_output: 0,
        }],
        ..Default::default()
    };
    ws.set_led_project(Some(&serde_json::to_string(&p).unwrap()))
        .unwrap();
    for (kind, head) in [
        ("cables", "Mur,Circuit,Type"),
        ("parts", "Cat\u{e9}gorie,Article"),
    ] {
        let r = ws.export_led(kind, "2026-12-21T00:00:00Z").unwrap();
        assert!(r.route_count > 0, "{kind}");
        let text = std::fs::read_to_string(&r.path).unwrap();
        assert!(text.starts_with(head), "{kind}: {text}");
        assert!(r.path.contains("exports"), "{}", r.path);
    }
    let r = ws.export_led("pixelmap", "2026-12-21T00:00:00Z").unwrap();
    assert!(r.path.ends_with(".svg"), "{}", r.path);
    assert!(
        std::fs::read_to_string(&r.path)
            .unwrap()
            .starts_with("<svg")
    );
    let r = ws.export_led("drawings", "2026-12-21T00:00:00Z").unwrap();
    assert!(r.path.ends_with(".pdf"), "{}", r.path);
    assert!(std::fs::read(&r.path).unwrap().starts_with(b"%PDF-"));
    assert!(ws.export_led("nonsense", "2026-12-21T00:00:00Z").is_err());
    let r = ws.export_led("comp-mask", "2026-12-21T00:00:00Z").unwrap();
    assert!(r.path.ends_with(".png"), "{}", r.path);
    assert!(
        std::fs::read(&r.path)
            .unwrap()
            .starts_with(b"\x89PNG\r\n\x1a\n")
    );
    let r = ws
        .export_led("comp-template", "2026-12-21T00:00:00Z")
        .unwrap();
    assert!(
        std::fs::read_to_string(&r.path)
            .unwrap()
            .starts_with("<svg")
    );
    let r = ws
        .export_led("comp-slices", "2026-12-21T00:00:00Z")
        .unwrap();
    assert!(
        std::fs::read_to_string(&r.path)
            .unwrap()
            .starts_with("Slice,Comp X")
    );
}

const SAMPLE: &str =
    include_str!("../../ledwall/tests/fixtures/ledwalltool/novastar-simple-wall.ledwall");

#[test]
fn a_ledwall_file_is_imported_once_and_replaced_only_when_confirmed() {
    let path = project_dir("import");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let file = path.parent().unwrap().join("Simple Wall.ledwall");
    std::fs::write(&file, SAMPLE).unwrap();

    let st = ws.import_ledwall(&file, false).unwrap();
    let p: cablepath_ledwall::LedProject =
        serde_json::from_str(st.led_project.as_deref().unwrap()).unwrap();
    assert_eq!(p.name, "Novastar Simple Wall");
    assert_eq!(p.walls.len(), 1);
    // Sections the planner does not model are reported, not dropped.
    assert!(
        st.led_import_notes.iter().any(|n| n == "drawing"),
        "{:?}",
        st.led_import_notes
    );

    // A second import over existing LED data needs the replace confirmation.
    assert!(ws.import_ledwall(&file, false).is_err());
    assert!(ws.import_ledwall(&file, true).is_ok());

    // Wrong extension and broken content are refused, and the saved project is untouched.
    let txt = path.parent().unwrap().join("x.txt");
    std::fs::write(&txt, SAMPLE).unwrap();
    assert!(ws.import_ledwall(&txt, true).is_err());
    let bad = path.parent().unwrap().join("bad.ledwall");
    std::fs::write(&bad, "{\"panelTypes\":[{\"spec\":{\"pxW\":-1}}]}").unwrap();
    assert!(ws.import_ledwall(&bad, true).is_err());
    assert!(ws.state().unwrap().led_project.is_some());
}

#[test]
fn label_exports_follow_the_chosen_template_and_the_drawings_the_revisions() {
    use cablepath_ledwall::labels::{self, LabelElement, LabelShape};
    use cablepath_ledwall::lengths::CableMedium;
    let path = project_dir("labels");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ledwall/tests/fixtures/ledwalltool/demo-arena-set.ledwall");
    let st = ws.import_ledwall(&fixture, false).unwrap();
    let mut p: cablepath_ledwall::LedProject =
        serde_json::from_str(st.led_project.as_deref().unwrap()).unwrap();
    let mut t = labels::cable_flag().duplicate("custom-1", "Mine");
    let mut e = LabelElement::new(LabelShape::Text, 0, 0, 40_000, 8_000);
    e.text = "CUSTOM {port}".into();
    t.elements = vec![e];
    t.media = vec![CableMedium::Power];
    t.copies = 1;
    p.label_templates.push(t);
    p.revisions.push(cablepath_ledwall::TitleRevision {
        rev: "B".into(),
        date: "2026-12-28".into(),
        description: "moved a wall".into(),
        by: "MM".into(),
    });
    ws.set_led_project(Some(&serde_json::to_string(&p).unwrap()))
        .unwrap();
    let at = "2026-12-28T00:00:00Z";

    let plain = ws.export_led("labels", at).unwrap();
    let plain_text = std::fs::read_to_string(&plain.path).unwrap();
    let csv = ws.export_led("labels:custom-1", at).unwrap();
    let text = std::fs::read_to_string(&csv.path).unwrap();
    assert!(text.contains("Power") && !text.contains("Cat5e"), "{text}");
    assert!(plain_text.contains("Cat5e"), "no template: as before");

    let pdf = ws.export_led("labels-pdf:custom-1", at).unwrap();
    assert!(pdf.path.ends_with(".pdf"), "{}", pdf.path);
    assert_eq!(pdf.route_count, csv.route_count, "same labels in both");
    let body = String::from_utf8_lossy(&std::fs::read(&pdf.path).unwrap()).into_owned();
    assert!(body.contains("(CUSTOM "), "the custom template is printed");
    // A built-in template can be printed too; an unknown one is refused.
    assert!(ws.export_led("labels-pdf:builtin-1", at).is_ok());
    assert!(ws.export_led("labels-pdf:custom-9", at).is_err());
    assert!(ws.export_led("labels:custom-9", at).is_err());

    let set = ws.export_led("drawings", at).unwrap();
    let body = String::from_utf8_lossy(&std::fs::read(&set.path).unwrap()).into_owned();
    assert!(body.contains("(Rev. B) Tj") && body.contains("(moved a wall) Tj"));
}

#[test]
fn the_drawing_set_for_the_upstream_demo_arena_set_has_every_sheet_and_the_upstream_totals() {
    let path = project_dir("drawings");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ledwall/tests/fixtures/ledwalltool/demo-arena-set.ledwall");
    ws.import_ledwall(&fixture, false).unwrap();
    let r = ws.export_led("drawings", "2026-12-22T00:00:00Z").unwrap();
    let pdf = std::fs::read(&r.path).unwrap();
    let text = String::from_utf8_lossy(&pdf);
    // Summary + 4 walls x (data, power, rear) + 2 schedule pages + BOM + 4 processor pixel maps.
    assert!(text.contains("/Count 20"), "page count");
    // Figures upstream's own drawing set prints for this file (docs/samples/demo-drawing-set.pdf).
    for want in ["388", "14.30 MP", "2444.4 kg", "46.56 kW", "15.52 kW"] {
        assert!(text.contains(want), "{want}");
    }
    // Every sheet number is printed in its title block, each once as a big number.
    for no in [
        "001", "101", "102", "103", "104", "201", "202", "203", "204", "301", "302", "303", "304",
        "401", "501", "601", "602", "603", "604",
    ] {
        assert!(
            text.matches(&format!("(LED-{no}) Tj")).count() >= 1,
            "sheet {no}"
        );
    }
}

#[test]
fn feet_marks_in_the_drawing_set_are_not_turned_into_question_marks() {
    let path = project_dir("prime");
    let mut ws = ProjectWorkspace::create(&path).unwrap();
    let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../ledwall/tests/fixtures/ledwalltool/demo-arena-set.ledwall");
    ws.import_ledwall(&fixture, false).unwrap();
    let r = ws.export_led("drawings", "2026-12-22T00:00:00Z").unwrap();
    let text = String::from_utf8_lossy(&std::fs::read(&r.path).unwrap()).to_string();
    assert!(text.contains("(100')"), "length with the foot mark");
    assert!(!text.contains("(100?)"));
}
