//! Signal flow: which device feeds which, over which cable, and whether the
//! measured cable is inside the limit of its signal type.
//!
//! Lengths are integer µm from the takeoff. Limits are **data supplied by the
//! caller** (from a manufacturer sheet or the project); this crate has no
//! built-in limit, so no figure is ever invented. A cable with no measured
//! length is reported as unmeasured, never checked against a guess.

pub mod ports;

use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
}

/// One cable run from an output of one device to an input of another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub cable_id: String,
    pub from: String,
    pub to: String,
    /// Signal type label, for example "HDMI". Compared as given.
    pub signal: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Finding {
    /// A link names a device that is not in the list.
    UnknownDevice { cable_id: String, device: String },
    /// No limit was supplied for this signal type: nothing is checked.
    NoLimit { cable_id: String, signal: String },
    /// The cable has no measured length yet.
    Unmeasured { cable_id: String },
    /// Measured length is above the supplied limit (both in µm).
    OverLimit {
        cable_id: String,
        length_um: i64,
        max_um: i64,
    },
}

/// `lengths_um`: cable id to measured length. `limits_um`: signal to maximum.
pub fn check(
    devices: &[Device],
    links: &[Link],
    lengths_um: &BTreeMap<String, i64>,
    limits_um: &BTreeMap<String, i64>,
) -> Vec<Finding> {
    let known = |id: &str| devices.iter().any(|d| d.id == id);
    let mut out = Vec::new();
    for l in links {
        for end in [&l.from, &l.to] {
            if !known(end) {
                out.push(Finding::UnknownDevice {
                    cable_id: l.cable_id.clone(),
                    device: end.clone(),
                });
            }
        }
        let Some(&max_um) = limits_um.get(&l.signal) else {
            out.push(Finding::NoLimit {
                cable_id: l.cable_id.clone(),
                signal: l.signal.clone(),
            });
            continue;
        };
        match lengths_um.get(&l.cable_id) {
            None => out.push(Finding::Unmeasured {
                cable_id: l.cable_id.clone(),
            }),
            Some(&length_um) if length_um > max_um => out.push(Finding::OverLimit {
                cable_id: l.cable_id.clone(),
                length_um,
                max_um,
            }),
            Some(_) => {}
        }
    }
    out
}

/// Metres typed as "15", "15.5" or "15,5" (up to 6 decimals) to integer µm.
/// `None` for anything else, zero or negative included.
pub fn parse_metres_um(s: &str) -> Option<i64> {
    let s = s.trim().replace(',', ".");
    let (whole, frac) = s.split_once('.').unwrap_or((&s, ""));
    let digits = |x: &str| x.bytes().all(|b| b.is_ascii_digit());
    if whole.is_empty() && frac.is_empty() || !digits(whole) || !digits(frac) || frac.len() > 6 {
        return None;
    }
    let w: i64 = if whole.is_empty() {
        0
    } else {
        whole.parse().ok()?
    };
    let f: i64 = if frac.is_empty() {
        0
    } else {
        format!("{frac:0<6}").parse().ok()?
    };
    let um = w.checked_mul(1_000_000)?.checked_add(f)?;
    (um > 0).then_some(um)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(id: &str) -> Device {
        Device {
            id: id.into(),
            name: id.into(),
        }
    }
    fn link(c: &str, a: &str, b: &str, s: &str) -> Link {
        Link {
            cable_id: c.into(),
            from: a.into(),
            to: b.into(),
            signal: s.into(),
        }
    }

    #[test]
    fn reports_over_limit_unmeasured_no_limit_and_unknown_device() {
        let devices = [dev("cam"), dev("sw")];
        let links = [
            link("C1", "cam", "sw", "X"),    // within
            link("C2", "cam", "sw", "X"),    // over
            link("C3", "cam", "sw", "X"),    // unmeasured
            link("C4", "cam", "sw", "Y"),    // no limit for Y
            link("C5", "cam", "ghost", "X"), // unknown device
        ];
        let lengths = BTreeMap::from([
            ("C1".to_string(), 5_000_000),
            ("C2".to_string(), 15_000_001),
            ("C4".to_string(), 1),
        ]);
        let limits = BTreeMap::from([("X".to_string(), 15_000_000)]);
        let f = check(&devices, &links, &lengths, &limits);
        assert!(f.contains(&Finding::OverLimit {
            cable_id: "C2".into(),
            length_um: 15_000_001,
            max_um: 15_000_000
        }));
        assert!(f.contains(&Finding::Unmeasured {
            cable_id: "C3".into()
        }));
        assert!(f.contains(&Finding::NoLimit {
            cable_id: "C4".into(),
            signal: "Y".into()
        }));
        assert!(f.contains(&Finding::UnknownDevice {
            cable_id: "C5".into(),
            device: "ghost".into()
        }));
        assert!(
            !f.iter()
                .any(|x| matches!(x, Finding::OverLimit { cable_id, .. } if cable_id == "C1"))
        );
        // exactly at the limit is allowed
        let at = check(
            &devices,
            &[link("C6", "cam", "sw", "X")],
            &BTreeMap::from([("C6".to_string(), 15_000_000)]),
            &limits,
        );
        assert!(at.is_empty());
    }

    #[test]
    fn metres_text_becomes_exact_um() {
        assert_eq!(parse_metres_um("15"), Some(15_000_000));
        assert_eq!(parse_metres_um(" 15,5 "), Some(15_500_000));
        assert_eq!(parse_metres_um("0.000001"), Some(1));
        assert_eq!(parse_metres_um(".5"), Some(500_000));
        for bad in ["", "0", "-1", "1.0000001", "abc", "1.2.3", "1e3", "."] {
            assert_eq!(parse_metres_um(bad), None, "{bad}");
        }
    }
}
