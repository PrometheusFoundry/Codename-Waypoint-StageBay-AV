//! Dependency rules and change detection. Pure; no files.
use cablepath_showfile::deps::*;

fn rule(field: Option<&str>, active: bool) -> Rule {
    Rule {
        id: "r1".into(),
        from_dept: "d-video".into(),
        from_kind: "led_wall".into(),
        field: field.map(String::from),
        to_dept: "d-light".into(),
        note: String::new(),
        active,
    }
}

#[test]
fn changed_fields_compares_top_level_values() {
    let a = r#"{"cols":10,"rows":4,"name":"W"}"#;
    let b = r#"{"cols":12,"rows":4,"extra":true}"#;
    assert_eq!(changed_fields(Some(a), Some(b)), ["cols", "extra", "name"]);
    assert_eq!(changed_fields(Some(a), Some(a)), Vec::<String>::new());
    assert_eq!(changed_fields(None, Some(b)), ["cols", "extra", "rows"]);
    assert_eq!(
        changed_fields(Some("not json"), Some(b)),
        ["cols", "extra", "rows"],
        "malformed side is empty"
    );
    // key order and spacing do not matter
    assert!(changed_fields(Some(r#"{"a":1,"b":2}"#), Some(r#"{ "b": 2, "a": 1 }"#)).is_empty());
    // nested values compare whole
    assert_eq!(
        changed_fields(Some(r#"{"m":{"x":1}}"#), Some(r#"{"m":{"x":2}}"#)),
        ["m"]
    );
}

#[test]
fn rules_fire_only_for_their_owner_kind_and_field() {
    let any = rule(None, true);
    let f = Change::Fields(vec!["rows".into()]);
    assert!(rule_matches(&any, "d-video", "led_wall", &f));
    assert!(
        !rule_matches(&any, "d-audio", "led_wall", &f),
        "wrong owner"
    );
    assert!(
        !rule_matches(&any, "d-video", "projector", &f),
        "wrong kind"
    );
    assert!(
        !rule_matches(&rule(None, false), "d-video", "led_wall", &f),
        "switched off"
    );
    let rows = rule(Some("rows"), true);
    assert!(rule_matches(&rows, "d-video", "led_wall", &f));
    assert!(!rule_matches(
        &rows,
        "d-video",
        "led_wall",
        &Change::Fields(vec!["name".into()])
    ));
    assert!(
        rule_matches(&rows, "d-video", "led_wall", &Change::Whole),
        "creation or deletion changes every field"
    );
}

#[test]
fn rules_are_validated_and_templates_are_sound() {
    assert!(check_rule(&rule(Some("rows"), true)).is_ok());
    let mut bad = rule(None, true);
    bad.to_dept = bad.from_dept.clone();
    assert!(check_rule(&bad).is_err(), "no self dependency");
    bad = rule(Some("Rows!"), true);
    assert!(check_rule(&bad).is_err());
    bad = rule(None, true);
    bad.from_kind = "Bad".into();
    assert!(check_rule(&bad).is_err());
    assert!(check_role("uses").is_ok() && check_role("Uses").is_err());
    let t = rule_templates();
    let ns: std::collections::HashSet<_> = t.iter().map(|x| x.n).collect();
    assert_eq!(ns.len(), t.len(), "template numbers are unique");
    for x in t {
        assert_ne!(x.from_key, x.to_key);
        assert!(
            cablepath_showfile::template(x.from_key).is_some()
                && cablepath_showfile::template(x.to_key).is_some(),
            "{}",
            x.n
        );
        assert!(
            cablepath_showfile::template(x.from_key)
                .unwrap()
                .modules
                .contains(&x.from_kind),
            "template {} kind {} is a module of {}",
            x.n,
            x.from_kind,
            x.from_key
        );
    }
}
