//! "Add header / wing" after ledwalltool's Add menu (MIT, Copyright (c) 2026 Sam Anderson): a new wall
//! attached to an edge of the selected one. Pure.

use crate::{Attachment, Edge, Length, LedProject, Wall};

/// Add a header (above, same width, two rows) or a wing (beside, four columns, same height) to wall
/// `parent`, hinged at 0 degrees for a header and 90 for a wing. It uses the parent's panel type and
/// processor and, for a header, hangs from the rig. Returns the new wall's index, or `None` when the
/// parent does not exist.
pub fn add_attached(p: &mut LedProject, parent: usize, edge: Edge) -> Option<usize> {
    let par = p.walls.get(parent)?;
    let top = edge == Edge::Top;
    let suffix = match edge {
        Edge::Top => "Header",
        Edge::Left => "L Wing",
        Edge::Right => "R Wing",
    };
    let name = format!("{} {suffix}", par.name);
    let (cols, rows) = if top { (par.cols, 2) } else { (4, par.rows) };
    let mut w = Wall::new(&name, par.panel_type, cols, rows);
    w.processor = par.processor;
    w.flown = if top { true } else { par.flown };
    w.attach = Some(Attachment {
        parent,
        edge,
        offset_cols: 0,
        offset: Length::ZERO,
        angle_mdeg: if top { 0 } else { 90_000 },
    });
    p.walls.push(w);
    Some(p.walls.len() - 1)
}

#[cfg(all(test, feature = "import"))]
mod tests {
    use super::*;
    use crate::examples::SAMPLES;
    use crate::import::import_ledwall;

    #[test]
    fn header_and_wings_attach_to_the_parent() {
        let mut p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        let n = p.walls.len();
        let (cols, rows) = (p.walls[0].cols, p.walls[0].rows);
        let h = add_attached(&mut p, 0, Edge::Top).unwrap();
        assert_eq!((h, p.walls[h].cols, p.walls[h].rows), (n, cols, 2));
        assert!(p.walls[h].flown);
        let w = add_attached(&mut p, 0, Edge::Right).unwrap();
        assert_eq!((p.walls[w].cols, p.walls[w].rows), (4, rows));
        assert_eq!(p.walls[w].attach.unwrap().angle_mdeg, 90_000);
        assert!(add_attached(&mut p, 999, Edge::Left).is_none());
        assert!(crate::analysis::analyze(&p).walls.contains_key(&w));
    }
}
