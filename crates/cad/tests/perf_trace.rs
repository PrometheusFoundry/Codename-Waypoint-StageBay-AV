//! Timing probe for route tracing on a large synthetic tray grid.
//! Run: cargo test --release -p cablepath-cad --test perf_trace -- --ignored --nocapture
use cablepath_cad::*;
use cablepath_domain::*;
use std::time::Instant;

fn grid_plan(n: usize) -> Plan {
    let mut paths = Vec::new();
    for i in 0..n {
        let row: Vec<Pt> = (0..n)
            .map(|j| Pt {
                x: j as f64 * 1000.0,
                y: i as f64 * 1000.0,
            })
            .collect();
        let col: Vec<Pt> = (0..n)
            .map(|j| Pt {
                x: i as f64 * 1000.0,
                y: j as f64 * 1000.0,
            })
            .collect();
        for (k, pts) in [row, col].into_iter().enumerate() {
            paths.push(PlanPath {
                handle: format!("H{k}{i}"),
                layer: "TRAY".into(),
                bulges: vec![0.0; pts.len()],
                points: pts,
                z: Vec::new(),
                closed: false,
            });
        }
    }
    let zero = Pt { x: 0.0, y: 0.0 };
    Plan {
        file_name: "g".into(),
        dxf_version: "AC1027".into(),
        insunits_raw: Some(4),
        um_per_unit: Some(1000),
        scale: DrawingScale::Units {
            unit: LinearUnit::Millimetre,
            origin: ScaleOrigin::UserConfirmed,
        },
        layers: vec!["TRAY".into()],
        paths,
        equipment: vec![],
        texts: vec![],
        unsupported: vec![],
        extents: (zero, zero),
    }
}

#[test]
#[ignore]
fn trace_timing() {
    for n in [20usize, 40, 80] {
        let plan = grid_plan(n);
        let picks = vec!["v:H00:0".to_string(), format!("v:H1{}:{}", n - 1, n - 1)];
        let t = Instant::now();
        let r = trace_route(&plan, "R1", &picks, &["TRAY"]).unwrap();
        println!(
            "n={n} nodes={} one trace: {:?} len_um={:?}",
            n * n,
            t.elapsed(),
            r.route.segments.len()
        );
        let t = Instant::now();
        for _ in 0..20 {
            trace_route(&plan, "R1", &picks, &["TRAY"]).unwrap();
        }
        println!("   20 traces: {:?}", t.elapsed());
    }
}

#[test]
fn find_snap_point_matches_snap_points() {
    let plan = grid_plan(6);
    for s in plan.snap_points() {
        assert_eq!(plan.find_snap_point(&s.id), Some(s));
    }
    for bad in [
        "v:H00:99", "v:H00:01", "v:NOPE:0", "b:X", "v:H00", "", "v:H00:-1",
    ] {
        assert!(plan.find_snap_point(bad).is_none(), "{bad}");
    }
}
