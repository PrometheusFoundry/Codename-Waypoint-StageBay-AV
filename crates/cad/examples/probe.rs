use std::collections::BTreeMap;
fn main() {
    // STACK_KB=n runs the probe on a thread with that stack size (a Tauri async
    // command runs on a pool thread, not on the 8 MiB main thread).
    match std::env::var("STACK_KB")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        Some(kb) => std::thread::Builder::new()
            .stack_size(kb * 1024)
            .spawn(run)
            .unwrap()
            .join()
            .unwrap(),
        None => run(),
    }
}

fn run() {
    let p = std::env::args().nth(1).unwrap();
    let bytes = std::fs::read(&p).unwrap();
    let t = std::time::Instant::now();
    {
        let dxf = if cablepath_cad::dwg::is_dwg(&bytes) {
            let (dxf, c) = cablepath_cad::dwg::dwg_to_dxf(&bytes).unwrap();
            println!(
                "dwg->dxf {:?} {} bytes; entities {:?}",
                t.elapsed(),
                dxf.len(),
                c.entities
            );
            println!("peak after convert {} MiB", peak_mib());
            dxf
        } else {
            // A DXF file: read as is (the app's own import does the same).
            bytes.clone()
        };
        let t = std::time::Instant::now();
        let plan = cablepath_cad::parse_dxf(&dxf, "x.dwg").unwrap();
        println!("parse {:?}; peak {} MiB", t.elapsed(), peak_mib());
        let mut k: BTreeMap<String, usize> = BTreeMap::new();
        for u in &plan.unsupported {
            *k.entry(u.kind.clone()).or_default() += 1;
        }
        println!(
            "layers {} paths {} equip {} texts {} unsupported {:?} extents {:?}",
            plan.layers.len(),
            plan.paths.len(),
            plan.equipment.len(),
            plan.texts.len(),
            k,
            plan.extents
        );
    }
}

/// Peak resident memory of this process so far (Linux; 0 elsewhere).
#[allow(dead_code)]
fn peak_mib() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .map_or(0, |kb| kb / 1024)
}
