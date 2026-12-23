//! Server panel helpers: pure list editing. Synthetic data only.

use cablepath_app_dto::showcontrol as sc;
use cablepath_app_dto::{BrowseElementDto, CueListDto, ItemOutcomeDto};
use cablepath_desktop_ui::server_ui::*;
use cablepath_showctl::servers::{Action, ElementKind, ElementRef, ServerKind};

fn el(uuid: &str, label: &str) -> BrowseElementDto {
    BrowseElementDto {
        element: ElementRef {
            kind: ElementKind::Clip,
            uuid: uuid.into(),
            label: label.into(),
            parent: "Fond".into(),
        },
        duration_s: Some(62.5),
    }
}

#[test]
fn servers_get_fresh_ids_names_and_usual_ports() {
    let mut l = CueListDto::default();
    let a = new_server(&l, ServerKind::Resolume);
    assert_eq!(
        (a.id.as_str(), a.name.as_str(), a.port, a.osc_port),
        ("srv-1", "Resolume 1", 8080, 7000)
    );
    l.servers.push(a);
    let b = new_server(&l, ServerKind::Resolume);
    assert_eq!((b.id.as_str(), b.name.as_str()), ("srv-2", "Resolume 2"));
    l.servers.push(b);
    let s = new_server(&l, ServerKind::Smode);
    assert_eq!((s.port, s.host.as_str()), (8081, "127.0.0.1"));
    assert!(check_server(&s).is_ok());
}

#[test]
fn check_server_refuses_bad_hosts_names_and_ports() {
    let l = CueListDto::default();
    let mut s = new_server(&l, ServerKind::Resolume);
    s.host = "8.8.8.8".into();
    assert!(check_server(&s).is_err());
    s.host = "arena.local".into();
    assert!(check_server(&s).is_err());
    s.host = "192.168.1.20".into();
    assert!(check_server(&s).is_ok());
    s.name = "  ".into();
    assert!(check_server(&s).is_err());
    s.name = "Arena".into();
    s.port = 70_000;
    assert!(check_server(&s).is_err());
    s.port = 8080;
    s.kind = "qlab".into();
    assert!(check_server(&s).is_err());
    let sim = new_server(&l, ServerKind::Simulation);
    assert!(check_server(&sim).is_ok(), "no host needed");
}

#[test]
fn an_element_makes_a_server_cue_and_more_go_onto_the_same_cue() {
    let mut l = CueListDto::default();
    let id = add_item(
        &mut l,
        None,
        item_for("srv-1", &el("1", "Ocean"), Action::On),
        Some(62.5),
    )
    .unwrap();
    assert_eq!(l.cues.len(), 1);
    let c = &l.cues[0];
    assert_eq!(
        (c.kind.as_str(), c.name.as_str(), c.duration_ms),
        ("server", "Ocean", 62_500)
    );
    add_item(
        &mut l,
        Some(id),
        item_for("srv-1", &el("2", "Logo"), Action::On),
        Some(10.0),
    );
    assert_eq!(l.cues.len(), 1, "added to the cue, not a new one");
    assert_eq!(sc::server_items(&l.cues[0].payload).unwrap().len(), 2);
    assert_eq!(l.cues[0].duration_ms, 62_500, "the longest wins");
    // A cue that is not a server cue is not extended: a new one is made.
    let memo = cablepath_desktop_ui::cue_ui::new_cue(&l, "memo");
    let mid = memo.id;
    l.cues.push(memo);
    add_item(
        &mut l,
        Some(mid),
        item_for("srv-1", &el("3", "X"), Action::Off),
        None,
    );
    assert_eq!(l.cues.len(), 3);
}

#[test]
fn a_reported_rename_is_adopted_by_the_cue() {
    let mut l = CueListDto::default();
    let id = add_item(
        &mut l,
        None,
        item_for("srv-1", &el("1", "Ocean"), Action::On),
        None,
    )
    .unwrap();
    let moved = ElementRef {
        label: "Ocean v2".into(),
        parent: "Calque 2".into(),
        ..el("1", "x").element
    };
    let o = ItemOutcomeDto {
        index: 0,
        status: "sent".into(),
        message: String::new(),
        followed: Some(moved.clone()),
        dmx: vec![],
    };
    assert!(adopt_follow(&mut l, id, std::slice::from_ref(&o)));
    assert_eq!(
        sc::server_items(&l.cues[0].payload).unwrap()[0].element,
        moved
    );
    assert!(!adopt_follow(&mut l, id, &[o]), "already adopted");
    assert!(!adopt_follow(&mut l, 99, &[]));
}

#[test]
fn not_found_marks_the_cue() {
    let o = |s: &str| ItemOutcomeDto {
        index: 0,
        status: s.into(),
        message: String::new(),
        followed: None,
        dmx: vec![],
    };
    assert_eq!(not_found(4, &[o("sent"), o("not_found")]), Some(4));
    assert_eq!(not_found(4, &[o("sent")]), None);
}

#[test]
fn removing_a_server_takes_its_actions_and_empty_cues_with_it() {
    let mut l = CueListDto::default();
    l.servers.push(new_server(&l, ServerKind::Resolume));
    let id = add_item(
        &mut l,
        None,
        item_for("srv-1", &el("1", "A"), Action::On),
        None,
    )
    .unwrap();
    l.servers.push(new_server(&l, ServerKind::Smode));
    add_item(
        &mut l,
        Some(id),
        item_for("srv-2", &el("2", "B"), Action::On),
        None,
    );
    add_item(
        &mut l,
        None,
        item_for("srv-1", &el("3", "C"), Action::On),
        None,
    );
    remove_server(&mut l, "srv-1");
    assert_eq!(l.servers.len(), 1);
    assert_eq!(l.cues.len(), 1, "the cue with only srv-1 actions is gone");
    let items = sc::server_items(&l.cues[0].payload).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].server, "srv-2");
}
