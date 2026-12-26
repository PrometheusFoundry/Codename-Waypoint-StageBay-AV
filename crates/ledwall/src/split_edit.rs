//! "Split Wall" after ledwalltool's inspector menu (MIT, Copyright (c) 2026 Sam Anderson): an even split
//! of a wall into 2 to 4 sections left to right, or 2 to 3 top to bottom, each driven by its own
//! processor. Pure.

use std::collections::BTreeSet;

use crate::{Cell, LedProject, WallZone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Sections side by side (split by columns).
    Columns,
    /// Sections stacked (split by rows).
    Rows,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitError {
    NoWall,
    /// 2 to 4 sections by columns, 2 to 3 by rows.
    Count,
    /// The wall is too small to cut into that many sections.
    TooSmall,
    /// Not enough other processors in the project: the number still missing.
    NeedProcessors(u32),
}

/// Replace the wall's zones with an even split into `n` sections. Section 1 stays on the wall's own
/// processor; the others go to the project's other processors in order. `n = 1` hands everything back
/// to the main processor. New sections are placed on their processors' canvases by the caller's next
/// `canvas::place_wall`; this function only fills the zones.
pub fn split_wall(p: &mut LedProject, wall: usize, n: u32, axis: Axis) -> Result<(), SplitError> {
    let w = p.walls.get(wall).ok_or(SplitError::NoWall)?;
    let ok_n = match axis {
        Axis::Columns => (1..=4).contains(&n),
        Axis::Rows => (1..=3).contains(&n),
    };
    if !ok_n {
        return Err(SplitError::Count);
    }
    let main = w.processor;
    let len = match axis {
        Axis::Columns => w.cols,
        Axis::Rows => w.rows,
    };
    if n > len {
        return Err(SplitError::TooSmall);
    }
    let others: Vec<u32> = p
        .processors
        .iter()
        .map(|x| x.id)
        .filter(|id| Some(*id) != main)
        .collect();
    if n > 1 && (others.len() as u32) < n - 1 {
        return Err(SplitError::NeedProcessors(n - 1 - others.len() as u32));
    }
    let (cols, rows) = (w.cols, w.rows);
    let wall_mut = &mut p.walls[wall];
    wall_mut.zones.clear();
    for k in 1..n {
        let (a, b) = (k * len / n, (k + 1) * len / n);
        let cells: BTreeSet<Cell> = match axis {
            Axis::Columns => (a..b)
                .flat_map(|c| (0..rows).map(move |r| Cell::new(c, r)))
                .collect(),
            // Row 0 is the bottom row: section 1 is the top one and stays on the main processor.
            Axis::Rows => (rows - b..rows - a)
                .flat_map(|r| (0..cols).map(move |c| Cell::new(c, r)))
                .collect(),
        };
        wall_mut.zones.push(WallZone {
            id: k,
            processor: Some(others[(k - 1) as usize]),
            canvas_x: 0,
            canvas_y: 0,
            cells,
        });
    }
    Ok(())
}

#[cfg(all(test, feature = "import"))]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::examples::SAMPLES;
    use crate::import::import_ledwall;

    #[test]
    fn even_splits_cover_every_panel_once_and_back_to_main() {
        let mut p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        let wi = 0;
        p.walls[wi].zones.clear();
        let all = (p.walls[wi].cols * p.walls[wi].rows) as usize;
        split_wall(&mut p, wi, 3, Axis::Columns).expect("split");
        let z: Vec<_> = p.walls[wi].zones.iter().collect();
        assert_eq!(z.len(), 2);
        assert!(z[0].cells.is_disjoint(&z[1].cells));
        let moved: usize = z.iter().map(|z| z.cells.len()).sum();
        assert!(moved < all && moved > 0);
        let rep = analyze(&p);
        assert!(rep.walls.contains_key(&wi));
        split_wall(&mut p, wi, 2, Axis::Rows).expect("rows");
        assert_eq!(p.walls[wi].zones.len(), 1);
        // Section 1 (the top rows) stays on the main processor; the lower rows move.
        let rows = p.walls[wi].rows;
        assert!(
            p.walls[wi].zones[0]
                .cells
                .iter()
                .all(|c| c.r < rows - rows / 2)
        );
        split_wall(&mut p, wi, 1, Axis::Columns).expect("back");
        assert!(p.walls[wi].zones.is_empty());
        assert_eq!(
            split_wall(&mut p, wi, 5, Axis::Columns),
            Err(SplitError::Count)
        );
        assert_eq!(
            split_wall(&mut p, 999, 2, Axis::Columns),
            Err(SplitError::NoWall)
        );
    }

    #[test]
    fn asks_for_the_missing_processors() {
        let mut p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        p.processors.truncate(1);
        p.walls[0].processor = Some(p.processors[0].id);
        assert_eq!(
            split_wall(&mut p, 0, 3, Axis::Columns),
            Err(SplitError::NeedProcessors(2))
        );
    }
}
