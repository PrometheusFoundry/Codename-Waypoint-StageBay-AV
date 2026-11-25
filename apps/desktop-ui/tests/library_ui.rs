//! Cable library screen (spec §8): rows, filters and form values come from
//! the core's DTOs; the UI converts no length.
use cablepath_app_dto::CableTypeDto;
use cablepath_desktop_ui::format::UnitMode;
use cablepath_desktop_ui::library_ui::{
    LibraryCtl, LibrarySection, form_input, lengths_text, matches_search,
};
use leptos::prelude::*;

const FOOT_UM: i64 = 304_800;

fn ty(id: &str, name: &str, category: &str, archived: bool) -> CableTypeDto {
    CableTypeDto {
        type_id: id.into(),
        name: name.into(),
        category: category.into(),
        manufacturer: "Belden".into(),
        part_number: "1694A".into(),
        description: String::new(),
        connector: "BNC".into(),
        color: "#22d3ee".into(),
        default_quantity: 1,
        notes: String::new(),
        stock: "own".into(),
        lengths_um: vec![25 * FOOT_UM, 50 * FOOT_UM],
        catalog_revision: Some(format!("LIB-{id}-r1")),
        archived,
        revision: 1,
        routes: 2,
    }
}

fn html_of(ctl: Option<LibraryCtl>) -> String {
    view! { <LibrarySection ctl=ctl /> }.to_html()
}

#[test]
fn lengths_use_the_project_format_and_the_form_separator() {
    let t = ty("CT-001", "SDI 12G", "Vidéo", false);
    let text = lengths_text(&t, UnitMode::FeetInches);
    assert_eq!(text.matches("; ").count(), 1, "{text}");
    assert!(text.contains("25'") && text.contains("50'"), "{text}");
    // The edit form starts from the same text; an inventory type has none.
    assert_eq!(form_input(Some(&t), UnitMode::FeetInches).lengths, text);
    let mut inv = t.clone();
    inv.stock = "inventory".into();
    assert_eq!(form_input(Some(&inv), UnitMode::FeetInches).lengths, "");
    let blank = form_input(None, UnitMode::FeetInches);
    assert_eq!((blank.stock.as_str(), blank.default_quantity), ("own", 1));
}

#[test]
fn search_matches_name_id_category_connector_and_part_number() {
    let t = ty("CT-007", "SDI 12G", "Vidéo", false);
    for q in ["sdi", "ct-007", "VIDÉO", "bnc", "1694", "  "] {
        assert!(matches_search(&t, q), "{q}");
    }
    assert!(!matches_search(&t, "xlr"));
}

#[test]
fn section_lists_active_types_and_hides_archived_ones() {
    let ctl = LibraryCtl::inert(true);
    ctl.types.set(vec![
        ty("CT-001", "SDI 12G", "Vidéo", false),
        ty("CT-002", "XLR3 ancien", "Audio", true),
    ]);
    let html = html_of(Some(ctl));
    assert_eq!(html.matches("data-testid=\"lib-row\"").count(), 1);
    assert!(html.contains("data-type=\"CT-001\""));
    assert!(!html.contains("data-type=\"CT-002\""));
    // The catalog revision the calculation records is shown on the lengths.
    assert!(html.contains("title=\"LIB-CT-001-r1\""));
    // Categories feed the filter.
    assert!(
        html.contains("<option value=\"Vidéo\"") || html.contains("<option value=\"Vid&#233;o\"")
    );
}

#[test]
fn section_without_a_project_explains_where_the_library_lives() {
    let closed = html_of(Some(LibraryCtl::inert(false)));
    assert!(closed.contains("Ouvrez ou cr"));
    assert!(!closed.contains("data-testid=\"lib-new\""));
    let none = html_of(None);
    assert!(!none.contains("data-testid=\"lib-table\""));
    let empty = html_of(Some(LibraryCtl::inert(true)));
    assert!(empty.contains("data-testid=\"lib-empty\""));
}

#[test]
fn the_form_opens_on_new_type_and_on_edit() {
    let ctl = LibraryCtl::inert(true);
    ctl.types.set(vec![ty("CT-001", "SDI 12G", "Vidéo", false)]);
    ctl.form.set(Some(Some("CT-001".into())));
    let html = html_of(Some(ctl));
    assert!(html.contains("data-testid=\"lib-form\""));
    assert!(html.contains("Modifier CT-001"));
    let ctl = LibraryCtl::inert(true);
    ctl.form.set(Some(None));
    ctl.error.set(Some("nom requis".into()));
    let html = html_of(Some(ctl));
    assert!(html.contains("Nouveau type de c"));
    assert!(html.contains("data-testid=\"lib-error\""));
}

#[test]
fn library_commands_send_the_input_unchanged() {
    use cablepath_app_dto::CableTypeInputDto;
    use cablepath_desktop_ui::api;
    let input = CableTypeInputDto {
        name: "SDI 12G".into(),
        lengths: "25'; 50'".into(),
        stock: "own".into(),
        default_quantity: 2,
        ..Default::default()
    };
    let a = api::ws_create_cable_type_args(&input);
    let back: CableTypeInputDto = serde_json::from_value(a["input"].clone()).unwrap();
    assert_eq!(back.lengths, "25'; 50'");
    let u = api::ws_update_cable_type_args("CT-001", &input);
    assert_eq!(u["typeId"], "CT-001");
    assert_eq!(
        api::ws_archive_cable_type_args("CT-001", true),
        serde_json::json!({ "typeId": "CT-001", "archived": true })
    );
    assert_eq!(
        api::ws_duplicate_cable_type_args("CT-002"),
        serde_json::json!({ "typeId": "CT-002" })
    );
}
