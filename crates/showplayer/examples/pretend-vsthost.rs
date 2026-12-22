//! Stands in for `sp-vsthost` in tests: one plug-in, "Half", that halves the
//! sound. `{"cmd":"crash"}` ends it with code 3.

use serde_json::{Value, json};
use std::io::{Read, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "--scan") {
        let bad = args[2].contains("broken");
        println!("some plug-ins talk while they load");
        println!(
            "{}",
            if bad {
                json!({ "ok": false, "error": "not a plug-in" })
            } else {
                json!({ "ok": true, "classes": [{ "uid": "U1", "name": "Half", "vendor": "Test", "sub": "Fx" }] })
            }
        );
        return;
    }
    let (mut i, mut o) = (std::io::stdin().lock(), std::io::stdout().lock());
    let mut head = [0; 4];
    while i.read_exact(&mut head).is_ok() {
        let mut b = vec![0; u32::from_le_bytes(head) as usize];
        i.read_exact(&mut b).unwrap();
        let out = if b[0] == 1 {
            let v: Value = serde_json::from_slice(&b[1..]).unwrap();
            if v["cmd"] == "crash" {
                std::process::exit(3);
            }
            let a = json!({ "rid": v["rid"], "ok": true, "name": "Half", "latency": 0, "num": v["num"], "comp": "c", "ctrl": "t" });
            [vec![1], a.to_string().into_bytes()].concat()
        } else {
            for s in b[13..].chunks_exact_mut(4) {
                let v = f32::from_le_bytes([s[0], s[1], s[2], s[3]]) / 2.0;
                s.copy_from_slice(&v.to_le_bytes());
            }
            b
        };
        o.write_all(&(out.len() as u32).to_le_bytes()).unwrap();
        o.write_all(&out).unwrap();
        o.flush().unwrap();
    }
}
