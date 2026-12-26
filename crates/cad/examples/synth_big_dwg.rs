//! Writes a large SYNTHETIC DWG (invented coordinates, many layers) for load and
//! memory checks. Usage: synth_big_dwg <out.dwg> <entity-count>
//! Dev-time only; nothing here comes from a client drawing.
use acadrust::{CadDocument, DwgWriter, EntityType, Line};

fn main() {
    let mut a = std::env::args().skip(1);
    let out = a.next().expect("out path");
    let n: usize = a.next().expect("entity count").parse().expect("count");
    let mut doc = CadDocument::new();
    for i in 0..n {
        let x = (i % 2000) as f64 * 10.0;
        let y = (i / 2000) as f64 * 10.0;
        let mut l = Line::from_coords(x, y, 0.0, x + 8.0, y + 3.0, 0.0);
        l.common.layer = format!("SYN-{:03}", i % 300);
        doc.add_entity(EntityType::Line(l)).unwrap();
    }
    DwgWriter::write_to_file(&out, &doc).unwrap();
    println!("wrote {out}: {} entities", n);
}
