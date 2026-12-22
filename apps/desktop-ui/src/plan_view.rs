//! The whole-drawing viewer (like a CAD viewer): its layer list and notes.
//! The picture itself is drawn by `viewer.js` on a canvas under the SVG
//! overlay; display only, no length comes from here.

use serde::Deserialize;

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ViewLayerInfo {
    pub name: String,
    /// CSS colour of the layer.
    pub color: String,
    /// Off or frozen in the file.
    pub off: bool,
    pub strokes: u32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ViewInfo {
    /// min x, min y, max x, max y in drawing units (everything drawn).
    pub extents: [f64; 4],
    /// The dense part of the drawing, without far strays: what "fit" frames.
    pub core: [f64; 4],
    pub truncated: bool,
    /// Entities read but not drawn (3D meshes, solids, hatches), by kind.
    pub skipped: Vec<(String, u32)>,
    pub strokes: u32,
    pub layers: Vec<ViewLayerInfo>,
}

pub fn parse_info(json: &str) -> Result<ViewInfo, String> {
    serde_json::from_str(json).map_err(|e| e.to_string())
}

impl ViewInfo {
    /// Layers the file keeps off or frozen: hidden when the drawing opens.
    pub fn off_layers(&self) -> Vec<String> {
        self.layers
            .iter()
            .filter(|l| l.off)
            .map(|l| l.name.clone())
            .collect()
    }

    pub fn color_of(&self, layer: &str) -> Option<&str> {
        self.layers
            .iter()
            .find(|l| l.name == layer)
            .map(|l| l.color.as_str())
    }

    /// What the viewer did not draw, for the reading note (empty when it
    /// drew everything).
    pub fn not_drawn(&self) -> String {
        let n: u32 = self.skipped.iter().map(|(_, n)| n).sum();
        if n == 0 && !self.truncated {
            return String::new();
        }
        let mut kinds = self.skipped.clone();
        kinds.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        let list: Vec<String> = kinds
            .iter()
            .take(4)
            .map(|(k, n)| format!("{k} {n}"))
            .collect();
        let mut s = format!("{n}: {}", list.join(", "));
        if self.truncated {
            s.push_str(" (limit)");
        }
        s
    }
}
