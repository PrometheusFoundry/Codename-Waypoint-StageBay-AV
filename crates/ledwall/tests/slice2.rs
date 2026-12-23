//! Slice 2 golden tests: split walls, rigging, fiber, fers, inputs, comp.
//! Expected values are derived by hand from the rules.

use cablepath_domain::Length;
use cablepath_ledwall::catalog::{panel_named, processor_named};
use cablepath_ledwall::comp;
use cablepath_ledwall::*;
use std::collections::BTreeSet;

fn proc(id: u32, model: &str, number: &str, distros: u32) -> Processor {
    Processor {
        id,
        name: format!("Processor {number}"),
        number: number.into(),
        spec: processor_named(model).expect("catalog"),
        input_w: 3840,
        input_h: 2160,
        distros,
        auto_distros: false,
        backup: false,
        port_pixels_override: 0,
        receiving_card: String::new(),
        use_fiber: false,
        fiber_backup: false,
        source: None,
        source_output: 0,
    }
}

fn project(cols: u32, rows: u32, procs: Vec<Processor>) -> LedProject {
    let panel = panel_named("Unilumin UPAD IV 2.6").expect("panel");
    let mut wall = Wall::new("Main Wall", 0, cols, rows);
    wall.processor = Some(1);
    LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel],
        walls: vec![wall],
        processors: procs,
        ..Default::default()
    }
}

#[test]
fn wall_split_across_two_processors() {
    let mut p = project(
        40,
        10,
        vec![
            proc(1, "Tessera SX40", "1", 2),
            proc(2, "Tessera SX40", "2", 2),
        ],
    );
    p.walls[0].split_columns(&[(20, Some(2), 0, 0)]);
    let rep = analyze(&p);
    let wr = &rep.walls[&0];
    assert_eq!(wr.feeds.len(), 2);
    assert_eq!((wr.feeds[0].cols, wr.feeds[1].cols), ((0, 20), (20, 40)));
    assert_eq!(wr.feeds[1].tag, "S2");
    assert_eq!(
        wr.data_runs.iter().map(|r| r.cells.len()).sum::<usize>(),
        400
    );
    for r in &wr.data_runs {
        assert!(r.cells.iter().all(|c| wr.feeds[r.feed].cells.contains(c)));
        assert!(
            r.label.starts_with(if r.feed == 0 { "1" } else { "2" }),
            "{}",
            r.label
        );
    }
    // 200 panels per section, 14 per port, balanced fill -> 15 runs each.
    assert_eq!(wr.data_runs.iter().filter(|r| r.feed == 0).count(), 15);
    assert_eq!(rep.processors[&2].slots[0].w, 20 * 192);
    assert_eq!(
        rep.processors[&1].pixels_used + rep.processors[&2].pixels_used,
        wr.pixels
    );
    assert_eq!(rep.error_count(), 0, "{:?}", rep.findings);
}

#[test]
fn custom_run_crossing_sections_is_an_error() {
    let mut p = project(
        40,
        10,
        vec![
            proc(1, "Tessera SX40", "1", 2),
            proc(2, "Tessera SX40", "2", 2),
        ],
    );
    p.walls[0].split_columns(&[(20, Some(2), 0, 0)]);
    p.walls[0].data.custom = true;
    p.walls[0].data.runs = vec![Run {
        cells: vec![Cell::new(19, 0), Cell::new(20, 0)],
        port: None,
    }];
    let rep = analyze(&p);
    assert!(rep.findings.iter().any(
        |f| matches!(&f.kind, FindingKind::RunCrossesSection { run: 0, section } if section == "S1")
    ));
}

#[test]
fn wall_split_inside_one_canvas() {
    let mut p = project(20, 5, vec![proc(1, "Tessera SX40", "1", 2)]);
    p.walls[0].split_columns(&[(10, Some(1), 1920, 0)]);
    let rep = analyze(&p);
    assert_eq!(p.walls[0].processor_ids(), vec![1]);
    let mut xs: Vec<i64> = rep.processors[&1].slots.iter().map(|s| s.x).collect();
    xs.sort();
    assert_eq!(xs, vec![0, 1920]);
    assert_eq!(rep.processors[&1].pixels_used, rep.walls[&0].pixels);
    assert_eq!(rep.error_count(), 0, "{:?}", rep.findings);
}

