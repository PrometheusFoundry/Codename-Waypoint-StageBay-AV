//! Deterministic layered layout of a sub-diagram (slice L3): devices in columns from
//! sources to sinks, links as curves. Pure data (no drawing), so the page, a PDF export
//! and the tests read the same geometry. No device is dropped: a device with no wire in
//! this diagram is not part of it (see [`crate::diagram::sub_diagram`]).

use crate::Family;
use crate::diagram::SubDiagram;
use std::collections::BTreeMap;

pub const NODE_W: i32 = 150;
pub const NODE_H: i32 = 44;
pub const GAP_X: i32 = 90;
pub const GAP_Y: i32 = 28;
pub const MARGIN: i32 = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub layer: usize,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub family: Family,
    pub wires: Vec<String>,
    /// SVG path data of the link.
    pub path: String,
    /// Where the label (family and wire count) goes.
    pub label_at: (i32, i32),
}

impl Edge {
    /// The link as one cubic curve `[p0, c1, c2, p3]`, read back from `path` (for print
    /// formats that draw curves themselves). `None` when the path is not that shape.
    pub fn curve(&self) -> Option<[(i32, i32); 4]> {
        let nums: Vec<i32> = self
            .path
            .replace(['M', 'C'], " ")
            .split_whitespace()
            .map(|t| t.parse().ok())
            .collect::<Option<_>>()?;
        match nums[..] {
            [a, b, c, d, e, f, g, h] => Some([(a, b), (c, d), (e, f), (g, h)]),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layout {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub width: i32,
    pub height: i32,
    /// Group frames (empty until [`Layout::with_frames`]); drawn behind the nodes.
    pub frames: Vec<Frame>,
}

impl Layout {
    /// The same layout with a frame per group (see [`frames`]); the drawing area grows to hold
    /// them. Nothing else changes.
    pub fn with_frames(mut self, groups: &BTreeMap<String, String>) -> Layout {
        self.frames = frames(&self.nodes, groups);
        for f in &self.frames {
            self.width = self.width.max(f.x + f.w);
            self.height = self.height.max(f.y + f.h);
        }
        self
    }
}

/// Lay out `sub`. `names` maps a device id to its display name (the id is used when absent).
pub fn layout(sub: &SubDiagram, names: &BTreeMap<String, String>) -> Layout {
    layout_with(sub, names, &BTreeMap::new())
}

/// Like [`layout`], with hand-placed devices: `pins` maps a device id to its top-left corner.
/// Pins of devices that are not in the diagram are ignored; the canvas grows to fit them.
pub fn layout_with(
    sub: &SubDiagram,
    names: &BTreeMap<String, String>,
    pins: &BTreeMap<String, (i32, i32)>,
) -> Layout {
    let ids = &sub.devices;
    let idx: BTreeMap<&str, usize> = ids
        .iter()
        .enumerate()
        .map(|(i, d)| (d.as_str(), i))
        .collect();
    let n = ids.len();
    // Forward edges only: an edge that closes a cycle (or loops) is drawn, not used for layers.
    let mut layer = vec![0usize; n];
    for _ in 0..n {
        let mut changed = false;
        for g in &sub.groups {
            let (a, b) = (idx[g.from_device.as_str()], idx[g.to_device.as_str()]);
            if a != b && layer[b] < layer[a] + 1 && layer[a] + 1 < n {
                layer[b] = layer[a] + 1;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let depth = layer.iter().copied().max().map_or(0, |m| m + 1);
    let mut cols: Vec<Vec<usize>> = vec![Vec::new(); depth];
    for i in 0..n {
        cols[layer[i]].push(i);
    }
    // Barycenter sweeps, ties by id: stable for equal input.
    let mut row = vec![0f64; n];
    for c in &cols {
        for (r, &i) in c.iter().enumerate() {
            row[i] = r as f64;
        }
    }
    for _ in 0..4 {
        for col in cols.iter_mut() {
            let mut keyed: Vec<(f64, usize)> = col
                .iter()
                .map(|&i| {
                    let mut s = 0.0;
                    let mut k = 0.0;
                    for g in &sub.groups {
                        let (a, b) = (idx[g.from_device.as_str()], idx[g.to_device.as_str()]);
                        if a == i && b != i {
                            s += row[b];
                            k += 1.0;
                        } else if b == i && a != i {
                            s += row[a];
                            k += 1.0;
                        }
                    }
                    (if k > 0.0 { s / k } else { row[i] }, i)
                })
                .collect();
            keyed.sort_by(|a, b| a.0.total_cmp(&b.0).then(ids[a.1].cmp(&ids[b.1])));
            *col = keyed.iter().map(|k| k.1).collect();
            for (r, &i) in col.iter().enumerate() {
                row[i] = r as f64;
            }
        }
    }
    let tallest = cols.iter().map(Vec::len).max().unwrap_or(0) as i32;
    let height = MARGIN * 2 + tallest.max(1) * NODE_H + (tallest - 1).max(0) * GAP_Y;
    let width = MARGIN * 2 + depth.max(1) as i32 * NODE_W + (depth as i32 - 1).max(0) * GAP_X;
    let mut width = width;
    let mut height = height;
    let mut pos = vec![(0, 0); n];
    for (c, members) in cols.iter().enumerate() {
        let col_h = members.len() as i32 * NODE_H + (members.len() as i32 - 1).max(0) * GAP_Y;
        let top = (height - col_h) / 2;
        for (r, &i) in members.iter().enumerate() {
            pos[i] = (
                MARGIN + c as i32 * (NODE_W + GAP_X),
                top + r as i32 * (NODE_H + GAP_Y),
            );
        }
    }
    for i in 0..n {
        if let Some(&(x, y)) = pins.get(&ids[i]) {
            pos[i] = (x.max(0), y.max(0));
            width = width.max(pos[i].0 + NODE_W + MARGIN);
            height = height.max(pos[i].1 + NODE_H + MARGIN);
        }
    }
    let nodes = (0..n)
        .map(|i| Node {
            id: ids[i].clone(),
            label: names
                .get(&ids[i])
                .cloned()
                .unwrap_or_else(|| ids[i].clone()),
            layer: layer[i],
            x: pos[i].0,
            y: pos[i].1,
        })
        .collect();
    let edges = sub
        .groups
        .iter()
        .map(|g| {
            let (a, b) = (idx[g.from_device.as_str()], idx[g.to_device.as_str()]);
            let (path, label_at) = route(pos[a], pos[b], pos[a].0 + NODE_W < pos[b].0);
            Edge {
                from: g.from_device.clone(),
                to: g.to_device.clone(),
                family: g.family,
                wires: g.wires.clone(),
                path,
                label_at,
            }
        })
        .collect();
    Layout {
        nodes,
        edges,
        width,
        height,
        frames: Vec::new(),
    }
}

fn route(a: (i32, i32), b: (i32, i32), forward: bool) -> (String, (i32, i32)) {
    if forward {
        let (x1, y1) = (a.0 + NODE_W, a.1 + NODE_H / 2);
        let (x2, y2) = (b.0, b.1 + NODE_H / 2);
        let mx = (x1 + x2) / 2;
        (
            format!("M{x1} {y1} C{mx} {y1} {mx} {y2} {x2} {y2}"),
            (mx, (y1 + y2) / 2 - 4),
        )
    } else {
        // Same column or backwards: leave from the bottom, return into the top, bulging outward.
        let (x1, y1) = (a.0 + NODE_W / 2, a.1 + NODE_H);
        let (x2, y2) = (b.0 + NODE_W / 2, b.1);
        let bulge = GAP_Y + 12;
        let (cy1, cy2) = (y1 + bulge, y2 - bulge);
        (
            format!("M{x1} {y1} C{x1} {cy1} {x2} {cy2} {x2} {y2}"),
            ((x1 + x2) / 2, (y1 + y2) / 2),
        )
    }
}

/// Padding between the devices of a group and its frame, and room for the frame's label above.
pub const FRAME_PAD: i32 = 12;
pub const FRAME_LABEL_H: i32 = 16;

/// A frame drawn around the devices of one group (room, zone or department) in a diagram.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Frame {
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// One frame per non-empty group that has at least two devices in `nodes`: the smallest box
/// holding them plus padding. `groups` maps a device id to its group text (trimmed here). A
/// frame is drawing only: it never changes wiring or positions. Sorted by label.
pub fn frames(nodes: &[Node], groups: &BTreeMap<String, String>) -> Vec<Frame> {
    let mut by: BTreeMap<String, Vec<&Node>> = BTreeMap::new();
    for n in nodes {
        if let Some(g) = groups
            .get(&n.id)
            .map(|g| g.trim())
            .filter(|g| !g.is_empty())
        {
            by.entry(g.to_string()).or_default().push(n);
        }
    }
    by.into_iter()
        .filter(|(_, v)| v.len() >= 2)
        .map(|(label, v)| {
            let x0 = v.iter().map(|n| n.x).min().unwrap_or(0);
            let y0 = v.iter().map(|n| n.y).min().unwrap_or(0);
            let x1 = v.iter().map(|n| n.x + NODE_W).max().unwrap_or(0);
            let y1 = v.iter().map(|n| n.y + NODE_H).max().unwrap_or(0);
            Frame {
                label,
                x: (x0 - FRAME_PAD).max(0),
                y: (y0 - FRAME_PAD - FRAME_LABEL_H).max(0),
                w: x1 - x0 + 2 * FRAME_PAD,
                h: y1 - y0 + 2 * FRAME_PAD + FRAME_LABEL_H,
            }
        })
        .collect()
}
