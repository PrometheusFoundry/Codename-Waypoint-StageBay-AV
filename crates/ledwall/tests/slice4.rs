//! Slice 4 golden tests: label sheets, templates, fields, colours and CSV.
//! Expected values are derived by hand from the rules (see comments).

use cablepath_ledwall::catalog::{panel_named, processor_named};
use cablepath_ledwall::labels::{self, Filter, LabelRecord, Lang};
use cablepath_ledwall::lengths::{CableMedium, FOOT_UM};
use cablepath_ledwall::*;
use std::collections::BTreeMap;

fn project() -> LedProject {
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    LedProject {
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
    }
}

fn rec(pairs: &[(&str, &str)]) -> LabelRecord {
    let mut r = labels::sample(&project());
    r.values = pairs
        .iter()
        .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
        .collect::<BTreeMap<_, _>>();
    r
}

#[test]
fn length_text_is_whole_or_one_decimal() {
    assert_eq!(
        labels::length_text(25 * FOOT_UM, UnitSystem::Imperial),
        "25\u{2032}"
    );
    assert_eq!(labels::length_text(10_000_000, UnitSystem::Metric), "10 m");
    // 12.5 ft is exactly one decimal.
    assert_eq!(
        labels::length_text(25 * FOOT_UM / 2, UnitSystem::Imperial),
        "12.5\u{2032}"
    );
}

#[test]
fn fill_drops_empty_dot_parts_and_keeps_unknown_tokens() {
    let r = rec(&[("panels", ""), ("load", "1.2 kW"), ("port", "A1")]);
    assert_eq!(labels::fill("{panels} panels \u{b7} {load}", &r), "1.2 kW");
    assert_eq!(labels::fill("Port {port}", &r), "Port A1");
    assert_eq!(labels::fill("{nope}", &r), "{nope}");
    assert_eq!(labels::fill("plain", &r), "plain");
}

#[test]
fn phase_and_fiber_colours_follow_the_standards() {
    assert_eq!(labels::phase_hex("L1-L2"), Some("000000"));
    assert_eq!(labels::phase_hex("L2"), Some("E03131"));
    assert_eq!(labels::phase_hex("L3-N"), Some("1F6FEB"));
    assert_eq!(labels::phase_hex("N"), None);
    assert_eq!(labels::fiber_hex(1), "1F6FEB");
    assert_eq!(labels::fiber_hex(12), "3BC9DB");
    assert_eq!(labels::fiber_hex(13), "1F6FEB");
}

#[test]
fn contrast_picks_black_on_light_and_white_on_dark() {
    assert_eq!(labels::contrast_on("FFFFFF"), "000000");
    assert_eq!(labels::contrast_on("FAD02C"), "000000");
    assert_eq!(labels::contrast_on("000000"), "FFFFFF");
    assert_eq!(labels::contrast_on("1F6FEB"), "FFFFFF");
}

#[test]
fn avery_5160_slots_land_on_the_published_grid() {
    let s = labels::sheet_preset("avery-5160").unwrap();
    assert_eq!(s.per_sheet(), 30);
    // 0.1875 in = 4762.5 um rounds to 4763; pitch 2.75 in = 69,850 um; top 0.5 in = 12,700 um.
    assert_eq!(s.frame(0), (4_763, 12_700, 66_675, 25_400));
    assert_eq!(s.frame(1).0, 4_763 + 69_850);
    assert_eq!(s.frame(3), (4_763, 12_700 + 25_400, 66_675, 25_400));
    // Slot 30 wraps to slot 0 of the next page.
    assert_eq!(s.frame(30), s.frame(0));
}

#[test]
fn every_preset_fits_its_page() {
    for s in labels::sheet_presets() {
        let (x, y, w, h) = s.frame(s.per_sheet() - 1);
        assert!(x + w <= s.page_w + 1, "{} overflows width", s.id);
        assert!(y + h <= s.page_h + 1, "{} overflows height", s.id);
    }
}

#[test]
fn placements_skip_used_slots() {
    // 5 labels, 3 per sheet, starting at slot 2: (0,2) (1,0) (1,1) (1,2) (2,0).
    assert_eq!(
        labels::placements(5, 3, 2),
        vec![(0, 2), (1, 0), (1, 1), (1, 2), (2, 0)]
    );
}