#[test]
fn assign_hands_panels_to_another_processor_and_back() {
    let mut p = project(
        4,
        4,
        vec![
            proc(1, "Tessera SX40", "1", 2),
            proc(2, "Tessera SX40", "2", 2),
        ],
    );
    let bottom: BTreeSet<Cell> = (0..4)
        .flat_map(|c| (0..2).map(move |r| Cell::new(c, r)))
        .collect();
    p.walls[0].assign(&bottom, Some(2));
    let feeds = p.walls[0].feeds();
    assert_eq!(
        feeds.iter().map(|f| f.cells.len()).collect::<Vec<_>>(),
        vec![8, 8]
    );
    assert_eq!(feeds[1].rows, (0, 2));
    p.walls[0].assign(&bottom, Some(1));
    assert!(p.walls[0].zones.is_empty());
    assert_eq!(p.walls[0].feeds().len(), 1);
}

#[test]
fn rigging_hardware_counts_and_weighs() {
    let mut p = project(16, 8, vec![proc(1, "Tessera SX40", "1", 2)]);
    let base = analyze(&p).walls[&0].grams;
    p.walls[0].rig = vec![
        RigItem {
            name: "Ground stack base".into(),
            every: 3,
            per_point: 1,
            grams: 20_000,
            columns: None,
        },
        RigItem {
            name: "Brace".into(),
            every: 5,
            per_point: 2,
            grams: 5_000,
            columns: None,
        },
    ];
    // every 3: columns 0,3,6,9,12,15 (6). every 5: 0,5,10,15 (4) x 2 pieces = 8.
    assert_eq!(
        p.walls[0].rig[0].attach_columns(&p.walls[0]),
        vec![0, 3, 6, 9, 12, 15]
    );
    assert_eq!(p.walls[0].rig[1].quantity(&p.walls[0]), 8);
    assert_eq!(analyze(&p).walls[&0].grams, base + 6 * 20_000 + 8 * 5_000);
    // A removed column loses its attach point; hand-set columns skip unused columns.
    p.walls[0].disabled = (0..8).map(|r| Cell::new(3, r)).collect();
    assert_eq!(
        p.walls[0].rig[0].attach_columns(&p.walls[0]),
        vec![0, 6, 9, 12, 15]
    );
    let manual = RigItem {
        name: "m".into(),
        every: 1,
        per_point: 1,
        grams: 0,
        columns: Some(vec![15, 0, 99, 0]),
    };
    assert_eq!(manual.attach_columns(&p.walls[0]), vec![0, 15]);
}

#[test]
fn fiber_to_cvt10_labels_ports_and_limits() {
    let mut pr = proc(1, "NovaPro UHD", "1", 0);
    pr.use_fiber = true;
    let p = project(32, 8, vec![pr.clone()]);
    let rep = analyze(&p);
    let runs = &rep.walls[&0].data_runs;
    // 650,000 / 36,864 = 17 per port; 256 panels, two 8-panel columns per run -> 16 runs, ports 0..15.
    assert_eq!(runs.len(), 16);
    assert_eq!(
        runs[7].converter.as_deref(),
        Some("CVT10 1-1 \u{b7} port 8")
    );
    assert_eq!(
        runs[8].converter.as_deref(),
        Some("CVT10 1-2 \u{b7} port 1")
    );
    assert_eq!(runs[8].optical, Some(1));
    assert_eq!(rep.processors[&1].optical_used, vec![0, 1]);
    assert_eq!(pr.optical_label(2), "1-OPT3");
    // The 6144-px wide wall is wider than a 4K input, which is the only error expected here.
    let errors: Vec<_> = rep
        .findings
        .iter()
        .filter(|f| f.level == Level::Error)
        .map(|f| &f.kind)
        .collect();
    assert!(
        matches!(
            errors.as_slice(),
            [FindingKind::CanvasOutside { w: 6144, .. }]
        ),
        "{errors:?}"
    );
    // 288 panels need 17 ports: more than the 16 the processor (and its optical outputs) carry.
    let big = analyze(&project(36, 8, vec![pr]));
    assert!(big.findings.iter().any(|f| matches!(
        f.kind,
        FindingKind::FiberPortsExceeded {
            needed: 17,
            carried: 16
        }
    )));
    assert!(big.findings.iter().any(|f| matches!(
        f.kind,
        FindingKind::ExceedsModelPorts {
            needed: 17,
            max: 16
        }
    )));
}

