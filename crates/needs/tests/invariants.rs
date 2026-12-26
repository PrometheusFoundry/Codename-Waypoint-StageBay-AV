//! Counting invariants of ADR-0015 over thousands of small pseudo-random
//! projects. Fixed seeds, no dependency, SYNTHETIC data only. A failing case
//! is shrunk before it is printed.

use cablepath_needs::*;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

const CASES: u64 = 1200;

// ---------------------------------------------------------------- generator

/// SplitMix64.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn pick<T: Clone>(&mut self, v: &[T]) -> T {
        v[self.below(v.len())].clone()
    }
    fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
    fn shuffle<T>(&mut self, v: &mut [T]) {
        for i in (1..v.len()).rev() {
            v.swap(i, self.below(i + 1));
        }
    }
}

/// Spellings of the three synthetic devices; all of one row are one name.
const DEVICES: [[&str; 3]; 3] = [
    ["Rack 1", "rack 1", "  RACK   1 "],
    ["PJ 1", "pj 1", " Pj  1"],
    ["Wall", "WALL", " wall "],
];
/// Spellings of one type per category (one type after trim and lowercase).
const TYPES: [[&str; 3]; 3] = [
    ["SDI", "sdi", " Sdi "],
    ["HDMI", "hdmi", " Hdmi "],
    ["Cat6", "cat6", " CAT6 "],
];
/// Other type names of the same three categories.
const OTHER_TYPES: [&str; 3] = ["BNC", "Mini HDMI", "Cat5e"];
const PORTS: [(&str, &str); 3] = [("BNC", "SDI"), ("HDMI", "HDMI"), ("RJ45", "Ethernet")];
const DEPTS: [&str; 3] = ["video", "audio", "lighting"];

/// What a generator is allowed to produce.
#[derive(Clone, Copy, Default)]
struct Opts {
    /// Sheet routes and link numbers that name traces, lines or each other.
    explicit: bool,
    /// Records with no category at all.
    unknown: bool,
    /// Only one known category (SDI).
    one_category: bool,
    /// Several type names in one category.
    other_types: bool,
    /// Departments on traces and sheet lines.
    departments: bool,
    /// Sheet length cells (different from line to line).
    lengths: bool,
    /// Traces of different measured lengths, and unmeasured ones.
    trace_lengths: bool,
}

const ALL: Opts = Opts {
    explicit: true,
    unknown: true,
    one_category: false,
    other_types: true,
    departments: true,
    lengths: true,
    trace_lengths: true,
};

fn device(r: &mut Rng) -> Option<usize> {
    (!r.chance(7)).then(|| r.below(3))
}

fn name(r: &mut Rng, d: Option<usize>) -> String {
    d.map_or_else(|| "  ".to_string(), |d| r.pick(&DEVICES[d]).to_string())
}

/// A category index, or `None` for a record that says nothing.
fn category(r: &mut Rng, o: Opts) -> Option<usize> {
    if o.unknown && r.chance(25) {
        None
    } else if o.one_category {
        Some(0)
    } else {
        Some(r.below(3))
    }
}

fn type_name(r: &mut Rng, o: Opts) -> String {
    match category(r, o) {
        None => String::new(),
        Some(c) if o.other_types && r.chance(30) => OTHER_TYPES[c].to_string(),
        Some(c) => r.pick(&TYPES[c]).to_string(),
    }
}

