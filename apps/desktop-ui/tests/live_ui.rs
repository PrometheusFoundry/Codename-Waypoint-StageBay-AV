//! The live view: what it says about the show, and that it lists the project's
//! cues. The times themselves are tested in `cablepath_showctl::live`.

use cablepath_app_dto::CueListDto;
use cablepath_desktop_ui::cue_ui::{SECTION, add_to, is_section, length};
use cablepath_desktop_ui::live_ui::*;
use cablepath_desktop_ui::project_ui::ProjectCtl;
use leptos::prelude::*;

/// Views with an effect or a keyed list start a task; a test has no browser to run it.
fn executor() {
    let _ = any_spawner::Executor::init_futures_executor();
}

fn list() -> CueListDto {
    let mut l = CueListDto::default();
    add_to(&mut l, SECTION).name = "Ouverture".into();
    let c = add_to(&mut l, "memo");
    c.name = "Mot de bienvenue".into();
    c.duration_ms = 600_000;
    let c = add_to(&mut l, "light");
    c.name = "Noir salle".into();
    c.fade_ms = 3000;
    l.start_ms = Some(19 * 3_600_000 + 30 * 60_000);
    l
}

#[test]
fn the_countdown_rounds_up_and_marks_overtime() {
    assert_eq!(countdown(79_000), "00:01:19");
    assert_eq!(countdown(78_001), "00:01:19");
    assert_eq!(countdown(0), "00:00:00");
    assert_eq!(countdown(-999), "00:00:00");
    assert_eq!(countdown(-61_500), "+00:01:01");
}

#[test]
fn late_and_early_are_said_in_words() {
    assert_eq!(drift(398_000), "Retard 6:38");
    assert_eq!(drift(-60_000), "Avance 1:00");
    assert_eq!(drift(999), "À l'heure");
}

#[test]
fn a_start_time_is_shown_as_it_is_typed() {
    assert_eq!(time_field(9 * 3_600_000), "09:00");
    assert_eq!(time_field(9 * 3_600_000 + 5000), "09:00:05");
}

#[test]
fn a_section_takes_no_number_and_the_engine_never_starts_it() {
    let l = list();
    let numbers: Vec<_> = l.cues.iter().map(|c| c.number.as_str()).collect();
    assert_eq!(numbers, ["", "1", "2"]);
    assert!(is_section(&l.cues[0]) && !is_section(&l.cues[1]));
    assert_eq!(l.cues.iter().map(length).sum::<i64>(), 603_000);
    let e = cablepath_showctl::Engine::new(
        cablepath_desktop_ui::cue_ui::engine_cues(&l).expect("readable"),
    );
    assert_eq!(e.standby_id(), Some(2), "GO starts the first real cue");
}

#[test]
fn the_page_lists_the_cues_and_says_there_is_no_clock_here() {
    executor();
    let owner = Owner::new();
    owner.set();
    let ctl = ProjectCtl::inert(true, false);
    ctl.cue_list.set(list());
    ctl.runner.load("p", &list());
    let html = view! { <LiveSection ctl=Some(ctl) /> }.to_html();
    assert_eq!(html.matches("data-testid=\"live-cue\"").count(), 3);
    assert!(html.contains("Mot de bienvenue"));
    assert!(html.contains("data-testid=\"live-no-clock\""));
    // Without a clock GO is off and no time is made up.
    assert!(html.contains("--:--:--"));
    assert!(html.contains("data-state=\"standby\""));
    assert!(html.contains("10:03"), "total length");
}

#[test]
fn without_a_project_the_page_asks_for_one() {
    let owner = Owner::new();
    owner.set();
    let html = view! { <LiveSection ctl=None /> }.to_html();
    assert!(html.contains("live-no-project"));
}
