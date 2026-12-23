//! Slice 3 golden tests: geometry, equipment placement, cable lengths, cable schedule and BOM.
//! Expected numbers are derived by hand (see comments).

use cablepath_domain::Length;
use cablepath_ledwall::catalog::{panel_named, processor_named};
use cablepath_ledwall::equipment::{EquipmentKind, resolve};
use cablepath_ledwall::geometry::{self, to_um};
use cablepath_ledwall::lengths::{self, CableMedium, FOOT_UM};
use cablepath_ledwall::schedule::{self, BomCategory, BomItem, CableNote};
use cablepath_ledwall::*;

fn proc(id: u32, model: &str, number: &str, distros: u32) -> Processor {
    Processor {
        id,
        name: format!("Processor {number}"),
        number: number.into(),
        spec: processor_named(model).expect("catalog"),
        input_w: 4096,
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

/// 16x8 UPAD IV 2.6 wall (panel 500 x 500 x 70 mm) at the origin on one SX40.
fn starter() -> LedProject {
    let mut wall = Wall::new("Main Wall", 0, 16, 8);
    wall.processor = Some(1);
    LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel_named("Unilumin UPAD IV 2.6").unwrap()],
        walls: vec![wall],
        processors: vec![proc(1, "Tessera SX40", "1", 2)],
        ..Default::default()
    }
}

#[test]
fn flat_wall_panel_positions() {
    let p = starter();
    let g = geometry::compute(&p)[0].clone().unwrap();
    assert_eq!(to_um(g.center(0, 0)), [250_000, 250_000, 0]);
    assert_eq!(to_um(g.center(3, 2)), [1_750_000, 1_250_000, 0]);
    assert_eq!(to_um(g.rear_point(0, 0)), [250_000, 250_000, -70_000]);
    assert_eq!(to_um(g.col_frames[16].origin()), [8_000_000, 0, 0]);
}

#[test]
fn a_90_degree_hinge_wraps_toward_the_audience() {
    let mut p = starter();
    p.walls[0].col_angles = vec![90_000];
    let g = geometry::compute(&p)[0].clone().unwrap();
    // Column 1 starts at x = 0.5 m; the wall then turns toward +Z for column 2.
    assert_eq!(to_um(g.col_frames[2].origin()), [500_000, 0, 500_000]);
}

#[test]
fn radius_and_angle_round_trip() {
    let a = geometry::angle_for_radius(10.0, 0.5);
    assert!((geometry::radius_for_angle(a, 0.5) - 10.0).abs() < 1e-9);
    assert!(geometry::radius_for_angle(0.0, 0.5).is_infinite());
}

#[test]
fn headers_and_wings_meet_their_parent() {
    let mut p = starter();
    let mut header = Wall::new("Header", 0, 16, 2);
    header.attach = Some(Attachment {
        parent: 0,
        edge: Edge::Top,
        offset_cols: 2,
        offset: Length::ZERO,
        angle_mdeg: 0,
    });
    let mut wing = Wall::new("Wing", 0, 4, 4);
    wing.attach = Some(Attachment {
        parent: 0,
        edge: Edge::Right,
        offset_cols: 0,
        offset: Length::from_um(500_000),
        angle_mdeg: 0,
    });
    p.walls.extend([header, wing]);
    let g = geometry::compute(&p);
    // Header column 0 sits on parent column 2 at the top (8 rows x 0.5 m = 4 m).
    assert_eq!(
        to_um(g[1].as_ref().unwrap().col_frames[0].origin()),
        [1_000_000, 4_000_000, 0]
    );
    // Wing column 0 sits at the parent's right edge, 0.5 m up.
    assert_eq!(
        to_um(g[2].as_ref().unwrap().col_frames[0].origin()),
        [8_000_000, 500_000, 0]
    );
}

