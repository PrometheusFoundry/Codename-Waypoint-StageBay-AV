//! Totals per department, category and type (ADR-0015 §3). SYNTHETIC data only.

use cablepath_needs::*;

const FT: i64 = 304_800;

fn cable(
    dep: Option<&str>,
    cat: Category,
    ty: Option<&str>,
    kind: LengthKind,
    ft: Option<i64>,
    pieces: &[i64],
) -> SizedCable {
    SizedCable {
        department: dep.map(Into::into),
        category: cat,
        cable_type: ty.map(Into::into),
        kind,
        length_um: ft.map(|f| f * FT),
        catalog: (!pieces.is_empty()).then(|| "INV-1/SDI".to_string()),
        pieces: pieces.iter().map(|p| p * FT).collect(),
    }
}

fn order() -> Vec<String> {
    ["electrical", "audio", "video"].map(String::from).to_vec()
}

#[test]
fn measured_and_provisional_lengths_are_never_added_together() {
    use LengthKind::*;
    let v = Some("video");
    let r = roll_up(
        &[
            cable(v, Category::Sdi, Some("SDI"), Measured, Some(80), &[100]),
            cable(v, Category::Sdi, Some("sdi"), SamePath, Some(80), &[100]),
            cable(v, Category::Sdi, Some("SDI"), Sheet, Some(150), &[100, 50]),
            cable(v, Category::Sdi, Some("SDI"), Estimated, Some(20), &[]),
            cable(v, Category::Sdi, Some("SDI"), InRack, None, &[]),
            cable(v, Category::Sdi, Some("SDI"), Missing, None, &[]),
        ],
        &order(),
    );
    assert_eq!(r.departments.len(), 1);
    let t = &r.departments[0].totals;
    assert_eq!(
        (
            t.cables,
            t.measured,
            t.same_path,
            t.sheet,
            t.estimated,
            t.in_rack,
            t.no_length
        ),
        (6, 1, 1, 1, 1, 1, 1)
    );
    assert_eq!(t.measured_um, Some(160 * FT));
    assert_eq!(t.provisional_um, Some(170 * FT));
    // The estimated cable has a length and no stock piece.
    assert_eq!(t.without_stock, 1);
    let types = &r.departments[0].categories[0].types;
    assert_eq!(types.len(), 1, "sdi and SDI are one type");
    let stock: Vec<(i64, u32, u32)> = types[0]
        .stock
        .iter()
        .map(|s| (s.length_um / FT, s.measured, s.provisional))
        .collect();
    assert_eq!(stock, [(50, 0, 1), (100, 2, 1)]);
    assert_eq!(r.totals, *t);
}

#[test]
fn departments_keep_the_project_order_and_none_comes_last() {
    use LengthKind::*;
    let r = roll_up(
        &[
            cable(None, Category::Network, None, Missing, None, &[]),
            cable(Some("zeta"), Category::Usb, None, Missing, None, &[]),
            cable(Some("video"), Category::Fibre, None, Missing, None, &[]),
            cable(Some("video"), Category::Sdi, None, Missing, None, &[]),
            cable(Some("audio"), Category::Audio, None, Missing, None, &[]),
        ],
        &order(),
    );
    let keys: Vec<Option<&str>> = r.departments.iter().map(|d| d.key.as_deref()).collect();
    assert_eq!(keys, [Some("audio"), Some("video"), Some("zeta"), None]);
    let cats: Vec<&Category> = r.departments[1]
        .categories
        .iter()
        .map(|c| &c.category)
        .collect();
    assert_eq!(cats, [&Category::Sdi, &Category::Fibre]);
}

#[test]
fn a_sum_past_the_exact_limit_is_refused_not_rounded() {
    use LengthKind::*;
    let mut a = cable(None, Category::Sdi, None, Measured, Some(1), &[]);
    a.length_um = Some(cablepath_domain::MAX_EXACT_UM);
    let b = cable(None, Category::Sdi, None, Measured, Some(1), &[]);
    let r = roll_up(&[a, b], &order());
    assert_eq!(r.totals.measured_um, None);
    assert_eq!(r.totals.provisional_um, Some(0));
}

#[test]
fn every_level_adds_up_to_the_same_cables() {
    use LengthKind::*;
    let list = [
        cable(
            Some("audio"),
            Category::Audio,
            Some("XLR3"),
            Measured,
            Some(10),
            &[25],
        ),
        cable(Some("audio"), Category::Speaker, None, Missing, None, &[]),
        cable(None, Category::Unknown, None, Sheet, Some(5), &[]),
    ];
    let r = roll_up(&list, &order());
    let by_type: u32 = r
        .departments
        .iter()
        .flat_map(|d| &d.categories)
        .flat_map(|c| &c.types)
        .map(|t| t.totals.cables)
        .sum();
    assert_eq!(by_type, 3);
    assert_eq!(r.totals.cables, 3);
}
