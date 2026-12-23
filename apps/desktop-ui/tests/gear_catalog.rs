use cablepath_app_dto::equipment::EquipmentTypeDto;
use cablepath_desktop_ui::gear_catalog::{EQUIPMENT, GearCatalog, add, entries, filter, fresh_id};
use cablepath_gear::Gear;
use leptos::prelude::*;

fn par() -> EquipmentTypeDto {
    EquipmentTypeDto {
        id: "eq-1".into(),
        manufacturer: "Synthetic Test Co".into(),
        name: "LED Par".into(),
        modes: vec![("RGB".into(), 3)],
        ..Default::default()
    }
}

#[test]
fn the_catalog_lists_library_models_then_imported_fixture_types() {
    let all = entries(&[par()]);
    assert!(
        all.iter().any(|e| e.library && e.ports > 0),
        "library models come with ports"
    );
    let last = all.last().unwrap();
    assert!(!last.library && last.kind == EQUIPMENT && last.ports == 0);
    assert!(all.iter().filter(|e| e.library).count() >= 1);
}

#[test]
fn search_ignores_case_and_the_kind_filter_narrows() {
    let all = entries(&[par()]);
    assert_eq!(filter(&all, "led par", "").len(), 1);
    assert_eq!(filter(&all, "SYNTHETIC", "").len(), 1);
    assert_eq!(filter(&all, "", EQUIPMENT).len(), 1);
    assert!(filter(&all, "no such thing", "").is_empty());
    assert_eq!(filter(&all, "", "").len(), all.len());
}

#[test]
fn adding_gives_a_fresh_id_each_time_and_keeps_the_ports_of_a_library_model() {
    let all = entries(&[par()]);
    let mut g = Gear::default();
    let lib = all.iter().find(|e| e.library && e.ports > 0).unwrap();
    let a = add(&mut g, lib).unwrap();
    let b = add(&mut g, lib).unwrap();
    assert_ne!(a, b);
    assert_eq!(g.items.len(), 2);
    let ports: usize = g
        .item(&a)
        .unwrap()
        .modules
        .iter()
        .map(|m| m.ports.len())
        .sum();
    assert!(ports >= lib.ports, "{ports} < {}", lib.ports);
    // An imported fixture type is a device with its maker and name and no ports.
    let fx = add(&mut g, all.last().unwrap()).unwrap();
    let it = g.item(&fx).unwrap();
    assert_eq!(
        (it.mfr.as_str(), it.model.as_str()),
        ("Synthetic Test Co", "LED Par")
    );
    assert!(it.modules.is_empty());
    assert!(fx.starts_with("LEDPAR-"), "{fx}");
    assert_eq!(fresh_id(&Gear::default(), "!!!"), "DEV-1");
}

#[test]
fn the_panel_renders_a_row_per_entry_with_an_add_button() {
    let eq = RwSignal::new(vec![par()]);
    let html = view! { <GearCatalog equipment=eq.into() on_add=Callback::new(|_| {}) /> }.to_html();
    let n = entries(&[par()]).len();
    assert_eq!(
        html.matches("data-testid=\"gear-cat-row\"").count(),
        n,
        "{html}"
    );
    assert_eq!(html.matches("data-testid=\"gear-cat-add\"").count(), n);
    assert!(html.contains("gear-cat-search") && html.contains("gear-cat-kind"));
}