#[test]
fn an_attachment_cycle_does_not_loop() {
    let mut p = starter();
    let mut b = Wall::new("B", 0, 2, 2);
    b.attach = Some(Attachment {
        parent: 0,
        edge: Edge::Top,
        offset_cols: 0,
        offset: Length::ZERO,
        angle_mdeg: 0,
    });
    p.walls[0].attach = Some(Attachment {
        parent: 1,
        edge: Edge::Top,
        offset_cols: 0,
        offset: Length::ZERO,
        angle_mdeg: 0,
    });
    p.walls.push(b);
    assert!(geometry::compute(&p).iter().all(Option::is_some));
}

#[test]
fn route_slack_loops_and_stock_rounding() {
    let p = starter();
    // 3 ft across + 1 ft along + 8 ft up = 12 ft of route.
    let a = [0, 0, 0];
    let b = [3 * FOOT_UM, 8 * FOOT_UM, FOOT_UM];
    assert_eq!(lengths::route(a, b).um(), 12 * FOOT_UM);
    assert_eq!(lengths::path(a, b)[1], [3 * FOOT_UM, 0, 0]);
    let e = lengths::estimate(a, b, &p.settings);
    // 10% slack = 365,760 um; two 1 m loops = 2,000,000 um; total 6,023,360 um = 19.76 ft.
    assert_eq!(
        (e.route.um(), e.slack.um(), e.loops.um(), e.total.um()),
        (3_657_600, 365_760, 2_000_000, 6_023_360)
    );
    assert_eq!(
        lengths::round_up(&p, e.total, CableMedium::Cat).um(),
        25 * FOOT_UM
    );
    // Slack rounds up, never down.
    assert_eq!(
        lengths::estimate([0; 3], [1, 0, 0], &p.settings).slack.um(),
        1
    );
}

#[test]
fn past_the_longest_stock_rounds_to_five_units() {
    let p = starter();
    assert_eq!(
        lengths::round_up(&p, Length::from_um(301 * FOOT_UM), CableMedium::Cat).um(),
        305 * FOOT_UM
    );
    let mut m = starter();
    m.settings.units = UnitSystem::Metric;
    assert_eq!(
        lengths::round_up(&m, Length::from_um(2_500_000), CableMedium::Cat).um(),
        3_000_000
    );
    assert_eq!(
        lengths::round_up(&m, Length::from_um(101_000_000), CableMedium::Cat).um(),
        105_000_000
    );
    // A custom stock list wins over the defaults.
    m.cable_stock.insert(
        CableMedium::Cat,
        vec![Length::from_um(7_000_000), Length::from_um(4_000_000)],
    );
    assert_eq!(
        lengths::round_up(&m, Length::from_um(2_500_000), CableMedium::Cat).um(),
        4_000_000
    );
}

#[test]
fn default_gear_sits_behind_the_wall() {
    let p = starter();
    let rep = analyze(&p);
    let gear = resolve(&p, &rep);
    let at = |k: EquipmentKind| gear.iter().find(|g| g.item.kind == k).unwrap();
    // Wall spans x 0..8 m on z = 0: centre 4 m, processor 5 m back.
    assert_eq!(
        at(EquipmentKind::Processor(1)).item.position,
        [4_000_000, 0, -5_000_000]
    );
    // 1A hangs behind the wall (70 mm panel depth + 1 m); 1B has no runs so it takes the fallback spot.
    assert_eq!(at(EquipmentKind::Distro(1, 0)).item.position[2], -1_070_000);
    assert_eq!(
        at(EquipmentKind::Distro(1, 1)).item.position,
        [4_700_000, 0, -2_000_000]
    );
    let power = gear
        .iter()
        .find(|g| g.item.kind == EquipmentKind::PowerDistro)
        .unwrap();
    assert_eq!(
        (power.item.position, power.placed),
        ([9_500_000, 0, -2_000_000], false)
    );
    assert!(gear.iter().filter(|g| g.placed).count() == 0);
}

