use std::collections::BTreeMap;
fn main() {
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
            dxf
        } else {
            // A DXF file: read as is (the app's own import does the same).
            bytes.clone()
        };
        let t = std::time::Instant::now();
        let plan = cablepath_cad::parse_dxf(&dxf, "x.dwg").unwrap();
        println!("parse {:?}", t.elapsed());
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
