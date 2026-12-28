//! Video & LED workspace (SSR): no project, no LED data yet, a saved project, an unreadable one.
use cablepath_desktop_ui::ledwall_ui::VideoLedWorkspace;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use leptos::prelude::*;

fn json() -> String {
    let panel = cablepath_ledwall::catalog::panel_named("Unilumin UPAD IV 2.6").unwrap();
    let mut wall = cablepath_ledwall::Wall::new("Main Wall", 0, 16, 8);
    wall.processor = None;
    serde_json::to_string(&cablepath_ledwall::LedProject {
        name: "synthetic".into(),
        panel_types: vec![panel],
        walls: vec![wall],
        ..Default::default()
    })
    .unwrap()
}

fn render(open: bool, led: Option<String>) -> String {
    let ctl = ProjectCtl::inert(open, true);
    ctl.led_project.set(led);
    view! { <VideoLedWorkspace ctl=Some(ctl).filter(|c| c.open.get_untracked()) /> }.to_html()
}

#[test]
fn without_a_project_it_asks_to_open_one() {
    let html = render(false, None);
    assert!(html.contains("led-no-project"), "{html}");
    assert!(!html.contains("led-map"));
}

#[test]
fn a_project_without_led_data_offers_a_starting_point() {
    let html = render(true, None);
    assert!(html.contains("led-create"), "{html}");
    // Opening an existing LED Wall Tool file is offered from the empty state, without a replace tick.
    assert!(html.contains("led-import-go"), "{html}");
    assert!(!html.contains("led-import-replace"), "{html}");
    assert!(!html.contains("led-map"));
}

#[test]
fn a_saved_wall_shows_its_map_totals_and_a_missing_processor() {
    let html = render(true, Some(json()));
    assert!(html.contains("led-map"), "{html}");
    // With LED data present an import asks for the replace tick.
    assert!(html.contains("led-import-replace"), "{html}");
    // 16 x 8 panels at 500 mm = 8 m x 4 m; the planner's own numbers, not typed here.
    assert!(html.contains("128"), "panel total: {html}");
    assert!(
        html.contains("led-findings"),
        "no processor must be reported: {html}"
    );
    assert!(html.contains("Main Wall \u{b7} "), "{html}");
    assert!(html.contains("led-tab-procs"), "processors tab: {html}");
    assert!(html.contains("led-disclaimer"), "{html}");
    assert!(html.contains("led-tab-labels"), "{html}");
    assert!(html.contains("led-tab-comp"), "{html}");
    assert!(html.contains("led-tab-view3d"), "{html}");
    assert!(html.contains("led-tab-canvas"), "{html}");
    assert!(html.contains("led-totals"), "{html}");
    // One hinge input per gap: 15 between 16 columns, 7 between 8 rows.
    assert!(html.contains("led-i-colhinge-14"), "{html}");
    assert!(!html.contains("led-i-colhinge-15"), "{html}");
    assert!(html.contains("led-i-rowhinge-6"), "{html}");
    assert!(!html.contains("led-i-rowhinge-7"), "{html}");
}

#[test]
fn unreadable_saved_text_is_reported_not_hidden() {
    let html = render(true, Some("{\"walls\": 3}".into()));
    assert!(html.contains("led-bad"), "{html}");
}

#[test]
fn the_inspector_and_processor_settings_show_for_a_saved_wall() {
    let proc = {
        let mut p: cablepath_ledwall::LedProject = serde_json::from_str(&json()).unwrap();
        let spec = cablepath_ledwall::catalog::processor_named("Tessera SX40").unwrap();
        p.processors.push(cablepath_ledwall::Processor {
            id: 1,
            name: "SX40 1".into(),
            number: "1".into(),
            spec,
            input_w: 3840,
            input_h: 2160,
            distros: 2,
            auto_distros: false,
            backup: false,
            port_pixels_override: 0,
            receiving_card: String::new(),
            use_fiber: false,
            fiber_backup: false,
            source: None,
            source_output: 0,
        });
        p.walls[0].processor = Some(1);
        serde_json::to_string(&p).unwrap()
    };
    let html = render(true, Some(proc));
    for id in [
        "led-inspector",
        "led-i-name",
        "led-i-proc",
        "led-i-datapat",
        "led-i-powpat",
        "led-i-cx",
        "led-i-flown",
        "led-p1-W",
        "led-p1-H",
        "led-p1-Distros",
        "led-p1-backup",
    ] {
        assert!(html.contains(id), "{id}: {html}");
    }
    // The wall is assigned, so the "no processor" finding is gone.
    assert!(
        !html.contains("The wall has no processor")
            && !html.contains("n\u{2019}a pas de processeur")
    );
}

