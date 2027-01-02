//! Compatibility findings for a gear model (ADR-0021 step 3).
//!
//! Every rule has an id and a version. A finding names its rule, so a report can say
//! which rule set produced it. Rules read only what the model states; a value that is
//! not stated is reported as unchecked, never filled in. A reviewer can accept a
//! finding with a reason: it then becomes `Accepted`, keeps its text, and carries the
//! reviewer's name, so nothing is hidden. The evaluation is pure and deterministic.

use cablepath_gear::{Dir, Gear};
use cablepath_rack::Racks;
use cablepath_signalflow::ports::{self, PortFinding};

pub const RULESET_VERSION: &str = "COMPAT-2027-01-01";

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Error,
    Warning,
    Information,
    /// A finding a reviewer accepted. Never shown as clean.
    Accepted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: &'static str,
    pub rule_version: u32,
    pub severity: Severity,
    /// Stable subject key, for example `patch:3` or `patch:3:mon.i`. Exceptions match on rule and subject.
    pub subject: String,
    pub message: String,
    /// Set when `severity` is `Accepted`.
    pub accepted_by: Option<Exception>,
}

/// A reviewer's decision to accept one finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exception {
    pub rule_id: String,
    pub subject: String,
    pub reviewer: String,
    pub reason: String,
    /// ISO date text typed by the reviewer's tool; stored as given.
    pub date: String,
}

fn f(rule_id: &'static str, severity: Severity, subject: String, message: String) -> Finding {
    Finding {
        rule_id,
        rule_version: 1,
        severity,
        subject,
        message,
        accepted_by: None,
    }
}