#[test]
fn a_placed_distro_gives_a_hand_checkable_length() {
    let mut p = starter();
    p.place(EquipmentKind::Distro(1, 0), [0, 0, -1_000_000], 0);
    let rep = analyze(&p);
    let cables = schedule::cables(&p, &rep, &[0]);
    let first = cables.iter().find(|c| c.key == "d:0:0").unwrap();
    // Distro port (0, 90 mm, -1 m) to the first panel's rear (250 mm, 250 mm, -70 mm):
    // 250,000 + 160,000 + 930,000 = 1,340,000 um of route.
    let e = first.estimate.as_ref().unwrap();
    assert_eq!(e.route.um(), 1_340_000);
    assert_eq!(
        (e.slack.um(), e.loops.um(), e.total.um()),
        (134_000, 2_000_000, 3_474_000)
    );
    // 3.474 m = 11.4 ft -> the 15 ft stock cable.
    assert_eq!(first.length.unwrap().um(), 15 * FOOT_UM);
    assert!(first.length_estimated);
    assert_eq!(first.path.len(), 4);
    assert_eq!(first.start, Some(Cell::new(0, 0)));

    // A typed override wins; turning lengths off keeps the route but drops the number.
    p.cable_overrides
        .insert("d:0:0".into(), Length::from_um(6_096_000));
    let ov = schedule::cables(&p, &rep, &[0])
        .into_iter()
        .find(|c| c.key == "d:0:0")
        .unwrap();
    assert_eq!(
        (ov.length.unwrap().um(), ov.length_estimated),
        (6_096_000, false)
    );
    p.settings.cable_lengths = false;
    let off = schedule::cables(&p, &rep, &[0])
        .into_iter()
        .find(|c| c.key == "d:0:0")
        .unwrap();
    assert!(off.length.is_none() && off.path.len() == 4);
}

#[test]
fn schedule_lists_trunks_then_data_then_power() {
    let p = starter();
    let rep = analyze(&p);
    let c = schedule::cables(&p, &rep, &[0]);
    let n = |m: CableMedium| c.iter().filter(|x| x.medium == m).count();
    assert_eq!(
        (
            n(CableMedium::Trunk),
            n(CableMedium::Cat),
            n(CableMedium::Power)
        ),
        (2, 10, 5)
    );
    assert_eq!(c[0].medium, CableMedium::Trunk);
    assert_eq!(c[0].run, "1-T1");
    assert_eq!(c[0].fiber_cores, vec![1, 2]);
    assert_eq!(c[1].fiber_cores, vec![3, 4]);
    let data = c.iter().find(|x| x.medium == CableMedium::Cat).unwrap();
    assert_eq!(
        (
            data.run.as_str(),
            data.source.as_str(),
            data.fiber_cores.clone()
        ),
        ("1A-1", "XD 1A", vec![1, 2])
    );
    assert_eq!(data.to, "1.1");
    let power = c.iter().find(|x| x.medium == CableMedium::Power).unwrap();
    assert_eq!(
        (
            power.run.as_str(),
            power.phase.as_deref(),
            power.source.as_str()
        ),
        ("MW-C1", Some("L1-L2"), "Power Distro")
    );
}

#[test]
fn socapex_adds_multicables_with_breakouts() {
    let mut p = starter();
    p.settings.socapex = true;
    let rep = analyze(&p);
    let c = schedule::cables(&p, &rep, &[0]);
    // Five circuits fit one six-circuit multicable.
    let soca: Vec<_> = c
        .iter()
        .filter(|x| x.medium == CableMedium::Socapex)
        .collect();
    assert_eq!(soca.len(), 1);
    assert_eq!(soca[0].run, "MW-S1");
    assert_eq!(
        soca[0].note,
        CableNote::Circuits {
            first: "MW-C1".into(),
            last: "MW-C5".into()
        }
    );
    assert!(
        c.iter()
            .filter(|x| x.medium == CableMedium::Power)
            .all(|x| x.source == "MW-S1 breakout")
    );
}

