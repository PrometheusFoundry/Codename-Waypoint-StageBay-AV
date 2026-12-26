//! Which records are the same physical cable (ADR-0015 §1 and §2).

use crate::Category;
use crate::category::fold;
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
    /// Connector of that type, when the library or inventory gives one.
    pub connector: Option<String>,
    pub quantity: String,
    pub length: String,
    /// Department key read from the line, if it names one.
    pub department: Option<String>,
    /// Routes linked to the line, in link order.
    pub routes: Vec<String>,
}

/// The two views of the design. They describe the same cables, so between two
/// ends the higher of the two counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Origin {
    #[default]
    Patch,
    SignalFlow,
}

/// A link between two devices of the diagram or the signal flow.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesignLink {
    pub origin: Origin,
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
    /// The sources give other types between these ends, so none was matched:
    /// perhaps the same cables with a wrong type.
    TypesDiffer {
        from: String,
        to: String,
        diagram: u32,
        sheet: u32,
        traced: u32,
        counted: u32,
    },
    /// Cables of one category that sources place between other ends: perhaps
    /// the same ones under other names. For [`Category::Unknown`], cables
    /// without a type and those of any type.
    PossibleDouble {
        category: Category,
        diagram: u32,
        sheet: u32,
        traced: u32,
        led: u32,
    },
    /// A link has the number of a cable between other ends. `joined`: counted
    /// as that cable; otherwise counted apart.
    NumberEndsDiffer {
        link: String,
        number: String,
        cable: String,
        joined: bool,
    },
    /// Several devices of the diagram have this name.
    AmbiguousName {
        name: String,
    },
    /// One cable, but a link says another type or an unknown signal word.
    TypeConflict {
        id: String,
        used: Category,
        diagram: Category,
    },
    QuantityUnreadable {
        cable_id: String,
        text: String,
    },
    /// The sheet states 0. `kept`: cables counted all the same, for the
    /// routes linked to the line.
    QuantityZero {
        cable_id: String,
        kept: u32,
    },
}

