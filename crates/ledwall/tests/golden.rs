//! Golden tests. Expected values are derived by hand from the published rules
//! (see each comment), not read back from the code under test. Synthetic
//! fixtures only.

use cablepath_ledwall::catalog::{panel_named, processor_named};
use cablepath_ledwall::routing;
use cablepath_ledwall::*;

fn proc(id: u32, name: &str, number: &str, distros: u32) -> Processor {
    Processor {
        id,
        name: format!("Processor {number}"),
        number: number.into(),
        spec: processor_named(name).expect("catalog"),
        input_w: 3840,
        input_h: 2160,
        distros,
        auto_distros: false,
        backup: false,
        port_pixels_override: 0,
        receiving_card: String::new(),
        use_fiber: false,
        fiber_backup: false,
        source: None,
        source_output: 0,
    }
}

/// One SX40 (2 XDs) driving a 16x8 wall of 192x192-px, 500 mm, 120 W panels.
fn starter() -> LedProject {
    let panel = panel_named("Unilumin UPAD IV 2.6").expect("panel");
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    let mut p = LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel],
        walls: vec![wall],
        processors: vec![proc(1, "Tessera SX40", "1", 2)],
        ..Default::default()
    };
    p.processors[0].input_w = 4096;
    p
}

#[test]
fn starter_is_fully_connected() {
    let p = starter();
    let rep = analyze(&p);
    let wr = &rep.walls[&0];
    assert_eq!(wr.panel_count, 128);
    // 525,000 px per port / (192*192 = 36,864) = 14.2 -> 14
    assert_eq!(wr.data_cap, 14);
    // 208 V * 20 A * 80% = 3328 W / 120 W = 27.7 -> 27
    assert_eq!(wr.power_cap, 27);
    assert_eq!(
        wr.data_runs.iter().map(|r| r.cells.len()).sum::<usize>(),
        128
    );
    assert_eq!(
        wr.power_runs.iter().map(|r| r.cells.len()).sum::<usize>(),
        128
    );
    // 16 columns of 8: balanced fill gives ceil(128/14)=10 runs of ceil(128/10)=13 or fewer.
    assert_eq!(wr.data_runs.len(), 10);
    assert_eq!(wr.power_runs.len(), 5);
    assert_eq!(rep.error_count(), 0, "{:?}", rep.findings);
}

#[test]
fn resolution_size_weight_and_power_totals() {
    let rep = analyze(&starter());
    let wr = &rep.walls[&0];
    assert_eq!((wr.res_w, wr.res_h), (3072, 1536));
    assert_eq!(wr.pixels, 128 * 192 * 192);
    assert_eq!(wr.width.um(), 16 * 500_000); // 8.000 m
    assert_eq!(wr.height.um(), 8 * 500_000); // 4.000 m
    assert_eq!(wr.grams, 128 * 6_300); // 806.4 kg
    assert_eq!(wr.w_max, 128 * 120);
    assert_eq!(wr.w_avg, 128 * 40);
    assert_eq!(rep.totals.panels, 128);
    assert_eq!(rep.totals.grams, 806_400);
    // 5120 W average * 3.412 = 17,469.44 -> 17,470 BTU/h
    assert_eq!(rep.totals.btu_per_hour(), 17_470);
}

#[test]
fn port_labels_use_house_convention() {
    let mut pr = proc(1, "Tessera SX40", "1", 2);
    assert_eq!(pr.port_label(0), "1A-1");
    assert_eq!(pr.port_label(12), "1B-3");
    pr.spec = processor_named("COEX MX30").unwrap();
    assert_eq!(pr.port_label(2), "1-P3");
}

#[test]
fn over_capacity_names_the_next_distro() {
    let mut p = starter();
    p.walls[0].cols = 40;
    p.walls[0].rows = 12; // 480 panels -> ceil(480/14)=35 ports; 2 XDs give 20
    let rep = analyze(&p);
    assert!(
        rep.findings.iter().any(|f| matches!(&f.kind, FindingKind::NeedsMorePorts { needed: 35, available: 20, add_distro: Some(d) } if d == "1C") && f.level == Level::Error),
        "{:?}",
        rep.findings
    );
    p.processors[0].auto_distros = true;
    let fixed = analyze(&p);
    assert!(
        !fixed
            .findings
            .iter()
            .any(|f| matches!(f.kind, FindingKind::NeedsMorePorts { .. }))
    );
}

