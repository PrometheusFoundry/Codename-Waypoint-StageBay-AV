use cablepath_showfile::report::{Lang, payload_summary};

#[test]
fn summary_takes_scalars_in_key_order_and_skips_nested_values() {
    let (label, d) = payload_summary(r#"{"title":"Mur","b":2,"a":true,"n":{"x":1},"l":[1]}"#, 100);
    assert_eq!(label, "Mur");
    assert_eq!(d, "a=true; b=2; title=Mur");
}

#[test]
fn summary_is_cut_and_tolerates_junk() {
    let (_, d) = payload_summary(r#"{"k":"aaaaaaaaaaaaaaaaaaaa"}"#, 10);
    assert_eq!(d, "k=aaaaa...");
    assert_eq!(
        payload_summary("not json", 10),
        (String::new(), String::new())
    );
    assert_eq!(payload_summary("[1]", 10), (String::new(), String::new()));
}

#[test]
fn english_is_the_default_language() {
    assert_eq!(Lang::default().pick("fr", "en"), "en");
}
