//! Cable needs (ADR-0015) from a real project folder: traces, pull sheet,
//! diagram, racks, signal flow and LED wall. SYNTHETIC data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::needs::{CableNeedsDto, NeedsCableDto, NeedsDepartmentDto};
use cablepath_app_dto::{SignalDeviceDto, SignalFlowDto, SignalLinkDto, SlackPolicyInputDto};
use cablepath_gear::{Dir, End, Gear, numbered_ports};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");
const FT: i64 = 304_800;

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-needs-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn put(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let p = root.join(name);
    std::fs::write(&p, bytes).unwrap();
    p
}

fn trace(ws: &mut ProjectWorkspace, from: &str, to: &str) {
    let snap = |tag: &str| {
        let plan = ws.plan().unwrap().plan();
        let b = plan
            .equipment
            .iter()
            .find(|b| b.tag.as_deref() == Some(tag));
        b.unwrap_or_else(|| panic!("{tag}")).snap_id()
    };
    let picks = [snap(from), snap(to)];
    ws.trace(&picks).unwrap();
}

/// Drawing and inventory imported; nothing traced yet.
fn project(root: &Path) -> ProjectWorkspace {
    let mut ws = ProjectWorkspace::create(&root.join("Needs.cablepath")).unwrap();
    ws.import_drawing(&put(root, "venue.dxf", DXF), true)
        .unwrap();
    ws.preview_inventory(&put(root, "ProductList.csv", INVENTORY))
        .unwrap();
    ws.apply_inventory().unwrap();
    ws
}

fn apply_sheet(ws: &mut ProjectWorkspace, root: &Path, csv: &str) {
    ws.preview_pullsheet(&put(root, "pull.csv", csv.as_bytes()), None)
        .unwrap();
    ws.apply_pullsheet().unwrap();
}

/// `n` SDI outputs of `from` patched to `to`.
fn diagram(from: &str, to: &str, n: u32) -> Gear {
    let mut g = Gear::default();
    for (id, dir, p) in [(from, Dir::Out, "OUT"), (to, Dir::In, "IN")] {
        g.add_item(id, id).unwrap();
        g.add_module(id, "M", numbered_ports(p, n, "SDI", dir, "BNC").unwrap())
            .unwrap();
    }
    for k in 1..=n {
        let e = |i: &str, p: &str| End {
            item: i.into(),
            port: format!("{p}{k}"),
        };
        g.add_patch(e(from, "OUT"), e(to, "IN"), "").unwrap();
    }
    g
}

fn set_gear(ws: &mut ProjectWorkspace, g: &Gear) {
    ws.set_gear(Some(&serde_json::to_string(g).unwrap()))
        .unwrap();
}

fn dep<'a>(n: &'a CableNeedsDto, key: Option<&str>) -> &'a NeedsDepartmentDto {
    n.departments
        .iter()
        .find(|d| d.key.as_deref() == key)
        .unwrap_or_else(|| panic!("{key:?}"))
}

fn cable<'a>(n: &'a CableNeedsDto, id: &str) -> &'a NeedsCableDto {
    n.cables
        .iter()
        .find(|c| c.id == id)
        .unwrap_or_else(|| panic!("{id}: {:?}", n.cables))
}

#[test]
fn an_empty_project_needs_nothing() {
    let root = tmp("empty");
    let ws = ProjectWorkspace::create(&root.join("Empty.cablepath")).unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!(n.rules_version, "NEEDS-2026-12-26");
    assert_eq!(n.totals.cables, 0);
    assert!(n.departments.is_empty() && n.findings.is_empty());
}

#[test]
fn a_measured_cable_has_the_takeoff_length_and_pieces() {
    let root = tmp("measured");
    let mut ws = project(&root);
    trace(&mut ws, "RACK-01", "PJ-01");
    ws.set_slack(&SlackPolicyInputDto {
        family: None,
        percent_bp: 1000,
        min_um: 0,
        max_um: 1000 * FT,
        approved_by: Some("Test".into()),
        approved_date: Some("2026-12-26".into()),
    })
    .unwrap();
    let st = ws.set_route_cable_type("C-001", Some("SDI")).unwrap();
    let takeoff = &st.cable_list.results[0];
    let n = ws.cable_needs().unwrap();
    let c = cable(&n, "C-001");
    assert_eq!(c.length_from, "measured");
    assert_eq!(c.length_um, takeoff.required_length_um);
    assert!(c.length_um > takeoff.measured_path_um);
    assert_eq!(c.pieces_um, takeoff.stock.pieces_um());
    let v = dep(&n, Some("video"));
    assert_eq!(v.totals.measured_um, takeoff.required_length_um);
    assert_eq!(v.totals.provisional_um, Some(0));
    assert_eq!(v.categories[0].key, "sdi");
    let pieces: u32 = v.categories[0].types[0]
        .stock
        .iter()
        .map(|s| s.measured)
        .sum();
    assert_eq!(pieces as usize, c.pieces_um.len());
}

