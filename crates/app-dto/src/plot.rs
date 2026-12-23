//! Fixture groups and the lighting plot (a plan seen from above). Pure and wasm-friendly.
//!
//! A fixture has a free group name and, once placed, a position in whole millimetres: X to the
//! right, Y upward, origin where the operator decides. Nothing here converts units or reads
//! drawings; positions are exactly what was typed or clicked. The plot draws one cell per metre.

use crate::{CueListDto, FixtureDto};

/// Largest coordinate accepted on either axis (1 km): keeps a typo from wrecking the view.
pub const LIMIT_MM: i64 = 1_000_000;
/// Cell size of the plot, millimetres.
pub const CELL_MM: i64 = 1000;
const MAX_GROUP_CHARS: usize = 40;

/// Group name as stored: trimmed, one line, at most 40 characters.
pub fn clean_group(text: &str) -> String {
    text.split(['\n', '\r'])
        .next()
        .unwrap_or_default()
        .trim()
        .chars()
        .take(MAX_GROUP_CHARS)
        .collect()
}

/// Every group in use, sorted, case-sensitive, without the empty one.
pub fn groups(list: &CueListDto) -> Vec<String> {
    let mut g: Vec<String> = list
        .fixtures
        .iter()
        .map(|f| f.group.clone())
        .filter(|g| !g.is_empty())
        .collect();
    g.sort();
    g.dedup();
    g
}

pub fn placed(f: &FixtureDto) -> Option<(i64, i64)> {
    Some((f.plot_x_mm?, f.plot_y_mm?))
}

/// The visible part of the plot, in whole cells (metres).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Extent {
    /// Left and bottom edge, in cells (millimetres divided by 1000, rounded down).
    pub min_col: i64,
    pub min_row: i64,
    pub cols: i64,
    pub rows: i64,
}

impl Extent {
    /// Cell holding a position.
    pub fn cell_of(&self, x_mm: i64, y_mm: i64) -> (i64, i64) {
        (
            x_mm.div_euclid(CELL_MM) - self.min_col,
            y_mm.div_euclid(CELL_MM) - self.min_row,
        )
    }
    /// Centre of cell (`col`, `row`), millimetres.
    pub fn centre_mm(&self, col: i64, row: i64) -> (i64, i64) {
        (
            (self.min_col + col) * CELL_MM + CELL_MM / 2,
            (self.min_row + row) * CELL_MM + CELL_MM / 2,
        )
    }
}

/// At least 20 x 12 cells around the origin, grown by one cell of margin around every placed
/// fixture, never beyond 200 cells on a side.
pub fn extent(list: &CueListDto) -> Extent {
    let (mut x0, mut x1, mut y0, mut y1) = (-10, 10, -2, 10);
    for (x, y) in list.fixtures.iter().filter_map(placed) {
        let (cx, cy) = (x.div_euclid(CELL_MM), y.div_euclid(CELL_MM));
        x0 = x0.min(cx - 1);
        x1 = x1.max(cx + 2);
        y0 = y0.min(cy - 1);
        y1 = y1.max(cy + 2);
    }
    Extent {
        min_col: x0,
        min_row: y0,
        cols: (x1 - x0).min(200),
        rows: (y1 - y0).min(200),
    }
}

/// Put fixture `id` at a position, or take it off the plot with `None`.
pub fn place(list: &mut CueListDto, id: &str, at: Option<(i64, i64)>) -> Result<(), &'static str> {
    if let Some((x, y)) = at
        && (x.abs() > LIMIT_MM || y.abs() > LIMIT_MM)
    {
        return Err("position hors limites (1 km au plus)");
    }
    let f = list
        .fixtures
        .iter_mut()
        .find(|f| f.id == id)
        .ok_or("projecteur inconnu")?;
    f.plot_x_mm = at.map(|p| p.0);
    f.plot_y_mm = at.map(|p| p.1);
    Ok(())
}