#[test]
fn fer_on_one_circuit_keeps_the_same_panels() {
    let mut p = project(16, 8, vec![proc(1, "Tessera SX40", "1", 2)]);
    let before = analyze(&p).walls[&0].power_runs.clone();
    p.walls[0].power.fer_overrides.insert(2, 3);
    let after = analyze(&p).walls[&0].power_runs.clone();
    assert_eq!(after.len(), before.len());
    assert_eq!(after[2].legs.len(), 3);
    assert_eq!(
        after[2].cells.iter().collect::<BTreeSet<_>>(),
        before[2].cells.iter().collect::<BTreeSet<_>>()
    );
    assert_eq!(after[2].leg_label(2), "MW-C3c");
    assert!(
        after
            .iter()
            .enumerate()
            .all(|(i, r)| i == 2 || r.legs.len() == 1)
    );
}

#[test]
fn mosaic_places_media_server_outputs_on_one_desktop() {
    let server = MediaServer::new(1, "Server", InputKind::MediaServer);
    let xs: Vec<u64> = mosaic(&server).iter().map(|c| c.x).collect();
    assert_eq!(xs, vec![0, 3840, 7680, 11520]);
    let mut two = MediaServer::new(2, "Laptop", InputKind::Computer);
    two.outputs = vec![
        VideoOutput {
            w: 1920,
            h: 1080,
            hz_mhz: 60_000
        };
        2
    ];
    assert!(!two.uses_mosaic());
    assert_eq!(
        mosaic(&two).iter().map(|c| c.x).collect::<Vec<_>>(),
        vec![0, 1920]
    );
}

#[test]
fn input_checks() {
    let mut p = project(
        8,
        4,
        vec![
            proc(1, "Tessera SX40", "1", 2),
            proc(2, "Tessera SX40", "2", 2),
        ],
    );
    p.servers = vec![MediaServer::new(7, "SDI feed", InputKind::Sdi)];
    for pr in &mut p.processors {
        pr.source = Some(7);
        pr.source_output = 0; // SDI is 1920x1080 at 59.94 Hz; processors expect 3840x2160 at 60 Hz
    }
    let rep = analyze(&p);
    let k: Vec<&FindingKind> = rep.findings.iter().map(|f| &f.kind).collect();
    assert!(k.iter().any(|k| matches!(
        k,
        FindingKind::InputExceedsOutput {
            server: 7,
            in_w: 3840,
            out_w: 1920,
            ..
        }
    )));
    assert!(k.iter().any(|k| matches!(
        k,
        FindingKind::RefreshMismatch {
            output_mhz: 59_940,
            project_mhz: 60_000,
            ..
        }
    )));
    assert!(
        k.iter()
            .any(|k| matches!(k, FindingKind::OutputFeedsSeveral { count: 2, .. }))
    );
    p.processors[0].source_output = 5;
    assert!(
        analyze(&p)
            .findings
            .iter()
            .any(|f| matches!(f.kind, FindingKind::SourceOutputMissing { output: 5, .. }))
    );
    p.processors[1].source = None;
    assert!(
        analyze(&p)
            .findings
            .iter()
            .any(|f| f.kind == FindingKind::NoInput && f.level == Level::Info)
    );
}

fn comp_project() -> LedProject {
    let mut p = project(16, 8, vec![proc(1, "Tessera SX40", "1", 2)]);
    let mut header = Wall::new("Header", 0, 16, 2);
    header.attach = Some(Attachment {
        parent: 0,
        edge: Edge::Top,
        offset_cols: 0,
        offset: Length::ZERO,
        angle_mdeg: 0,
    });
    let mut wing = Wall::new("Wing", 0, 4, 4);
    wing.attach = Some(Attachment {
        parent: 0,
        edge: Edge::Right,
        offset_cols: 0,
        offset: Length::ZERO,
        angle_mdeg: 0,
    });
    p.walls.extend([header, wing]);
    p
}

#[test]
fn comp_stage_layout_unrolls_headers_and_wings() {
    let p = comp_project();
    let rep = analyze(&p);
    let rects = comp::rects(&p, &rep);
    let at = |w: usize| {
        rects
            .iter()
            .find(|r| r.wall == w)
            .map(|r| (r.x, r.y, r.w, r.h))
            .unwrap()
    };
    // main 3072x1536; header 3072x384 above it; wing 768x768 bottom-aligned to its right.
    assert_eq!(at(1), (0, 0, 3072, 384));
    assert_eq!(at(0), (0, 384, 3072, 1536));
    assert_eq!(at(2), (3072, 1152, 768, 768));
    assert_eq!(comp::fit(&rects), (3840, 1920));
}