#[test]
fn the_diagram_the_sheet_and_the_trace_make_one_list() {
    let root = tmp("three");
    let mut ws = project(&root);
    trace(&mut ws, "RACK-01", "PJ-01");
    ws.set_route_cable_type("C-001", Some("SDI")).unwrap();
    set_gear(&mut ws, &diagram("RACK-01", "PJ-01", 4));
    apply_sheet(
        &mut ws,
        &root,
        "Câble;De;À;Type;Longueur;Quantité\nV-1;RACK-01;PJ-01;sdi;100';3\nA-1;FOH;Scene;XLR3;60';2\n",
    );
    let n = ws.cable_needs().unwrap();
    let v = dep(&n, Some("video"));
    assert_eq!(v.totals.cables, 4, "{:#?}", n.cables);
    assert_eq!((v.totals.measured, v.totals.same_path), (1, 3));
    let own = cable(&n, "C-001").length_um.unwrap();
    // A followed path has the length of the measured one, not the sheet's.
    assert_eq!(v.totals.measured_um, Some(4 * own));
    assert_eq!(v.totals.provisional_um, Some(0));
    assert_eq!(cable(&n, "V-1#2").path_of.as_deref(), Some("C-001"));

    // Not traced: the sheet's length, provisional, with no slack.
    let a = dep(&n, Some("audio"));
    assert_eq!(a.totals.cables, 2);
    assert_eq!(a.totals.measured_um, Some(0));
    assert_eq!(a.totals.provisional_um, Some(120 * FT));
    let c = cable(&n, "A-1");
    assert_eq!(
        (c.length_from.as_str(), c.length_um),
        ("sheet", Some(60 * FT))
    );
    assert_eq!(c.pieces_um, [100 * FT]);

    assert_eq!(n.totals.cables, 6);
    let f: Vec<&str> = n.findings.iter().map(|f| f.code.as_str()).collect();
    assert_eq!(f, ["COUNT_MISMATCH"]);
    assert_eq!(
        n.findings[0].message,
        "RACK-01 → PJ-01 (SDI / BNC) : 4 sur le schéma, 3 sur la feuille, 1 tracé(s) ; 4 câble(s) compté(s)"
    );
    // The takeoff and its totals are what they were: no sheet length in them.
    let st = ws.state().unwrap();
    assert_eq!(st.cable_list.summary.total_required_resolved_um, Some(own));
}

#[test]
fn a_sheet_type_is_matched_to_the_inventory_without_case() {
    let root = tmp("case");
    let mut ws = project(&root);
    apply_sheet(
        &mut ws,
        &root,
        "Câble;De;À;Type;Longueur\nV-1;A;B;sdi;40'\n",
    );
    let n = ws.cable_needs().unwrap();
    let c = cable(&n, "V-1");
    assert_eq!(c.cable_type.as_deref(), Some("SDI"));
    assert_eq!(c.pieces_um, [50 * FT]);
}

#[test]
fn an_unreadable_sheet_length_stays_missing_and_is_reported() {
    let root = tmp("unreadable");
    let mut ws = project(&root);
    apply_sheet(
        &mut ws,
        &root,
        "Câble;De;À;Type;Longueur\nV-1;A;B;SDI;à voir\nV-2;A;C;SDI;0\nV-3;A;D;SDI;\nV-4;A;E;SDI;1,000'\n",
    );
    let n = ws.cable_needs().unwrap();
    assert_eq!((n.totals.cables, n.totals.no_length), (4, 4));
    assert_eq!(n.totals.provisional_um, Some(0));
    let f: Vec<(&str, Option<&str>)> = n
        .findings
        .iter()
        .map(|f| (f.code.as_str(), f.cable_id.as_deref()))
        .collect();
    // A blank cell is missing, not unreadable. "1,000" is one or a thousand:
    // refused, not guessed.
    assert_eq!(
        f,
        [
            ("SHEET_LENGTH_UNREADABLE", Some("V-1")),
            ("SHEET_LENGTH_UNREADABLE", Some("V-2")),
            ("SHEET_LENGTH_UNREADABLE", Some("V-4"))
        ]
    );
}

