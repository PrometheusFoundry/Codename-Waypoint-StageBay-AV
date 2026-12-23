//! MVR scene import into the lighting patch (ADR-0013). Pure and wasm-friendly.
//!
//! The backend reads the `.mvr` file into rows (`MvrPreviewDto`); nothing is written. The screen
//! then plans each row against the live patch (`plan`), the operator accepts or skips rows, and
//! `apply` returns the new patch, all or nothing. A patched fixture is named `mvr-<uuid>` so a
//! second import of the same file finds it again (`same` or `moved`) instead of duplicating it.
//! Only fixtures that name a GDTF mode found in the archive are ready: the width and the channel
//! names come from that mode, and a fixture without them is never given a guessed footprint.

use crate::{CueListDto, FixtureDto};
use serde::{Deserialize, Serialize};

/// One fixture of the scene, as read.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MvrRowDto {
    pub uuid: String,
    pub name: String,
    pub layer: String,
    pub gdtf_spec: String,
    pub gdtf_mode: String,
    /// First valid address of the fixture (1-based universe and slot), as the file gave it.
    pub universe: Option<u32>,
    pub slot: Option<u16>,
    /// Slot names of the fixture's mode, read from the GDTF file inside the archive. Empty when
    /// the archive has no such file or mode.
    pub slot_names: Vec<String>,
    /// Things worth a look: extra addresses, missing GDTF, unreadable address.
    pub notes: Vec<String>,
}

/// An MVR file read and waiting for review. The original is kept in the project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MvrPreviewDto {
    pub source_name: String,
    pub source_sha256: String,
    pub provider: String,
    pub rows: Vec<MvrRowDto>,
    /// Items that are not fixtures (trusses, screens, ...): counted, not imported.
    pub other_items: usize,
    pub warnings: Vec<String>,
}

/// What importing one row would do to the current patch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Not in the patch: would be added.
    New,
    /// Already in the patch with the same place and channels: nothing to do.
    Same,
    /// Already in the patch elsewhere: its address, universe and channels would follow the file.
    Moved,
    /// Cannot be imported as it stands.
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RowPlan {
    pub verdict: Verdict,
    /// Set for `Refused`.
    pub reason: Option<Why>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApplyError {
    pub reason: Why,
    pub who: String,
}

/// Why a row cannot be imported. The screen turns it into text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    NoAddress,
    NoChannels,
    NoFit,
    Clash,
}

pub fn fixture_id(uuid: &str) -> String {
    format!("mvr-{}", uuid.to_lowercase())
}

fn width(f: &FixtureDto) -> i64 {
    f.attrs.len().max(1) as i64
}

fn overlaps(a: &FixtureDto, b: &FixtureDto) -> bool {
    a.protocol == b.protocol
        && a.universe == b.universe
        && a.host == b.host
        && a.address < b.address + width(b)
        && b.address < a.address + width(a)
}

/// The patch fixture a row stands for, with `name` as given.
fn fixture_of(r: &MvrRowDto, name: String) -> Result<FixtureDto, Why> {
    let (Some(u), Some(s)) = (r.universe, r.slot) else {
        return Err(Why::NoAddress);
    };
    if r.slot_names.is_empty() {
        return Err(Why::NoChannels);
    }
    if i64::from(s) + r.slot_names.len() as i64 - 1 > 512 {
        return Err(Why::NoFit);
    }
    Ok(FixtureDto {
        id: fixture_id(&r.uuid),
        name,
        protocol: "sacn".into(),
        universe: i64::from(u),
        host: String::new(),
        address: i64::from(s),
        attrs: r.slot_names.clone(),
        // A new fixture joins the group of its MVR layer; an existing one keeps its own.
        group: r.layer.clone(),
        plot_x_mm: None,
        plot_y_mm: None,
    })
}

/// An existing fixture keeps what the operator set that the file does not carry.
fn keep_operator_fields(f: &mut FixtureDto, e: &FixtureDto) {
    f.group = e.group.clone();
    f.plot_x_mm = e.plot_x_mm;
    f.plot_y_mm = e.plot_y_mm;
}

