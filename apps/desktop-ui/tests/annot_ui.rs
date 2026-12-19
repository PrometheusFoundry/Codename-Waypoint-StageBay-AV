//! "Plan annoté (DXF)" block of the export card (spec §14). SSR.
use cablepath_app_dto::ExportResultDto;
use cablepath_desktop_ui::project_ui::{ExportCard, ProjectCtl};
use leptos::prelude::*;

fn render(ready: bool, done: Option<Result<ExportResultDto, String>>) -> String {
    let ctl = ProjectCtl::inert(true, ready);
    ctl.annot_export.set(done);
    view! { <ExportCard ctl=ctl /> }.to_html()
}

#[test]
fn the_button_waits_for_a_drawing_and_names_the_layer() {
    let off = render(false, None);
    assert!(off.contains("data-testid=\"export-dxf\""));
    assert!(off.contains("STAGEBAY-ROUTES"));
    let btn_off = off.split("data-testid=\"export-dxf\"").nth(1).unwrap();
    assert!(
        btn_off.split('>').next().unwrap().contains("disabled"),
        "{btn_off}"
    );
    let on = render(true, None);
    let btn_on = on.split("data-testid=\"export-dxf\"").nth(1).unwrap();
    assert!(!btn_on.split('>').next().unwrap().contains("disabled"));
    assert!(!on.contains("annot-export-result"));
}

#[test]
fn the_result_and_the_refusal_are_shown() {
    let ok = render(
        true,
        Some(Ok(ExportResultDto {
            path: "C:\\P\\exports\\P-annotations.dxf".into(),
            size_bytes: 10,
            route_count: 3,
            unresolved_count: 1,
        })),
    );
    assert!(
        ok.contains("annot-export-result") && ok.contains("3 c"),
        "{ok}"
    );
    assert!(ok.contains("P-annotations.dxf"));
    let err = render(true, Some(Err("aucun câble tracé".into())));
    assert!(err.contains("annot-export-error") && err.contains("aucun câble tracé"));
}
