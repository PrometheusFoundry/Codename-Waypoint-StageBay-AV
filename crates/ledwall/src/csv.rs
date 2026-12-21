//! CSV for the cable schedule and the parts list, for other software and for the pull sheet.
//! Fields with commas, quotes or line breaks are quoted. Lengths are the engine's stock lengths,
//! printed in the project's units; an unknown length is left empty, never filled in.

use crate::UnitSystem;
use crate::labels::{self, Lang};
use crate::schedule::{BomLine, CableLine};
use crate::text;

fn q(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn row(cells: &[String]) -> String {
    cells.iter().map(|c| q(c)).collect::<Vec<_>>().join(",")
}

/// One line per cable. The length column is empty when no length is known; the last column says
/// whether the length was estimated (rounded up to a stock length) or typed.
pub fn cables_csv(lines: &[CableLine], units: UnitSystem, lang: Lang) -> String {
    let fr = lang == Lang::Fr;
    let head: Vec<String> = if fr {
        [
            "Mur", "Circuit", "Type", "De", "\u{c0}", "Panneaux", "Longueur", "Longueur", "Note",
        ]
    } else {
        [
            "Wall", "Run", "Type", "From", "To", "Panels", "Length", "Length", "Note",
        ]
    }
    .iter()
    .map(|s| (*s).to_string())
    .collect();
    let mut head = head;
    head[7] = if fr {
        "Origine de la longueur"
    } else {
        "Length source"
    }
    .into();
    let mut out = vec![row(&head)];
    for l in lines {
        let (len, src) = match l.length {
            Some(v) => (
                labels::length_text(v.um(), units),
                match (l.length_estimated, fr) {
                    (true, true) => "estim\u{e9}e",
                    (true, false) => "estimated",
                    (false, true) => "saisie",
                    (false, false) => "typed",
                }
                .to_string(),
            ),
            None => (String::new(), String::new()),
        };
        out.push(row(&[
            l.wall.clone(),
            l.run.clone(),
            labels::medium_name(l.medium, lang).to_string(),
            l.from.clone(),
            l.to.clone(),
            l.panels.to_string(),
            len,
            src,
            labels::note_text(&l.note, lang),
        ]));
    }
    out.join("\n") + "\n"
}

/// The parts list with spares.
pub fn bom_csv(lines: &[BomLine], lang: Lang) -> String {
    let head: [&str; 5] = if lang == Lang::Fr {
        ["Cat\u{e9}gorie", "Article", "Qt\u{e9}", "Rechange", "Total"]
    } else {
        ["Category", "Item", "Qty", "Spares", "Total"]
    };
    let mut out = vec![row(&head.map(str::to_string))];
    for b in lines {
        out.push(row(&[
            text::category_name(b.category, lang).to_string(),
            text::bom_text(&b.item, lang),
            b.qty.to_string(),
            b.spares.to_string(),
            b.total().to_string(),
        ]));
    }
    out.join("\n") + "\n"
}