#[test]
fn fiber_lines_carry_main_and_backup() {
    let mut pr = proc(1, "NovaPro UHD", "1", 0);
    pr.use_fiber = true;
    pr.fiber_backup = true;
    pr.input_w = 4096;
    let mut p = starter();
    p.processors = vec![pr];
    p.walls[0].cols = 32;
    let rep = analyze(&p);
    let c = schedule::cables(&p, &rep, &[0]);
    let main: Vec<_> = c
        .iter()
        .filter(|x| x.medium == CableMedium::Fiber)
        .map(|x| x.run.as_str())
        .collect();
    let back: Vec<_> = c
        .iter()
        .filter(|x| x.medium == CableMedium::FiberBackup)
        .collect();
    assert_eq!(main, ["1-OPT1", "1-OPT2"]);
    assert_eq!(
        back.iter().map(|x| x.run.as_str()).collect::<Vec<_>>(),
        ["1-OPT3", "1-OPT4"]
    );
    assert_eq!(back[0].note, CableNote::BackupFor("1-OPT1".into()));
    assert_eq!(back[0].fiber_cores, vec![5, 6]);
    assert_eq!(c[0].note, CableNote::EthernetRange { first: 1, last: 8 });
}

#[test]
fn bom_counts_match_the_runs() {
    let mut p = starter();
    p.walls[0].power.pattern.fer = Some(2);
    let rep = analyze(&p);
    let bom = schedule::bom(&p, &rep, &[0], 10);
    let find = |f: &dyn Fn(&BomItem) -> bool| {
        bom.iter()
            .find(|l| f(&l.item))
            .unwrap_or_else(|| panic!("{bom:?}"))
    };
    let panels = find(&|i| matches!(i, BomItem::Panel { .. }));
    assert_eq!(
        (panels.qty, panels.spares, panels.category),
        (128, 13, BomCategory::Led)
    ); // ceil(12.8)
    let data_runs = rep.walls[&0].data_runs.len() as u64;
    assert_eq!(find(&|i| *i == BomItem::DataJumper).qty, 128 - data_runs);
    assert_eq!(find(&|i| *i == BomItem::CatMain).qty, data_runs);
    assert_eq!(
        find(&|i| matches!(i, BomItem::Distro(d) if d == "XD")).qty,
        2
    );
    assert_eq!(find(&|i| *i == BomItem::TrunkFiber).qty, 2);
    // Two-fer circuits: count of circuits, and jumpers = panels minus chains.
    let circuits = rep.walls[&0].power_runs.len() as u64;
    assert_eq!(find(&|i| *i == BomItem::Fer(2)).qty, circuits);
    let legs: u64 = rep.walls[&0]
        .power_runs
        .iter()
        .map(|r| r.legs.len() as u64)
        .sum();
    assert_eq!(find(&|i| *i == BomItem::PowerJumper).qty, 128 - legs);
}

#[test]
fn per_hinge_angles_edit_one_hinge_and_keep_the_rest() {
    let mut p = starter();
    let w = &mut p.walls[0];
    w.set_col_angle(3, 10_000);
    w.set_col_angle(5, -4_500);
    assert_eq!(w.col_angles, vec![0, 0, 0, 10_000, 0, -4_500]);
    assert_eq!(
        (w.col_angle(3), w.col_angle(4), w.col_angle(99)),
        (10_000, 0, 0)
    );
    // Clearing the last hinge drops the trailing zeros; the last column has no hinge after it.
    w.set_col_angle(5, 0);
    assert_eq!(w.col_angles, vec![0, 0, 0, 10_000]);
    let n = w.cols as usize;
    w.set_col_angle(n - 1, 5_000);
    assert_eq!(w.col_angles.len(), 4);
    // Clamped to +/- 90 degrees.
    w.set_row_angle(0, 200_000);
    assert_eq!(w.row_angles, vec![Wall::MAX_HINGE_MDEG]);
    let r = w.rows as usize;
    w.set_row_angle(r - 1, 1_000);
    assert_eq!(w.row_angles.len(), 1);
    // Shrinking the wall drops hinges that no longer exist.
    w.resize(2, 2);
    assert_eq!(w.col_angles, vec![0]);
    assert_eq!(w.row_angles, vec![Wall::MAX_HINGE_MDEG]);
}