#[test]
fn comp_placement_and_hidden_walls() {
    let mut p = comp_project();
    p.walls[2].comp = Some(CompPlacement {
        x: 10,
        y: 20,
        hidden: false,
    });
    p.walls[1].comp = Some(CompPlacement {
        x: 0,
        y: 0,
        hidden: true,
    });
    let rep = analyze(&p);
    let rects = comp::rects(&p, &rep);
    assert_eq!(rects.len(), 2);
    let wing = rects.iter().find(|r| r.wall == 2).unwrap();
    assert_eq!((wing.x, wing.y, wing.placed), (10, 20, true));
}

#[test]
fn slices_follow_the_media_server_mosaic() {
    let mut p = project(16, 8, vec![proc(1, "Tessera SX40", "1", 2)]);
    p.servers = vec![MediaServer::new(7, "Server", InputKind::MediaServer)];
    p.processors[0].source = Some(7);
    p.processors[0].source_output = 1;
    let rep = analyze(&p);
    let s = comp::slices(&p, &rep);
    assert_eq!(s.len(), 1);
    assert_eq!(
        (s[0].output, s[0].desktop_x, s[0].desktop_y, s[0].on_mosaic),
        (Some(2), Some(3840), Some(0), true)
    );
    assert_eq!(
        (s[0].comp_x, s[0].comp_y, s[0].w, s[0].h),
        (0, 0, 3072, 1536)
    );
}

#[test]
fn rig_columns_text_round_trips_and_rejects_bad_numbers() {
    use cablepath_ledwall::RigItem;
    assert_eq!(RigItem::parse_columns("", 16), Ok(None));
    assert_eq!(
        RigItem::parse_columns("9, 1;5 5", 16),
        Ok(Some(vec![0, 4, 8]))
    );
    assert!(RigItem::parse_columns("0", 16).is_err());
    assert!(RigItem::parse_columns("17", 16).is_err());
    assert!(RigItem::parse_columns("a", 16).is_err());
    let mut it = RigItem::new("Bumper");
    assert_eq!(
        (it.every, it.per_point, it.columns_text()),
        (4, 1, String::new())
    );
    it.columns = RigItem::parse_columns("1, 16", 16).unwrap();
    assert_eq!(it.columns_text(), "1, 16");
}

#[test]
fn comp_svg_draws_every_wall_and_grows_to_hold_a_wall_placed_outside() {
    let mut p = comp_project();
    p.walls[0].name = "Main <A>".into();
    let rep = analyze(&p);
    let svg = comp::comp_svg(&p, &rep);
    assert!(svg.contains("viewBox=\"0 0 3840 2160\""), "{svg}");
    assert!(svg.contains("Main &lt;A&gt; 3072\u{d7}1536"), "{svg}");
    assert!(
        svg.contains("x=\"3072\" y=\"1152\" width=\"768\" height=\"768\""),
        "{svg}"
    );
    // A hand-placed wall past the comp edge widens the view; a hidden wall is not drawn.
    p.walls[2].comp = Some(CompPlacement {
        x: 5000,
        y: 0,
        hidden: false,
    });
    p.walls[1].comp = Some(CompPlacement {
        x: 0,
        y: 0,
        hidden: true,
    });
    let svg = comp::comp_svg(&p, &analyze(&p));
    assert!(svg.contains("viewBox=\"0 0 5768 2160\""), "{svg}");
    assert!(!svg.contains("Header"), "{svg}");
}

#[test]
fn label_templates_duplicate_reorder_and_colour_kinds_round_trip() {
    use cablepath_ledwall::labels::{self, LabelColor, LabelTemplate};
    let src = labels::cable_flag();
    assert!(src.is_built_in());
    let mut c = src.duplicate("custom-1", "Mine");
    assert!(!c.is_built_in());
    assert_eq!(c.elements, src.elements);
    assert_eq!(LabelTemplate::next_custom_id(&[c.clone()]), "custom-2");
    let n = c.elements.len();
    let top = c.move_element(0, true);
    assert_eq!(top, 1);
    assert_eq!(c.elements[1], src.elements[0]);
    assert_eq!(c.move_element(n - 1, true), n - 1, "already in front");
    assert_eq!(c.move_element(0, false), 0, "already at the back");
    for i in 0..LabelColor::KIND_NAMES.len() {
        assert_eq!(LabelColor::from_kind(i, "ff8800").kind_index(), i);
    }
    assert_eq!(
        LabelColor::from_kind(1, "#ff8800"),
        LabelColor::Fixed("FF8800".into())
    );
    assert_eq!(LabelColor::from_kind(1, "zz"), LabelColor::black());
}