#[test]
fn records_are_cables_times_copies() {
    let p = project();
    let rep = analyze(&p);
    let f = Filter {
        copies: 3,
        ..Filter::default()
    };
    let n_cat = cablepath_ledwall::schedule::cables(&p, &rep, &[0])
        .iter()
        .filter(|l| l.medium == CableMedium::Cat)
        .count();
    assert!(n_cat > 0);
    let rs = labels::records(&p, &rep, &f, Lang::Fr);
    assert_eq!(rs.len(), n_cat * 3);
    // Copies carry their number; ids are unique.
    assert_eq!(rs[0].values["copy"], "1");
    assert_eq!(rs[0].values["copies"], "3");
    let ids: std::collections::BTreeSet<_> = rs.iter().map(LabelRecord::id).collect();
    assert_eq!(ids.len(), rs.len());
}

#[test]
fn csv_has_a_header_and_quotes_awkward_fields() {
    let mut r = rec(&[("port", "A,1"), ("note", "say \"hi\"")]);
    r.colors.clear();
    let csv = labels::to_csv(&[r]);
    let mut lines = csv.lines();
    let header = lines.next().unwrap();
    assert!(header.starts_with("port,wall,wallCode,source,"));
    assert!(header.ends_with("color_core1"));
    let row = lines.next().unwrap();
    assert!(row.starts_with("\"A,1\","));
    assert!(row.contains("\"say \"\"hi\"\"\""));
    assert!(csv.ends_with('\n'));
}

#[test]
fn built_in_templates_fit_their_labels() {
    for t in labels::built_ins() {
        assert!(t.is_built_in());
        for e in &t.elements {
            assert!(e.x >= 0 && e.y >= 0, "{}: element origin negative", t.id);
            assert!(
                e.x + e.w <= t.width + 1 && e.y + e.h <= t.height + 1,
                "{}: element outside label",
                t.id
            );
        }
    }
}

#[test]
fn findings_read_in_both_languages() {
    use cablepath_ledwall::analysis::{Finding, FindingKind, Level};
    use cablepath_ledwall::text::finding_text;
    let p = project();
    let f = Finding {
        level: Level::Error,
        kind: FindingKind::PortOverCapacity {
            port: "1A".into(),
            pixels: 1_234_567,
            capacity: 650_000,
        },
        wall: Some(0),
        processor: Some(1),
        wiring: None,
    };
    assert_eq!(
        finding_text(&f, &p, Lang::En),
        "Main Wall \u{b7} Port 1A carries 1\u{202f}234\u{202f}567 px; its capacity is 650\u{202f}000 px."
    );
    assert!(finding_text(&f, &p, Lang::Fr).starts_with("Main Wall \u{b7} Le port 1A porte"));
}

#[test]
fn schedule_and_parts_csv_follow_the_engine() {
    use cablepath_ledwall::csv::{bom_csv, cables_csv};
    use cablepath_ledwall::schedule;
    let mut p = project();
    p.place(
        cablepath_ledwall::equipment::EquipmentKind::Distro(1, 0),
        [0, 0, -1_000_000],
        0,
    );
    let rep = analyze(&p);
    let lines = schedule::cables(&p, &rep, &[0]);
    let csv = cables_csv(&lines, UnitSystem::Imperial, Lang::En);
    let mut it = csv.lines();
    assert_eq!(
        it.next().unwrap(),
        "Wall,Run,Type,From,To,Panels,Length,Length source,Note"
    );
    assert_eq!(csv.lines().count(), lines.len() + 1);
    // The placed distro's first cable is 15 ft (see slice3), marked as an estimate.
    assert!(
        csv.lines().any(|l| l.contains("15\u{2032},estimated")),
        "{csv}"
    );
    let parts = bom_csv(&schedule::bom(&p, &rep, &[0], 5), Lang::Fr);
    assert!(parts.starts_with("Cat\u{e9}gorie,Article,Qt\u{e9},Rechange,Total\n"));
    assert!(parts.lines().any(|l| l.starts_with("LED,")), "{parts}");
}