#[test]
fn a_row_hinge_tilts_the_rows_above_it() {
    let mut p = starter();
    p.walls[0].set_row_angle(0, 90_000);
    let g = geometry::compute(&p)[0].clone().unwrap();
    // Row 1 starts one panel (0.5 m) up; the rows above lean toward the audience (+Z).
    assert_eq!(to_um(g.row_frames[1].origin())[1], 500_000);
    let top = to_um(g.panel(0, 2).origin());
    assert_eq!(top[2], 500_000);
}

fn xs(svg: &str) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for tok in svg.split("points=\"").skip(1) {
        let pts = tok.split('"').next().unwrap();
        for pair in pts.split(' ') {
            let x: f64 = pair.split(',').next().unwrap().parse().unwrap();
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    (lo, hi)
}

#[test]
fn view3d_front_is_wide_and_a_side_view_is_edge_on() {
    use cablepath_ledwall::view3d::{Camera, Layers};
    let mut p = starter();
    p.walls[0].processor = None;
    let rep = analyze(&p);
    let layers = Layers {
        gear: false,
        data: false,
        power: false,
    };
    let front = view3d::scene_svg(
        &p,
        &rep,
        Camera {
            azimuth_mdeg: 0,
            elevation_mdeg: 0,
            zoom_permille: 1000,
        },
        layers,
    );
    let side = view3d::scene_svg(
        &p,
        &rep,
        Camera {
            azimuth_mdeg: 90_000,
            elevation_mdeg: 0,
            zoom_permille: 1000,
        },
        layers,
    );
    let (fl, fh) = xs(&front);
    let (sl, sh) = xs(&side);
    assert_eq!(
        front.matches("<polygon").count(),
        16 * 8,
        "one quad per panel"
    );
    assert!(fh - fl > 400.0, "front fills the view: {fl}..{fh}");
    assert!(sh - sl < 60.0, "side view is edge-on: {sl}..{sh}");
}

#[test]
fn view3d_draws_runs_and_gear_only_when_asked_and_curves_wrap() {
    use cablepath_ledwall::view3d::{Camera, Layers};
    let mut p = starter();
    let rep = analyze(&p);
    let cam = Camera::default();
    let off = view3d::scene_svg(
        &p,
        &rep,
        cam,
        Layers {
            gear: false,
            data: false,
            power: false,
        },
    );
    assert!(!off.contains("<polyline"));
    let on = view3d::scene_svg(
        &p,
        &rep,
        cam,
        Layers {
            gear: true,
            data: true,
            power: true,
        },
    );
    assert!(on.contains("<polyline"));
    assert!(
        on.matches("<polygon").count() > off.matches("<polygon").count(),
        "gear adds boxes"
    );
    // A curve changes the picture; disabled panels are not drawn.
    p.walls[0].set_col_angle(3, 20_000);
    let curved = view3d::scene_svg(
        &p,
        &analyze(&p),
        cam,
        Layers {
            gear: false,
            data: false,
            power: false,
        },
    );
    assert_ne!(curved, off);
    p.walls[0].disabled.insert(Cell::new(0, 0));
    let hole = view3d::scene_svg(
        &p,
        &analyze(&p),
        cam,
        Layers {
            gear: false,
            data: false,
            power: false,
        },
    );
    assert_eq!(hole.matches("<polygon").count(), 16 * 8 - 1);
}
