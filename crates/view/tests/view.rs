//! Display list tests on SYNTHETIC drawings only.
#![cfg(feature = "build")]

use acadrust::entities::{Circle, EntityType, Insert, Line};
use acadrust::tables::{BlockRecord, Layer};
use acadrust::types::{Color, Vector3};
use acadrust::{CadDocument, DxfWriter};
use cablepath_view::{DrawingView, build_view};

fn dxf(doc: &CadDocument) -> Vec<u8> {
    DxfWriter::new(doc).write_to_vec().unwrap()
}

fn v(x: f64, y: f64) -> Vector3 {
    Vector3::new(x, y, 0.0)
}

fn doc_with_block() -> CadDocument {
    let mut doc = CadDocument::new();
    let mut lay = Layer::new("POWER");
    lay.color = Color::Index(1);
    doc.layers.add(lay).unwrap();
    // Block BX: one line (0,0)-(10,0), base point 0,0.
    let mut br = BlockRecord::new("BX");
    br.handle = doc.allocate_handle();
    br.block_entity_handle = doc.allocate_handle();
    br.block_end_handle = doc.allocate_handle();
    let owner = br.handle;
    doc.block_records.add(br).unwrap();
    let mut l = Line::new();
    l.start = v(0.0, 0.0);
    l.end = v(10.0, 0.0);
    l.common.owner_handle = owner;
    l.common.layer = "POWER".into();
    doc.add_entity(EntityType::Line(l)).unwrap();
    // Insert at (100,200), rotated 90 degrees, scaled 2.
    let mut ins = Insert::new("BX", v(100.0, 200.0));
    ins.rotation = std::f64::consts::FRAC_PI_2;
    ins.set_x_scale(2.0);
    ins.set_y_scale(2.0);
    ins.common.layer = "POWER".into();
    doc.add_entity(EntityType::Insert(ins)).unwrap();
    // A circle in model space on another layer.
    let mut c = Circle::from_coords(0.0, 0.0, 0.0, 5.0);
    c.common.layer = "AUDIO".into();
    doc.add_entity(EntityType::Circle(c)).unwrap();
    doc
}

#[test]
fn block_inserts_are_expanded_with_their_transform() {
    let view = build_view(&dxf(&doc_with_block())).unwrap();
    let power = view.layers.iter().position(|l| l.name == "POWER").unwrap() as u32;
    let g = view.groups.iter().find(|g| g.layer == power).unwrap();
    assert_eq!(g.rgb, [255, 0, 0], "layer colour ACI 1 is red");
    assert_eq!(g.runs.len(), 1);
    let r = g.runs[0];
    assert_eq!(r.len, 2);
    let at = |i: usize| {
        let k = (r.start as usize + i) * 2;
        (
            g.coords[k] as f64 + view.origin[0],
            g.coords[k + 1] as f64 + view.origin[1],
        )
    };
    let (a, b) = (at(0), at(1));
    assert!(
        (a.0 - 100.0).abs() < 1e-3 && (a.1 - 200.0).abs() < 1e-3,
        "{a:?}"
    );
    assert!(
        (b.0 - 100.0).abs() < 1e-3 && (b.1 - 220.0).abs() < 1e-3,
        "{b:?}"
    );
}

#[test]
fn circle_is_drawn_and_extents_cover_everything() {
    let view = build_view(&dxf(&doc_with_block())).unwrap();
    let audio = view.layers.iter().position(|l| l.name == "AUDIO").unwrap() as u32;
    let g = view.groups.iter().find(|g| g.layer == audio).unwrap();
    assert!(g.runs[0].len >= 8, "a circle is many chords");
    let e = view.extents;
    assert!(e[0] <= -5.0 + 1e-6 && e[1] <= -5.0 + 1e-6, "{e:?}");
    assert!(e[2] >= 100.0 - 1e-6 && e[3] >= 220.0 - 1e-6, "{e:?}");
    assert_eq!(view.layers.iter().map(|l| l.strokes).sum::<u32>(), 2);
}

#[test]
fn encode_decode_round_trips_and_runs_are_largest_first() {
    let view = build_view(&dxf(&doc_with_block())).unwrap();
    assert_eq!(DrawingView::decode(&view.encode()).unwrap(), view);
    for g in &view.groups {
        let size = |r: &cablepath_view::Run| (r.bbox[2] - r.bbox[0]).max(r.bbox[3] - r.bbox[1]);
        assert!(g.runs.windows(2).all(|w| size(&w[0]) >= size(&w[1])));
    }
}

