//! Hand-wiring after ledwalltool's Custom wiring (MIT, Copyright (c) 2026 Sam Anderson): copy the
//! current auto runs, add panels to a run in order, remove panels, reverse, clear, delete, pin a data
//! port. Pure; the page only calls these.

use crate::analysis::WallReport;
use crate::{Cell, Run, Wall, Wiring, WiringKind};

fn wiring_mut(w: &mut Wall, kind: WiringKind) -> &mut Wiring {
    match kind {
        WiringKind::Data => &mut w.data,
        WiringKind::Power => &mut w.power,
    }
}

/// Switch to hand wiring. The runs the planner generated now are copied so they can be edited; a wall
/// that is already custom is left alone.
pub fn begin_custom(w: &mut Wall, kind: WiringKind, rep: &WallReport) {
    let wiring = wiring_mut(w, kind);
    if wiring.custom {
        return;
    }
    wiring.runs = match kind {
        WiringKind::Data => rep
            .data_runs
            .iter()
            .map(|d| Run {
                cells: d.cells.clone(),
                port: d.explicit_port,
            })
            .collect(),
        WiringKind::Power => rep
            .power_runs
            .iter()
            .map(|p| Run {
                cells: p.cells.clone(),
                port: None,
            })
            .collect(),
    };
    wiring.custom = true;
}

/// Back to generated runs (the hand-drawn ones are dropped).
pub fn end_custom(w: &mut Wall, kind: WiringKind) {
    let wiring = wiring_mut(w, kind);
    wiring.custom = false;
    wiring.runs.clear();
}

/// Start an empty run at the end; returns its index. No effect unless the wall is custom.
pub fn new_run(w: &mut Wall, kind: WiringKind) -> Option<usize> {
    let wiring = wiring_mut(w, kind);
    if !wiring.custom {
        return None;
    }
    wiring.runs.push(Run {
        cells: Vec::new(),
        port: None,
    });
    Some(wiring.runs.len() - 1)
}

/// Add panels to the end of a run in the order given. A panel is on one run only, so it leaves any
/// other run first; one already last on this run is not repeated. Cells outside the wall or cut out
/// are ignored. Returns how many were added.
pub fn add_cells(w: &mut Wall, kind: WiringKind, run: usize, cells: &[Cell]) -> usize {
    let (cols, rows) = (w.cols, w.rows);
    let ok: Vec<Cell> = cells
        .iter()
        .copied()
        .filter(|c| c.c < cols && c.r < rows && w.is_enabled(*c))
        .collect();
    let wiring = wiring_mut(w, kind);
    if !wiring.custom || run >= wiring.runs.len() {
        return 0;
    }
    let mut added = 0;
    for c in ok {
        if wiring.runs[run].cells.last() == Some(&c) {
            continue;
        }
        for r in &mut wiring.runs {
            r.cells.retain(|x| *x != c);
        }
        wiring.runs[run].cells.push(c);
        added += 1;
    }
    added
}

/// Take panels off every run. Runs left empty are removed, except `keep` (the selected run).
/// Returns the selected run's new index, if it survives.
pub fn remove_cells(
    w: &mut Wall,
    kind: WiringKind,
    cells: &[Cell],
    keep: Option<usize>,
) -> Option<usize> {
    let wiring = wiring_mut(w, kind);
    if !wiring.custom {
        return keep;
    }
    for r in &mut wiring.runs {
        r.cells.retain(|c| !cells.contains(c));
    }
    prune_empty(wiring, keep)
}

fn prune_empty(wiring: &mut Wiring, keep: Option<usize>) -> Option<usize> {
    let mut out = None;
    let mut i = 0;
    let mut idx = 0;
    wiring.runs.retain(|r| {
        let stay = !r.cells.is_empty() || keep == Some(idx);
        if stay && keep == Some(idx) {
            out = Some(i);
        }
        if stay {
            i += 1;
        }
        idx += 1;
        stay
    });
    out
}

