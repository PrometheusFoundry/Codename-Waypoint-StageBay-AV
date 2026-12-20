//! SlackSettings at the unit level (ADR-0003): validation, approval,
//! revision numbering that survives removal, renames and restores.
//! SYNTHETIC values; 1 ft = 304 800 µm.

use cablepath_app_core::{AppError, SlackSettings};
use cablepath_app_dto::SlackPolicyInputDto;
use cablepath_domain::Approval;

const FT: i64 = 304_800;

fn input(family: Option<&str>, bp: u32, min: i64, max: i64) -> SlackPolicyInputDto {
    SlackPolicyInputDto {
        family: family.map(str::to_string),
        percent_bp: bp,
        min_um: min,
        max_um: max,
        approved_by: Some("TD".into()),
        approved_date: Some("2026-12-20".into()),
    }
}

fn is_rules_err(r: Result<impl std::fmt::Debug, AppError>) -> bool {
    matches!(r, Err(AppError::Rules(_)))
}

#[test]
fn a_family_policy_wins_then_the_default_then_nothing() {
    let mut s = SlackSettings::new();
    assert!(s.for_family(Some("XLR")).is_none());
    assert!(s.for_family(None).is_none());
    s.set(&input(None, 500, 0, 10 * FT)).unwrap();
    assert_eq!(
        s.for_family(Some("XLR")).unwrap().percent_bp,
        500,
        "default"
    );
    assert_eq!(s.for_family(None).unwrap().percent_bp, 500);
    s.set(&input(Some("XLR"), 1_000, 0, 10 * FT)).unwrap();
    assert_eq!(s.for_family(Some("XLR")).unwrap().percent_bp, 1_000);
    assert_eq!(s.for_family(Some("Cat6")).unwrap().percent_bp, 500);
    // Family keys are exact: a differently-cased name is a different key,
    // so it falls back to the default instead of matching (documented).
    assert_eq!(s.for_family(Some("xlr")).unwrap().percent_bp, 500);
}

#[test]
fn bad_bounds_are_refused_and_change_nothing() {
    let mut s = SlackSettings::new();
    s.set(&input(None, 500, 0, FT)).unwrap();
    let before = s.clone();
    assert!(is_rules_err(s.set(&input(None, 10_001, 0, FT))), ">100 %");
    assert!(
        is_rules_err(s.set(&input(None, 100, -1, FT))),
        "negative min"
    );
    assert!(
        is_rules_err(s.set(&input(None, 100, 0, -1))),
        "negative max"
    );
    assert!(
        is_rules_err(s.set(&input(None, 100, 2 * FT, FT))),
        "min > max"
    );
    assert_eq!(s, before);
    // The limits themselves are allowed.
    assert!(s.set(&input(None, 10_000, 0, 0)).is_ok());
    assert!(s.set(&input(None, 0, FT, FT)).is_ok());
}

#[test]
fn a_policy_is_approved_only_with_both_an_approver_and_a_date() {
    let mut s = SlackSettings::new();
    let mut i = input(None, 500, 0, FT);
    let dto = s.set(&i).unwrap();
    assert_eq!(dto.approved_by.as_deref(), Some("TD"));
    assert!(matches!(
        s.for_family(None).unwrap().approval,
        Approval::Approved { .. }
    ));
    for (by, date) in [
        (None, Some("2026-12-20")),
        (Some("TD"), None),
        (Some("  "), Some("2026-12-20")),
        (Some("TD"), Some("")),
    ] {
        i.approved_by = by.map(str::to_string);
        i.approved_date = date.map(str::to_string);
        let dto = s.set(&i).unwrap();
        assert_eq!(
            (dto.approved_by, dto.approved_date),
            (None, None),
            "{by:?} {date:?}"
        );
        assert_eq!(s.for_family(None).unwrap().approval, Approval::Pending);
    }
}

#[test]
fn a_blank_family_means_the_default_policy_and_names_are_trimmed() {
    let mut s = SlackSettings::new();
    let d = s.set(&input(Some("   "), 100, 0, FT)).unwrap();
    assert_eq!(d.family, None);
    assert_eq!(d.id, "SLK-DEFAUT");
    let d = s.set(&input(Some("  XLR "), 100, 0, FT)).unwrap();
    assert_eq!(d.family.as_deref(), Some("XLR"));
    assert_eq!(d.id, "SLK-XLR");
    assert!(s.has("XLR") && !s.has(" XLR "));
}

