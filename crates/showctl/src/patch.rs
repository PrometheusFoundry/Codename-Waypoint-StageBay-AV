//! Named fixtures on top of the plain channel syntax.
//!
//! A cue may say `"Front Wash"=full`, `"Front Wash".Red=50%` or `1=255`.
//! Names with spaces go in double quotes; matching ignores case.

use crate::{Levels, ShowError, channels};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Protocol {
    Sacn,
    ArtNet,
}

/// Where a universe goes. An empty host means sACN multicast or Art-Net broadcast.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UniverseSpec {
    pub protocol: Protocol,
    pub universe: u16,
    pub host: String,
}

impl UniverseSpec {
    pub fn valid(&self) -> bool {
        match self.protocol {
            Protocol::ArtNet => self.universe <= 32767,
            Protocol::Sacn => (1..=63999).contains(&self.universe),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fixture {
    pub id: String,
    pub name: String,
    pub spec: UniverseSpec,
    /// First channel, 1 to 512.
    pub address: u16,
    /// One name per channel, for example Red, Green, Blue.
    pub attrs: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemLevel {
    /// A cue using this fixture is refused or would send to the wrong place.
    Bad,
    Warn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub level: ProblemLevel,
    pub fixture_id: String,
    pub text: String,
}

fn lc(s: &str) -> String {
    s.trim().to_lowercase()
}

fn span(f: &Fixture) -> (u16, u16) {
    (f.address, f.address + (f.attrs.len().max(1) as u16) - 1)
}

/// One universe of a patch, slot by slot: which fixtures sit on each of the 512 channels.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UniverseMap {
    pub spec: UniverseSpec,
    /// Index into the patch of every fixture on slot `n + 1`, in patch order. Two or
    /// more entries mean a clash.
    pub slots: Vec<Vec<usize>>,
}

impl UniverseMap {
    /// Slots (1 to 512) where two or more fixtures overlap.
    pub fn clashes(&self) -> Vec<u16> {
        (0..512usize)
            .filter(|i| self.slots[*i].len() > 1)
            .map(|i| i as u16 + 1)
            .collect()
    }
    /// Slots used by at least one fixture.
    pub fn used(&self) -> usize {
        self.slots.iter().filter(|s| !s.is_empty()).count()
    }
}

/// The slot map of every universe a patch uses, ordered by protocol, universe and host.
/// Fixtures with an invalid universe or an address outside 1 to 512 are left out (they
/// are reported by [`validate`]); a footprint running past 512 is cut at slot 512.
pub fn universe_map(list: &[Fixture]) -> Vec<UniverseMap> {
    let mut by: BTreeMap<UniverseSpec, Vec<Vec<usize>>> = BTreeMap::new();
    for (i, f) in list.iter().enumerate() {
        if !f.spec.valid() || !(1..=512).contains(&f.address) {
            continue;
        }
        let slots = by
            .entry(f.spec.clone())
            .or_insert_with(|| vec![Vec::new(); 512]);
        let (a, b) = span(f);
        for n in a..=b.min(512) {
            slots[n as usize - 1].push(i);
        }
    }
    by.into_iter()
        .map(|(spec, slots)| UniverseMap { spec, slots })
        .collect()
}

/// First start address (1 to 512) of `width` free channels in `spec`'s universe, or `None`
/// when no gap fits. Only fixtures of the same universe count; invalid ones are ignored.
pub fn next_free(list: &[Fixture], spec: &UniverseSpec, width: u16) -> Option<u16> {
    if width == 0 || width > 512 {
        return None;
    }
    let mut taken = [false; 513];
    for f in list
        .iter()
        .filter(|f| &f.spec == spec && (1..=512).contains(&f.address))
    {
        let (a, b) = span(f);
        for n in a..=b.min(512) {
            taken[n as usize] = true;
        }
    }
    let mut run = 0u16;
    for n in 1..=512u16 {
        run = if taken[n as usize] { 0 } else { run + 1 };
        if run == width {
            return Some(n + 1 - width);
        }
    }
    None
}

/// Problems in a patch, in fixture order.
pub fn validate(list: &[Fixture]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut names: BTreeMap<String, Vec<&Fixture>> = BTreeMap::new();
    let mut add = |level, f: &Fixture, text: String| {
        let n = if f.name.is_empty() {
            "(sans nom)"
        } else {
            f.name.as_str()
        };
        out.push(Problem {
            level,
            fixture_id: f.id.clone(),
            text: format!("{n}\u{a0}: {text}"),
        });
    };
    for f in list {
        if f.name.trim().is_empty() {
            add(ProblemLevel::Bad, f, "n\u{2019}a pas de nom".into());
        } else if f.name.contains(['"', '=', ',', '.']) {
            add(
                ProblemLevel::Bad,
                f,
                "le nom ne peut pas contenir de guillemet, de signe =, de virgule ni de point"
                    .into(),
            );
        } else {
            names.entry(lc(&f.name)).or_default().push(f);
        }
        if !f.spec.valid() {
            add(
                ProblemLevel::Bad,
                f,
                format!("l\u{2019}univers {} est hors limites", f.spec.universe),
            );
        }
        if f.attrs.is_empty() {
            add(
                ProblemLevel::Bad,
                f,
                "n\u{2019}a aucun canal (donnez au moins un attribut, par exemple Dimmer)".into(),
            );
        } else if f.attrs.iter().any(|a| {
            a.is_empty() || a.contains(['"', '=', ',', '.']) || a.contains(char::is_whitespace)
        }) {
            add(ProblemLevel::Bad, f, "un nom d\u{2019}attribut est vide ou contient une espace, un guillemet, =, une virgule ou un point".into());
        } else {
            let mut seen: Vec<String> = f.attrs.iter().map(|a| lc(a)).collect();
            seen.sort();
            seen.dedup();
            if seen.len() != f.attrs.len() {
                add(
                    ProblemLevel::Bad,
                    f,
                    "deux attributs portent le m\u{ea}me nom".into(),
                );
            }
        }
        if f.address < 1 {
            add(
                ProblemLevel::Bad,
                f,
                "l\u{2019}adresse de d\u{e9}part va de 1 \u{e0} 512".into(),
            );
        } else if span(f).1 > 512 {
            add(
                ProblemLevel::Bad,
                f,
                format!("les canaux {}-{} d\u{e9}passent 512", span(f).0, span(f).1),
            );
        }
    }
    for list2 in names.values().filter(|v| v.len() > 1) {
        for f in list2 {
            add(
                ProblemLevel::Bad,
                f,
                format!("le nom est utilis\u{e9} {} fois", list2.len()),
            );
        }
    }
    for (i, a) in list.iter().enumerate() {
        for b in &list[i + 1..] {
            if a.spec != b.spec || a.address < 1 || b.address < 1 {
                continue;
            }
            let ((a0, a1), (b0, b1)) = (span(a), span(b));
            if a0 <= b1 && b0 <= a1 {
                let who = if b.name.is_empty() {
                    "(sans nom)"
                } else {
                    b.name.as_str()
                };
                add(
                    ProblemLevel::Warn,
                    a,
                    format!(
                        "chevauche \u{ab}\u{a0}{who}\u{a0}\u{bb} sur les canaux {}-{}",
                        a0.max(b0),
                        a1.min(b1)
                    ),
                );
            }
        }
    }
    out
}

/// Split on spaces and commas, keeping quoted names whole. `None` when a quote stays open.
fn tokens(text: &str) -> Option<Vec<String>> {
    let (mut out, mut cur, mut q) = (Vec::new(), String::new(), false);
    for ch in text.chars() {
        if ch == '"' {
            q = !q;
            cur.push(ch);
        } else if !q && (ch.is_whitespace() || ch == ',') {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(ch);
        }
    }
    if q {
        return None;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    Some(out)
}

/// What one cue sets on one universe.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub spec: UniverseSpec,
    pub levels: Levels,
}

/// Turn a cue's channel text into levels per universe. Plain channel numbers go
/// to `default`. One bad token refuses everything.
pub fn resolve(
    text: &str,
    patch: &[Fixture],
    default: &UniverseSpec,
) -> Result<Vec<Group>, ShowError> {
    let toks = tokens(text).ok_or(ShowError::OpenQuote)?;
    if toks.is_empty() {
        return Err(ShowError::NoChannels);
    }
    let mut groups: Vec<Group> = Vec::new();
    fn grp<'a>(g: &'a mut Vec<Group>, spec: &UniverseSpec) -> &'a mut Group {
        if let Some(i) = g.iter().position(|x| &x.spec == spec) {
            return &mut g[i];
        }
        g.push(Group {
            spec: spec.clone(),
            levels: Levels::new(),
        });
        g.last_mut().unwrap()
    }
    for t in &toks {
        let (target, value) = match t.rsplit_once('=') {
            Some((a, b)) => (a, Some(b)),
            None => (t.as_str(), None),
        };
        if value.is_none() || target.starts_with(|c: char| c.is_ascii_digit()) {
            let lv = channels::parse_channels(t)?;
            grp(&mut groups, default).levels.extend(lv);
            continue;
        }
        let value = value.unwrap_or_default();
        let (name, attr) = split_target(target).ok_or_else(|| ShowError::BadToken(t.clone()))?;
        let f = patch
            .iter()
            .find(|f| lc(&f.name) == lc(&name))
            .ok_or_else(|| ShowError::NoFixture(name.clone()))?;
        let same_name = patch.iter().filter(|x| lc(&x.name) == lc(&name)).count();
        if same_name > 1
            || validate(std::slice::from_ref(f))
                .iter()
                .any(|p| p.level == ProblemLevel::Bad)
        {
            return Err(ShowError::BadFixture(f.name.clone()));
        }
        let level = channels::parse_level(value).ok_or_else(|| ShowError::BadLevel(t.clone()))?;
        let idx: Vec<usize> = match attr {
            None => (0..f.attrs.len()).collect(),
            Some(a) => vec![
                f.attrs
                    .iter()
                    .position(|x| lc(x) == lc(&a))
                    .ok_or_else(|| ShowError::NoAttr {
                        fixture: f.name.clone(),
                        attr: a.clone(),
                        have: f.attrs.join(", "),
                    })?,
            ],
        };
        let g = grp(&mut groups, &f.spec);
        for i in idx {
            g.levels.insert(f.address + i as u16, level);
        }
    }
    Ok(groups)
}

/// `"Front Wash".Red` or `Front.Red` or `Front` into (name, attribute).
fn split_target(target: &str) -> Option<(String, Option<String>)> {
    if let Some(rest) = target.strip_prefix('"') {
        let (name, after) = rest.split_once('"')?;
        return match after {
            "" => Some((name.to_string(), None)),
            _ => after
                .strip_prefix('.')
                .filter(|a| !a.is_empty())
                .map(|a| (name.to_string(), Some(a.to_string()))),
        };
    }
    match target.split_once('.') {
        None if !target.is_empty() => Some((target.to_string(), None)),
        Some((n, a)) if !n.is_empty() && !a.is_empty() => {
            Some((n.to_string(), Some(a.to_string())))
        }
        _ => None,
    }
}

/// Which fixture owns channel `ch` on this universe, and which attribute. First match wins.
pub fn owner<'a>(
    patch: &'a [Fixture],
    spec: &UniverseSpec,
    ch: u16,
) -> Option<(&'a Fixture, &'a str)> {
    patch.iter().find_map(|f| {
        (f.spec == *spec
            && f.address >= 1
            && ch >= f.address
            && usize::from(ch - f.address) < f.attrs.len())
        .then(|| (f, f.attrs[usize::from(ch - f.address)].as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(u: u16) -> UniverseSpec {
        UniverseSpec {
            protocol: Protocol::Sacn,
            universe: u,
            host: String::new(),
        }
    }
    fn fx(id: &str, name: &str, u: u16, addr: u16, attrs: &[&str]) -> Fixture {
        Fixture {
            id: id.into(),
            name: name.into(),
            spec: spec(u),
            address: addr,
            attrs: attrs.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn next_free_finds_the_first_gap_that_fits() {
        let list = vec![
            fx("a", "A", 1, 1, &["x"; 10]),
            fx("b", "B", 1, 15, &["x"; 4]),
        ];
        let u = spec(1);
        assert_eq!(next_free(&list, &u, 4), Some(11));
        assert_eq!(next_free(&list, &u, 5), Some(19));
        assert_eq!(next_free(&list, &spec(2), 512), Some(1));
        assert_eq!(next_free(&list, &u, 495), None);
        assert_eq!(next_free(&list, &u, 0), None);
        assert_eq!(next_free(&[], &u, 513), None);
    }

    #[test]
    fn the_map_shows_footprints_and_clashes_per_universe() {
        let list = vec![
            fx("a", "Wash", 1, 1, &["R", "G", "B"]),
            fx("b", "Spot", 1, 3, &["Dimmer", "Pan"]),
            fx("c", "Bar", 2, 510, &["R", "G", "B", "W"]),
            fx("d", "Bad", 64000, 1, &["Dimmer"]),
            fx("e", "Zero", 1, 0, &["Dimmer"]),
        ];
        let maps = universe_map(&list);
        assert_eq!(maps.len(), 2);
        assert_eq!(maps[0].spec.universe, 1);
        assert_eq!(maps[0].clashes(), vec![3]);
        assert_eq!(maps[0].used(), 4);
        assert_eq!(maps[0].slots[2], vec![0, 1]);
        // A footprint past 512 is cut, not wrapped into the next universe.
        assert_eq!(maps[1].used(), 3);
        assert!(maps[1].clashes().is_empty());
        assert!(universe_map(&[]).is_empty());
    }
    fn patch() -> Vec<Fixture> {
        vec![
            fx("a", "Front Wash", 1, 1, &["Red", "Green", "Blue"]),
            fx("b", "Haze", 2, 10, &["Dimmer"]),
        ]
    }

    #[test]
    fn named_fixture_sets_all_or_one_attribute() {
        let g = resolve("\"Front Wash\"=full", &patch(), &spec(1)).unwrap();
        assert_eq!(g.len(), 1);
        assert_eq!(
            g[0].levels.values().copied().collect::<Vec<_>>(),
            vec![255, 255, 255]
        );
        let g = resolve("\"front wash\".red=50% haze=off", &patch(), &spec(1)).unwrap();
        assert_eq!(g.len(), 2);
        assert_eq!(g[0].levels[&1], 128);
        assert_eq!(g[1].spec.universe, 2);
        assert_eq!(g[1].levels[&10], 0);
    }

    #[test]
    fn plain_numbers_use_the_default_universe() {
        let g = resolve("5=255", &patch(), &spec(7)).unwrap();
        assert_eq!(g[0].spec.universe, 7);
    }

    #[test]
    fn refusals_name_the_problem() {
        assert_eq!(
            resolve("\"Front Wash=full", &patch(), &spec(1)),
            Err(ShowError::OpenQuote)
        );
        assert!(matches!(
            resolve("Nope=full", &patch(), &spec(1)),
            Err(ShowError::NoFixture(_))
        ));
        assert!(matches!(
            resolve("\"Front Wash\".White=full", &patch(), &spec(1)),
            Err(ShowError::NoAttr { .. })
        ));
        assert!(matches!(
            resolve("Haze=300", &patch(), &spec(1)),
            Err(ShowError::BadLevel(_))
        ));
        assert_eq!(resolve("", &patch(), &spec(1)), Err(ShowError::NoChannels));
        // A bad fixture in the patch is refused, never half sent.
        let bad = vec![fx("a", "Lamp", 1, 511, &["R", "G", "B"])];
        assert!(matches!(
            resolve("Lamp=full", &bad, &spec(1)),
            Err(ShowError::BadFixture(_))
        ));
        // A name used twice is ambiguous: refused, never the first match.
        let twice = vec![fx("a", "Lamp", 1, 1, &["D"]), fx("b", "lamp", 1, 5, &["D"])];
        assert!(matches!(
            resolve("Lamp=full", &twice, &spec(1)),
            Err(ShowError::BadFixture(_))
        ));
    }

    #[test]
    fn validate_finds_duplicates_overruns_and_overlaps() {
        let p = vec![
            fx("a", "Lamp", 1, 1, &["R", "G", "B"]),
            fx("b", "lamp", 1, 3, &["Dimmer"]),
            fx("c", "Edge", 1, 511, &["R", "G", "B"]),
            fx("d", "", 1, 1, &["X"]),
            fx("e", "Dup", 1, 20, &["A", "a"]),
        ];
        let v = validate(&p);
        let has = |id: &str, level: ProblemLevel, s: &str| {
            v.iter()
                .any(|x| x.fixture_id == id && x.level == level && x.text.contains(s))
        };
        assert!(has("a", ProblemLevel::Bad, "utilis\u{e9} 2 fois"));
        assert!(has("a", ProblemLevel::Warn, "chevauche"));
        assert!(has("c", ProblemLevel::Bad, "d\u{e9}passent 512"));
        assert!(has("d", ProblemLevel::Bad, "pas de nom"));
        assert!(has("e", ProblemLevel::Bad, "m\u{ea}me nom"));
        assert!(validate(&patch()).is_empty());
    }

    #[test]
    fn owner_finds_the_attribute() {
        let p = patch();
        let (f, a) = owner(&p, &spec(1), 2).unwrap();
        assert_eq!((f.name.as_str(), a), ("Front Wash", "Green"));
        assert!(owner(&p, &spec(1), 4).is_none());
        assert!(owner(&p, &spec(3), 1).is_none());
    }
}