#[test]
fn every_preset_covers_every_panel_once() {
    let mut wall = starter().walls[0].clone();
    wall.disabled = [Cell::new(0, 7), Cell::new(15, 7)].into_iter().collect();
    for preset in PatternPreset::ALL {
        for chunk in Chunking::ALL {
            let pat = RunPattern {
                preset,
                chunk,
                ..Default::default()
            };
            let runs = routing::generate(&wall, 14, &pat);
            let all: Vec<Cell> = runs.iter().flatten().copied().collect();
            let uniq: std::collections::BTreeSet<Cell> = all.iter().copied().collect();
            assert_eq!(
                all.len(),
                wall.panel_count() as usize,
                "{preset:?} {chunk:?}"
            );
            assert_eq!(uniq.len(), all.len(), "{preset:?} {chunk:?} duplicates");
            assert!(
                runs.iter().all(|r| r.len() <= 14),
                "{preset:?} {chunk:?} over cap"
            );
        }
    }
}

#[test]
fn snake_goes_up_then_down() {
    let wall = Wall::new("W", 0, 2, 3);
    let pat = RunPattern {
        preset: PatternPreset::SnakeV,
        chunk: Chunking::Fill,
        ..Default::default()
    };
    let runs = routing::generate(&wall, 100, &pat);
    let want: Vec<Cell> = [(0, 0), (0, 1), (0, 2), (1, 2), (1, 1), (1, 0)]
        .iter()
        .map(|&(c, r)| Cell::new(c, r))
        .collect();
    assert_eq!(runs, vec![want]);
}

#[test]
fn flown_wall_starts_top_left() {
    let mut wall = Wall::new("W", 0, 2, 3);
    wall.flown = true;
    let pat = RunPattern {
        preset: PatternPreset::SnakeV,
        chunk: Chunking::Fill,
        ..Default::default()
    };
    assert_eq!(routing::generate(&wall, 100, &pat)[0][0], Cell::new(0, 2));
}

#[test]
fn center_out_runs_start_at_the_middle() {
    let wall = Wall::new("W", 0, 4, 1);
    let pat = RunPattern {
        preset: PatternPreset::CenterH,
        chunk: Chunking::Fill,
        ..Default::default()
    };
    let runs = routing::generate(&wall, 100, &pat);
    let cols: Vec<Vec<u32>> = runs
        .iter()
        .map(|r| r.iter().map(|c| c.c).collect())
        .collect();
    assert_eq!(cols, vec![vec![1, 0], vec![2, 3]]);
}

#[test]
fn mode_override_sets_port_capacity() {
    let mut p = starter();
    p.processors = vec![proc(1, "NovaPro UHD", "1", 0)];
    p.processors[0].spec.mode_overrides.push(PortModeOverride {
        frame_rate_mhz: Some(120_000),
        bit_depth: Some(8),
        receiving_card: String::new(),
        port_pixels: 200_000,
    });
    p.settings.frame_rate_mhz = 120_000;
    let proc0 = &p.processors[0];
    assert_eq!(port_capacity(&p, Some(proc0)), 200_000);
    // No matching override: 650,000 * 60 / 120 = 325,000.
    p.settings.frame_rate_mhz = 120_000;
    p.settings.bit_depth = 12;
    // UHD built-in 10/12-bit override is 60 Hz only, so 120 Hz 12-bit halves 325,000.
    assert_eq!(port_capacity(&p, Some(&p.processors[0])), 162_500);
    // UHD at 60 Hz 10-bit uses the built-in override as-is.
    p.settings.frame_rate_mhz = 60_000;
    p.settings.bit_depth = 10;
    assert_eq!(port_capacity(&p, Some(&p.processors[0])), 320_000);
    // No processor: 650,000 px at 60 Hz.
    assert_eq!(port_capacity(&p, None), 650_000);
}

#[test]
fn two_fers_and_socapex() {
    let mut p = starter();
    p.walls[0].power.pattern.fer = Some(2);
    p.settings.socapex = true;
    let rep = analyze(&p);
    let wr = &rep.walls[&0];
    // 27 panels fit a circuit; a 2-fer splits it into legs of 27/2 = 13.
    assert_eq!((wr.fer, wr.leg_cap), (2, 13));
    assert!(
        wr.power_runs
            .iter()
            .all(|r| r.cells.len() <= 26 && r.legs.iter().all(|l| l.len() <= 13))
    );
    assert_eq!(
        wr.power_runs.iter().map(|r| r.cells.len()).sum::<usize>(),
        128
    );
    assert_eq!(wr.power_runs[0].leg_label(1), "MW-C1b");
    assert_eq!(wr.power_runs[0].soca.as_deref(), Some("MW-S1 \u{b7} 1"));
    assert_eq!(rep.error_count(), 0, "{:?}", rep.findings);
}