fn same(a: &str, b: &str) -> bool {
    let n = |s: &str| {
        s.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    n(a) == n(b)
}

/// Run every rule over the model and apply the reviewers' exceptions.
pub fn evaluate(g: &Gear, exceptions: &[Exception]) -> Vec<Finding> {
    let mut out = Vec::new();
    for pf in ports::audit(g) {
        out.push(match pf {
            PortFinding::UnknownEnd { patch, end } => f(
                "COMPAT-PORT-UNKNOWN",
                Severity::Error,
                format!("patch:{patch}"),
                format!("patch {patch} names {}.{} which does not exist", end.item, end.port),
            ),
            PortFinding::WrongDirection { patch } => f(
                "COMPAT-DIRECTION",
                Severity::Error,
                format!("patch:{patch}"),
                format!("patch {patch} runs from an input or into an output"),
            ),
            PortFinding::SignalMismatch { patch, from, to } => f(
                "COMPAT-SIGNAL",
                Severity::Error,
                format!("patch:{patch}"),
                format!("patch {patch} joins {from:?} to {to:?}"),
            ),
            PortFinding::SignalUnchecked { patch } => f(
                "COMPAT-SIGNAL-UNCHECKED",
                Severity::Information,
                format!("patch:{patch}"),
                format!("patch {patch}: signal text is missing or not recognised, so it was not compared"),
            ),
            PortFinding::AdapterNeeded { patch, from, to } => f(
                "COMPAT-ADAPTER",
                Severity::Warning,
                format!("patch:{patch}"),
                format!("patch {patch} joins {from:?} to {to:?} and lists no adapter"),
            ),
            PortFinding::PortReused { end, patches } => f(
                "COMPAT-PORT-REUSED",
                Severity::Error,
                format!("port:{}.{}", end.item, end.port),
                format!("{}.{} is used by patches {patches:?}", end.item, end.port),
            ),
        });
    }
    // Picture resolution: compare only when the destination input states its own and the
    // source's resolution can be followed. Nothing stated means nothing compared.
    for (i, p) in g.patches.iter().enumerate() {
        let Some(dest) = g.item(&p.to.item).and_then(|it| {
            let (_, port) = it.port(&p.to.port)?;
            (port.dir != Dir::Out).then(|| it.port_info.get(&p.to.port))
        }) else {
            continue;
        };
        let want = dest.map(|d| d.resolution.as_str()).unwrap_or("");
        if want.is_empty() {
            continue;
        }
        if let Some(have) = g.resolution_at(&p.from.item, &p.from.port)
            && !same(&have, want)
        {
            out.push(f(
                "COMPAT-RESOLUTION",
                Severity::Warning,
                format!("patch:{i}"),
                format!("patch {i} carries {have} into an input stated as {want}"),
            ));
        }
    }
    finish(out, exceptions)
}

/// Rack rules, on top of [`evaluate`]: the rack planner's own findings (overlap, out of range)
/// and a height check against the rack height the device record states. Nothing stated means
/// nothing compared.
pub fn evaluate_racks(g: &Gear, racks: &Racks, exceptions: &[Exception]) -> Vec<Finding> {
    let mut out = evaluate(g, &[]);
    for rf in racks.check(g) {
        let severity = match rf.severity {
            cablepath_rack::Severity::Error => Severity::Error,
            cablepath_rack::Severity::Warning => Severity::Warning,
        };
        out.push(f(
            "COMPAT-RACK",
            severity,
            format!("rack:{}:{}", rf.rack, rf.placements.join(",")),
            rf.message,
        ));
    }
    for r in &racks.racks {
        for pl in &r.placements {
            let cablepath_rack::Content::Device(item) = &pl.content else {
                continue;
            };
            let stated = g
                .item(item)
                .and_then(|it| it.physical.as_ref())
                .and_then(|p| p.rack_u);
            if let Some(u) = stated
                && u != pl.height
            {
                out.push(f(
                    "COMPAT-RACK-U",
                    Severity::Warning,
                    format!("rack:{}:{}", r.id, pl.id),
                    format!(
                        "{item} is stated as {u} U but occupies {} U in rack {}",
                        pl.height, r.id
                    ),
                ));
            }
        }
    }
    for r in &racks.racks {
        rack_limits(g, r, &mut out);
    }
    finish(out, exceptions)
}

/// Weight, depth and rear clearance of one rack, from the figures that are stated. A rack or
/// device figure that is not stated is never compared; a total with unstated weights is
/// reported as a lower bound.
fn rack_limits(g: &Gear, r: &cablepath_rack::Rack, out: &mut Vec<Finding>) {
    let mut total_g: u64 = 0;
    let mut unknown: Vec<&str> = Vec::new();
    let mut total_w: u64 = 0;
    let mut unknown_w: Vec<&str> = Vec::new();
    for pl in &r.placements {
        let cablepath_rack::Content::Device(item) = &pl.content else {
            continue;
        };
        let phys = g.item(item).and_then(|it| it.physical.as_ref());
        match g
            .item(item)
            .and_then(|it| it.power.as_ref())
            .and_then(|p| p.draw_w)
        {
            Some(w) => total_w += u64::from(w),
            None => unknown_w.push(item),
        }
        match phys.and_then(|p| p.weight_g) {
            Some(w) => total_g += u64::from(w),
            None => unknown.push(item),
        }
        if let (Some(space), Some(c)) = (r.front_space_mm, phys.and_then(|p| p.clearance_front_mm))
            && c > space
        {
            out.push(f(
                "COMPAT-RACK-FRONT",
                Severity::Warning,
                format!("rack:{}:{}", r.id, pl.id),
                format!(
                    "{item} needs {c} mm in front of it, only {space} mm are free in front of rack {}",
                    r.id
                ),
            ));
        }
        let (Some(rack_d), Some(p)) = (r.depth_mm, phys) else {
            continue;
        };
        if let Some(d) = p.depth_mm {
            let subject = format!("rack:{}:{}", r.id, pl.id);
            if d > rack_d {
                out.push(f(
                    "COMPAT-RACK-DEPTH",
                    Severity::Error,
                    subject,
                    format!("{item} is {d} mm deep, rack {} is {rack_d} mm deep", r.id),
                ));
            } else if let Some(c) = p.clearance_rear_mm
                && d + c > rack_d
            {
                out.push(f(
                    "COMPAT-RACK-CLEARANCE",
                    Severity::Warning,
                    subject,
                    format!(
                        "{item} needs {c} mm behind it, only {} mm are left in rack {}",
                        rack_d - d,
                        r.id
                    ),
                ));
            }
        }
    }
    if let Some(max) = r.max_power_w {
        let subject = format!("rack:{}", r.id);
        if total_w > u64::from(max) {
            out.push(f(
                "COMPAT-RACK-POWER",
                Severity::Error,
                subject,
                format!(
                    "rack {} draws at least {total_w} W, its limit is {max} W",
                    r.id
                ),
            ));
        } else if !unknown_w.is_empty() {
            out.push(f(
                "COMPAT-RACK-POWER",
                Severity::Information,
                subject,
                format!(
                    "rack {}: {total_w} W of {max} W counted, {} without a stated draw ({})",
                    r.id,
                    unknown_w.len(),
                    unknown_w.join(", ")
                ),
            ));
        }
    }
    let Some(max) = r.max_load_g else { return };
    let subject = format!("rack:{}", r.id);
    if total_g > u64::from(max) {
        out.push(f(
            "COMPAT-RACK-WEIGHT",
            Severity::Error,
            subject,
            format!(
                "rack {} carries at least {total_g} g, its limit is {max} g",
                r.id
            ),
        ));
    } else if !unknown.is_empty() {
        out.push(f(
            "COMPAT-RACK-WEIGHT",
            Severity::Information,
            subject,
            format!(
                "rack {}: {total_g} g of {max} g counted, {} without a stated weight ({})",
                r.id,
                unknown.len(),
                unknown.join(", ")
            ),
        ));
    }
}

fn finish(mut out: Vec<Finding>, exceptions: &[Exception]) -> Vec<Finding> {
    out.sort_by(|a, b| {
        (a.severity, a.rule_id, &a.subject).cmp(&(b.severity, b.rule_id, &b.subject))
    });
    for finding in &mut out {
        if let Some(e) = exceptions
            .iter()
            .find(|e| e.rule_id == finding.rule_id && e.subject == finding.subject)
        {
            finding.severity = Severity::Accepted;
            finding.accepted_by = Some(e.clone());
        }
    }
    out
}

/// Whether anything is still an error after exceptions.
pub fn has_errors(findings: &[Finding]) -> bool {
    findings.iter().any(|x| x.severity == Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_gear::{End, Item, Module, Patch, Port, PortInfo};

    fn item(id: &str, ports: &[(&str, &str, Dir)]) -> Item {
        Item {
            id: id.into(),
            name: id.into(),
            modules: vec![Module {
                id: "m".into(),
                name: "m".into(),
                ports: ports
                    .iter()
                    .map(|(p, s, d)| Port {
                        id: (*p).into(),
                        label: (*p).into(),
                        signal: (*s).into(),
                        dir: *d,
                        connector: String::new(),
                    })
                    .collect(),
            }],
            ..Default::default()
        }
    }
    fn patch(a: &str, b: &str) -> Patch {
        let e = |s: &str| {
            let (i, p) = s.split_once('.').unwrap();
            End {
                item: i.into(),
                port: p.into(),
            }
        };
        Patch {
            from: e(a),
            to: e(b),
            cable: String::new(),
            adapter: String::new(),
        }
    }
    fn res(r: &str) -> PortInfo {
        PortInfo {
            resolution: r.into(),
            ..Default::default()
        }
    }
    fn model() -> Gear {
        let mut cam = item("cam", &[("o", "SDI", Dir::Out)]);
        cam.port_info.insert("o".into(), res("1920x1080"));
        let mut mon = item("mon", &[("i", "SDI", Dir::In), ("j", "HDMI", Dir::In)]);
        mon.port_info.insert("i".into(), res("3840x2160"));
        Gear {
            items: vec![cam, mon],
            patches: vec![patch("cam.o", "mon.i")],
            ..Default::default()
        }
    }

    #[test]
    fn resolution_mismatch_is_a_warning_and_stated_only() {
        let f = evaluate(&model(), &[]);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].rule_id, "COMPAT-RESOLUTION");
        assert_eq!(f[0].severity, Severity::Warning);
        let mut g = model();
        g.items[1].port_info.clear();
        assert!(evaluate(&g, &[]).is_empty());
        let mut g = model();
        g.items[1].port_info.insert("i".into(), res("1920 x 1080"));
        assert!(evaluate(&g, &[]).is_empty());
    }

    #[test]
    fn port_audit_findings_map_to_severities() {
        let mut g = model();
        g.patches.push(patch("cam.o", "mon.j"));
        let f = evaluate(&g, &[]);
        assert!(
            f.iter()
                .any(|x| x.rule_id == "COMPAT-SIGNAL" && x.severity == Severity::Error)
        );
        assert!(has_errors(&f));
        assert_eq!(f[0].severity, Severity::Error, "errors sort first");
    }

    #[test]
    fn exception_accepts_with_reviewer_and_keeps_the_text() {
        let ex = Exception {
            rule_id: "COMPAT-RESOLUTION".into(),
            subject: "patch:0".into(),
            reviewer: "TD".into(),
            reason: "scaler in the chain".into(),
            date: "2027-01-01".into(),
        };
        let f = evaluate(&model(), &[ex.clone()]);
        assert_eq!(f[0].severity, Severity::Accepted);
        assert_eq!(f[0].accepted_by, Some(ex));
        assert!(f[0].message.contains("3840x2160"));
        assert!(!has_errors(&f));
    }

    #[test]
    fn rack_height_mismatch_and_planner_findings() {
        use cablepath_gear::Physical;
        use cablepath_rack::{Content, Face, Placement};
        let mut g = model();
        g.items[1].physical = Some(Physical {
            rack_u: Some(2),
            ..Default::default()
        });
        let mut racks = Racks::default();
        racks.add_rack("R1", "R1", 10).unwrap();
        let pl = |id: &str, ru| Placement {
            id: id.into(),
            content: Content::Device("mon".into()),
            face: Face::Front,
            ru,
            height: 1,
            parts: 1,
            slot: 0,
        };
        racks.racks[0].placements = vec![pl("a", 1), pl("b", 1)];
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(
            f.iter()
                .any(|x| x.rule_id == "COMPAT-RACK-U" && x.severity == Severity::Warning)
        );
        assert!(f.iter().any(|x| x.rule_id == "COMPAT-RACK"));
        g.items[1].physical = None;
        assert!(
            !evaluate_racks(&g, &racks, &[])
                .iter()
                .any(|x| x.rule_id == "COMPAT-RACK-U")
        );
    }

    #[test]
    fn rack_weight_depth_and_clearance_use_only_stated_figures() {
        use cablepath_gear::Physical;
        use cablepath_rack::{Content, Face, Placement};
        let mut g = model();
        g.items[1].physical = Some(Physical {
            weight_g: Some(6000),
            depth_mm: Some(500),
            clearance_rear_mm: Some(100),
            ..Default::default()
        });
        let mut racks = Racks::default();
        racks.add_rack("R1", "R1", 10).unwrap();
        racks.racks[0].placements = vec![Placement {
            id: "a".into(),
            content: Content::Device("mon".into()),
            face: Face::Front,
            ru: 1,
            height: 1,
            parts: 1,
            slot: 0,
        }];
        let has = |f: &[Finding], id: &str, s: Severity| {
            f.iter().any(|x| x.rule_id == id && x.severity == s)
        };
        // Nothing stated on the rack: nothing compared.
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(
            !f.iter()
                .any(|x| x.rule_id.starts_with("COMPAT-RACK-") && x.rule_id != "COMPAT-RACK-U")
        );
        // Over the load, too deep for the rack.
        racks.set_limits("R1", Some(400), Some(5000)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-WEIGHT", Severity::Error));
        assert!(has(&f, "COMPAT-RACK-DEPTH", Severity::Error));
        // Fits, but not the rear clearance.
        racks.set_limits("R1", Some(550), Some(9000)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-CLEARANCE", Severity::Warning));
        assert!(!f.iter().any(|x| x.rule_id == "COMPAT-RACK-WEIGHT"));
        // An unstated weight is a lower bound, said so, never zero-filled silently.
        g.items[1].physical.as_mut().unwrap().weight_g = None;
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-WEIGHT", Severity::Information));
        // Front clearance: only compared when the rack states its free front space.
        g.items[1].physical.as_mut().unwrap().clearance_front_mm = Some(800);
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(!f.iter().any(|x| x.rule_id == "COMPAT-RACK-FRONT"));
        racks.set_front_space("R1", Some(600)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-FRONT", Severity::Warning));
        racks.set_front_space("R1", Some(900)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(!f.iter().any(|x| x.rule_id == "COMPAT-RACK-FRONT"));
        assert!(racks.set_front_space("R1", Some(0)).is_err());
        assert!(racks.set_front_space("nope", None).is_err());
        // Power: over the feed is an error; an unstated draw is a lower bound, said so.
        g.items[1].power = Some(cablepath_gear::PowerSpec {
            draw_w: Some(900),
            ..Default::default()
        });
        racks.set_max_power("R1", Some(500)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-POWER", Severity::Error));
        racks.set_max_power("R1", Some(2000)).unwrap();
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(
            !f.iter()
                .any(|x| x.rule_id == "COMPAT-RACK-POWER" && x.severity == Severity::Error)
        );
        g.items[1].power = None;
        let f = evaluate_racks(&g, &racks, &[]);
        assert!(has(&f, "COMPAT-RACK-POWER", Severity::Information));
        assert!(racks.set_max_power("R1", Some(0)).is_err());
        assert!(racks.set_max_power("nope", None).is_err());
        assert!(racks.set_limits("R1", Some(0), None).is_err());
        assert!(racks.set_limits("nope", None, None).is_err());
    }

    #[test]
    fn exception_for_another_subject_changes_nothing() {
        let ex = Exception {
            rule_id: "COMPAT-RESOLUTION".into(),
            subject: "patch:9".into(),
            reviewer: "TD".into(),
            reason: "x".into(),
            date: "d".into(),
        };
        assert_eq!(evaluate(&model(), &[ex])[0].severity, Severity::Warning);
    }
}