/// Reverse the order of one run.
pub fn reverse_run(w: &mut Wall, kind: WiringKind, run: usize) {
    if let Some(r) = wiring_mut(w, kind).runs.get_mut(run) {
        r.cells.reverse();
    }
}

/// Empty one run but keep it.
pub fn clear_run(w: &mut Wall, kind: WiringKind, run: usize) {
    if let Some(r) = wiring_mut(w, kind).runs.get_mut(run) {
        r.cells.clear();
    }
}

/// Delete one run.
pub fn delete_run(w: &mut Wall, kind: WiringKind, run: usize) {
    let wiring = wiring_mut(w, kind);
    if run < wiring.runs.len() {
        wiring.runs.remove(run);
    }
}

/// Pin a data run to a processor port (0-based), or `None` for the next free port.
pub fn set_port(w: &mut Wall, run: usize, port: Option<u32>) {
    if let Some(r) = w.data.runs.get_mut(run) {
        r.port = port;
    }
}

#[cfg(all(test, feature = "import"))]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::examples::SAMPLES;
    use crate::import::import_ledwall;

    #[test]
    fn custom_wiring_copies_the_auto_runs_and_edits_them() {
        let mut p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        let rep = analyze(&p);
        let auto = rep.walls[&0].data_runs.len();
        let all_before = rep.walls[&0]
            .data_runs
            .iter()
            .map(|r| r.cells.len())
            .sum::<usize>();
        begin_custom(&mut p.walls[0], WiringKind::Data, &rep.walls[&0]);
        assert!(p.walls[0].data.custom);
        assert_eq!(p.walls[0].data.runs.len(), auto);
        // The copy plans exactly like the auto runs.
        let rep2 = analyze(&p);
        assert_eq!(rep2.walls[&0].data_runs.len(), auto);

        // Move one panel to a new run; it leaves the old one.
        let moved = p.walls[0].data.runs[0].cells[0];
        let n = new_run(&mut p.walls[0], WiringKind::Data).expect("custom");
        assert_eq!(add_cells(&mut p.walls[0], WiringKind::Data, n, &[moved]), 1);
        assert!(!p.walls[0].data.runs[0].cells.contains(&moved));
        assert_eq!(p.walls[0].data.runs[n].cells, vec![moved]);
        let total: usize = p.walls[0].data.runs.iter().map(|r| r.cells.len()).sum();
        assert_eq!(total, all_before);

        // Out-of-wall and repeated cells are ignored.
        assert_eq!(
            add_cells(
                &mut p.walls[0],
                WiringKind::Data,
                n,
                &[Cell::new(999, 0), moved]
            ),
            0
        );

        reverse_run(&mut p.walls[0], WiringKind::Data, 0);
        set_port(&mut p.walls[0], n, Some(3));
        assert_eq!(p.walls[0].data.runs[n].port, Some(3));
        let rep3 = analyze(&p);
        assert_eq!(rep3.walls[&0].data_runs[n].explicit_port, Some(3));

        // Removing the only panel of the selected run keeps the run; others empty out and go.
        let keep = remove_cells(&mut p.walls[0], WiringKind::Data, &[moved], Some(n));
        assert_eq!(keep, Some(n));
        assert!(p.walls[0].data.runs[n].cells.is_empty());
        delete_run(&mut p.walls[0], WiringKind::Data, n);
        assert_eq!(p.walls[0].data.runs.len(), auto);

        end_custom(&mut p.walls[0], WiringKind::Data);
        assert!(!p.walls[0].data.custom && p.walls[0].data.runs.is_empty());
        assert!(new_run(&mut p.walls[0], WiringKind::Data).is_none());
    }

    #[test]
    fn power_circuits_copy_the_same_way() {
        let mut p = import_ledwall(SAMPLES[0].1).expect("sample").project;
        let rep = analyze(&p);
        let n = rep.walls[&0].power_runs.len();
        begin_custom(&mut p.walls[0], WiringKind::Power, &rep.walls[&0]);
        assert_eq!(p.walls[0].power.runs.len(), n);
        assert_eq!(analyze(&p).walls[&0].power_runs.len(), n);
    }
}