#[test]
fn revisions_count_up_and_survive_a_removal() {
    let mut s = SlackSettings::new();
    assert_eq!(s.set(&input(Some("XLR"), 100, 0, FT)).unwrap().revision, 1);
    assert_eq!(s.set(&input(Some("XLR"), 200, 0, FT)).unwrap().revision, 2);
    s.remove(Some("XLR"));
    assert!(!s.has("XLR"));
    // A re-added policy never reuses a revision number.
    assert_eq!(s.set(&input(Some("XLR"), 300, 0, FT)).unwrap().revision, 3);
    // Removing something that is not there is harmless.
    s.remove(Some("nope"));
    s.remove(None);
}

#[test]
fn the_list_puts_the_default_first_then_families_by_name() {
    let mut s = SlackSettings::new();
    s.set(&input(Some("Cat6"), 100, 0, FT)).unwrap();
    s.set(&input(None, 100, 0, FT)).unwrap();
    s.set(&input(Some("BNC"), 100, 0, FT)).unwrap();
    let fam: Vec<Option<String>> = s.list().into_iter().map(|d| d.family).collect();
    assert_eq!(fam, [None, Some("BNC".into()), Some("Cat6".into())]);
}

#[test]
fn renaming_keeps_the_rate_and_takes_the_next_revision_under_the_new_name() {
    let mut s = SlackSettings::new();
    s.set(&input(Some("XLR"), 750, FT, 5 * FT)).unwrap();
    s.set(&input(Some("XLR"), 750, FT, 5 * FT)).unwrap(); // rev 2
    s.rename("XLR", "XLR 3").unwrap();
    assert!(!s.has("XLR") && s.has("XLR 3"));
    let p = s.for_family(Some("XLR 3")).unwrap();
    assert_eq!((p.percent_bp, p.min.um(), p.max.um()), (750, FT, 5 * FT));
    assert_eq!((p.id.as_str(), p.name.as_str()), ("SLK-XLR 3", "Mou XLR 3"));
    assert_eq!(p.revision, 1, "first revision under the new name");
    assert!(matches!(p.approval, Approval::Approved { .. }));
    // Renaming back does not reuse the old name's revisions either.
    s.rename("XLR 3", "XLR").unwrap();
    assert_eq!(s.for_family(Some("XLR")).unwrap().revision, 3);
}

#[test]
fn rename_edge_cases() {
    let mut s = SlackSettings::new();
    s.set(&input(Some("A"), 100, 0, FT)).unwrap();
    s.set(&input(Some("B"), 200, 0, FT)).unwrap();
    // No policy for the old name, or the same name: nothing happens.
    s.rename("Z", "Y").unwrap();
    s.rename("A", "A").unwrap();
    assert_eq!(s.list().len(), 2);
    // A clash with another policy is refused and both stay as they were.
    let before = s.clone();
    assert!(is_rules_err(s.rename("A", "B")));
    assert_eq!(s, before);
}

#[test]
fn restore_keeps_saved_revisions_and_never_lets_the_counter_go_back() {
    let mut a = SlackSettings::new();
    let dto = a.set(&input(Some("XLR"), 100, 0, FT)).unwrap();
    assert_eq!(dto.revision, 1);
    let policy = a.for_family(Some("XLR")).unwrap().clone();

    let mut b = SlackSettings::new();
    b.restore_mark(Some("XLR".into()), 7); // history says 7 was used
    b.restore(Some("XLR".into()), policy.clone()); // saved policy is rev 1
    assert_eq!(
        b.for_family(Some("XLR")).unwrap().revision,
        1,
        "kept as saved"
    );
    assert_eq!(b.set(&input(Some("XLR"), 200, 0, FT)).unwrap().revision, 8);
    // A lower mark afterwards does not lower the counter.
    b.restore_mark(Some("XLR".into()), 2);
    assert_eq!(b.set(&input(Some("XLR"), 300, 0, FT)).unwrap().revision, 9);
}
