//! Revamp stage 2 screens (ADR-0004): project measurement settings and the
//! drawing-scale prompt. Native SSR, synthetic drawings only.
#![recursion_limit = "512"]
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

// ---- Stage 3: calibration tool ----

use cablepath_desktop_ui::workspace::{CalibrateBar, CalibrateCtl, calibration_preview};
use cablepath_desktop_ui::workspace_state::Tool;

#[test]
fn calibration_preview_states_the_scale_in_both_systems() {
    let m = MeasurementSettingsDto::default();
    // 240 drawing units = 20 ft -> 1 unit = 1 in = 25.4 mm.
    let t = calibration_preview([0.0, 0.0], [240.0, 0.0], "20 ft", &m).unwrap();
    assert!(t.starts_with("240.000 unit\u{e9}s = 20' 0\""), "{t}");
    assert!(t.contains("(6096.000 mm)"), "{t}");
    assert!(t.contains("1 unit\u{e9} = 25.4000 mm = 1.00000 in"), "{t}");
    // Bare number: the project input unit (imperial default: feet).
    let bare = calibration_preview([0.0, 0.0], [240.0, 0.0], "20", &m).unwrap();
    assert_eq!(bare, t);
    // Metric entry in an imperial project.
    let mm = calibration_preview([0.0, 0.0], [0.0, 1_000.0], "5000 mm", &m).unwrap();
    assert!(mm.contains("1 unit\u{e9} = 5.0000 mm"), "{mm}");
    // Refusals, never guesses.
    assert!(calibration_preview([1.0, 1.0], [1.0, 1.0], "10 m", &m).is_err());
    assert!(calibration_preview([0.0, 0.0], [1.0, 0.0], "0 m", &m).is_err());
    assert!(calibration_preview([0.0, 0.0], [1.0, 0.0], "1 m 6 in", &m).is_err());
}

fn calib_ctl() -> CalibrateCtl {
    CalibrateCtl {
        on_apply: Callback::new(|_: ([f64; 2], [f64; 2], String)| {}),
        measurement: RwSignal::new(MeasurementSettingsDto::default()),
        error: RwSignal::new(None),
        busy: RwSignal::new(false),
    }
}

#[test]
fn calibrate_bar_guides_the_two_picks() {
    let ws = Workspace::new();
    ws.tool.set(Tool::Calibrate);
    let html =
        view! { <CalibrateBar ws=ws picks=RwSignal::new(Vec::new()) ctl=calib_ctl() /> }.to_html();
    assert!(html.contains("Cliquez le 1er point"), "{html}");
    assert!(html.contains("data-testid=\"calib-apply\"") && html.contains("disabled"));
    ws.calib.set(vec![[0.0, 0.0], [240.0, 0.0]]);
    let html =
        view! { <CalibrateBar ws=ws picks=RwSignal::new(Vec::new()) ctl=calib_ctl() /> }.to_html();
    assert!(html.contains("Distance r\u{e9}elle :"), "{html}");
}

#[test]
fn calibrate_button_is_disabled_without_a_saved_project() {
    use cablepath_desktop_ui::workspace::WorkspaceTools;
    let dto = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let ws = Workspace::new();
    let tools = |c: Option<CalibrateCtl>| {
        view! {
            <WorkspaceTools ws=ws picks=RwSignal::new(Vec::new()) vb=RwSignal::new(None)
                extents=dto.extents layers=dto.layers.clone() on_finish=Callback::new(|_: ()| {})
                calibrate=c />
        }
        .to_html()
    };
    let without = tools(None);
    assert!(
        without.contains("ouvrez ou cr\u{e9}ez un projet enregistr\u{e9}"),
        "{without}"
    );
    let with = tools(Some(calib_ctl()));
    assert!(with.contains("aria-keyshortcuts=\"E\""), "{with}");
    assert!(!with.contains("ouvrez ou cr\u{e9}ez un projet enregistr\u{e9}"));
}

#[test]
fn the_canvas_warns_when_a_drawing_is_uncalibrated() {
    use cablepath_desktop_ui::plan::PlanView;
    let unitless = plan_demo::plan_dto(&cablepath_cad::parse_dxf(UNITLESS, "u.dxf").unwrap());
    let venue = plan_demo::plan_dto(&plan_demo::venue_plan().unwrap());
    let render = |p: cablepath_app_dto::PlanDto| {
        view! {
            <PlanView plan=p picks=RwSignal::new(Vec::new()) ws=Workspace::new() vb=RwSignal::new(None)
                traced=Signal::stored(Vec::new()) unresolved=Signal::stored(Vec::new())
                error=Signal::stored(None) />
        }
        .to_html()
    };
    assert!(render(unitless).contains("canvas-uncalibrated"));
    assert!(!render(venue).contains("canvas-uncalibrated"));
}