fn inputs(r: &mut Rng, o: Opts) -> Inputs {
    let mut i = Inputs::default();
    for n in 0..r.below(5) {
        let (a, b) = (device(r), device(r));
        let ty = type_name(r, o);
        let opt = |s: String| (!s.trim().is_empty()).then_some(s);
        i.traces.push(Trace {
            route_id: format!("C-{:03}", n + 1),
            from: opt(name(r, a)),
            to: opt(name(r, b)),
            cable_type: opt(ty),
            connector: None,
            department: (o.departments && r.chance(40)).then(|| r.pick(&DEPTS).to_string()),
            measured_um: if o.trace_lengths {
                (!r.chance(20)).then(|| 1 + r.below(9) as i64 * 10)
            } else {
                Some(10)
            },
        });
    }
    for n in 0..r.below(4) {
        let (a, b) = (device(r), device(r));
        let quantity = r.pick(&["", "", "1", " 2 ", "3", "0", "two", "-1", "1001"]);
        let mut routes = Vec::new();
        if o.explicit && r.chance(40) {
            for _ in 0..1 + r.below(2) {
                // "C-099" does not exist.
                let id = r.pick(&["C-001", "C-002", "C-003", "C-099"]).to_string();
                if !routes.contains(&id) {
                    routes.push(id);
                }
            }
        }
        i.sheet.push(SheetLine {
            cable_id: format!("S{}", n + 1),
            from: name(r, a),
            to: name(r, b),
            cable_type: type_name(r, o),
            connector: None,
            quantity: quantity.to_string(),
            length: if o.lengths && r.chance(50) {
                format!("{}", 1 + r.below(9))
            } else {
                String::new()
            },
            department: (o.departments && r.chance(40)).then(|| r.pick(&DEPTS).to_string()),
            routes,
        });
    }
    for n in 0..r.below(5) {
        let (a, b) = (device(r), device(r));
        let ends = |r: &mut Rng, d: Option<usize>| match d {
            Some(x) => vec![format!("id{x}"), name(r, d)],
            None => vec![String::new(), "  ".to_string()],
        };
        let (connector, signal) = category(r, o).map_or(("", ""), |c| PORTS[c]);
        let number = if o.explicit && r.chance(45) {
            r.pick(&["C-001", "c-002", "S1", "s2", "N1", "N1", "N2", "nothing"])
                .to_string()
        } else {
            String::new()
        };
        // The rack and the departments are facts of the devices.
        let rack = (a.is_some() && a == b && a == Some(0)).then(|| "R1".to_string());
        let dep = |d: Option<usize>| d.filter(|d| *d < 2).map(|d| DEPTS[d].to_string());
        i.links.push(DesignLink {
            origin: if o.explicit && r.chance(20) {
                Origin::SignalFlow
            } else {
                Origin::Patch
            },
            label: format!("P{}", n + 1),
            number,
            from: ends(r, a),
            to: ends(r, b),
            connector: connector.to_string(),
            signal: signal.to_string(),
            from_department: dep(a),
            to_department: dep(b),
            signal_department: (signal == "SDI").then(|| "video".to_string()),
            rack,
        });
    }
    for n in 0..if r.chance(15) { r.below(3) } else { 0 } {
        i.led.push(LedCable {
            key: format!("w:{n}"),
            from: "XD 1".into(),
            to: "1.1".into(),
            cable_type: "Cat".into(),
            category: Category::Network,
            department: "video".into(),
        });
    }
    i
}

// ------------------------------------------------------------------ shrinking

type Check = dyn Fn(&Inputs) -> Result<(), String>;

fn run(check: &Check, i: &Inputs) -> Result<(), String> {
    catch_unwind(AssertUnwindSafe(|| check(i))).unwrap_or_else(|_| Err("panic".into()))
}

/// Every one-step simplification of `i`.
fn smaller(i: &Inputs) -> Vec<Inputs> {
    let mut out = Vec::new();
    macro_rules! drop_each {
        ($f:ident) => {
            for at in 0..i.$f.len() {
                let mut c = i.clone();
                c.$f.remove(at);
                out.push(c);
            }
        };
    }
    drop_each!(traces);
    drop_each!(sheet);
    drop_each!(links);
    drop_each!(led);
    let clean = |s: &str| {
        DEVICES
            .iter()
            .find(|d| d.contains(&s))
            .map_or_else(|| s.to_string(), |d| d[0].to_string())
    };
    let mut edit = |f: &dyn Fn(&mut Inputs)| {
        let mut c = i.clone();
        f(&mut c);
        if c != *i {
            out.push(c);
        }
    };
    for at in 0..i.traces.len() {
        edit(&|c| c.traces[at].department = None);
        edit(&|c| c.traces[at].from = c.traces[at].from.as_deref().map(clean));
        edit(&|c| c.traces[at].to = c.traces[at].to.as_deref().map(clean));
    }
    for at in 0..i.sheet.len() {
        edit(&|c| c.sheet[at].department = None);
        edit(&|c| c.sheet[at].length.clear());
        edit(&|c| c.sheet[at].quantity.clear());
        edit(&|c| c.sheet[at].routes.clear());
        edit(&|c| c.sheet[at].from = clean(&c.sheet[at].from));
        edit(&|c| c.sheet[at].to = clean(&c.sheet[at].to));
    }
    for at in 0..i.links.len() {
        edit(&|c| c.links[at].number.clear());
        edit(&|c| c.links[at].from_department = None);
        edit(&|c| c.links[at].to_department = None);
        edit(&|c| c.links[at].signal_department = None);
        edit(&|c| c.links[at].rack = None);
        edit(&|c| c.links[at].from = c.links[at].from.iter().map(|s| clean(s)).collect());
        edit(&|c| c.links[at].to = c.links[at].to.iter().map(|s| clean(s)).collect());
    }
    out
}