/// Move every placed fixture of a group by (dx, dy) millimetres. All or nothing: a result
/// outside the limits refuses the whole move. Returns how many fixtures moved; unplaced
/// ones stay unplaced.
pub fn shift_group(
    list: &mut CueListDto,
    group: &str,
    dx: i64,
    dy: i64,
) -> Result<usize, &'static str> {
    if group.is_empty() {
        return Err("choisissez un groupe");
    }
    let moved: Vec<(usize, i64, i64)> = list
        .fixtures
        .iter()
        .enumerate()
        .filter(|(_, f)| f.group == group)
        .filter_map(|(i, f)| placed(f).map(|(x, y)| (i, x, y)))
        .map(|(i, x, y)| (i, x.saturating_add(dx), y.saturating_add(dy)))
        .collect();
    if moved
        .iter()
        .any(|(_, x, y)| x.abs() > LIMIT_MM || y.abs() > LIMIT_MM)
    {
        return Err("position hors limites (1 km au plus)");
    }
    for (i, x, y) in &moved {
        list.fixtures[*i].plot_x_mm = Some(*x);
        list.fixtures[*i].plot_y_mm = Some(*y);
    }
    Ok(moved.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(id: &str, group: &str, at: Option<(i64, i64)>) -> FixtureDto {
        FixtureDto {
            id: id.into(),
            name: id.into(),
            group: group.into(),
            plot_x_mm: at.map(|p| p.0),
            plot_y_mm: at.map(|p| p.1),
            ..Default::default()
        }
    }

    fn list(f: Vec<FixtureDto>) -> CueListDto {
        CueListDto {
            fixtures: f,
            ..Default::default()
        }
    }

    #[test]
    fn group_names_are_one_trimmed_line_and_listed_once() {
        assert_eq!(clean_group("  Front \nsecond line"), "Front");
        assert_eq!(clean_group(&"x".repeat(100)).len(), 40);
        let l = list(vec![
            fx("a", "Front", None),
            fx("b", "", None),
            fx("c", "Back", None),
            fx("d", "Front", None),
        ]);
        assert_eq!(groups(&l), ["Back", "Front"]);
    }

    #[test]
    fn extent_grows_around_placed_fixtures_and_maps_cells_both_ways() {
        let e0 = extent(&list(vec![fx("a", "", None)]));
        assert_eq!(
            (e0.min_col, e0.cols, e0.min_row, e0.rows),
            (-10, 20, -2, 12)
        );
        let l = list(vec![
            fx("a", "", Some((-25_400, 3_200))),
            fx("b", "", Some((30_000, 40_500))),
        ]);
        let e = extent(&l);
        // -25.4 m falls in cell -26, 30 m in cell 30, 40.5 m in cell 40: each keeps a cell of margin.
        assert!(e.min_col <= -27 && e.min_col + e.cols > 31, "{e:?}");
        assert!(e.min_row + e.rows > 41, "{e:?}");
        let (c, r) = e.cell_of(-25_400, 3_200);
        assert_eq!(e.centre_mm(c, r), (-25_500, 3_500));
        // A position on a negative cell edge rounds down, not toward zero.
        assert_eq!(e.cell_of(-1, 0).0, -1 - e.min_col);
    }

    #[test]
    fn place_and_unplace_check_the_limits() {
        let mut l = list(vec![fx("a", "", None)]);
        place(&mut l, "a", Some((1500, -2000))).unwrap();
        assert_eq!(placed(&l.fixtures[0]), Some((1500, -2000)));
        assert!(place(&mut l, "a", Some((2_000_000, 0))).is_err());
        assert!(place(&mut l, "zzz", None).is_err());
        place(&mut l, "a", None).unwrap();
        assert_eq!(placed(&l.fixtures[0]), None);
    }

    #[test]
    fn shifting_a_group_moves_only_its_placed_fixtures_and_is_all_or_nothing() {
        let mut l = list(vec![
            fx("a", "Front", Some((0, 0))),
            fx("b", "Front", Some((999_000, 0))),
            fx("c", "Back", Some((5, 5))),
            fx("d", "Front", None),
        ]);
        let before = l.clone();
        assert!(shift_group(&mut l, "Front", 5_000, 0).is_err());
        assert_eq!(l, before, "nothing moved");
        assert_eq!(shift_group(&mut l, "Front", -1_000, 2_000), Ok(2));
        assert_eq!(placed(&l.fixtures[0]), Some((-1_000, 2_000)));
        assert_eq!(placed(&l.fixtures[2]), Some((5, 5)));
        assert_eq!(placed(&l.fixtures[3]), None);
        assert!(shift_group(&mut l, "", 1, 1).is_err());
    }
}
