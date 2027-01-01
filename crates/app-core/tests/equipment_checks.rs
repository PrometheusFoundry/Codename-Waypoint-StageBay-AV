//! Equipment checks through the app layer: findings sorted worst first and the
//! downstream list of a device. Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_gear::{Dir, End, Gear, Port};

fn port(id: &str, dir: Dir) -> Port {
    Port {
        id: id.into(),
        label: id.into(),
        signal: "XLR analog".into(),
        dir,
        connector: "XLR".into(),
    }
}

fn open() -> ProjectWorkspace {
    let dir = std::env::temp_dir().join(format!(
        "cpav-chk-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    ProjectWorkspace::create(&dir.join("show.cablepath")).unwrap()
}

#[test]
fn an_empty_project_has_no_findings_and_no_dependencies() {
    let w = open();
    let c = w.equipment_checks().unwrap();
    assert_eq!((c.devices, c.patches), (0, 0));
    assert!(c.findings.is_empty() && c.dependencies.is_empty());
    assert!(c.ruleset.starts_with("COMPAT-"));
}

#[test]
fn a_patch_puts_its_cable_downstream_of_both_devices_and_findings_sort_worst_first() {
    let mut w = open();
    let mut g = Gear::default();
    g.add_item("mic", "Micro").unwrap();
    g.add_item("mix", "Console").unwrap();
    g.add_module("mic", "Sortie", vec![port("out", Dir::Out)])
        .unwrap();
    g.add_module("mix", "Entrées", vec![port("in 1", Dir::In)])
        .unwrap();
    g.add_patch(
        End {
            item: "mic".into(),
            port: "out".into(),
        },
        End {
            item: "mix".into(),
            port: "in 1".into(),
        },
        "C-12",
    )
    .unwrap();
    w.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    let c = w.equipment_checks().unwrap();
    assert_eq!((c.devices, c.patches), (2, 1));
    let mic = c
        .dependencies
        .iter()
        .find(|d| d.device_id == "mic")
        .unwrap();
    assert!(
        mic.downstream
            .iter()
            .any(|l| l.starts_with("Patch 1: mic.out -> mix.in 1")),
        "{mic:?}"
    );
    assert!(mic.downstream.contains(&"Cable C-12".to_string()));
    // findings are ordered error, warning, information, accepted
    let rank = |s: &str| {
        ["error", "warning", "information", "accepted"]
            .iter()
            .position(|x| *x == s)
            .unwrap()
    };
    assert!(
        c.findings
            .windows(2)
            .all(|p| rank(&p[0].severity) <= rank(&p[1].severity))
    );
}