fn forall(o: Opts, check: &Check) {
    for seed in 0..CASES {
        let mut i = inputs(&mut Rng(seed), o);
        if run(check, &i).is_ok() {
            continue;
        }
        while let Some(s) = smaller(&i).into_iter().find(|s| run(check, s).is_err()) {
            i = s;
        }
        let why = run(check, &i).unwrap_err();
        panic!(
            "seed {seed}\n{why}\nminimal input: {i:#?}\nplan: {:#?}",
            plan(&i)
        );
    }
}

fn same<T: PartialEq + std::fmt::Debug>(what: &str, got: T, want: T) -> Result<(), String> {
    (got == want)
        .then_some(())
        .ok_or_else(|| format!("{what}\n  actual:   {got:?}\n  expected: {want:?}"))
}

// -------------------------------------------------------------------- oracle

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

type Ends = (String, String);

/// The two device names of a record, sorted; `None` when one is blank.
fn ends(a: &str, b: &str) -> Option<Ends> {
    let (a, b) = (norm(a), norm(b));
    (!a.is_empty() && !b.is_empty()).then(|| if a <= b { (a, b) } else { (b, a) })
}

fn cable_ends(c: &Cable) -> Option<Ends> {
    ends(
        c.from.as_deref().unwrap_or(""),
        c.to.as_deref().unwrap_or(""),
    )
}

fn link_ends(l: &DesignLink) -> Option<Ends> {
    ends(l.from.last().unwrap(), l.to.last().unwrap())
}

fn of_type(name: &str) -> Category {
    Category::from_name(name).unwrap_or(Category::Unknown)
}

fn asked(line: &SheetLine) -> Option<usize> {
    let q = line.quantity.trim();
    if q.is_empty() {
        return Some(1);
    }
    q.parse().ok().filter(|n| *n <= MAX_SHEET_QUANTITY)
}

/// Records of each source: [diagram, sheet (by quantity), traced].
fn records<K: Ord>(i: &Inputs, key: impl Fn(Ends, Category) -> K) -> BTreeMap<K, [u32; 3]> {
    let mut out: BTreeMap<K, [u32; 3]> = BTreeMap::new();
    for l in &i.links {
        if let Some(e) = link_ends(l) {
            let c = Category::from_port(&l.connector, &l.signal);
            out.entry(key(e, c)).or_default()[0] += 1;
        }
    }
    for s in &i.sheet {
        let n = asked(s).unwrap_or(1) as u32;
        if let Some(e) = ends(&s.from, &s.to)
            && n > 0
        {
            out.entry(key(e, of_type(&s.cable_type))).or_default()[1] += n;
        }
    }
    for t in &i.traces {
        let (a, b) = (
            t.from.as_deref().unwrap_or(""),
            t.to.as_deref().unwrap_or(""),
        );
        if let Some(e) = ends(a, b) {
            let c = of_type(t.cable_type.as_deref().unwrap_or(""));
            out.entry(key(e, c)).or_default()[2] += 1;
        }
    }
    out
}

fn disagree(n: [u32; 3]) -> bool {
    n.iter().filter(|x| **x > 0).collect::<BTreeSet<_>>().len() > 1
}

// ------------------------------------------------------------ record keeping

