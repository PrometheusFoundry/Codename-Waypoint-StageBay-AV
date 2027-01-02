//! Synthetic inventory CSV only. No real company rows belong in this repository.
use cablepath_equipment::inventory::{department_of, department_of_type, from_inventory_csv};

const CSV: &str = "\u{feff}\"Product Id\",\"Sort\",\"Product Name\",\"Manufacturer\",\"Part #\",\"Owned\",\"Weight (Kg)\",\"Is Package\"\r\n\
\"1\",\"0\",\"##### AUDIO #####\",\"\",\"\",\"0\",\"0\",\"No\"\r\n\
\"2\",\"0\",\"Synthetic XLR cable, 10 ft\",\"\u{200b}\",\"SYN-XLR-10\",\"12\",\"0.4\",\"No\"\r\n\
\"3\",\"0\",\"Synthetic \"\"Hub\"\" HDMI\",\"Acme\",\"\u{200b}\",\"3\",\"0\",\"No\"\r\n\
\"4\",\"0\",\"\",\"Acme\",\"\",\"1\",\"0\",\"No\"\r\n\
\"5\",\"0\",\"Synthetic mystery box\",\"\",\"\",\"1\",\"-3\",\"No\"\r\n";

#[test]
fn reads_items_and_skips_banners_and_nameless_rows() {
    let (t, notes) = from_inventory_csv(CSV.as_bytes()).unwrap();
    assert_eq!(t.len(), 3);
    assert_eq!(notes.len(), 2);
    assert_eq!(t[0].name, "Synthetic XLR cable, 10 ft");
    assert_eq!(
        t[0].manufacturer, "",
        "zero-width space means empty, not a value"
    );
    assert_eq!(t[0].weight_g, Some(400));
    assert_eq!(t[1].name, "Synthetic \"Hub\" HDMI");
    assert_eq!(
        t[1].weight_g, None,
        "0 means not recorded, never a real zero"
    );
    assert_eq!(t[2].weight_g, None, "a negative weight stays unknown");
}

#[test]
fn department_is_a_named_keyword_guess() {
    let (t, _) = from_inventory_csv(CSV.as_bytes()).unwrap();
    assert_eq!(department_of_type(&t[0]).as_deref(), Some("audio"));
    assert_eq!(department_of_type(&t[1]).as_deref(), Some("video"));
    assert_eq!(department_of_type(&t[2]).as_deref(), Some("other"));
    assert_eq!(department_of("Rallonge 25 pi"), "power");
    assert_eq!(department_of("Écran 55 po"), "video");
}

#[test]
fn same_file_gives_same_ids_and_bad_files_are_refused() {
    let a = from_inventory_csv(CSV.as_bytes()).unwrap().0;
    let b = from_inventory_csv(CSV.as_bytes()).unwrap().0;
    assert_eq!(a, b);
    assert!(from_inventory_csv(b"a,b\n1,2\n").is_err());
    assert!(from_inventory_csv(&[0xff, 0xfe, 0x00]).is_err());
}