#[test]
fn devices_of_one_rack_need_a_patch_cable_without_a_length() {
    use cablepath_rack::{Content, Face, Placement, Racks};
    let root = tmp("rack");
    let mut ws = project(&root);
    let g = diagram("SW", "ROUTER", 2);
    set_gear(&mut ws, &g);
    let mut r = Racks::default();
    r.add_rack("R1", "Video rack", 20).unwrap();
    for (id, ru) in [("SW", 1), ("ROUTER", 5)] {
        let p = Placement {
            id: id.into(),
            content: Content::Device(id.into()),
            face: Face::Front,
            ru,
            height: 1,
            parts: 1,
            slot: 0,
        };
        r.place("R1", p, &g).unwrap();
    }
    ws.set_racks(Some(&serde_json::to_string(&r).unwrap()))
        .unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!((n.totals.cables, n.totals.in_rack), (2, 2));
    assert_eq!(n.cables[0].rack.as_deref(), Some("Video rack"));
    assert_eq!(n.cables[0].length_um, None);
}

#[test]
fn the_department_of_devices_and_of_the_sheet_is_used() {
    let root = tmp("departments");
    let mut ws = project(&root);
    let mut g = diagram("CAM", "REC", 1);
    for i in &mut g.items {
        i.group = "Éclairage".into();
    }
    set_gear(&mut ws, &g);
    apply_sheet(
        &mut ws,
        &root,
        "Câble;De;À;Type;Système\nN-1;FOH;STAGE;Cat6;Son\nN-2;FOH;LED;Cat6;\n",
    );
    let n = ws.cable_needs().unwrap();
    assert_eq!(dep(&n, Some("lighting")).totals.cables, 1);
    assert_eq!(dep(&n, Some("audio")).totals.cables, 1);
    assert_eq!(dep(&n, None).totals.cables, 1);
    assert_eq!(n.departments.last().unwrap().key, None);
}

#[test]
fn a_signal_flow_link_belongs_to_the_route_it_names() {
    let root = tmp("signal");
    let mut ws = project(&root);
    trace(&mut ws, "RACK-01", "PJ-01");
    let d = |id: &str| SignalDeviceDto {
        id: id.into(),
        name: id.into(),
    };
    ws.set_signal_flow(&SignalFlowDto {
        devices: vec![d("SW"), d("PJ")],
        links: vec![SignalLinkDto {
            cable_id: "C-001".into(),
            from: "SW".into(),
            to: "PJ".into(),
            signal: "HDMI".into(),
        }],
        limits: vec![],
    })
    .unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!(n.cables.len(), 1);
    assert_eq!(n.cables[0].category, "hdmi");
    // A length and no type: counted as without stock.
    assert_eq!((n.totals.measured, n.totals.without_stock), (1, 1));
}