#[test]
fn every_built_in_label_renders_to_escaped_svg() {
    use cablepath_ledwall::label_svg::label_svg;
    use cablepath_ledwall::labels;
    let p = cablepath_ledwall::LedProject::default();
    let mut r = labels::sample(&p);
    r.values.insert("port".into(), "<A&B>".into());
    for t in labels::built_ins() {
        let svg = label_svg(&t, &r);
        assert!(
            svg.starts_with("<svg") && svg.ends_with("</svg>"),
            "{}",
            t.id
        );
        assert!(!svg.contains("<A&B>"), "unescaped field in {}", t.id);
        assert!(svg.contains(&format!("viewBox=\"0 0 {} {}\"", t.width, t.height)));
    }
}

#[test]
fn pixel_map_has_one_rect_per_enabled_panel_and_escapes_names() {
    use cablepath_ledwall::{Cell, LedProject, pixel_map::pixel_map_svg};
    assert!(pixel_map_svg(&LedProject::default()).is_none());
    let mut p = LedProject::default();
    p.panel_types
        .push(cablepath_ledwall::catalog::panels()[0].clone());
    let mut w = cablepath_ledwall::Wall::new("A&B <1>", 0, 3, 2);
    w.disabled.insert(Cell::new(0, 0));
    p.walls.push(w);
    let svg = pixel_map_svg(&p).expect("svg");
    // background rect + 5 enabled panels
    assert_eq!(svg.matches("<rect").count(), 6, "{svg}");
    assert!(svg.contains("A&amp;B &lt;1&gt;"), "{svg}");
    assert!(!svg.contains("A&B"), "{svg}");
    // a wall with a missing panel type is refused, not guessed
    p.walls[0].panel_type = 99;
    assert!(pixel_map_svg(&p).is_none());
}

#[test]
fn resizing_a_wall_prunes_what_falls_outside_and_never_leaves_half_runs() {
    use cablepath_ledwall::{Cell, Run, Wall, analysis::analyze};
    let mut p = cablepath_ledwall::LedProject::default();
    p.panel_types
        .push(cablepath_ledwall::catalog::panels()[0].clone());
    let mut w = Wall::new("W", 0, 8, 4);
    w.disabled.insert(Cell::new(7, 3));
    w.disabled.insert(Cell::new(0, 0));
    w.data.custom = true;
    w.data.runs.push(Run {
        cells: (0..8).map(|c| Cell::new(c, 0)).collect(),
        port: None,
    });
    assert!(w.resize(4, 2), "hand-drawn runs are reported cleared");
    assert_eq!((w.cols, w.rows), (4, 2));
    assert_eq!(w.disabled.len(), 1);
    assert!(!w.data.custom && w.data.runs.is_empty());
    // Sides are clamped, never zero.
    assert!(!w.resize(0, 100_000));
    assert_eq!((w.cols, w.rows), (1, Wall::MAX_SIDE));
    p.walls.push(w);
    let _ = analyze(&p); // must not panic
}

#[test]
fn a_custom_panel_is_built_from_millimetres_and_bad_fields_are_named() {
    use cablepath_ledwall::catalog::custom_panel;
    let p = custom_panel("ACME", "Strip 2.5", 100, 50, 500, 250, 80, 3200, 90, 30).unwrap();
    assert_eq!(
        (p.px_w, p.px_h, p.width.um(), p.height.um()),
        (100, 50, 500_000, 250_000)
    );
    assert_eq!(p.verified, None);
    assert_eq!(
        custom_panel("", " ", 1, 1, 100, 100, 10, 1, 1, 1).unwrap_err(),
        "name"
    );
    assert_eq!(
        custom_panel("", "x", 0, 1, 100, 100, 10, 1, 1, 1).unwrap_err(),
        "px_w"
    );
    assert_eq!(
        custom_panel("", "x", 1, 1, 100, 100, 10, 1, 10, 11).unwrap_err(),
        "w_avg"
    );
    assert_eq!(
        custom_panel("", "x", 1, 1, 100, 100, 10, 0, 10, 1).unwrap_err(),
        "grams"
    );
}
