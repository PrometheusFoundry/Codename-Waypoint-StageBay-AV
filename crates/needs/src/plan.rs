//! Which records are the same physical cable (ADR-0015 §1 and §2).

use crate::Category;
use std::collections::{BTreeMap, BTreeSet};

/// Largest quantity a sheet line can state; above it, it is a typing error.
pub const MAX_SHEET_QUANTITY: usize = 1000;

/// A saved route. `measured_um` is its measured path, `None` when it has none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Trace {
    pub route_id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cable_type: Option<String>,
    /// Connector of that type, when the library or inventory gives one.
    pub connector: Option<String>,
    pub department: Option<String>,
    pub measured_um: Option<i64>,
}

/// A pull sheet line with the operator's edits applied. Text as written.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetLine {
    pub cable_id: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub quantity: String,
    pub length: String,
    /// Department key read from the line, if it names one.
    pub department: Option<String>,
    /// Routes linked to the line, in link order.
    pub routes: Vec<String>,
}

/// A link between two devices of the diagram or the signal flow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesignLink {
    /// How to name the link when it has no cable number.
    pub label: String,
    /// Cable number typed on the link (may be empty).
    pub number: String,
    /// Names of each end: device id, then device name.
    pub from: Vec<String>,
    pub to: Vec<String>,
    pub connector: String,
    pub signal: String,
    pub from_department: Option<String>,
    pub to_department: Option<String>,
    /// Department the signal belongs to, when it says so.
    pub signal_department: Option<String>,
    /// The rack that holds both devices.
    pub rack: Option<String>,
}

/// A cable of the LED wall schedule. Never matched with other sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LedCable {
    pub key: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub category: Category,
    pub department: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inputs {
    pub traces: Vec<Trace>,
    pub sheet: Vec<SheetLine>,
    pub links: Vec<DesignLink>,
    pub led: Vec<LedCable>,
}

/// What decided a cable's department.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DepartmentFrom {
    Trace,
    Sheet,
    /// A power cable of the diagram.
    Power,
    /// Both devices are in it.
    Devices,
    Signal,
    /// The category's usual department.
    Category,
    LedWall,
    #[default]
    Nothing,
}

/// One physical cable and the records that prove it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cable {
    pub id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cable_type: Option<String>,
    pub category: Category,
    pub department: Option<String>,
    pub department_from: DepartmentFrom,
    /// Its own trace.
    pub trace: Option<String>,
    /// Another cable's trace whose path this one follows; only set when it
    /// has no measured trace of its own.
    pub path_of: Option<String>,
    pub sheet: Option<String>,
    /// The sheet's length cell, as written.
    pub sheet_length: Option<String>,
    /// Diagram links it carries (several for a multicore).
    pub links: Vec<String>,
    pub rack: Option<String>,
    pub led: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// The sources that have cables between these ends give other counts.
    /// The highest is used.
    CountMismatch {
        from: String,
        to: String,
        category: Category,
        diagram: u32,
        sheet: u32,
        traced: u32,
        /// Cables in the list.
        counted: u32,
    },
    /// Cables of a category known only by the design, others known only by
    /// traces or the sheet: perhaps the same ones under other names.
    PossibleDouble {
        category: Category,
        diagram: u32,
        other: u32,
    },
    /// One cable by its number, but two physical types.
    TypeConflict {
        id: String,
        used: Category,
        diagram: Category,
    },
    QuantityUnreadable {
        cable_id: String,
        text: String,
    },
}