#[test]
fn led_wall_cables_are_video_and_electrical_estimates() {
    use cablepath_ledwall::catalog::{panel_named, processor_named};
    use cablepath_ledwall::{LedProject, Processor, Wall, analyze, schedule};
    let root = tmp("led");
    let mut ws = ProjectWorkspace::create(&root.join("Led.cablepath")).unwrap();
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    let mut p = LedProject {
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
    p.settings.cable_lengths = true;
    let lines = schedule::cables(&p, &analyze(&p), &[0]);
    assert!(!lines.is_empty());
    ws.set_led_project(Some(&serde_json::to_string(&p).unwrap()))
        .unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!(n.cables.len(), lines.len());
    let known: i64 = lines
        .iter()
        .filter_map(|l| l.estimate.as_ref().map(|e| e.total).or(l.length))
        .map(|l| l.um())
        .sum();
    assert!(known > 0);
    assert_eq!(n.totals.provisional_um, Some(known));
    assert_eq!(n.totals.measured_um, Some(0));
    // Only lengths the planner's stock has: a warehouse has no others.
    let stock: std::collections::BTreeMap<String, Vec<i64>> = lines
        .iter()
        .map(|l| {
            let s = cablepath_ledwall::lengths::stock(&p, l.medium);
            (l.key.clone(), s.iter().map(|x| x.um()).collect())
        })
        .collect();
    for c in &n.cables {
        for um in &c.pieces_um {
            assert!(stock[c.led.as_ref().unwrap()].contains(um), "{c:?}");
        }
    }
    let keys: Vec<Option<&str>> = n.departments.iter().map(|d| d.key.as_deref()).collect();
    assert_eq!(keys, [Some("electrical"), Some("video")]);
}

#[test]
fn asking_for_the_needs_changes_nothing_and_repeats() {
    let root = tmp("repeat");
    let mut ws = project(&root);
    trace(&mut ws, "RACK-01", "PJ-01");
    set_gear(&mut ws, &diagram("RACK-01", "PJ-01", 2));
    let before = ws.state().unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!(ws.cable_needs().unwrap(), n);
    assert_eq!(ws.state().unwrap(), before);
}

#[test]
fn the_needs_are_exported_as_two_csv_files() {
    let root = tmp("export");
    let mut ws = project(&root);
    let at = "2026-12-26T10:00:00Z";
    assert!(ws.export_cable_needs("summary", at).is_err(), "no cable");
    assert!(!root.join("Needs.cablepath/exports").exists());
    trace(&mut ws, "RACK-01", "PJ-01");
    set_gear(&mut ws, &diagram("RACK-01", "PJ-01", 2));
    let s = ws.export_cable_needs("summary", at).unwrap();
    assert!(
        s.path.ends_with("besoins-cables-20261226100000.csv"),
        "{}",
        s.path
    );
    assert_eq!((s.route_count, s.unresolved_count), (2, 0));
    let text = std::fs::read_to_string(&s.path).unwrap();
    assert!(text.contains("Project"), "{text}");
    assert!(
        text.contains("2 on the diagram, 0 on the sheet, 1 traced"),
        "{text}"
    );
    let c = ws.export_cable_needs("cables", at).unwrap();
    assert!(
        c.path.ends_with("besoins-cables-detail-20261226100000.csv"),
        "{}",
        c.path
    );
    // A second export never replaces the first.
    let again = ws.export_cable_needs("cables", at).unwrap();
    assert_ne!(again.path, c.path);
    assert!(ws.export_cable_needs("other", at).is_err());
}

#[test]
fn a_diagram_cable_alone_has_no_length_and_no_piece() {
    let root = tmp("diagram-only");
    let mut ws = project(&root);
    set_gear(&mut ws, &diagram("CAM", "SW", 1));
    let n = ws.cable_needs().unwrap();
    let c = &n.cables[0];
    assert_eq!((c.length_from.as_str(), c.length_um), ("none", None));
    // The category is known; no type is picked for it.
    assert_eq!(
        (c.category.as_str(), c.cable_type.as_deref()),
        ("sdi", None)
    );
    assert!(c.pieces_um.is_empty());
    assert_eq!(c.department.as_deref(), Some("video"));
    assert_eq!(c.department_from, "signal");
}

#[test]
fn a_sheet_length_without_a_unit_is_read_in_the_project_unit() {
    let root = tmp("unit");
    let mut ws = project(&root);
    apply_sheet(&mut ws, &root, "Câble;De;À;Type;Longueur\nV-1;A;B;SDI;40\n");
    let unit = ws.state().unwrap().measurement.input_unit;
    let n = ws.cable_needs().unwrap();
    assert_eq!(cable(&n, "V-1").length_um, Some(40 * FT), "{unit:?}");
}

#[test]
fn a_past_the_stock_led_length_is_not_a_piece() {
    // A typed length nobody stocks: the length counts, the piece does not.
    use cablepath_ledwall::catalog::{panel_named, processor_named};
    use cablepath_ledwall::{LedProject, Processor, Wall, analyze, schedule};
    let root = tmp("led-typed");
    let mut ws = ProjectWorkspace::create(&root.join("Led.cablepath")).unwrap();
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    let mut p = LedProject {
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
    let key = schedule::cables(&p, &analyze(&p), &[0])[0].key.clone();
    p.settings.cable_lengths = true;
    p.cable_overrides
        .insert(key.clone(), cablepath_domain::Length::from_um(37 * FT));
    ws.set_led_project(Some(&serde_json::to_string(&p).unwrap()))
        .unwrap();
    let n = ws.cable_needs().unwrap();
    let c = n.cables.iter().find(|c| c.led.as_ref() == Some(&key));
    let c = c.unwrap();
    assert_eq!(c.length_um, Some(37 * FT));
    assert!(c.pieces_um.is_empty(), "{c:?}");
    assert!(n.totals.without_stock >= 1);
}

#[test]
fn a_trace_that_is_not_measured_is_said() {
    let root = tmp("unmeasured");
    let mut ws = project(&root);
    trace(&mut ws, "RACK-01", "PJ-01");
    drop(ws);
    // The project's own copy of the drawing is damaged: nothing to measure.
    let dir = root.join("Needs.cablepath");
    let store = cablepath_project_store::ProjectStore::open(&dir).unwrap();
    let id = store.sources().unwrap()[0].id.clone();
    let copy = store.source_with_path(&id).unwrap().1;
    drop(store);
    let mut p = std::fs::metadata(&copy).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    p.set_readonly(false);
    std::fs::set_permissions(&copy, p).unwrap();
    std::fs::write(&copy, b"changed").unwrap();
    let ws = ProjectWorkspace::open(&dir).unwrap();
    let n = ws.cable_needs().unwrap();
    assert_eq!((n.totals.cables, n.totals.no_length), (1, 1));
    let f = &n.findings[0];
    assert_eq!(
        (f.code.as_str(), f.cable_id.as_deref()),
        ("TRACE_NOT_MEASURED", Some("C-001"))
    );
}