#[test]
fn rigging_items_are_listed_with_their_attach_count() {
    let mut p: cablepath_ledwall::LedProject = serde_json::from_str(&json()).unwrap();
    p.walls[0].rig = vec![cablepath_ledwall::RigItem {
        name: "Bumper".into(),
        every: 5,
        per_point: 2,
        grams: 12_000,
        columns: None,
    }];
    let html = render(true, Some(serde_json::to_string(&p).unwrap()));
    assert!(html.contains("led-rig-add"), "{html}");
    assert!(html.contains("led-rig-0-name"), "{html}");
    // 16 columns, every 5 from the first, plus the last: columns 1, 6, 11, 16 = 4 points x 2 pieces.
    assert!(html.contains("8 \u{d7}"), "{html}");
    assert!(!html.contains("led-rig-1"), "{html}");
}

fn editor_html(tpl: usize, p: &cablepath_ledwall::LedProject) -> String {
    // The editor's view tree is deep: in a debug build it can pass the 2 MB
    // default stack of a test thread, so it is rendered on a bigger one.
    let p = p.clone();
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            use cablepath_desktop_ui::ledwall_label_editor::LabelEditor;
            let ctl = ProjectCtl::inert(true, true);
            let parsed = Memo::new({
                let p = p.clone();
                move |_| Some(Ok::<_, String>(p.clone()))
            });
            let tpl = RwSignal::new(tpl);
            let el = RwSignal::new(0usize);
            view! { <LabelEditor ctl=ctl parsed=parsed tpl=tpl el=el /> }.to_html()
        })
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn a_built_in_label_template_is_copied_before_editing_and_a_copy_is_editable() {
    let mut p: cablepath_ledwall::LedProject = serde_json::from_str(&json()).unwrap();
    let html = editor_html(0, &p);
    assert!(html.contains("led-label-dup"), "{html}");
    assert!(!html.contains("led-label-editor"), "{html}");
    let nb = cablepath_ledwall::labels::built_ins().len();
    p.label_templates
        .push(cablepath_ledwall::labels::cable_flag().duplicate("custom-1", "Mine"));
    let html = editor_html(nb, &p);
    assert!(html.contains("led-label-editor"), "{html}");
    assert!(html.contains("led-lt-name"), "{html}");
    assert!(html.contains("led-lel-0"), "{html}");
    assert!(html.contains("led-label-element"), "{html}");
    assert!(!html.contains("led-label-dup"), "{html}");
}

#[test]
fn a_copied_template_offers_pictures_and_the_cables_it_prints() {
    let mut p: cablepath_ledwall::LedProject = serde_json::from_str(&json()).unwrap();
    p.label_templates
        .push(cablepath_ledwall::labels::cable_flag().duplicate("custom-1", "Mine"));
    let html = editor_html(cablepath_ledwall::labels::built_ins().len(), &p);
    for id in [
        "led-le-add-image",
        "led-le-add-logo",
        "led-lt-logo",
        "led-lt-media-0",
        "led-lt-media-6",
    ] {
        assert!(html.contains(id), "{id}: {html}");
    }
}

#[test]
fn the_revisions_of_the_drawing_set_can_be_listed_and_added() {
    let mut p: cablepath_ledwall::LedProject = serde_json::from_str(&json()).unwrap();
    let html = render(true, Some(json()));
    assert!(
        html.contains("led-revisions") && html.contains("led-rev-add"),
        "{html}"
    );
    assert!(!html.contains("led-rev-0-rev"), "{html}");
    p.revisions = vec![cablepath_ledwall::TitleRevision {
        rev: "A".into(),
        description: "Issued for build".into(),
        ..Default::default()
    }];
    let html = render(true, Some(serde_json::to_string(&p).unwrap()));
    for id in [
        "led-rev-0-rev",
        "led-rev-0-date",
        "led-rev-0-desc",
        "led-rev-0-by",
        "led-rev-0-del",
    ] {
        assert!(html.contains(id), "{id}: {html}");
    }
}
