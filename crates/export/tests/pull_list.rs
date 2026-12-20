//! Pull list CSV export. SYNTHETIC data only.

use cablepath_app_dto::units::measure::LengthFormat;
use cablepath_app_dto::{PullLineDto, PullListDto, PullOutsideDto, PullProductDto};
use cablepath_export::{ExportError, ExportMeta, pull_list_to_csv};

const FT: i64 = 304_800;

fn meta() -> ExportMeta {
    ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        project_name: "Projet synthétique".into(),
        generated_at: "2026-12-01T09:30:00Z".into(),
        synthetic: true,
        approved: false,
        length_format: LengthFormat::FEET_INCHES_16,
        validation: Vec::new(),
    }
}

fn list() -> PullListDto {
    PullListDto {
        rules_version: "PULL-2026-12-01".into(),
        inventory_revision: Some("INV-aaaaaaaaaaaa".into()),
        lines: vec![PullLineDto {
            family: "UG (Edison)".into(),
            connector: "NEMA 5-15".into(),
            length_um: 25 * FT,
            needed: 7,
            owned: 5,
            shortfall: 2,
            products: vec![
                PullProductDto {
                    product_id: "900035".into(),
                    name: "=UG 25'".into(),
                    owned: 4,
                },
                PullProductDto {
                    product_id: "900036".into(),
                    name: "UG 25' @ box".into(),
                    owned: 1,
                },
            ],
        }],
        outside: vec![PullOutsideDto {
            catalog_revision: "LIB-CT-001-r2".into(),
            length_um: 30 * FT,
            count: 1,
            reason: "library".into(),
        }],
        short_count: 1,
        unresolved_count: 0,
    }
}

fn text(bytes: Vec<u8>) -> String {
    let s = String::from_utf8(bytes).unwrap();
    assert!(s.starts_with('\u{feff}'));
    s.trim_start_matches('\u{feff}').to_string()
}

#[test]
fn rows_are_exact_lengths_products_and_shortfall() {
    let s = text(pull_list_to_csv(&list(), &meta()).unwrap());
    let lines: Vec<&str> = s.split("\r\n").collect();
    assert_eq!(
        lines[0],
        "Famille,Connecteur,Longueur (ft-in),Longueur (µm),Requis,Possédé,Manque,No produit,Produit,Statut,Révision catalogue,Règles"
    );
    // The formula guard prefixes a product cell that starts with '='.
    assert_eq!(
        lines[1],
        "UG (Edison),NEMA 5-15,25' 0\",7620000,7,5,2,900035 | 900036,'=UG 25' | UG 25' @ box,MANQUE,INV-aaaaaaaaaaaa/UG (Edison),PULL-2026-12-01"
            .replace("25' 0\",", "\"25' 0\"\"\",")
    );
    assert!(lines[2].contains("HORS INVENTAIRE : longueurs propres de la bibliothèque"));
    assert!(lines[2].contains("LIB-CT-001-r2"));
    assert_eq!(lines.len(), 4); // header, 2 rows, trailing empty
}

#[test]
fn same_input_same_bytes_and_bad_clock_refused() {
    assert_eq!(
        pull_list_to_csv(&list(), &meta()).unwrap(),
        pull_list_to_csv(&list(), &meta()).unwrap()
    );
    let bad = ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        generated_at: "hier".into(),
        ..meta()
    };
    assert!(matches!(
        pull_list_to_csv(&list(), &bad),
        Err(ExportError::InvalidGeneratedAt(_))
    ));
}