impl Finding {
    pub fn code(&self) -> &'static str {
        match self {
            Finding::CountMismatch { .. } => "COUNT_MISMATCH",
            Finding::PossibleDouble { .. } => "POSSIBLE_DOUBLE",
            Finding::TypeConflict { .. } => "TYPE_CONFLICT",
            Finding::QuantityUnreadable { .. } => "QUANTITY_UNREADABLE",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Sheet cables in sheet order, then traces, links and LED wall cables
    /// that matched nothing before them.
    pub cables: Vec<Cable>,
    pub findings: Vec<Finding>,
}

/// Two ends without direction, folded and in a fixed order.
type Pair = (String, String);

fn norm(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// Every pair of an end name with the other end's names.
fn pairs<S: AsRef<str>>(from: &[S], to: &[S]) -> Vec<Pair> {
    let names = |v: &[S]| -> Vec<String> {
        v.iter()
            .map(|s| norm(s.as_ref()))
            .filter(|s| !s.is_empty())
            .collect()
    };
    let to = names(to);
    let mut out = Vec::new();
    for a in names(from) {
        for b in to.iter().cloned() {
            let p = if a <= b {
                (a.clone(), b)
            } else {
                (b, a.clone())
            };
            if !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

fn text(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

fn category_of_type(name: &str) -> Category {
    match text(name) {
        None => Category::Unknown,
        Some(n) => Category::from_name(&n).unwrap_or(Category::Other(n)),
    }
}

/// A cable being put together: indexes into [`Inputs`].
#[derive(Default)]
struct Slot {
    trace: Option<usize>,
    /// Sheet line and 1-based piece number of its quantity.
    sheet: Option<(usize, usize)>,
    links: Vec<usize>,
    pairs: Vec<Pair>,
}

struct Matcher<'a> {
    i: &'a Inputs,
    slots: Vec<Slot>,
    by_pair: BTreeMap<Pair, BTreeSet<usize>>,
    /// Route id, sheet id or cable number (folded) to slots.
    by_id: BTreeMap<String, BTreeSet<usize>>,
}

impl Matcher<'_> {
    fn trace_category(&self, t: &Trace) -> Category {
        let Some(name) = t.cable_type.as_deref().and_then(text) else {
            return Category::Unknown;
        };
        // A library type with a name of its own: its connector may say more.
        Category::from_name(&name)
            .or_else(|| Category::from_name(t.connector.as_deref()?))
            .unwrap_or(Category::Other(name))
    }

    fn link_category(&self, s: &Slot) -> Category {
        s.links
            .iter()
            .map(|&l| Category::from_port(&self.i.links[l].connector, &self.i.links[l].signal))
            .find(|c| *c != Category::Unknown)
            .unwrap_or_default()
    }

    /// The operator's type, then the sheet's, then the diagram's.
    fn category(&self, s: &Slot) -> Category {
        let trace = s.trace.map(|t| self.trace_category(&self.i.traces[t]));
        let sheet = s
            .sheet
            .map(|(l, _)| category_of_type(&self.i.sheet[l].cable_type));
        [trace, sheet]
            .into_iter()
            .flatten()
            .find(|c| *c != Category::Unknown)
            .unwrap_or_else(|| self.link_category(s))
    }

    fn department(&self, s: &Slot) -> (Option<String>, DepartmentFrom) {
        let trace = s.trace.and_then(|t| self.i.traces[t].department.clone());
        if trace.is_some() {
            return (trace, DepartmentFrom::Trace);
        }
        let sheet = s
            .sheet
            .and_then(|(l, _)| self.i.sheet[l].department.clone());
        if sheet.is_some() {
            return (sheet, DepartmentFrom::Sheet);
        }
        let category = self.category(s);
        if let Some(l) = s.links.first().map(|&l| &self.i.links[l]) {
            if matches!(category, Category::Power | Category::Socapex) {
                let key = category.usual_department().map(str::to_string);
                return (key, DepartmentFrom::Power);
            }
            if l.from_department.is_some() && l.from_department == l.to_department {
                return (l.from_department.clone(), DepartmentFrom::Devices);
            }
            if l.signal_department.is_some() {
                return (l.signal_department.clone(), DepartmentFrom::Signal);
            }
        }
        match category.usual_department() {
            Some(d) => (Some(d.to_string()), DepartmentFrom::Category),
            None => (None, DepartmentFrom::Nothing),
        }
    }

    fn know(&mut self, at: usize, pairs: Vec<Pair>, ids: &[&str]) {
        for p in pairs {
            self.by_pair.entry(p.clone()).or_default().insert(at);
            if !self.slots[at].pairs.contains(&p) {
                self.slots[at].pairs.push(p);
            }
        }
        for id in ids.iter().map(|s| norm(s)).filter(|s| !s.is_empty()) {
            self.by_id.entry(id).or_default().insert(at);
        }
    }

    fn new_slot(&mut self) -> usize {
        self.slots.push(Slot::default());
        self.slots.len() - 1
    }

    fn put_trace(&mut self, at: usize, t: usize) {
        let i = self.i;
        let r = &i.traces[t];
        self.slots[at].trace = Some(t);
        let ends = |e: &Option<String>| e.clone().unwrap_or_default();
        let p = pairs(&[&ends(&r.from)], &[&ends(&r.to)]);
        self.know(at, p, &[&r.route_id]);
    }

    fn put_link(&mut self, at: usize, l: usize) {
        let i = self.i;
        let d = &i.links[l];
        self.slots[at].links.push(l);
        self.know(at, pairs(&d.from, &d.to), &[&d.number]);
    }

    /// Slots between the same two ends, first created first.
    fn between(&self, pairs: &[Pair]) -> BTreeSet<usize> {
        pairs
            .iter()
            .filter_map(|p| self.by_pair.get(p))
            .flatten()
            .copied()
            .collect()
    }

    /// The best free slot between the same ends for a record alone in `probe`:
    /// same category before an unknown one, then same department, then first.
    fn best(&self, pairs: &[Pair], probe: &Slot, free: impl Fn(&Slot) -> bool) -> Option<usize> {
        let (cat, dep) = (self.category(probe), self.department(probe).0);
        self.between(pairs)
            .into_iter()
            .filter(|&s| free(&self.slots[s]))
            .filter_map(|s| {
                let c = self.category(&self.slots[s]);
                let exact = c == cat;
                let compatible = exact || c == Category::Unknown || cat == Category::Unknown;
                let same_dep = self.department(&self.slots[s]).0 == dep;
                compatible.then_some((!exact, !same_dep, s))
            })
            .min()
            .map(|(_, _, s)| s)
    }

    /// The measured trace a slot without one follows: a trace linked to its
    /// sheet line, else one between the same ends (same category first, then
    /// the longest, then the first).
    fn path_of(&self, at: usize) -> Option<String> {
        let s = &self.slots[at];
        let measured = |t: &Trace| t.measured_um.filter(|um| *um > 0);
        if s.trace
            .is_some_and(|t| measured(&self.i.traces[t]).is_some())
        {
            return None;
        }
        let linked = s.sheet.and_then(|(l, _)| {
            self.i.sheet[l]
                .routes
                .iter()
                .filter_map(|r| self.i.traces.iter().find(|t| t.route_id == *r))
                .find(|t| measured(t).is_some())
        });
        if let Some(t) = linked {
            return Some(t.route_id.clone());
        }
        let cat = self.category(s);
        self.between(&s.pairs)
            .into_iter()
            .filter_map(|o| {
                let t = self.slots[o].trace?;
                let um = measured(&self.i.traces[t])?;
                let other = self.category(&self.slots[o]) != cat;
                Some((other, std::cmp::Reverse(um), t))
            })
            .min()
            .map(|(_, _, t)| self.i.traces[t].route_id.clone())
    }

    fn cable(&self, at: usize) -> Cable {
        let s = &self.slots[at];
        let trace = s.trace.map(|t| &self.i.traces[t]);
        let sheet = s.sheet.map(|(l, n)| (&self.i.sheet[l], n));
        let link = s.links.first().map(|&l| &self.i.links[l]);
        let id = match (trace, sheet, link) {
            (Some(t), ..) => t.route_id.clone(),
            (_, Some((l, 1)), _) => l.cable_id.clone(),
            (_, Some((l, n)), _) => format!("{}#{n}", l.cable_id),
            (_, _, Some(d)) => text(&d.number).unwrap_or_else(|| d.label.clone()),
            _ => String::new(),
        };
        let end = |t: Option<&String>, s: Option<&String>, d: Option<&Vec<String>>| {
            t.and_then(|x| text(x))
                .or_else(|| s.and_then(|x| text(x)))
                .or_else(|| d.and_then(|x| x.iter().rev().find_map(|n| text(n))))
        };
        let (department, department_from) = self.department(s);
        Cable {
            id,
            from: end(
                trace.and_then(|t| t.from.as_ref()),
                sheet.map(|(l, _)| &l.from),
                link.map(|d| &d.from),
            ),
            to: end(
                trace.and_then(|t| t.to.as_ref()),
                sheet.map(|(l, _)| &l.to),
                link.map(|d| &d.to),
            ),
            cable_type: trace
                .and_then(|t| text(t.cable_type.as_deref()?))
                .or_else(|| sheet.and_then(|(l, _)| text(&l.cable_type))),
            category: self.category(s),
            department,
            department_from,
            trace: trace.map(|t| t.route_id.clone()),
            path_of: self.path_of(at),
            sheet: sheet.map(|(l, _)| l.cable_id.clone()),
            sheet_length: sheet.and_then(|(l, _)| text(&l.length)),
            links: s
                .links
                .iter()
                .map(|&l| self.i.links[l].label.clone())
                .collect(),
            rack: link.and_then(|d| d.rack.clone()),
            led: None,
        }
    }

    /// Slots of one category between the same ends, by first slot. A slot
    /// known under two pairs of names joins both.
    fn groups(&self, cables: &[Cable]) -> Vec<Vec<usize>> {
        let mut head: Vec<usize> = (0..self.slots.len()).collect();
        fn root(head: &[usize], mut x: usize) -> usize {
            while head[x] != x {
                x = head[x];
            }
            x
        }
        let mut first: BTreeMap<(&Pair, &Category), usize> = BTreeMap::new();
        for (at, s) in self.slots.iter().enumerate() {
            for p in &s.pairs {
                let f = *first.entry((p, &cables[at].category)).or_insert(at);
                let (a, b) = (root(&head, f), root(&head, at));
                head[a.max(b)] = a.min(b);
            }
        }
        let mut out: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for at in 0..head.len() {
            out.entry(root(&head, at)).or_default().push(at);
        }
        out.into_values().collect()
    }
}

/// How many cables a sheet line asks for: blank is 1, an unreadable or
/// impossible number is `None`.
fn quantity(raw: &str) -> Option<usize> {
    let q = raw.trim();
    if q.is_empty() {
        return Some(1);
    }
    q.parse().ok().filter(|n| *n <= MAX_SHEET_QUANTITY)
}

/// Every cable the project needs, each once (ADR-0015).
pub fn plan(i: &Inputs) -> Plan {
    let mut findings = Vec::new();
    let mut m = Matcher {
        i,
        slots: Vec::new(),
        by_pair: BTreeMap::new(),
        by_id: BTreeMap::new(),
    };
    let mut used = vec![false; i.traces.len()];

    // 1. Sheet lines with their linked routes. A line has as many cables as
    // its quantity or its routes, whichever is higher.
    for (l, line) in i.sheet.iter().enumerate() {
        let asked = quantity(&line.quantity).unwrap_or_else(|| {
            findings.push(Finding::QuantityUnreadable {
                cable_id: line.cable_id.clone(),
                text: line.quantity.trim().to_string(),
            });
            1
        });
        let mut own = Vec::new();
        for r in &line.routes {
            if let Some(t) = i.traces.iter().position(|t| t.route_id == *r)
                && !used[t]
            {
                used[t] = true;
                own.push(t);
            }
        }
        for n in 0..asked.max(own.len()) {
            let at = m.new_slot();
            m.slots[at].sheet = Some((l, n + 1));
            m.know(at, pairs(&[&line.from], &[&line.to]), &[&line.cable_id]);
            if let Some(&t) = own.get(n) {
                m.put_trace(at, t);
            }
        }
    }

    // 2. The other traces: a sheet cable between the same ends, else their own.
    for (t, r) in i.traces.iter().enumerate() {
        if used[t] {
            continue;
        }
        let ends = |e: &Option<String>| e.clone().unwrap_or_default();
        let p = pairs(&[&ends(&r.from)], &[&ends(&r.to)]);
        let probe = Slot {
            trace: Some(t),
            ..Default::default()
        };
        let at = m
            .best(&p, &probe, |s| s.trace.is_none())
            .unwrap_or_else(|| m.new_slot());
        m.put_trace(at, t);
    }

    // 3. Diagram links whose number names a cable. Links of one number share
    // its cables evenly, so one cable takes them all (a multicore).
    let mut rest = Vec::new();
    for (l, d) in i.links.iter().enumerate() {
        let known = m.by_id.get(&norm(&d.number)).cloned().unwrap_or_default();
        match known
            .into_iter()
            .min_by_key(|&s| (m.slots[s].links.len(), s))
        {
            Some(at) => m.put_link(at, l),
            None => rest.push(l),
        }
    }
    // 4. The others: numbered first, so that the links after a multicore's
    // first one find its number.
    rest.sort_by_key(|&l| norm(&i.links[l].number).is_empty());
    for l in rest {
        let number = norm(&i.links[l].number);
        let numbered = m.by_id.get(&number).and_then(|s| {
            s.iter()
                .copied()
                .min_by_key(|&s| (m.slots[s].links.len(), s))
        });
        let probe = Slot {
            links: vec![l],
            ..Default::default()
        };
        let at = numbered
            .or_else(|| {
                m.best(&pairs(&i.links[l].from, &i.links[l].to), &probe, |s| {
                    s.links.is_empty()
                })
            })
            .unwrap_or_else(|| m.new_slot());
        m.put_link(at, l);
    }

    let mut cables: Vec<Cable> = (0..m.slots.len()).map(|at| m.cable(at)).collect();

    for (at, c) in cables.iter().enumerate() {
        let diagram = m.link_category(&m.slots[at]);
        if diagram != Category::Unknown && diagram != c.category {
            findings.push(Finding::TypeConflict {
                id: c.id.clone(),
                used: c.category.clone(),
                diagram,
            });
        }
    }

    // Category -> (cables only the design knows, cables it does not know),
    // counted between ends where the other side has nothing.
    let mut apart: BTreeMap<Category, (u32, u32)> = BTreeMap::new();
    for g in m.groups(&cables) {
        let count =
            |f: &dyn Fn(&Cable) -> bool| g.iter().filter(|&&s| f(&cables[s])).count() as u32;
        let diagram = count(&|c| !c.links.is_empty());
        let sheet = count(&|c| c.sheet.is_some());
        let traced = count(&|c| c.trace.is_some());
        let head = &cables[g[0]];
        let counts: BTreeSet<u32> = [diagram, sheet, traced]
            .into_iter()
            .filter(|n| *n > 0)
            .collect();
        if counts.len() > 1 {
            findings.push(Finding::CountMismatch {
                from: head.from.clone().unwrap_or_default(),
                to: head.to.clone().unwrap_or_default(),
                category: head.category.clone(),
                diagram,
                sheet,
                traced,
                counted: g.len() as u32,
            });
        }
        let e = apart.entry(head.category.clone()).or_default();
        if diagram == 0 {
            e.1 += g.len() as u32;
        } else if sheet == 0 && traced == 0 {
            e.0 += count(&|c| c.rack.is_none());
        }
    }
    for led in &i.led {
        apart.entry(led.category.clone()).or_default().0 += 1;
        cables.push(Cable {
            id: format!("LED {}", led.key),
            from: text(&led.from),
            to: text(&led.to),
            cable_type: text(&led.cable_type),
            category: led.category.clone(),
            department: Some(led.department.clone()),
            department_from: DepartmentFrom::LedWall,
            led: Some(led.key.clone()),
            ..Default::default()
        });
    }
    for (category, (diagram, other)) in apart {
        if diagram > 0 && other > 0 {
            findings.push(Finding::PossibleDouble {
                category,
                diagram,
                other,
            });
        }
    }
    Plan { cables, findings }
}
