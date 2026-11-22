//! Revamp stage 2 screens (ADR-0004): project measurement settings and the
//! drawing-scale prompt. Native SSR, synthetic drawings only.
use cablepath_app_dto::MeasurementSettingsDto;
use cablepath_desktop_ui::plan_demo;
use cablepath_desktop_ui::project_ui::{MeasurementCard, ProjectCtl, measurement_preview};
use cablepath_desktop_ui::workspace::{DrawingInfo, DrawingScaleForm};
use cablepath_desktop_ui::workspace_state::Workspace;
use leptos::prelude::*;

const UNITLESS: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-unitless-r2018.dxf");

#[test]
fn preview_uses_the_shared_formatter() {
    let mut d = MeasurementSettingsDto::default();
    assert_eq!(
        measurement_preview(&d).unwrap(),
        "24.6 m \u{2192} 80' 8 9/16\"\u{2191}"
    );
    d.imperial.style = "ft_decimal".into();
    d.imperial.rounding = "nearest".into();
    d.imperial.notation = "words".into();
    assert_eq!(
        measurement_preview(&d).unwrap(),
        "24.6 m \u{2192} 80.71 ft\u{2248}"
    );
    d.system = "metric".into();
    assert_eq!(measurement_preview(&d).unwrap(), "24.6 m \u{2192} 24.600 m");
    d.metric.fraction_den = 10;
    assert!(measurement_preview(&d).is_err());
}

#[test]
fn measurement_card_shows_the_saved_settings() {
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <MeasurementCard ctl=ctl /> }.to_html();
    assert!(html.contains("Mesures du projet"));
    assert!(html.contains("data-testid=\"ms-system\""));
    assert!(
        html.contains("80&#x27; 8 9/16") || html.contains("80' 8 9/16"),
        "{html}"
    );
    assert!(html.contains("Enregistrer les mesures"));
}

#[test]
fn an_unitless_drawing_asks_for_its_unit_and_never_guesses() {
    let plan = cablepath_cad::parse_dxf(UNITLESS, "unitless.dxf").unwrap();
    let dto = plan_demo::plan_dto(&plan);
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <DrawingScaleForm plan=dto.clone() ctl=ctl /> }.to_html();
    assert!(html.contains("data-testid=\"scale-unknown\""), "{html}");
    assert!(html.contains("Confirmer l"));
    assert!(!html.contains("scale-clear"));
    // Preselected from the project's hint (imperial default: inch), still
    // only a suggestion until the button is pressed.
    assert!(html.contains("value=\"in\" selected"), "{html}");
    // Without a project (demo), no form.
    let demo = view! { <DrawingInfo plan=dto ws=Workspace::new() /> }.to_html();
    assert!(!demo.contains("drawing-scale"));
}

#[test]
fn a_header_drawing_offers_a_correction_but_no_warning() {
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let ctl = ProjectCtl::inert(true, true);
    let html = view! { <DrawingInfo plan=dto ws=Workspace::new() project=Some(ctl) /> }.to_html();
    assert!(html.contains("data-testid=\"drawing-scale\""));
    assert!(!html.contains("scale-unknown"));
    assert!(html.contains("Corriger l"));
    assert!(!html.contains("scale-clear"));
}
