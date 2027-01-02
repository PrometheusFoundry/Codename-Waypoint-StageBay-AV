//! Group frames of a diagram. SYNTHETIC nodes only.
use cablepath_library::layout::{FRAME_LABEL_H, FRAME_PAD, NODE_H, NODE_W, Node, frames};
use std::collections::BTreeMap;

fn node(id: &str, x: i32, y: i32) -> Node {
    Node {
        id: id.into(),
        label: id.into(),
        layer: 0,
        x,
        y,
    }
}

fn groups(p: &[(&str, &str)]) -> BTreeMap<String, String> {
    p.iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
}

#[test]
fn a_frame_holds_all_its_devices_with_padding() {
    let n = [node("A", 100, 100), node("B", 400, 220), node("C", 0, 0)];
    let f = frames(&n, &groups(&[("A", "FOH"), ("B", " FOH "), ("C", "")]));
    assert_eq!(f.len(), 1);
    let f = &f[0];
    assert_eq!(f.label, "FOH");
    assert_eq!(f.x, 100 - FRAME_PAD);
    assert_eq!(f.y, 100 - FRAME_PAD - FRAME_LABEL_H);
    assert_eq!(f.w, 300 + NODE_W + 2 * FRAME_PAD);
    assert_eq!(f.h, 120 + NODE_H + 2 * FRAME_PAD + FRAME_LABEL_H);
}

#[test]
fn a_lone_device_or_an_empty_group_gets_no_frame() {
    let n = [node("A", 0, 0), node("B", 200, 0), node("C", 400, 0)];
    assert!(frames(&n, &groups(&[("A", "FOH"), ("B", "Stage"), ("C", "  ")])).is_empty());
    assert!(frames(&n, &BTreeMap::new()).is_empty());
}

#[test]
fn a_frame_never_goes_off_the_left_or_top_edge_and_follows_a_moved_device() {
    let mut n = vec![node("A", 0, 0), node("B", 200, 0)];
    let g = groups(&[("A", "Z"), ("B", "Z")]);
    let f = frames(&n, &g);
    assert_eq!((f[0].x, f[0].y), (0, 0));
    n[1].x = 600;
    assert!(frames(&n, &g)[0].w > f[0].w);
}

#[test]
fn the_svg_draws_the_frame_behind_the_boxes_and_escapes_its_label() {
    use cablepath_library::Diagram;
    use cablepath_library::layout::Layout;
    use cablepath_library::svg::to_svg;
    let nodes = vec![node("A", 16, 16), node("B", 300, 16)];
    let l = Layout {
        nodes,
        edges: vec![],
        width: 500,
        height: 100,
        frames: vec![],
    }
    .with_frames(&groups(&[("A", "FOH <1>"), ("B", "FOH <1>")]));
    assert_eq!(l.frames.len(), 1);
    let svg = to_svg(Diagram::Video, "Show", &l);
    let f = svg.find("stroke-dasharray").expect("frame drawn");
    let first_box = svg.find("fill=\"#f2f2f2\"").unwrap();
    assert!(f < first_box, "frame is behind the boxes");
    assert!(svg.contains("FOH &lt;1&gt;") && !svg.contains("FOH <1>"));
    // No group, no frame, and nothing else changes.
    let plain = Layout {
        frames: vec![],
        ..l.clone()
    }
    .with_frames(&BTreeMap::new());
    assert!(!to_svg(Diagram::Video, "Show", &plain).contains("stroke-dasharray"));
}
