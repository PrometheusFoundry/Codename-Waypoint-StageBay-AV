//! Data and power run generation: an ordered chain of panels is one data port
//! or one circuit. Port of the routing rules in ledwalltool (MIT, see lib.rs).

use crate::{Cell, Chunking, PatternPreset, RunPattern, StartCorner, Wall};

#[derive(Clone, Copy)]
struct Shape {
    vertical: bool,
    serpentine: bool,
    even_lines: bool,
    from_center: bool,
}

fn shape(p: PatternPreset) -> Shape {
    use PatternPreset::*;
    let (vertical, serpentine, even_lines, from_center) = match p {
        Recommend | SnakeV => (true, true, false, false),
        SnakeH => (false, true, false, false),
        RasterV => (true, false, false, false),
        RasterH => (false, false, false, false),
        UV => (true, true, true, false),
        CH => (false, true, true, false),
        CenterV => (true, true, false, true),
        CenterH => (false, true, false, true),
    };
    Shape {
        vertical,
        serpentine,
        even_lines,
        from_center,
    }
}

/// `Auto` starts bottom-left for ground stacks and top-left for flown walls.
pub fn resolved_start(wall: &Wall, s: StartCorner) -> StartCorner {
    match s {
        StartCorner::Auto => {
            if wall.flown {
                StartCorner::TopLeft
            } else {
                StartCorner::BottomLeft
            }
        }
        other => other,
    }
}

fn seq(n: u32, fwd: bool) -> Vec<u32> {
    if fwd {
        (0..n).collect()
    } else {
        (0..n).rev().collect()
    }
}

/// Groups -> lines -> cells; each line ordered forward from the start edge.
fn lines(
    wall: &Wall,
    vertical: bool,
    start: StartCorner,
    from_center: bool,
) -> Vec<Vec<Vec<Cell>>> {
    let left = matches!(start, StartCorner::BottomLeft | StartCorner::TopLeft);
    let bottom = matches!(start, StartCorner::BottomLeft | StartCorner::BottomRight);
    let mid = wall.cols.div_ceil(2);
    let col_line = |c: u32| -> Vec<Cell> {
        seq(wall.rows, bottom)
            .into_iter()
            .map(|r| Cell::new(c, r))
            .filter(|x| wall.is_enabled(*x))
            .collect()
    };
    let row_line = |r: u32, cols: Vec<u32>| -> Vec<Cell> {
        cols.into_iter()
            .map(|c| Cell::new(c, r))
            .filter(|x| wall.is_enabled(*x))
            .collect()
    };
    let groups: Vec<Vec<Vec<Cell>>> = if vertical {
        if from_center && wall.cols > 1 {
            vec![
                (0..mid).rev().map(col_line).collect(),
                (mid..wall.cols).map(col_line).collect(),
            ]
        } else {
            vec![seq(wall.cols, left).into_iter().map(col_line).collect()]
        }
    } else {
        let rows = seq(wall.rows, bottom);
        if from_center && wall.cols > 1 {
            vec![
                rows.iter()
                    .map(|&r| row_line(r, (0..mid).rev().collect()))
                    .collect(),
                rows.iter()
                    .map(|&r| row_line(r, (mid..wall.cols).collect()))
                    .collect(),
            ]
        } else {
            vec![
                rows.iter()
                    .map(|&r| row_line(r, seq(wall.cols, left)))
                    .collect(),
            ]
        }
    };
    groups
        .into_iter()
        .map(|g| g.into_iter().filter(|l| !l.is_empty()).collect())
        .collect()
}

fn snake(lines: &[Vec<Cell>], serpentine: bool) -> Vec<Cell> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if serpentine && i % 2 == 1 {
            out.extend(l.iter().rev().copied());
        } else {
            out.extend(l.iter().copied());
        }
    }
    out
}

fn count(ls: &[Vec<Cell>]) -> usize {
    ls.iter().map(Vec::len).sum()
}

