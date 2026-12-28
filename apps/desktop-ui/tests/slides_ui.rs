//! Slides (ADR-0018 phase 2): a folder becomes slide cues the engine accepts.
use cablepath_app_dto::{CueListDto, showcontrol};
use cablepath_desktop_ui::slides_ui::{
    add_deck, player_message, set_notes, slide_of, slide_refs, target,
};

#[test]
fn a_folder_becomes_numbered_cues_in_reading_order() {
    let mut l = CueListDto::default();
    let files = [
        "C:\\deck\\Gala\\Slide10.PNG".to_string(),
        "C:\\deck\\Gala\\Slide2.PNG".to_string(),
    ];
    assert_eq!(add_deck(&mut l, "C:\\deck\\Gala\\", &files), Ok(2));
    let names: Vec<&str> = l.cues.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["Gala 1", "Gala 2"]);
    assert_eq!(target(&l.cues[0]), "Slide2.PNG");
    let engine = showcontrol::engine_cues(&l).unwrap();
    assert!(matches!(
        engine[0].kind,
        cablepath_showctl::CueKind::Slide { .. }
    ));
}

#[test]
fn a_folder_without_pictures_changes_nothing() {
    let mut l = CueListDto::default();
    assert!(add_deck(&mut l, "/d", &["/d/a.pdf".to_string()]).is_err());
    assert!(l.cues.is_empty());
}

#[test]
fn notes_are_kept_and_slides_replace_each_other_in_the_player() {
    let mut l = CueListDto::default();
    add_deck(&mut l, "/d", &["/d/1.png".into(), "/d/2.png".into()]).unwrap();
    set_notes(&mut l.cues[0], "Bienvenue\nMerci").unwrap();
    assert_eq!(slide_of(&l.cues[0]).unwrap().notes, "Bienvenue\nMerci");
    assert!(set_notes(&mut l.cues[0], &"x".repeat(5000)).is_err());
    let a = player_message(&l.cues[0]).unwrap();
    let b = player_message(&l.cues[1]).unwrap();
    assert_eq!(a["id"], b["id"]);
    assert!(!a.to_string().contains("Bienvenue"));
}

#[test]
fn the_remote_walks_armed_slides_only() {
    let mut l = CueListDto::default();
    add_deck(&mut l, "/d", &["/d/1.png".into(), "/d/2.png".into()]).unwrap();
    l.cues[0].armed = false;
    set_notes(&mut l.cues[1], "Merci").unwrap();
    let r = slide_refs(&l);
    assert_eq!(r.len(), 1);
    assert_eq!((r[0].id, r[0].notes.as_str()), (l.cues[1].id, "Merci"));
}

#[test]
fn documents_are_told_apart_and_their_notes_follow_the_files() {
    use cablepath_desktop_ui::slides_ui::{add_deck, apply_notes, is_document, slide_of};
    assert!(is_document("C:\\Gala\\Ouverture.PDF"));
    assert!(is_document("/shows/Gala.pptx"));
    assert!(!is_document("C:\\Gala\\Ouverture"));
    assert!(!is_document("/shows/pdf"));
    let files: Vec<String> = vec!["/d/page-001.png".into(), "/d/page-002.png".into()];
    let mut l = cablepath_app_dto::CueListDto::default();
    add_deck(&mut l, "Gala", &files).unwrap();
    apply_notes(&mut l, &files, &[String::new(), "Saluer".into()]);
    let notes: Vec<String> = l.cues.iter().filter_map(slide_of).map(|s| s.notes).collect();
    assert_eq!(notes, ["", "Saluer"]);
}
