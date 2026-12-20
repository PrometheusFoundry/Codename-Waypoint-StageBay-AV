//! Label records from the synthetic takeoff. SYNTHETIC data only.

use cablepath_app_core::{SyntheticProject, snapshot};
use cablepath_export::{ExportMeta, label_records};
use cablepath_labels::{fill, layout, preset};

fn meta() -> ExportMeta {
    ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        project_name: "Synthétique".into(),
        generated_at: "2026-11-20T09:30:00Z".into(),
        synthetic: true,
        approved: false,
        length_format: cablepath_app_dto::units::measure::LengthFormat::FEET_INCHES_16,
        validation: Vec::new(),
    }
}

#[test]
fn one_record_per_cable_with_the_takeoff_fields() {
    let snap = snapshot(&SyntheticProject::new()).unwrap();
    let recs = label_records(&snap, &meta(), 2).unwrap();
    assert_eq!(recs.len(), snap.routes.len());
    for (rec, route) in recs.iter().zip(&snap.routes) {
        assert_eq!(rec.copies, 2);
        assert_eq!(rec.values["cable"], route.route_id);
        assert_eq!(rec.values["from"], route.from.clone().unwrap_or_default());
        assert!(["ok", "non résolu"].contains(&rec.values["status"].as_str()));
        // An unresolved cable never shows a length.
        if rec.values["status"] != "ok" {
            assert_eq!(rec.values["length"], "?");
        }
    }
    // Lays out on a sheet: 2 copies each, no field left as {name}.
    let sheet = preset("avery-5160").unwrap();
    let placed = layout(&recs, sheet, 0);
    assert_eq!(placed.len(), recs.len() * 2);
    let text = fill("{cable}: {from} > {to} {length}", &recs[0]);
    assert!(!text.contains('{'), "{text}");
}

#[test]
fn label_sheet_pdf_is_a_valid_deterministic_pdf_with_the_cables() {
    use cablepath_export::label_sheet_pdf;
    let snap = snapshot(&SyntheticProject::new()).unwrap();
    let recs = label_records(&snap, &meta(), 1).unwrap();
    let sheet = preset("avery-5160").unwrap();
    let a = label_sheet_pdf(&recs, sheet, 4, "Étiquettes");
    assert_eq!(a, label_sheet_pdf(&recs, sheet, 4, "Étiquettes"));
    let text = String::from_utf8_lossy(&a);
    assert!(text.starts_with("%PDF-1.4"));
    assert!(text.trim_end().ends_with("%%EOF"));
    assert!(text.contains("/MediaBox [0 0 612 792]"));
    assert!(
        text.contains(&format!("({})", recs[0].values["cable"])),
        "first cable id on the page"
    );
    // Start slot 4 on Avery 5160 (3 columns): first label is row 2, column 2.
    let f = sheet.frame(4);
    assert!(f.y > sheet.frame(0).y);
}
