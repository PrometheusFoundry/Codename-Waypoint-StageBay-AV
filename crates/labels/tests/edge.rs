//! Label layout and templates at their edges (SYNTHETIC). Geometry is
//! hand-calculated from the preset tables (inches). The presets themselves
//! stay UNVERIFIED against a printed sheet (see the crate docs).

use cablepath_labels::*;

fn rec(pairs: &[(&str, &str)], copies: u32) -> LabelRecord {
    LabelRecord {
        values: pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        copies,
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn slot_geometry_on_avery_5160() {
    let s = preset("avery-5160").unwrap();
    assert_eq!(s.per_page(), 30);
    let f = s.frame(0);
    assert!(near(f.x, 0.1875) && near(f.y, 0.5) && near(f.w, 2.625) && near(f.h, 1.0));
    // Slot 1 is the next column, slot 3 the next row.
    assert!(near(s.frame(1).x, 0.1875 + 2.75) && near(s.frame(1).y, 0.5));
    assert!(near(s.frame(3).x, 0.1875) && near(s.frame(3).y, 1.5));
    // The last slot (column 3, row 10) ends inside the 8.5 x 11 page.
    let l = s.frame(29);
    assert!(near(l.x, 0.1875 + 2.0 * 2.75) && near(l.y, 0.5 + 9.0));
    assert!(l.x + l.w <= 8.5 && l.y + l.h <= 11.0);
    // A slot past the page wraps to the same place on the next page.
    assert_eq!(s.frame(30), s.frame(0));
}

#[test]
fn the_last_label_of_every_preset_is_on_the_page() {
    for s in &PRESETS {
        let l = s.frame(s.per_page() - 1);
        assert!(l.x + l.w <= s.page_w + 1e-9, "{}", s.id);
        assert!(l.y + l.h <= s.page_h + 1e-9, "{}", s.id);
        assert!(l.x >= 0.0 && l.y >= 0.0, "{}", s.id);
        assert!(s.h_pitch >= s.label_w && s.v_pitch >= s.label_h, "{}", s.id);
    }
    assert!(preset("avery-9999").is_none());
    assert!(preset("").is_none());
}

#[test]
fn copies_expand_in_order_and_zero_copies_print_nothing() {
    let s = preset("avery-5163").unwrap(); // 10 up
    let recs = [rec(&[], 2), rec(&[], 0), rec(&[], 1)];
    let p = layout(&recs, s, 0);
    let order: Vec<(usize, u32, u32)> = p.iter().map(|x| (x.record, x.page, x.slot)).collect();
    assert_eq!(order, [(0, 0, 0), (0, 0, 1), (2, 0, 2)]);
    assert!(layout(&[], s, 7).is_empty());
}

#[test]
fn a_part_used_sheet_starts_at_its_slot_and_wraps_to_page_two() {
    let s = preset("avery-5163").unwrap();
    let p = layout(&[rec(&[], 4)], s, 8);
    let at: Vec<(u32, u32)> = p.iter().map(|x| (x.page, x.slot)).collect();
    assert_eq!(at, [(0, 8), (0, 9), (1, 0), (1, 1)]);
    assert_eq!(p[2].frame, s.frame(0));
}

#[test]
fn the_preview_agrees_with_the_layout_for_every_valid_start_slot() {
    for s in &PRESETS {
        for start in 0..s.per_page() {
            for labels in [
                0_u32,
                1,
                2,
                s.per_page() - start,
                s.per_page(),
                s.per_page() + 3,
            ] {
                let placed = layout(&[rec(&[], labels)], s, start);
                let (pages, used) = first_page_usage(s, labels, start);
                assert_eq!(used.len() as u32, s.per_page());
                let last_page = placed.last().map_or(0, |p| p.page);
                assert_eq!(
                    pages,
                    last_page + 1,
                    "{} start {start} labels {labels}",
                    s.id
                );
                let first_page_slots: Vec<u32> = placed
                    .iter()
                    .filter(|p| p.page == 0)
                    .map(|p| p.slot)
                    .collect();
                let used_slots: Vec<u32> =
                    (0..s.per_page()).filter(|&i| used[i as usize]).collect();
                assert_eq!(
                    used_slots, first_page_slots,
                    "{} start {start} labels {labels}",
                    s.id
                );
            }
        }
    }
}

#[test]
fn templates_keep_unknown_fields_visible_and_do_not_expand_values() {
    let r = rec(&[("a", "{b}"), ("b", "B"), ("é", "accent")], 1);
    assert_eq!(fill("{a}|{b}", &r), "{b}|B", "a value is never re-expanded");
    assert_eq!(fill("{é} {zz} {}", &r), "accent {zz} {}");
    // The first `{` pairs with the first `}`: the key is `{a`, unknown, so
    // the whole text stays visible instead of guessing.
    assert_eq!(fill("{{a}}", &r), "{{a}}");
    assert_eq!(fill("{a", &r), "{a", "an unclosed brace is kept as typed");
    assert_eq!(fill("a} {b}", &r), "a} B");
    assert_eq!(fill("", &r), "");
    assert_eq!(fill("Çà et là", &r), "Çà et là");
}

#[test]
fn csv_one_row_per_copy_with_missing_fields_empty_and_headers_guarded() {
    let recs = [
        rec(&[("cable", "C-001"), ("notes", "=1+1")], 2),
        rec(&[("cable", "C-002")], 0),
        rec(&[("cable", "a,\"b\"\nc")], 1),
    ];
    let csv = to_csv(&recs, &["cable", "notes", "absent", "@h"]);
    let body = csv.strip_prefix('\u{feff}').unwrap();
    let lines: Vec<&str> = body.split("\r\n").collect();
    assert_eq!(lines[0], "cable,notes,absent,'@h");
    assert_eq!(lines[1], "C-001,'=1+1,,");
    assert_eq!(lines[2], lines[1]);
    assert_eq!(lines[3], "\"a,\"\"b\"\"\nc\",,,");
    assert_eq!(lines.len(), 5, "header, 3 rows, trailing empty");
    // No records: just the header.
    assert_eq!(to_csv(&[], &["x"]), "\u{feff}x\r\n");
}
