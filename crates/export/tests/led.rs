//! LED wall PDFs: label sheets from a template, rigging tags and the revisions table.
use cablepath_export::led_labels_pdf::led_labels_pdf;
use cablepath_export::led_pdf::{LedPdfMeta, led_drawing_set_pdf};
use cablepath_ledwall::labels::{self, LabelElement, LabelShape, LabelTemplate, Lang};
use cablepath_ledwall::{LedProject, RigItem, TitleRevision, Wall, analyze, catalog};

fn text(pdf: &[u8]) -> String {
    pdf.iter().map(|b| char::from(*b)).collect()
}

fn project() -> LedProject {
    let panel = catalog::panel_named("Unilumin UPAD IV 2.6").unwrap();
    LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel],
        walls: vec![Wall::new("Main Wall", 0, 16, 8)],
        ..Default::default()
    }
}

fn template() -> LabelTemplate {
    let mut t = LabelTemplate::new("custom-1", "Mine", 66_675, 25_400);
    let mut e = LabelElement::new(LabelShape::Text, 2_000, 2_000, 60_000, 10_000);
    e.text = "MINE {wall}".into();
    t.elements.push(e);
    t.sheet_id = Some("avery-5160".into());
    t
}

fn records(n: usize) -> Vec<labels::LabelRecord> {
    vec![labels::sample(&project()); n]
}

/// A real 2 x 1 RGBA PNG: one opaque red pixel, one transparent.
fn png_2x1() -> Vec<u8> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, 2, 1);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .unwrap()
        .write_image_data(&[255, 0, 0, 255, 0, 0, 0, 0])
        .unwrap();
    out
}

#[test]
fn labels_print_the_template_on_its_sheet() {
    let t = template();
    let sheet = labels::sheet_preset("avery-5160").unwrap();
    let pdf = led_labels_pdf(&t, &records(31), Some(&sheet), "synthetic");
    let s = text(&pdf);
    assert!(s.starts_with("%PDF-1.4"));
    assert!(s.contains("/Count 2 "), "30 per sheet");
    assert!(s.contains("/MediaBox [0 0 612 792]"), "{s}");
    assert_eq!(s.matches("(MINE Main Wall) Tj").count(), 31);
    assert_eq!(
        pdf,
        led_labels_pdf(&t, &records(31), Some(&sheet), "synthetic")
    );
}

#[test]
fn without_a_sheet_each_label_is_its_own_page() {
    let s = text(&led_labels_pdf(&template(), &records(3), None, "synthetic"));
    assert!(s.contains("/Count 3 "));
    assert!(
        s.contains("/MediaBox [0 0 189 72]"),
        "66.675 x 25.4 mm: {s}"
    );
}

#[test]
fn pictures_are_embedded_once_with_their_transparency() {
    let mut t = template();
    let mut img = LabelElement::new(LabelShape::Image, 0, 12_000, 20_000, 10_000);
    img.image = Some(png_2x1());
    t.elements.push(img);
    t.elements.push(LabelElement::new(
        LabelShape::Logo,
        30_000,
        12_000,
        20_000,
        10_000,
    ));
    let mut recs = records(2);
    for r in &mut recs {
        r.logo = Some(png_2x1());
    }
    let s = text(&led_labels_pdf(&t, &recs, None, "synthetic"));
    assert_eq!(
        s.matches("/ColorSpace /DeviceRGB").count(),
        1,
        "same picture once"
    );
    assert_eq!(
        s.matches("/ColorSpace /DeviceGray").count(),
        1,
        "its alpha mask"
    );
    assert!(s.contains("/SMask "));
    assert_eq!(s.matches("/Im1 Do").count(), 4);
}

#[test]
fn a_broken_picture_is_an_empty_box_not_a_failure() {
    let mut t = template();
    let mut img = LabelElement::new(LabelShape::Image, 0, 12_000, 20_000, 10_000);
    img.image = Some(b"not a png".to_vec());
    t.elements.push(img);
    let s = text(&led_labels_pdf(&t, &records(1), None, "synthetic"));
    assert!(!s.contains("/Subtype /Image"));
    assert!(s.contains("] 0 d"), "dashed box");
}

fn drawing_set(p: &LedProject) -> String {
    let meta = LedPdfMeta {
        date: "2026-12-27".into(),
        revision: p.current_revision().into(),
        lang: Lang::En,
    };
    text(&led_drawing_set_pdf(p, &analyze(p), &meta).unwrap())
}

#[test]
fn the_build_sheet_tags_the_rigging_hardware() {
    let mut p = project();
    assert!(!drawing_set(&p).contains("RIGGING HARDWARE"));
    p.walls[0].rig = vec![RigItem::new("Fly bar"), RigItem::new("Base plate")];
    let s = drawing_set(&p);
    assert_eq!(
        s.matches("(RIGGING HARDWARE) Tj").count(),
        1,
        "rear sheet only"
    );
    assert!(s.contains("(Fly bar) Tj") && s.contains("(Base plate) Tj"));
    // 16 columns, every 4th plus the last: 5 tags per item, plus one row each in the schedule.
    assert_eq!(s.matches("(A) Tj").count(), 6);
    assert_eq!(s.matches("(B) Tj").count(), 6);
    assert!(s.contains("(C1, C5, C9, C13, C16) Tj"), "attach columns");
}

#[test]
fn every_sheet_lists_the_latest_five_revisions() {
    let mut p = project();
    p.revisions = (0..7u8)
        .map(|i| TitleRevision {
            rev: char::from(b'A' + i).to_string(),
            date: format!("2026-12-{:02}", i + 1),
            description: format!("change {i}"),
            by: "MM".into(),
        })
        .collect();
    let s = drawing_set(&p);
    let pages = s.matches("/Type /Page ").count();
    assert_eq!(s.matches("(REVISIONS) Tj").count(), pages);
    assert_eq!(s.matches("(change 6) Tj").count(), pages);
    assert!(!s.contains("(change 1) Tj"), "older than the last five");
    assert!(s.contains("(Rev. G) Tj"));
}