#[test]
fn the_synthetic_ballroom_has_a_view() {
    let bytes = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf");
    let view = build_view(bytes).unwrap();
    assert!(view.stroke_count() > 0);
    assert!(view.extents[2] > view.extents[0]);
    assert!(!view.truncated);
}

#[test]
fn garbage_and_truncated_data_are_errors_not_panics() {
    assert!(build_view(b"not a drawing at all").is_err());
    assert!(build_view(b"AC1032\0\0\0\0\0\0\0garbage").is_err());
    let bytes = build_view(include_bytes!(
        "../../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf"
    ))
    .unwrap()
    .encode();
    for cut in [0, 3, 10, bytes.len() / 2, bytes.len() - 1] {
        assert!(DrawingView::decode(&bytes[..cut]).is_err(), "cut {cut}");
    }
    let mut bad = bytes.clone();
    bad[0] = b'X';
    assert!(DrawingView::decode(&bad).is_err());
}

#[test]
fn fit_box_ignores_a_stray_far_from_the_plan() {
    let mut doc = CadDocument::new();
    for i in 0..60 {
        let mut l = Line::new();
        l.start = v(i as f64, 0.0);
        l.end = v(i as f64, 10.0);
        doc.add_entity(EntityType::Line(l)).unwrap();
    }
    let mut stray = Line::new();
    stray.start = v(500_000.0, 500_000.0);
    stray.end = v(500_001.0, 500_001.0);
    doc.add_entity(EntityType::Line(stray)).unwrap();
    let view = build_view(&dxf(&doc)).unwrap();
    assert!(
        view.extents[2] >= 500_000.0,
        "everything: {:?}",
        view.extents
    );
    assert!(
        view.core[2] <= 60.0 && view.core[3] <= 10.0 + 1e-9,
        "core: {:?}",
        view.core
    );
    assert!(view.core[0] <= 0.0 && view.core[2] >= 59.0);
    assert_eq!(DrawingView::decode(&view.encode()).unwrap().core, view.core);
}

#[test]
fn hatch_boundaries_and_polyface_edges_are_drawn() {
    use acadrust::entities::{BoundaryEdge, BoundaryPath, Hatch, LineEdge, PolyfaceMesh};
    use acadrust::types::Vector2;
    let mut doc = CadDocument::new();
    // A hatch whose boundary is a square of four line edges.
    let mut h = Hatch::solid();
    let mut path = BoundaryPath::new();
    let corners = [
        (0.0, 0.0),
        (10.0, 0.0),
        (10.0, 10.0),
        (0.0, 10.0),
        (0.0, 0.0),
    ];
    for w in corners.windows(2) {
        path.add_edge(BoundaryEdge::Line(LineEdge {
            start: Vector2::new(w[0].0, w[0].1),
            end: Vector2::new(w[1].0, w[1].1),
        }));
    }
    h.add_path(path);
    h.common.layer = "FLOOR".into();
    doc.add_entity(EntityType::Hatch(Box::new(h))).unwrap();
    // A pyramid-like polyface mesh: two quads sharing an edge.
    let mut m = PolyfaceMesh::new();
    for (x, y) in [
        (0.0, 0.0),
        (1.0, 0.0),
        (2.0, 0.0),
        (0.0, 1.0),
        (1.0, 1.0),
        (2.0, 1.0),
    ] {
        m.add_vertex_xyz(x + 100.0, y, 3.0);
    }
    m.add_quad(1, 2, 5, 4);
    m.add_quad(2, 3, 6, 5);
    doc.add_entity(EntityType::PolyfaceMesh(m)).unwrap();

    let view = build_view(&dxf(&doc)).unwrap();
    let floor = view.layers.iter().position(|l| l.name == "FLOOR").unwrap() as u32;
    let strokes: usize = view
        .groups
        .iter()
        .filter(|g| g.layer == floor)
        .map(|g| g.runs.len())
        .sum();
    assert!(strokes >= 1, "the hatch outline is drawn");
    assert!(!view.skipped.iter().any(|(k, _)| k == "Hatch"));
    // The mesh edges live on their own layer, off at first: 7 distinct edges.
    let mesh = view
        .layers
        .iter()
        .find(|l| l.name.starts_with("3D"))
        .unwrap();
    assert!(mesh.off);
    assert_eq!(mesh.strokes, 7);
}