fn flush(cur: &mut Vec<Vec<Cell>>, runs: &mut Vec<Vec<Cell>>, serpentine: bool, even: bool) {
    if cur.is_empty() {
        return;
    }
    let carry = if even && cur.len() > 1 && cur.len() % 2 == 1 {
        cur.pop()
    } else {
        None
    };
    runs.push(snake(cur, serpentine));
    *cur = carry.into_iter().collect();
}

fn chunk(
    lines: &[Vec<Cell>],
    cap: usize,
    mode: Chunking,
    serpentine: bool,
    even: bool,
) -> Vec<Vec<Cell>> {
    let total = count(lines);
    if total == 0 {
        return Vec::new();
    }
    if mode != Chunking::Lines {
        let path = snake(lines, serpentine);
        let size = if mode == Chunking::Balanced {
            total.div_ceil(total.div_ceil(cap))
        } else {
            cap
        };
        return path.chunks(size.max(1)).map(<[Cell]>::to_vec).collect();
    }
    // Whole lines per run; each run restarts the snake so every port starts at the same edge.
    let mut runs: Vec<Vec<Cell>> = Vec::new();
    let mut cur: Vec<Vec<Cell>> = Vec::new();
    for line in lines {
        if line.len() > cap {
            flush(&mut cur, &mut runs, serpentine, even);
            flush(&mut cur, &mut runs, serpentine, even);
            runs.extend(line.chunks(cap).map(<[Cell]>::to_vec));
            continue;
        }
        if count(&cur) + line.len() > cap {
            flush(&mut cur, &mut runs, serpentine, even);
        }
        if count(&cur) + line.len() > cap {
            flush(&mut cur, &mut runs, serpentine, even);
        }
        cur.push(line.clone());
    }
    flush(&mut cur, &mut runs, serpentine, even);
    flush(&mut cur, &mut runs, serpentine, even);
    runs
}

/// What `Recommend` picked, for display.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recommendation {
    pub runs: Vec<Vec<Cell>>,
    pub vertical: bool,
    pub chunk: Chunking,
    pub start: StartCorner,
}

/// Fewest runs wins; ties prefer whole-line runs, then vertical snakes.
pub fn recommend(wall: &Wall, cap: usize, pattern: &RunPattern) -> Recommendation {
    let start = resolved_start(wall, pattern.start);
    let eff = if pattern.max_per_run > 0 {
        cap.min(pattern.max_per_run as usize)
    } else {
        cap
    }
    .max(1);
    let mut best: Option<(usize, Recommendation)> = None;
    for vertical in [true, false] {
        for mode in [Chunking::Lines, Chunking::Balanced] {
            let runs: Vec<Vec<Cell>> = lines(wall, vertical, start, false)
                .iter()
                .flat_map(|g| chunk(g, eff, mode, true, false))
                .collect();
            let score = runs.len() * 100
                + if mode == Chunking::Balanced { 30 } else { 0 }
                + usize::from(!vertical);
            if best.as_ref().is_none_or(|(s, _)| score < *s) {
                best = Some((
                    score,
                    Recommendation {
                        runs,
                        vertical,
                        chunk: mode,
                        start,
                    },
                ));
            }
        }
    }
    best.expect("four candidates").1
}

/// Generated runs for a wall under a pattern.
pub fn generate(wall: &Wall, cap: usize, pattern: &RunPattern) -> Vec<Vec<Cell>> {
    let cap = cap.max(1);
    if pattern.preset == PatternPreset::Recommend {
        return recommend(wall, cap, pattern).runs;
    }
    let s = shape(pattern.preset);
    let eff = if pattern.max_per_run > 0 {
        cap.min(pattern.max_per_run as usize)
    } else {
        cap
    };
    lines(
        wall,
        s.vertical,
        resolved_start(wall, pattern.start),
        s.from_center,
    )
    .iter()
    .flat_map(|g| chunk(g, eff.max(1), pattern.chunk, s.serpentine, s.even_lines))
    .collect()
}