impl Finding {
    pub fn code(&self) -> &'static str {
        match self {
            Finding::CountMismatch { .. } => "COUNT_MISMATCH",
            Finding::TypesDiffer { .. } => "TYPES_DIFFER",
            Finding::NumberEndsDiffer { .. } => "NUMBER_ENDS_DIFFER",
            Finding::AmbiguousName { .. } => "AMBIGUOUS_NAME",
            Finding::QuantityZero { .. } => "QUANTITY_ZERO",
            Finding::PossibleDouble { .. } => "POSSIBLE_DOUBLE",
            Finding::TypeConflict { .. } => "TYPE_CONFLICT",
            Finding::QuantityUnreadable { .. } => "QUANTITY_UNREADABLE",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Sheet cables in sheet order, then traces, links and LED wall cables
    /// that matched nothing before them. Ids are unique.
    pub cables: Vec<Cable>,
    pub findings: Vec<Finding>,
}

/// Two ends without direction, folded and in a fixed order.
type Pair = (String, String);

/// Every pair of an end name with the other end's names.
fn pairs<S: AsRef<str>>(from: &[S], to: &[S]) -> Vec<Pair> {
    let names = |v: &[S]| -> Vec<String> {
        v.iter()
            .map(|s| fold(s.as_ref()))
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

/// The category of a type name. One the table does not know may be a library
/// type with a name of its own: its connector says what it is.
fn category_of_type(name: Option<&str>, connector: Option<&str>) -> Category {
    let Some(name) = name.and_then(text) else {
        return Category::Unknown;
    };
    Category::from_name(&name)
        .or_else(|| Category::from_name(connector?))
        .unwrap_or_else(|| Category::Other(name.into()))
}

fn compatible(a: &Category, b: &Category) -> bool {
    a == b || *a == Category::Unknown || *b == Category::Unknown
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
    /// Folded names that several devices of one view of the design have.
    ambiguous: BTreeSet<String>,
}

impl Matcher<'_> {
    /// Category of each link, and whether it is only a signal word that the
    /// table does not know: a name for the list, no proof of another cable.
    fn link_words(&self, s: &Slot) -> impl Iterator<Item = (Category, bool)> {
        let i = self.i;
        let links = s.links.clone().into_iter().map(|l| &i.links[l]);
        links
            .map(|d| {
                let c = Category::from_port(&d.connector, &d.signal);
                let word = d.connector.trim().is_empty() && matches!(c, Category::Other(_));
                (c, word)
            })
            .filter(|(c, _)| *c != Category::Unknown)
    }

    fn link_categories(&self, s: &Slot) -> impl Iterator<Item = Category> {
        self.link_words(s).filter(|(_, word)| !word).map(|(c, _)| c)
    }

    fn signals(&self, s: &Slot) -> Vec<String> {
        let links = s.links.iter().map(|&l| fold(&self.i.links[l].signal));
        links.filter(|w| !w.is_empty()).collect()
    }

    /// What a link says the cable is, when the cable is something else. A
    /// signal word agrees with a link of the same signal that has a connector.
    fn conflict(&self, s: &Slot, used: &Category) -> Option<Category> {
        if *used == Category::Unknown {
            return None;
        }
        let said = |c: &Category| {
            let Category::Other(w) = c else { return false };
            let mut links = s.links.iter().map(|&l| &self.i.links[l]);
            links.any(|d| !d.connector.trim().is_empty() && fold(&d.signal) == fold(w))
        };
        self.link_words(s)
            .find(|(c, word)| c != used && !(*word && said(c)))
            .map(|(c, _)| c)
    }

    /// The category to compare with another record's.
    fn proven(&self, s: &Slot) -> Category {
        let word = |c: &Category| self.link_words(s).any(|(w, word)| word && w == *c);
        let c = self.category(s);
        if s.trace.is_none() && s.sheet.is_none() && word(&c) {
            return Category::Unknown;
        }
        c
    }

    /// The operator's type, then the sheet's, then the diagram's.
    fn category(&self, s: &Slot) -> Category {
        let trace = s.trace.map(|t| &self.i.traces[t]);
        let trace =
            trace.map(|t| category_of_type(t.cable_type.as_deref(), t.connector.as_deref()));
        let sheet = s.sheet.map(|(l, _)| &self.i.sheet[l]);
        let sheet = sheet.map(|l| category_of_type(Some(&l.cable_type), l.connector.as_deref()));
        [trace, sheet]
            .into_iter()
            .flatten()
            .find(|c| *c != Category::Unknown)
            .or_else(|| self.link_categories(s).next())
            .or_else(|| self.link_words(s).next().map(|(c, _)| c))
            .unwrap_or_default()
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
        for id in ids.iter().map(|s| fold(s)).filter(|s| !s.is_empty()) {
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
    /// same category or signal first, then same department, then first.
    fn best(&self, pairs: &[Pair], probe: &Slot, free: impl Fn(&Slot) -> bool) -> Option<usize> {
        let (cat, dep) = (self.proven(probe), self.department(probe).0);
        let (name, words) = (self.category(probe), self.signals(probe));
        self.between(pairs)
            .into_iter()
            .filter(|&s| free(&self.slots[s]))
            .filter_map(|s| {
                let slot = &self.slots[s];
                let same = self.category(slot) == name
                    || self.signals(slot).iter().any(|w| words.contains(w));
                let same_dep = self.department(slot).0 == dep;
                compatible(&self.proven(slot), &cat).then_some((!same, !same_dep, s))
            })
            .min()
            .map(|(_, _, s)| s)
    }

    /// The cable that has the link's number, and whether their ends agree (or
    /// one has none). Between other ends the number still joins a trace, a
    /// sheet line or the other view of the design, whose names may differ,
    /// unless the types say it is another cable. Links of one number share
    /// its cables evenly, so one cable takes them all (a multicore).
    fn numbered(&self, l: usize) -> Option<(usize, bool)> {
        let d = &self.i.links[l];
        let ends = pairs(&d.from, &d.to);
        let probe = Slot {
            links: vec![l],
            ..Default::default()
        };
        let cat = self.proven(&probe);
        let known = self.by_id.get(&fold(&d.number))?;
        known
            .iter()
            .filter_map(|&at| {
                let s = &self.slots[at];
                let agree = ends.is_empty()
                    || s.pairs.is_empty()
                    || ends.iter().any(|p| s.pairs.contains(p));
                let join = agree
                    || (!s.links.iter().any(|&o| self.i.links[o].origin == d.origin)
                        && compatible(&self.proven(s), &cat));
                join.then_some((!agree, s.links.len(), at))
            })
            .min()
            .map(|(apart, _, at)| (at, !apart))
    }

    /// The measured trace a slot without one follows: a trace linked to its
    /// sheet line, else one between the same ends. Same category first, then
    /// the longest, then the first. A name of several devices lends nothing.
    fn path_of(&self, at: usize) -> Option<String> {
        let s = &self.slots[at];
        let measured = |t: &Trace| t.measured_um.filter(|um| *um > 0);
        if s.trace
            .is_some_and(|t| measured(&self.i.traces[t]).is_some())
        {
            return None;
        }
        let cat = self.category(s);
        // Every trace has a slot by now.
        let best = |slots: &mut dyn Iterator<Item = usize>| {
            slots
                .filter_map(|o| {
                    let t = self.slots[o].trace?;
                    let um = measured(&self.i.traces[t])?;
                    let other = self.category(&self.slots[o]) != cat;
                    Some((other, std::cmp::Reverse(um), t))
                })
                .min()
                .map(|(_, _, t)| self.i.traces[t].route_id.clone())
        };
        let routes = s.sheet.map(|(l, _)| &self.i.sheet[l].routes);
        let linked = |o: &usize| {
            let t = self.slots[*o].trace.map(|t| &self.i.traces[t].route_id);
            t.is_some_and(|t| routes.is_some_and(|r| r.contains(t)))
        };
        let sure: Vec<Pair> = s
            .pairs
            .iter()
            .filter(|(a, b)| !self.ambiguous.contains(a) && !self.ambiguous.contains(b))
            .cloned()
            .collect();
        best(&mut (0..self.slots.len()).filter(linked))
            .or_else(|| best(&mut self.between(&sure).into_iter()))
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

    /// Slots between the same ends, by first slot, `split` further by a key.
    /// A slot known under two pairs of names joins both.
    fn groups<K: Ord>(&self, split: impl Fn(usize) -> K) -> Vec<Vec<usize>> {
        let mut head: Vec<usize> = (0..self.slots.len()).collect();
        fn root(head: &[usize], mut x: usize) -> usize {
            while head[x] != x {
                x = head[x];
            }
            x
        }
        let mut first: BTreeMap<(&Pair, K), usize> = BTreeMap::new();
        for (at, s) in self.slots.iter().enumerate() {
            for p in &s.pairs {
                let f = *first.entry((p, split(at))).or_insert(at);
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

/// Names that several devices of one view of the design have, folded, with
/// the text of the first.
fn ambiguous_names(links: &[DesignLink]) -> BTreeMap<String, String> {
    let mut of: BTreeMap<(Origin, String), (BTreeSet<String>, String)> = BTreeMap::new();
    for l in links {
        for end in [&l.from, &l.to] {
            let Some(id) = end.first().map(|id| fold(id)) else {
                continue;
            };
            for name in end.iter().filter(|n| !fold(n).is_empty()) {
                let e = of.entry((l.origin, fold(name)));
                let e = e.or_insert_with(|| (BTreeSet::new(), name.trim().to_string()));
                e.0.insert(id.clone());
            }
        }
    }
    of.into_iter()
        .filter(|(_, (ids, _))| ids.len() > 1)
        .map(|((_, name), (_, text))| (name, text))
        .collect()
}

/// Cables per source: design, sheet, traces, LED wall.
type Sources = [u32; 4];

/// Which sources know a group: patches, signal flow, sheet, traces, LED wall.
type KnownBy = [bool; 5];

/// How many cables a sheet line asks for: blank is 1, an unreadable or
/// impossible number is `None`.
fn quantity(raw: &str) -> Option<usize> {
    let q = raw.trim();
    if q.is_empty() {
        return Some(1);
    }
    q.parse().ok().filter(|n| *n <= MAX_SHEET_QUANTITY)
}

/// `v` by id, short ids first ("P2" before "P10"), and where each one was.
fn by_id<T: Clone>(v: &[T], id: impl Fn(&T) -> &str) -> (Vec<T>, Vec<usize>) {
    let mut at: Vec<usize> = (0..v.len()).collect();
    at.sort_by_key(|&n| (id(&v[n]).chars().count(), id(&v[n])));
    (at.iter().map(|&n| v[n].clone()).collect(), at)
}

/// Every cable the project needs, each once (ADR-0015). Records are matched in
/// the order of their ids: the order they are given in changes only the order
/// of the list.
pub fn plan(given: &Inputs) -> Plan {
    let (traces, trace_at) = by_id(&given.traces, |t| &t.route_id);
    let (sheet, sheet_at) = by_id(&given.sheet, |l| &l.cable_id);
    let (links, link_at) = by_id(&given.links, |l| &l.label);
    let i = &Inputs {
        traces,
        sheet,
        links,
        led: given.led.clone(),
    };
    let mut findings = Vec::new();
    let ambiguous = ambiguous_names(&i.links);
    let mut m = Matcher {
        i,
        slots: Vec::new(),
        by_pair: BTreeMap::new(),
        by_id: BTreeMap::new(),
        ambiguous: ambiguous.keys().cloned().collect(),
    };
    let mut used = vec![false; i.traces.len()];
    // Quantity each line states; `None` when it states none.
    let mut stated = Vec::new();

    // 1. Sheet lines with their linked routes. A line has as many cables as
    // its quantity or its routes, whichever is higher.
    for (l, line) in i.sheet.iter().enumerate() {
        let read = quantity(&line.quantity);
        if read.is_none() {
            findings.push(Finding::QuantityUnreadable {
                cable_id: line.cable_id.clone(),
                text: line.quantity.trim().to_string(),
            });
        }
        stated.push(read.filter(|_| !line.quantity.trim().is_empty()));
        let mut own = Vec::new();
        for r in &line.routes {
            if let Some(t) = i.traces.iter().position(|t| t.route_id == *r)
                && !used[t]
            {
                used[t] = true;
                own.push(t);
            }
        }
        if read == Some(0) {
            findings.push(Finding::QuantityZero {
                cable_id: line.cable_id.clone(),
                kept: own.len() as u32,
            });
        }
        for n in 0..read.unwrap_or(1).max(own.len()) {
            let at = m.new_slot();
            m.slots[at].sheet = Some((l, n + 1));
            m.know(at, pairs(&[&line.from], &[&line.to]), &[&line.cable_id]);
            if let Some(&t) = own.get(n) {
                m.put_trace(at, t);
            }
        }
    }

    // 2. The other traces: a sheet cable between the same ends, else their
    // own. Typed first: an untyped one can take what they leave.
    let probe = |t: usize| Slot {
        trace: Some(t),
        ..Default::default()
    };
    let mut rest: Vec<usize> = (0..i.traces.len()).filter(|&t| !used[t]).collect();
    rest.sort_by_key(|&t| m.category(&probe(t)) == Category::Unknown);
    for t in rest {
        let r = &i.traces[t];
        let ends = |e: &Option<String>| e.clone().unwrap_or_default();
        let p = pairs(&[&ends(&r.from)], &[&ends(&r.to)]);
        let at = m
            .best(&p, &probe(t), |s| s.trace.is_none())
            .unwrap_or_else(|| m.new_slot());
        m.put_trace(at, t);
    }

    // 3. Links whose number names a cable; 4. the others by their ends,
    // numbered first, so that the links after a multicore's first one find
    // its number, then typed first.
    let mut numbers = Vec::new();
    let mut rest: Vec<usize> = (0..i.links.len()).collect();
    // The links whose ends agree first: another may not take their place.
    for ends_agree in [true, false] {
        rest.retain(|&l| match m.numbered(l) {
            Some((at, agree)) if agree || !ends_agree => {
                m.put_link(at, l);
                if !agree {
                    numbers.push((l, at, true));
                }
                false
            }
            _ => true,
        });
    }
    let probe = |l: usize| Slot {
        links: vec![l],
        ..Default::default()
    };
    rest.sort_by_key(|&l| {
        let untyped = m.proven(&probe(l)) == Category::Unknown;
        (fold(&i.links[l].number).is_empty(), untyped)
    });
    for l in rest {
        let d = &i.links[l];
        if let Some((at, agree)) = m.numbered(l) {
            m.put_link(at, l);
            if !agree {
                numbers.push((l, at, true));
            }
            continue;
        }
        let known = m.by_id.get(&fold(&d.number));
        if let Some(&other) = known.and_then(|s| s.first()) {
            numbers.push((l, other, false));
        }
        let at = m
            .best(&pairs(&d.from, &d.to), &probe(l), |s| {
                !s.links.iter().any(|&o| i.links[o].origin == d.origin)
            })
            .unwrap_or_else(|| m.new_slot());
        m.put_link(at, l);
    }

    let mut cables: Vec<Cable> = (0..m.slots.len()).map(|at| m.cable(at)).collect();
    let mut order: Vec<usize> = (0..cables.len()).collect();
    order.sort_by_key(|&at| {
        let s = &m.slots[at];
        let link = s.links.iter().map(|&l| link_at[l]).min();
        match (s.sheet, s.trace) {
            (Some((l, n)), _) => (0, sheet_at[l], n),
            (_, Some(t)) => (1, trace_at[t], 0),
            _ => (2, link.unwrap_or(usize::MAX), 0),
        }
    });
    let mut ids = BTreeSet::new();
    for c in &mut cables {
        if ids.contains(&c.id)
            && let Some(label) = c.links.first()
        {
            c.id = format!("{} ({label})", c.id);
        }
        let base = c.id.clone();
        let mut n = 2;
        while !ids.insert(c.id.clone()) {
            c.id = format!("{base} ({n})");
            n += 1;
        }
    }

    findings.extend(
        ambiguous
            .into_values()
            .map(|name| Finding::AmbiguousName { name }),
    );
    numbers.sort_unstable();
    findings.extend(numbers.into_iter().map(|(l, at, joined)| {
        let d = &i.links[l];
        Finding::NumberEndsDiffer {
            link: d.label.clone(),
            number: d.number.trim().to_string(),
            cable: cables[at].id.clone(),
            joined,
        }
    }));
    for &at in &order {
        let c = &cables[at];
        if let Some(diagram) = m.conflict(&m.slots[at], &c.category) {
            findings.push(Finding::TypeConflict {
                id: c.id.clone(),
                used: c.category.clone(),
                diagram,
            });
        }
    }

    let sources = |g: &[usize]| -> Sources {
        let count = |f: &dyn Fn(&Slot) -> bool| g.iter().filter(|&&s| f(&m.slots[s])).count();
        [
            count(&|s| !s.links.is_empty()) as u32,
            // What the sheet states, not the routes beyond it.
            count(&|s| {
                s.sheet
                    .is_some_and(|(l, n)| stated[l].is_none_or(|q| n <= q))
            }) as u32,
            count(&|s| s.trace.is_some()) as u32,
            0,
        ]
    };
    // The two views of the design are two sources for the doubts below.
    let views = |g: &[usize]| {
        [Origin::Patch, Origin::SignalFlow].map(|o| {
            let has = |s: &usize| m.slots[*s].links.iter().any(|&l| i.links[l].origin == o);
            g.iter().filter(|s| has(s)).count() as u32
        })
    };
    let ends = |at: usize| {
        let (c, text) = (&cables[at], |e: &Option<String>| {
            e.clone().unwrap_or_default()
        });
        (text(&c.from), text(&c.to))
    };

    // An untyped cable counts with the first type found between its ends.
    let places = m.groups(|_| ());
    let mut counted_as: Vec<Category> = cables.iter().map(|c| c.category.clone()).collect();
    for g in &places {
        let typed = g.iter().map(|&s| &cables[s].category);
        if let Some(c) = typed.filter(|c| **c != Category::Unknown).min() {
            for &s in g {
                if counted_as[s] == Category::Unknown {
                    counted_as[s] = c.clone();
                }
            }
        }
    }
    // Groups for the doubtful doubles: category and sources that know them.
    let mut known: Vec<(Category, KnownBy, Sources)> = Vec::new();
    for g in m.groups(|at| counted_as[at].clone()) {
        let n = sources(&g);
        let [diagram, sheet, traced, _] = n;
        let category = counted_as[g[0]].clone();
        let counts: BTreeSet<u32> = n.into_iter().filter(|n| *n > 0).collect();
        if counts.len() > 1 {
            let (from, to) = ends(g[0]);
            findings.push(Finding::CountMismatch {
                from,
                to,
                category: category.clone(),
                diagram,
                sheet,
                traced,
                counted: g.len() as u32,
            });
        }
        let [patch, flow] = views(&g).map(|n| n > 0);
        let by = [patch, flow, sheet > 0, traced > 0, false];
        if sheet > 0 || traced > 0 {
            known.push((category, by, n));
            continue;
        }
        // A signal word alone may be any type under another name.
        let words = g
            .iter()
            .all(|&s| m.proven(&m.slots[s]) == Category::Unknown);
        let category = if words { Category::Unknown } else { category };
        // A patch cable inside a rack is not drawn nor listed elsewhere.
        let out = g.iter().filter(|&&s| cables[s].rack.is_none()).count() as u32;
        if out > 0 {
            known.push((category, by, [out, 0, 0, 0]));
        }
    }
    for g in &places {
        let n = sources(g);
        let [diagram, sheet, traced, _] = n;
        let types: BTreeSet<&Category> = g.iter().map(|&s| &counted_as[s]).collect();
        let [patch, flow] = views(g);
        let most = patch.max(flow).max(sheet).max(traced);
        if types.len() > 1 && g.len() as u32 > most {
            let (from, to) = ends(g[0]);
            findings.push(Finding::TypesDiffer {
                from,
                to,
                diagram,
                sheet,
                traced,
                counted: g.len() as u32,
            });
        }
    }

    let mut cables: Vec<Cable> = order
        .into_iter()
        .map(|at| std::mem::take(&mut cables[at]))
        .collect();
    for led in &i.led {
        let by = [false, false, false, false, true];
        known.push((led.category.clone(), by, [0, 0, 0, 1]));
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
    findings.extend(possible_doubles(&known));
    Plan { cables, findings }
}

/// Per category, the groups of cables that no source in common knows: they
/// may be the same ones under other names. An untyped group may be of any
/// type.
fn possible_doubles(known: &[(Category, KnownBy, Sources)]) -> Vec<Finding> {
    // Groups with the same sources behave the same: add them up.
    let mut of: BTreeMap<&Category, BTreeMap<KnownBy, Sources>> = BTreeMap::new();
    let add = |to: &mut Sources, n: &Sources| {
        for (t, n) in to.iter_mut().zip(n) {
            *t += n;
        }
    };
    for (category, by, n) in known {
        let sum = of.entry(category).or_default();
        add(sum.entry(*by).or_default(), n);
    }
    let apart = |a: &KnownBy, b: &KnownBy| !a.iter().zip(b).any(|(a, b)| *a && *b);
    let mut out = Vec::new();
    for (&category, own) in &of {
        let mut others = own.clone();
        if *category == Category::Unknown {
            for (key, n) in of
                .iter()
                .filter(|(c, _)| **c != category)
                .flat_map(|(_, g)| g)
            {
                add(others.entry(*key).or_default(), n);
            }
        }
        let doubtful = |k: &KnownBy| {
            let of_own = own.contains_key(k) && others.keys().any(|o| apart(k, o));
            of_own || own.keys().any(|o| apart(k, o))
        };
        let mut n = Sources::default();
        for (_, g) in others.iter().filter(|(k, _)| doubtful(k)) {
            add(&mut n, g);
        }
        if n != [0; 4] {
            let [diagram, sheet, traced, led] = n;
            out.push(Finding::PossibleDouble {
                category: category.clone(),
                diagram,
                sheet,
                traced,
                led,
            });
        }
    }
    out
}