#[test]
fn every_record_is_carried_exactly_once() {
    forall(ALL, &|i| {
        let p = plan(i);
        let sorted = |mut v: Vec<String>| {
            v.sort();
            v
        };
        same(
            "traces",
            sorted(p.cables.iter().filter_map(|c| c.trace.clone()).collect()),
            sorted(i.traces.iter().map(|t| t.route_id.clone()).collect()),
        )?;
        same(
            "diagram labels",
            sorted(p.cables.iter().flat_map(|c| c.links.clone()).collect()),
            sorted(i.links.iter().map(|l| l.label.clone()).collect()),
        )?;
        same(
            "LED cables",
            sorted(p.cables.iter().filter_map(|c| c.led.clone()).collect()),
            sorted(i.led.iter().map(|l| l.key.clone()).collect()),
        )?;
        let mut claimed = BTreeSet::new();
        for s in &i.sheet {
            let own = s
                .routes
                .iter()
                .filter(|r| i.traces.iter().any(|t| t.route_id == **r))
                .filter(|r| claimed.insert((*r).clone()))
                .count();
            same(
                &format!("cables of sheet line {}", s.cable_id),
                p.cables
                    .iter()
                    .filter(|c| c.sheet.as_ref() == Some(&s.cable_id))
                    .count(),
                asked(s).unwrap_or(1).max(own),
            )?;
            same(
                &format!("unreadable findings of {}", s.cable_id),
                p.findings
                    .iter()
                    .filter(|f| matches!(f, Finding::QuantityUnreadable { cable_id, .. } if *cable_id == s.cable_id))
                    .count(),
                usize::from(asked(s).is_none()),
            )?;
        }
        for c in &p.cables {
            if c.trace.is_none() && c.sheet.is_none() && c.links.is_empty() && c.led.is_none() {
                return Err(format!("cable without a record: {c:?}"));
            }
        }
        Ok(())
    });
}

fn unique_ids(i: &Inputs) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for c in plan(i).cables {
        if !seen.insert(c.id.clone()) {
            return Err(format!("two cables have the id {:?}", c.id));
        }
    }
    Ok(())
}

#[test]
fn cable_ids_are_unique() {
    forall(ALL, &unique_ids);
}

/// A cable number typed on one patch may be the label of another, unnumbered
/// one ("P1").
#[test]
fn cable_ids_are_unique_when_a_number_looks_like_a_label() {
    let link = |label: &str, number: &str, to: &str| DesignLink {
        label: label.into(),
        number: number.into(),
        from: vec!["SW".into()],
        to: vec![to.into()],
        ..Default::default()
    };
    let i = Inputs {
        links: vec![link("P1", "", "A"), link("P2", "P1", "B")],
        ..Default::default()
    };
    if let Err(e) = unique_ids(&i) {
        panic!("{e}\n{:#?}", plan(&i).cables);
    }
}

