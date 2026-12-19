//! Writes a Flashback Player show (`.showplayer`, plain JSON) made of **memo
//! cues**: one cue per item, in order. Flashback fills every missing cue field
//! with its defaults when it opens a show (`normalize` in its `src/model.js`),
//! so only `id`, `type`, `number`, `name` and `notes` are written. Memo cues
//! play no media, so the file opens with nothing missing.
//!
//! Format read from Flashback Player 1.3.0 source (read-only). UNVERIFIED:
//! opening the output in the real app (needs the user's PC).

use serde_json::{Value, json};

/// One cue to write. `number` is the cue number shown in Flashback (e.g. "A12").
pub struct Item<'a> {
    pub number: &'a str,
    pub name: &'a str,
    pub notes: &'a str,
}

/// The show as pretty JSON text. Ids are `cp1`, `cp2`, ... so the same input
/// always gives the same file.
pub fn memo_show(show_name: &str, items: &[Item<'_>]) -> String {
    let cues: Vec<Value> = items
        .iter()
        .enumerate()
        .map(|(i, it)| json!({ "id": format!("cp{}", i + 1), "type": "memo", "number": it.number, "name": it.name, "notes": it.notes }))
        .collect();
    serde_json::to_string_pretty(&json!({ "name": show_name, "cues": cues })).expect("plain JSON always serialises")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_ordered_memo_cues_with_stable_ids() {
        let out = memo_show("FOH to stage", &[
            Item { number: "1", name: "SDI FOH-S1", notes: "150 ft, 3G-SDI" },
            Item { number: "2", name: "CAT6 S1-S2", notes: "=cmd, \"quoted\"" },
        ]);
        let v: Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["name"], "FOH to stage");
        let c = v["cues"].as_array().unwrap();
        assert_eq!(c.len(), 2);
        assert_eq!((c[0]["id"].as_str(), c[0]["type"].as_str()), (Some("cp1"), Some("memo")));
        assert_eq!(c[1]["notes"], "=cmd, \"quoted\"");
        assert_eq!(out, memo_show("FOH to stage", &[
            Item { number: "1", name: "SDI FOH-S1", notes: "150 ft, 3G-SDI" },
            Item { number: "2", name: "CAT6 S1-S2", notes: "=cmd, \"quoted\"" },
        ]));
    }
}
