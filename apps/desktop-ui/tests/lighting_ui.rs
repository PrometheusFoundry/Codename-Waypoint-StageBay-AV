use cablepath_app_dto::{CueListDto, FixtureDto};
use cablepath_desktop_ui::lighting_ui::LightingSection;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use leptos::prelude::*;

fn fx(id: &str, name: &str, universe: i64, address: i64, n: usize) -> FixtureDto {
    FixtureDto {
        id: id.into(),
        name: name.into(),
        protocol: "sacn".into(),
        universe,
        address,
        attrs: (0..n).map(|i| format!("A{i}")).collect(),
        ..FixtureDto::default()
    }
}

fn page(fixtures: Vec<FixtureDto>) -> String {
    let ctl = ProjectCtl::inert(true, true);
    ctl.cue_list.set(CueListDto {
        fixtures,
        ..CueListDto::default()
    });
    view! { <LightingSection ctl=Some(ctl) /> }.to_html()
}

#[test]
fn an_empty_patch_says_so_and_draws_no_universe() {
    let html = page(vec![]);
    assert!(html.contains("data-testid=\"lt-empty\""), "{html}");
    assert!(!html.contains("data-testid=\"lt-universe\""));
}

#[test]
fn overlapping_fixtures_are_flagged_with_their_channels() {
    let html = page(vec![
        fx("a", "Wash", 1, 1, 3),
        fx("b", "Spot", 1, 3, 2),
        fx("c", "Bar", 2, 10, 4),
    ]);
    assert_eq!(html.matches("data-testid=\"lt-universe\"").count(), 2);
    assert_eq!(html.matches("data-testid=\"lt-clashes\"").count(), 1);
    assert!(html.contains("conflit aux canaux"), "{html}");
    assert_eq!(html.matches("data-testid=\"lt-fixture\"").count(), 3);
    // The first fixture is chosen by default and its span shown.
    assert!(html.contains("1 \u{2192} 3"), "{html}");
}

#[test]
fn a_library_mode_lands_on_the_first_free_channels_with_a_fresh_name_and_id() {
    use cablepath_desktop_ui::lighting_ui::fixture_from_mode;
    let l = CueListDto {
        fixtures: vec![fx("fx1", "Mac 700", 1, 1, 20), fx("fx3", "Bar", 1, 25, 4)],
        ..CueListDto::default()
    };
    let f = fixture_from_mode(&l, "Mac 700", 16, &[]).unwrap();
    assert_eq!((f.address, f.universe), (29, 1));
    assert_eq!(f.name, "Mac 700 2");
    assert_eq!(f.id, "fx2");
    assert_eq!(f.attrs.len(), 16);
    assert_eq!(f.attrs[0], "Ch1");
    // A name with a forbidden character is made valid, not refused.
    assert_eq!(
        fixture_from_mode(&l, "Aura X.B", 4, &[]).unwrap().name,
        "Aura X-B"
    );
    assert!(fixture_from_mode(&l, "X", 0, &[]).is_err());
    assert!(fixture_from_mode(&l, "X", 600, &[]).is_err());
    assert!(fixture_from_mode(&l, "X", 500, &[]).is_err());
}

#[test]
fn library_slot_names_name_the_channels_and_set_the_width() {
    use cablepath_desktop_ui::lighting_ui::fixture_from_mode;
    let l = CueListDto::default();
    let slots: Vec<String> = ["Pan", "PanFine", "Dimmer"].map(String::from).to_vec();
    // The slot list wins over the channel count the type reports.
    let f = fixture_from_mode(&l, "Spot", 9, &slots).unwrap();
    assert_eq!(f.attrs, slots);
    assert_eq!(f.address, 1);
}

fn placed_fx(id: &str, name: &str, group: &str, at: Option<(i64, i64)>) -> FixtureDto {
    FixtureDto {
        group: group.into(),
        plot_x_mm: at.map(|p| p.0),
        plot_y_mm: at.map(|p| p.1),
        ..fx(id, name, 1, 1, 1)
    }
}

#[test]
fn the_group_shows_in_the_list_and_the_inspector_and_a_filter_appears() {
    let html = page(vec![
        placed_fx("a", "Wash", "Front", None),
        placed_fx("b", "Bar", "", None),
    ]);
    assert!(html.contains("lt-group-filter"), "{html}");
    assert!(
        html.contains("lt-group-in") && html.contains("lt-x-in") && html.contains("lt-y-in"),
        "{html}"
    );
    assert!(html.contains("Front"), "{html}");
    // No group anywhere: no filter.
    assert!(!page(vec![placed_fx("a", "Wash", "", None)]).contains("lt-group-filter"));
}

#[test]
fn the_plot_draws_placed_fixtures_and_lists_the_others() {
    use cablepath_desktop_ui::lighting_plot::PlotView;
    let ctl = ProjectCtl::inert(true, true);
    let list = RwSignal::new(CueListDto {
        fixtures: vec![
            placed_fx("a", "Wash", "Front", Some((1500, 2500))),
            placed_fx("b", "Bar", "Front", Some((-3000, 0))),
            placed_fx("c", "Floating", "", None),
        ],
        ..CueListDto::default()
    });
    let html = view! { <PlotView list=list pick=RwSignal::new(0) on_save=Callback::new(|_| {}) busy=ctl.busy /> }.to_html();
    assert_eq!(html.matches("data-testid=\"lt-dot\"").count(), 2, "{html}");
    assert_eq!(
        html.matches("data-testid=\"lt-unplaced\"").count(),
        1,
        "{html}"
    );
    assert!(
        html.contains("lt-shift-group") && html.contains("lt-pcell"),
        "{html}"
    );
    // 20 x 12 cells at least.
    assert!(
        html.matches("lt-pcell").count() >= 240,
        "{}",
        html.matches("lt-pcell").count()
    );
}