/// A sheet line with a route's id that is not linked to it (the operator
/// removed the link added at import).
#[test]
fn cable_ids_are_unique_when_an_unlinked_line_has_a_route_id() {
    let i = Inputs {
        traces: vec![Trace {
            route_id: "C-001".into(),
            ..Default::default()
        }],
        sheet: vec![SheetLine {
            cable_id: "C-001".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    if let Err(e) = unique_ids(&i) {
        panic!("{e}\n{:#?}", plan(&i).cables);
    }
}

// ----------------------------------------------------------------- the count

/// Known categories, no explicit link: per ends and category, the count is the
/// highest source, and COUNT_MISMATCH shows exactly the disagreements.
#[test]
fn count_is_the_highest_source_and_mismatches_are_exact() {
    let o = Opts {
        unknown: false,
        explicit: false,
        ..ALL
    };
    forall(o, &|i| {
        let p = plan(i);
        let want = records(i, |e, c| (e, c));
        let mut got: BTreeMap<(Ends, Category), u32> = BTreeMap::new();
        for c in p.cables.iter().filter(|c| c.led.is_none()) {
            if let Some(e) = cable_ends(c) {
                *got.entry((e, c.category.clone())).or_default() += 1;
            }
        }
        same(
            "cables per ends and category",
            got,
            want.iter()
                .map(|(k, n)| (k.clone(), *n.iter().max().unwrap()))
                .collect(),
        )?;
        // Records with a blank end never match: one cable each.
        let blank = p
            .cables
            .iter()
            .filter(|c| c.led.is_none() && cable_ends(c).is_none())
            .count();
        let all: usize = i.traces.len()
            + i.links.len()
            + i.sheet.iter().map(|s| asked(s).unwrap_or(1)).sum::<usize>();
        let paired: u32 = want.values().map(|n| n.iter().sum::<u32>()).sum();
        same("cables with a blank end", blank, all - paired as usize)?;
        let mut found: Vec<_> = p
            .findings
            .iter()
            .filter_map(|f| match f {
                Finding::CountMismatch {
                    from,
                    to,
                    category,
                    diagram,
                    sheet,
                    traced,
                    counted,
                } => Some((
                    (ends(from, to).unwrap(), category.clone()),
                    [*diagram, *sheet, *traced],
                    *counted,
                )),
                _ => None,
            })
            .collect();
        found.sort();
        let expected: Vec<_> = want
            .into_iter()
            .filter(|(_, n)| disagree(*n))
            .map(|(k, n)| (k, n, *n.iter().max().unwrap()))
            .collect();
        same("COUNT_MISMATCH", found, expected)
    });
}

/// "An unknown category is compatible with any" and "the count between two
/// ends is the highest of the sources": between two ends there are
/// max(sum over categories of their highest source, records of each source)
/// cables.
fn total_between_ends(i: &Inputs) -> Result<(), String> {
    let p = plan(i);
    let by_cat = records(i, |e, c| (e, c));
    let by_ends = records(i, |e, _| e);
    for (e, n) in by_ends {
        let known: u32 = by_cat
            .iter()
            .filter(|((k, c), _)| *k == e && *c != Category::Unknown)
            .map(|(_, n)| *n.iter().max().unwrap())
            .sum();
        let want = known.max(*n.iter().max().unwrap());
        let got = p
            .cables
            .iter()
            .filter(|c| c.led.is_none() && cable_ends(c).as_ref() == Some(&e))
            .count() as u32;
        same(&format!("cables between {e:?}"), got, want)?;
    }
    Ok(())
}

#[test]
fn unknown_categories_never_add_a_cable() {
    let o = Opts {
        explicit: false,
        ..ALL
    };
    forall(o, &total_between_ends);
}

/// One known category plus untyped records, which are compatible with it: a
/// COUNT_MISMATCH is raised exactly when the sources between the two ends
/// disagree.
#[test]
fn mismatch_is_raised_when_untyped_records_make_sources_disagree() {
    let o = Opts {
        explicit: false,
        one_category: true,
        departments: false,
        ..ALL
    };
    forall(o, &|i| {
        let found: BTreeSet<Ends> = plan(i)
            .findings
            .iter()
            .filter_map(|f| match f {
                Finding::CountMismatch { from, to, .. } => ends(from, to),
                _ => None,
            })
            .collect();
        let want: BTreeSet<Ends> = records(i, |e, _| e)
            .into_iter()
            .filter(|(_, n)| disagree(*n))
            .map(|(e, _)| e)
            .collect();
        same("ends with COUNT_MISMATCH", found, want)
    });
}

// ------------------------------------------------------------------ the path

fn measured<'a>(i: &'a Inputs, id: &str) -> Option<&'a Trace> {
    i.traces
        .iter()
        .find(|t| t.route_id == id && t.measured_um.is_some_and(|um| um > 0))
}

#[test]
fn a_path_is_a_measured_trace_linked_or_between_the_same_ends() {
    forall(ALL, &|i| {
        let p = plan(i);
        // Every pair of ends any record of a cable names.
        let all_ends = |c: &Cable| -> BTreeSet<Ends> {
            let mut out = BTreeSet::new();
            if let Some(t) = i
                .traces
                .iter()
                .find(|t| Some(&t.route_id) == c.trace.as_ref())
            {
                out.extend(ends(
                    t.from.as_deref().unwrap_or(""),
                    t.to.as_deref().unwrap_or(""),
                ));
            }
            if let Some(s) = i
                .sheet
                .iter()
                .find(|s| Some(&s.cable_id) == c.sheet.as_ref())
            {
                out.extend(ends(&s.from, &s.to));
            }
            out.extend(
                i.links
                    .iter()
                    .filter(|l| c.links.contains(&l.label))
                    .filter_map(link_ends),
            );
            out
        };
        for c in &p.cables {
            let Some(path) = &c.path_of else { continue };
            if c.trace.as_deref().and_then(|t| measured(i, t)).is_some() {
                return Err(format!("{} has its own measured trace", c.id));
            }
            if measured(i, path).is_none() {
                return Err(format!("{}: {path} is not a measured trace", c.id));
            }
            let linked = i
                .sheet
                .iter()
                .any(|s| Some(&s.cable_id) == c.sheet.as_ref() && s.routes.contains(path));
            let holder = p
                .cables
                .iter()
                .find(|o| o.trace.as_ref() == Some(path))
                .ok_or_else(|| format!("no cable holds {path}"))?;
            if !linked && all_ends(c).is_disjoint(&all_ends(holder)) {
                return Err(format!("{}: {path} is between other ends", c.id));
            }
        }
        Ok(())
    });
}

/// Without explicit links: a path exists exactly when a measured trace is
/// between the same ends; same category first, then the longest.
#[test]
fn the_path_is_the_same_category_then_the_longest() {
    let o = Opts {
        explicit: false,
        ..ALL
    };
    forall(o, &|i| {
        let p = plan(i);
        let category_of_trace = |id: &str| {
            let c = p.cables.iter().find(|c| c.trace.as_deref() == Some(id));
            c.map(|c| c.category.clone())
        };
        for c in &p.cables {
            if c.led.is_some() || c.trace.as_deref().and_then(|t| measured(i, t)).is_some() {
                continue;
            }
            let best = i
                .traces
                .iter()
                .filter(|t| measured(i, &t.route_id).is_some())
                .filter(|t| {
                    let e = ends(
                        t.from.as_deref().unwrap_or(""),
                        t.to.as_deref().unwrap_or(""),
                    );
                    e.is_some() && e == cable_ends(c)
                })
                .map(|t| {
                    (
                        category_of_trace(&t.route_id) == Some(c.category.clone()),
                        t.measured_um,
                    )
                })
                .max();
            let got = c.path_of.as_deref().map(|id| {
                (
                    category_of_trace(id) == Some(c.category.clone()),
                    measured(i, id).and_then(|t| t.measured_um),
                )
            });
            same(&format!("path of {}", c.id), got, best)?;
        }
        Ok(())
    });
}

/// "another trace linked to the same sheet line [...]: same category first,
/// then the longest". Two routes linked to one line of three cables.
#[test]
fn the_path_among_linked_routes_is_the_longest() {
    let trace = |id: &str, um| Trace {
        route_id: id.into(),
        measured_um: Some(um),
        ..Default::default()
    };
    let i = Inputs {
        traces: vec![trace("C-001", 10), trace("C-002", 90)],
        sheet: vec![SheetLine {
            cable_id: "S1".into(),
            quantity: "3".into(),
            routes: vec!["C-001".into(), "C-002".into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    assert_eq!(plan(&i).cables[2].path_of.as_deref(), Some("C-002"));
}

// ------------------------------------------------------------------ ordering

/// What the app does with a cable (`size` in app-core), lengths as numbers.
fn sized(i: &Inputs, c: &Cable) -> SizedCable {
    let own = c.trace.as_deref().and_then(|t| measured(i, t));
    let path = c.path_of.as_deref().and_then(|t| measured(i, t));
    let sheet = c.sheet_length.as_ref().and_then(|s| s.parse::<i64>().ok());
    let (kind, length_um) = if let Some(t) = own {
        (LengthKind::Measured, t.measured_um)
    } else if let Some(t) = path {
        (LengthKind::SamePath, t.measured_um)
    } else if sheet.is_some() {
        (LengthKind::Sheet, sheet)
    } else if c.rack.is_some() {
        (LengthKind::InRack, None)
    } else {
        (LengthKind::Missing, None)
    };
    SizedCable {
        department: c.department.clone(),
        category: c.category.clone(),
        cable_type: c.cable_type.clone(),
        kind,
        length_um,
        catalog: None,
        pieces: Vec::new(),
    }
}

/// Totals per department, category and type (type without case).
fn totals_of(i: &Inputs) -> BTreeMap<String, Totals> {
    let cables: Vec<SizedCable> = plan(i).cables.iter().map(|c| sized(i, c)).collect();
    let order: Vec<String> = DEPTS.map(String::from).to_vec();
    let mut out = BTreeMap::new();
    for d in roll_up(&cables, &order).departments {
        for c in d.categories {
            for t in c.types {
                let ty = t.cable_type.map(|t| t.trim().to_lowercase());
                out.insert(format!("{:?}/{:?}/{ty:?}", d.key, c.category), t.totals);
            }
        }
    }
    out
}

/// Findings without device names or record ids.
fn findings_of(i: &Inputs) -> Vec<String> {
    let mut out: Vec<String> = plan(i)
        .findings
        .into_iter()
        .map(|f| match f {
            Finding::CountMismatch {
                category,
                diagram,
                sheet,
                traced,
                counted,
                ..
            } => format!("count {category:?} {diagram} {sheet} {traced} {counted}"),
            Finding::TypeConflict { used, diagram, .. } => format!("type {used:?} {diagram:?}"),
            Finding::TypesDiffer {
                diagram,
                sheet,
                traced,
                counted,
                ..
            } => format!("types {diagram} {sheet} {traced} {counted}"),
            f => format!("{f:?}"),
        })
        .collect();
    out.sort();
    out
}

fn shuffle_changes_nothing(i: &Inputs) -> Result<(), String> {
    let (totals, findings) = (totals_of(i), findings_of(i));
    let mut r = Rng(7);
    for _ in 0..4 {
        let mut s = i.clone();
        r.shuffle(&mut s.traces);
        r.shuffle(&mut s.sheet);
        r.shuffle(&mut s.links);
        r.shuffle(&mut s.led);
        if totals_of(&s) != totals || findings_of(&s) != findings {
            same(
                &format!("totals after {s:?}"),
                totals_of(&s),
                totals.clone(),
            )?;
            same(
                &format!("findings after {s:?}"),
                findings_of(&s),
                findings.clone(),
            )?;
        }
    }
    Ok(())
}

/// The case with nothing ambiguous: one type per category, no untyped record,
/// no explicit link, departments from the devices only, no sheet length, all
/// traces measured at one length.
const PLAIN: Opts = Opts {
    explicit: false,
    unknown: false,
    one_category: false,
    other_types: false,
    departments: false,
    lengths: false,
    trace_lengths: false,
};

#[test]
fn shuffling_plain_records_changes_nothing() {
    forall(PLAIN, &shuffle_changes_nothing);
}

#[test]
fn shuffling_with_untyped_records_changes_nothing() {
    let o = Opts {
        unknown: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

#[test]
fn shuffling_with_two_types_in_a_category_changes_nothing() {
    let o = Opts {
        other_types: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

#[test]
fn shuffling_with_record_departments_changes_nothing() {
    let o = Opts {
        departments: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

#[test]
fn shuffling_with_sheet_lengths_changes_nothing() {
    let o = Opts {
        lengths: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

#[test]
fn shuffling_with_different_trace_lengths_changes_nothing() {
    let o = Opts {
        trace_lengths: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

/// Two traces between the same ends, one measured, and one patch between two
/// audio devices: the department that gets the measured length must not depend
/// on which trace was saved first.
#[test]
fn shuffling_traces_keeps_the_measured_length_in_its_department() {
    let trace = |id: &str, measured_um| Trace {
        route_id: id.into(),
        from: Some("SW".into()),
        to: Some("PJ".into()),
        cable_type: Some("SDI".into()),
        measured_um,
        ..Default::default()
    };
    let i = Inputs {
        traces: vec![trace("C-001", Some(10)), trace("C-002", None)],
        links: vec![DesignLink {
            label: "P1".into(),
            from: vec!["SW".into()],
            to: vec!["PJ".into()],
            connector: "BNC".into(),
            signal: "SDI".into(),
            from_department: Some("audio".into()),
            to_department: Some("audio".into()),
            ..Default::default()
        }],
        ..Default::default()
    };
    if let Err(e) = shuffle_changes_nothing(&i) {
        panic!("{e}");
    }
}

/// One category only, so that a multicore never mixes two.
#[test]
fn shuffling_with_explicit_links_changes_nothing() {
    let o = Opts {
        explicit: true,
        one_category: true,
        ..PLAIN
    };
    forall(o, &shuffle_changes_nothing);
}

/// Two patches of one multicore number with different connectors: the cable's
/// category must not depend on which comes first.
#[test]
fn shuffling_a_mixed_multicore_changes_nothing() {
    let link = |label: &str, (connector, signal): (&str, &str)| DesignLink {
        label: label.into(),
        number: "N1".into(),
        from: vec!["SW".into()],
        to: vec!["PJ".into()],
        connector: connector.into(),
        signal: signal.into(),
        ..Default::default()
    };
    let i = Inputs {
        links: vec![link("P1", PORTS[1]), link("P2", PORTS[2])],
        ..Default::default()
    };
    if let Err(e) = shuffle_changes_nothing(&i) {
        panic!("{e}");
    }
}

#[test]
fn swapping_from_and_to_changes_no_total() {
    forall(ALL, &|i| {
        let mut r = Rng(11);
        let (totals, findings) = (totals_of(i), findings_of(i));
        for _ in 0..2 {
            let mut s = i.clone();
            for t in &mut s.traces {
                if r.chance(50) {
                    std::mem::swap(&mut t.from, &mut t.to);
                }
            }
            for l in &mut s.sheet {
                if r.chance(50) {
                    std::mem::swap(&mut l.from, &mut l.to);
                }
            }
            for l in &mut s.links {
                if r.chance(50) {
                    std::mem::swap(&mut l.from, &mut l.to);
                    std::mem::swap(&mut l.from_department, &mut l.to_department);
                }
            }
            same("totals after swapping ends", totals_of(&s), totals.clone())?;
            same(
                "findings after swapping ends",
                findings_of(&s),
                findings.clone(),
            )?;
        }
        Ok(())
    });
}

// ------------------------------------------------------------------- roll up

/// Counts, then the two length sums.
fn counts(t: &Totals) -> [i64; 10] {
    [
        t.cables.into(),
        t.measured.into(),
        t.same_path.into(),
        t.sheet.into(),
        t.estimated.into(),
        t.in_rack.into(),
        t.no_length.into(),
        t.without_stock.into(),
        t.measured_um.unwrap(),
        t.provisional_um.unwrap(),
    ]
}

fn sum<'a>(t: impl Iterator<Item = &'a Totals>) -> [i64; 10] {
    t.map(counts)
        .fold([0; 10], |a, b| std::array::from_fn(|k| a[k] + b[k]))
}

#[test]
fn every_level_of_the_roll_up_adds_up() {
    use LengthKind::*;
    for seed in 0..CASES {
        let mut r = Rng(seed);
        let cables: Vec<SizedCable> = (0..r.below(12))
            .map(|_| {
                let kind = r.pick(&[Measured, SamePath, Sheet, Estimated, InRack, Missing]);
                let has = !matches!(kind, InRack | Missing);
                SizedCable {
                    department: r
                        .pick(&[None, Some("video"), Some("audio"), Some("zeta")])
                        .map(String::from),
                    category: r.pick(&[Category::Sdi, Category::Power, Category::Unknown]),
                    cable_type: r
                        .pick(&[None, Some("SDI"), Some(" sdi "), Some("Cat6")])
                        .map(String::from),
                    kind,
                    length_um: has.then(|| 1 + r.below(1000) as i64),
                    catalog: has.then(|| r.pick(&["A", "B"]).to_string()),
                    pieces: if has {
                        (0..r.below(3)).map(|_| r.pick(&[10, 20])).collect()
                    } else {
                        Vec::new()
                    },
                }
            })
            .collect();
        let n = roll_up(&cables, &["audio".to_string(), "video".to_string()]);
        let ctx = format!("seed {seed}: {cables:?}");
        let t = &n.totals;
        assert_eq!(t.cables as usize, cables.len(), "{ctx}");
        assert_eq!(
            t.cables,
            t.measured + t.same_path + t.sheet + t.estimated + t.in_rack + t.no_length,
            "{ctx}"
        );
        let length = |provisional| {
            cables
                .iter()
                .filter(|c| c.kind.is_provisional() == provisional)
                .filter_map(|c| c.length_um)
                .sum::<i64>()
        };
        assert_eq!(t.measured_um, Some(length(false)), "{ctx}");
        assert_eq!(t.provisional_um, Some(length(true)), "{ctx}");
        assert_eq!(
            sum(n.departments.iter().map(|d| &d.totals)),
            counts(t),
            "{ctx}"
        );
        let mut stock = [0u32; 2];
        for d in &n.departments {
            let cats = sum(d.categories.iter().map(|c| &c.totals));
            assert_eq!(cats, counts(&d.totals), "{ctx}");
            for c in &d.categories {
                let types = sum(c.types.iter().map(|t| &t.totals));
                assert_eq!(types, counts(&c.totals), "{ctx}");
                for s in c.types.iter().flat_map(|t| &t.stock) {
                    stock[0] += s.measured;
                    stock[1] += s.provisional;
                }
            }
        }
        let pieces = |provisional| {
            cables
                .iter()
                .filter(|c| c.kind.is_provisional() == provisional)
                .map(|c| c.pieces.len() as u32)
                .sum::<u32>()
        };
        assert_eq!(stock, [pieces(false), pieces(true)], "{ctx}");
    }
}
