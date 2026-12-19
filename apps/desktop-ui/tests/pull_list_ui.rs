//! Pull list card (Rapports). SSR, SYNTHETIC data only.
#![recursion_limit = "512"]
use cablepath_app_dto::{PullLineDto, PullListDto, PullOutsideDto, PullProductDto};
use cablepath_desktop_ui::components::{ProjectCtl, PullListCard};
use cablepath_desktop_ui::format::UnitMode;
use leptos::prelude::*;

const FT: i64 = 304_800;

fn sample() -> PullListDto {
    PullListDto {
        rules_version: "PULL-2026-12-01".into(),
        inventory_revision: Some("INV-aaaaaaaaaaaa".into()),
        lines: vec![
            PullLineDto {
                family: "XLR3".into(),
                connector: "XLR3".into(),
                length_um: 50 * FT,
                needed: 3,
                owned: 15,
                shortfall: 0,
                products: vec![PullProductDto {
                    product_id: "900020".into(),
                    name: "XLR3 50'".into(),
                    owned: 15,
                }],
            },
            PullLineDto {
                family: "XLR3".into(),
                connector: "XLR3".into(),
                length_um: 100 * FT,
                needed: 11,
                owned: 8,
                shortfall: 3,
                products: vec![PullProductDto {
                    product_id: "900021".into(),
                    name: "XLR3 100'".into(),
                    owned: 8,
                }],
            },
        ],
        outside: vec![PullOutsideDto {
            catalog_revision: "LIB-CT-001-r2".into(),
            length_um: 30 * FT,
            count: 1,
            reason: "library".into(),
        }],
        short_count: 1,
        unresolved_count: 2,
    }
}

fn render(list: PullListDto) -> String {
    let ctl = ProjectCtl::inert(true, true);
    ctl.pull_list.set(list);
    let units = Signal::stored(UnitMode::default());
    view! { <PullListCard ctl=ctl units=units /> }.to_html()
}

#[test]
fn rows_show_products_owned_and_shortfall_from_the_core() {
    let html = render(sample());
    assert!(html.contains("data-testid=\"pull-table\""), "{html}");
    assert_eq!(html.matches("data-testid=\"pull-row\"").count(), 2);
    assert!(html.contains("900021"));
    assert!(html.contains("Manque 3"));
    assert!(html.contains("1 en manque"));
    assert!(html.contains("14 morceau(x) \u{b7} 2 ligne(s)"));
    assert!(html.contains("2 c\u{e2}ble(s) non r\u{e9}solu(s) non compt\u{e9}(s)"));
    assert!(html.contains("Inventaire INV-aaaaaaaaaaaa"));
    assert!(html.contains("data-testid=\"pull-outside\""));
    assert!(html.contains("Longueurs propres de la biblioth\u{e8}que"));
    let b = html.find("data-testid=\"pull-export-csv\"").unwrap();
    let tag = &html[html[..b].rfind('<').unwrap()..b + html[b..].find('>').unwrap()];
    assert!(!tag.contains("disabled"), "{tag}");
}

#[test]
fn empty_list_explains_and_disables_the_export() {
    let html = render(PullListDto::default());
    assert!(html.contains("data-testid=\"pull-empty\""), "{html}");
    assert!(html.contains("Aucun inventaire appliqu\u{e9}"));
    let b = html.find("data-testid=\"pull-export-csv\"").unwrap();
    let tag = &html[html[..b].rfind('<').unwrap()..b + html[b..].find('>').unwrap()];
    assert!(tag.contains("disabled"), "{tag}");
}