#[test]
fn three_phase_balances_round_robin_and_totals_add_up() {
    let rep = analyze(&starter());
    let wr = &rep.walls[&0];
    let phases: Vec<&str> = wr
        .power_runs
        .iter()
        .map(|r| r.phase.as_deref().unwrap())
        .collect();
    assert_eq!(phases, ["L1-L2", "L2-L3", "L3-L1", "L1-L2", "L2-L3"]);
    // Every circuit loads two lines, so line totals sum to twice the circuit total.
    let circuits: u64 = wr.power_runs.iter().map(|r| r.milliamps).sum();
    assert_eq!(
        rep.totals.line_milliamps.values().sum::<u64>(),
        2 * circuits
    );
}

#[test]
fn custom_run_errors_are_reported() {
    let mut p = starter();
    let w = &mut p.walls[0];
    w.data.custom = true;
    // One run of 15 panels (cap 14), leaving the rest unconnected, with one panel doubled.
    let run: Vec<Cell> = (0..15).map(|c| Cell::new(c, 0)).collect();
    w.data.runs = vec![
        Run {
            cells: run.clone(),
            port: None,
        },
        Run {
            cells: vec![Cell::new(0, 0)],
            port: None,
        },
    ];
    let rep = analyze(&p);
    let kinds: Vec<&FindingKind> = rep.findings.iter().map(|f| &f.kind).collect();
    assert!(kinds.iter().any(|k| matches!(
        k,
        FindingKind::RunTooLong {
            run: 0,
            count: 15,
            max: 14
        }
    )));
    assert!(
        kinds
            .iter()
            .any(|k| matches!(k, FindingKind::Unconnected { count: 113 }))
    );
    assert!(
        kinds
            .iter()
            .any(|k| matches!(k, FindingKind::Duplicated { count: 1 }))
    );
}

#[test]
fn canvas_checks_outside_and_overlap() {
    let mut p = starter();
    p.walls[0].canvas_x = 2000; // 2000 + 3072 > 4096
    let rep = analyze(&p);
    assert!(
        rep.findings
            .iter()
            .any(|f| matches!(f.kind, FindingKind::CanvasOutside { .. }))
    );
    p.walls[0].canvas_x = 0;
    let mut second = p.walls[0].clone();
    second.name = "Mirror".into();
    second.canvas_x = 0;
    p.walls.push(second);
    let rep = analyze(&p);
    assert!(rep.findings.iter().any(|f| matches!(
        f.kind,
        FindingKind::CanvasOverlap { other_wall: 1 }
    ) && f.level == Level::Warning));
}

#[test]
fn backup_halves_ports_and_labels_backfeed() {
    let mut p = starter();
    p.processors = vec![proc(1, "NovaPro UHD", "1", 0)];
    p.processors[0].backup = true;
    let rep = analyze(&p);
    let pr = &rep.processors[&1];
    assert_eq!((pr.ports_available, pr.hard_max), (8, 8));
    // First run is on 1-P1; its backfeed is 8 ports later (UHD has 16 direct ports).
    let wr = &rep.walls[&0];
    assert_eq!(wr.data_runs[0].label, "1-P1");
    assert_eq!(wr.data_runs[0].backfeed_label.as_deref(), Some("1-P9"));
}

#[test]
fn unassigned_wall_warns_and_label_codes() {
    let mut p = starter();
    p.walls[0].processor = None;
    assert!(analyze(&p).findings.iter().any(|f| matches!(
        f.kind,
        FindingKind::NotAssigned { section: None }
    ) && f.level == Level::Warning));
    assert_eq!(Wall::new("Main Wall", 0, 1, 1).label_code(), "MW");
    assert_eq!(Wall::new("Header", 0, 1, 1).label_code(), "HEAD");
    assert_eq!(Wall::new("Wall 2", 0, 1, 1).label_code(), "W2");
}

#[test]
fn catalog_is_complete_and_sane() {
    let panels = catalog::panels();
    assert_eq!(panels.len(), 67);
    assert!(
        panels
            .iter()
            .all(|p| p.px_w > 0 && p.px_h > 0 && p.width.um() > 0 && p.w_max >= p.w_avg)
    );
    let procs = catalog::processors();
    assert!(procs.len() >= 27);
    assert_eq!(
        processor_named("NovaPro UHD").unwrap().max_pixels,
        10_400_000
    );
}
