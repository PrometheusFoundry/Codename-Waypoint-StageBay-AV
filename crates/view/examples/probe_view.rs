//! Dev probe, not shipped: build the whole-drawing display list for each file given
//! on the command line and print version, time, counts and failures. Reads only.
//! Run: `cargo run --release -p cablepath-view --features build --example probe_view -- a.dwg b.dwg`
use std::time::Instant;

fn main() {
    for p in std::env::args().skip(1) {
        let name = std::path::Path::new(&p)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let bytes = match std::fs::read(&p) {
            Ok(b) => b,
            Err(e) => {
                println!("{name}: READ FAILED {e}");
                continue;
            }
        };
        let ver = String::from_utf8_lossy(&bytes[..bytes.len().min(6)]).into_owned();
        let t = Instant::now();
        match cablepath_view::build_view(&bytes) {
            Ok(v) => {
                if std::env::var("PROBE_FAR").is_ok() {
                    // Strokes whose centre lies outside the core box, by layer (what "fit" ignores).
                    let mut by: std::collections::BTreeMap<String, usize> = Default::default();
                    for g in &v.groups {
                        for r in &g.runs {
                            let cx = (r.bbox[0] + r.bbox[2]) as f64 / 2.0 + (v.origin[0]);
                            let cy = (r.bbox[1] + r.bbox[3]) as f64 / 2.0 + (v.origin[1]);
                            if cx < v.core[0] || cx > v.core[2] || cy < v.core[1] || cy > v.core[3]
                            {
                                *by.entry(v.layers[g.layer as usize].name.clone())
                                    .or_default() += 1;
                            }
                        }
                    }
                    let mut top: Vec<_> = by.into_iter().collect();
                    top.sort_by_key(|b| std::cmp::Reverse(b.1));
                    top.truncate(8);
                    println!("  outside core: {top:?}");
                }
                println!(
                    "{name}: {ver} OK {:.1}s layers={} strokes={} points={} texts={} truncated={} skipped={:?} extents={:?} core={:?} encoded={}B",
                    t.elapsed().as_secs_f64(),
                    v.layers.len(),
                    v.stroke_count(),
                    v.point_count(),
                    v.texts.len(),
                    v.truncated,
                    v.skipped,
                    v.extents,
                    v.core,
                    v.encode().len()
                );
            }
            Err(e) => println!("{name}: {ver} FAILED {:.1}s {e}", t.elapsed().as_secs_f64()),
        }
    }
}