/// Name a new fixture: forbidden characters become `-`, then `2`, `3`, ... until unused.
fn fresh_name(raw: &str, taken: impl Fn(&str) -> bool) -> String {
    let base: String = raw
        .chars()
        .map(|c| {
            if matches!(c, '"' | '=' | ',' | '.') {
                '-'
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_string();
    let base = if base.is_empty() {
        "Fixture".to_string()
    } else {
        base
    };
    let mut name = base.clone();
    let mut k = 2;
    while taken(&name) {
        name = format!("{base} {k}");
        k += 1;
    }
    name
}

fn name_taken(list: &[FixtureDto], n: &str) -> bool {
    list.iter()
        .any(|f| f.name.trim().eq_ignore_ascii_case(n.trim()))
}

/// Plan every row against the current patch, with no row accepted yet.
pub fn plan(list: &CueListDto, rows: &[MvrRowDto]) -> Vec<RowPlan> {
    plan_with(list, rows, &[])
}

/// Plan every row in file order. A row marked in `accepted` (same order as `rows`; missing means
/// not accepted) counts as already placed for the rows after it, so a later row that would
/// overlap it is refused here instead of failing at Apply.
pub fn plan_with(list: &CueListDto, rows: &[MvrRowDto], accepted: &[bool]) -> Vec<RowPlan> {
    let mut placed: Vec<FixtureDto> = Vec::new();
    rows.iter()
        .enumerate()
        .map(|(i, r)| {
            let id = fixture_id(&r.uuid);
            let existing = list.fixtures.iter().find(|f| f.id == id);
            let name = existing.map_or_else(
                || {
                    fresh_name(&r.name, |n| {
                        name_taken(&list.fixtures, n) || name_taken(&placed, n)
                    })
                },
                |e| e.name.clone(),
            );
            let f = match fixture_of(r, name) {
                Ok(mut f) => {
                    if let Some(e) = existing {
                        keep_operator_fields(&mut f, e);
                    }
                    f
                }
                Err(reason) => {
                    return RowPlan {
                        verdict: Verdict::Refused,
                        reason: Some(reason),
                    };
                }
            };
            let clash = list
                .fixtures
                .iter()
                .filter(|o| !placed.iter().any(|p| p.id == o.id))
                .chain(placed.iter())
                .any(|o| o.id != f.id && overlaps(o, &f));
            if clash {
                return RowPlan {
                    verdict: Verdict::Refused,
                    reason: Some(Why::Clash),
                };
            }
            let verdict = match existing {
                None => Verdict::New,
                Some(e) if e == &f => Verdict::Same,
                Some(_) => Verdict::Moved,
            };
            if accepted.get(i) == Some(&true) && matches!(verdict, Verdict::New | Verdict::Moved) {
                placed.push(f);
            }
            RowPlan {
                verdict,
                reason: None,
            }
        })
        .collect()
}

/// The patch after importing the rows marked in `accepted` (same length as `rows`), in file
/// order. A row that is refused, or that would overlap a fixture placed by an earlier accepted
/// row, stops everything: nothing is half applied. `Same` rows change nothing.
pub fn apply(
    list: &CueListDto,
    rows: &[MvrRowDto],
    accepted: &[bool],
) -> Result<CueListDto, ApplyError> {
    let mut out = list.clone();
    for (r, _) in rows.iter().zip(accepted).filter(|(_, a)| **a) {
        let id = fixture_id(&r.uuid);
        let pos = out.fixtures.iter().position(|f| f.id == id);
        let name = match pos {
            Some(i) => out.fixtures[i].name.clone(),
            None => fresh_name(&r.name, |n| name_taken(&out.fixtures, n)),
        };
        let mut f = fixture_of(r, name).map_err(|reason| ApplyError {
            reason,
            who: r.name.clone(),
        })?;
        if let Some(i) = pos {
            keep_operator_fields(&mut f, &out.fixtures[i]);
        }
        if out.fixtures.iter().any(|o| o.id != f.id && overlaps(o, &f)) {
            return Err(ApplyError {
                reason: Why::Clash,
                who: r.name.clone(),
            });
        }
        match pos {
            Some(i) => out.fixtures[i] = f,
            None => out.fixtures.push(f),
        }
    }
    Ok(out)
}

/// True when the row can be accepted: it would change the patch and is not refused.
pub fn acceptable(p: &RowPlan) -> bool {
    matches!(p.verdict, Verdict::New | Verdict::Moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(uuid: &str, name: &str, u: u32, s: u16, n: usize) -> MvrRowDto {
        MvrRowDto {
            uuid: uuid.into(),
            name: name.into(),
            universe: Some(u),
            slot: Some(s),
            slot_names: (1..=n).map(|i| format!("A{i}")).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn new_rows_are_added_with_safe_unique_names_and_the_mvr_id() {
        let rows = vec![
            row("AB-1", "Mac.700", 1, 1, 4),
            row("AB-2", "Mac.700", 1, 5, 4),
        ];
        let p = plan(&CueListDto::default(), &rows);
        assert!(p.iter().all(|x| x.verdict == Verdict::New));
        let l = apply(&CueListDto::default(), &rows, &[true, true]).unwrap();
        assert_eq!(l.fixtures[0].id, "mvr-ab-1");
        assert_eq!(l.fixtures[0].name, "Mac-700");
        assert_eq!(l.fixtures[1].name, "Mac-700 2");
        assert_eq!(l.fixtures[1].attrs.len(), 4);
        assert_eq!((l.fixtures[1].universe, l.fixtures[1].address), (1, 5));
    }

    #[test]
    fn a_second_import_finds_the_fixture_again() {
        let rows = vec![row("u1", "Spot", 1, 1, 4)];
        let l = apply(&CueListDto::default(), &rows, &[true]).unwrap();
        assert_eq!(plan(&l, &rows)[0].verdict, Verdict::Same);
        // The file moved the fixture; the operator's name is kept.
        let mut l2 = l.clone();
        l2.fixtures[0].name = "Front 1".into();
        let moved = vec![row("u1", "Spot", 2, 10, 4)];
        assert_eq!(plan(&l2, &moved)[0].verdict, Verdict::Moved);
        let l3 = apply(&l2, &moved, &[true]).unwrap();
        assert_eq!(l3.fixtures.len(), 1);
        assert_eq!(l3.fixtures[0].name, "Front 1");
        assert_eq!((l3.fixtures[0].universe, l3.fixtures[0].address), (2, 10));
    }

    #[test]
    fn clashes_and_unknown_footprints_are_refused_not_guessed() {
        let base = apply(&CueListDto::default(), &[row("u1", "A", 1, 1, 10)], &[true]).unwrap();
        let rows = vec![
            row("u2", "B", 1, 5, 4),
            MvrRowDto {
                universe: Some(1),
                slot: Some(100),
                ..row("u3", "C", 1, 100, 0)
            },
            MvrRowDto {
                universe: None,
                slot: None,
                ..row("u4", "D", 1, 1, 2)
            },
            row("u5", "E", 1, 510, 4),
        ];
        let p = plan(&base, &rows);
        assert_eq!(p[0].reason, Some(Why::Clash));
        assert_eq!(p[1].reason, Some(Why::NoChannels));
        assert_eq!(p[2].reason, Some(Why::NoAddress));
        assert_eq!(p[3].reason, Some(Why::NoFit));
        assert!(p.iter().all(|x| !acceptable(x)));
    }

    #[test]
    fn an_accepted_row_refuses_a_later_row_that_overlaps_it_and_skipping_frees_it() {
        let rows = vec![
            row("u1", "A", 1, 1, 4),
            row("u2", "B", 1, 3, 4),
            row("u3", "C", 1, 20, 2),
        ];
        let l = CueListDto::default();
        // Alone, both overlapping rows look fine.
        assert!(plan(&l, &rows).iter().all(|p| acceptable(p)));
        let p = plan_with(&l, &rows, &[true, false, false]);
        assert_eq!(p[1].reason, Some(Why::Clash));
        assert!(acceptable(&p[0]) && acceptable(&p[2]));
        // Skipping the first leaves the second importable.
        assert!(acceptable(&plan_with(&l, &rows, &[false, true, true])[1]));
    }

    #[test]
    fn two_accepted_rows_that_overlap_each_other_stop_everything() {
        let rows = vec![row("u1", "A", 1, 1, 4), row("u2", "B", 1, 3, 4)];
        let before = CueListDto::default();
        let e = apply(&before, &rows, &[true, true]).unwrap_err();
        assert_eq!((e.reason, e.who.as_str()), (Why::Clash, "B"));
        // Skipping one of them is fine.
        assert_eq!(
            apply(&before, &rows, &[true, false])
                .unwrap()
                .fixtures
                .len(),
            1
        );
    }
}
