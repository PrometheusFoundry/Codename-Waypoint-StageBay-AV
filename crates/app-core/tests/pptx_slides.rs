//! PowerPoint import around the export program, which is stood in for here.
use cablepath_app_core::pptx_slides::{export_with, is_powerpoint};

fn temp(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("sb-pptx-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn pictures_and_notes_are_collected_in_order() {
    let d = temp("ok");
    let deck = d.join("Gala.PPTX");
    std::fs::write(&deck, b"deck").unwrap();
    let r = export_with(deck.to_str().unwrap(), &d.join("slides"), |_, out| {
        for (name, text) in [("page-001", "Bonsoir\rÀ tous"), ("page-002", "")] {
            std::fs::write(out.join(format!("{name}.png")), b"png").unwrap();
            std::fs::write(out.join(format!("{name}.txt")), text).unwrap();
        }
        assert!(out.join("original.pptx").is_file());
        Ok(())
    })
    .unwrap();
    assert_eq!(r.deck, "Gala");
    assert_eq!(r.files.len(), 2);
    assert_eq!(r.notes, ["Bonsoir\nÀ tous", ""]);
    std::fs::remove_dir_all(&d).unwrap();
}

#[test]
fn a_failed_export_leaves_nothing() {
    let d = temp("bad");
    let deck = d.join("Gala.pptx");
    std::fs::write(&deck, b"deck").unwrap();
    let root = d.join("slides");
    let path = deck.to_str().unwrap();
    assert!(export_with(path, &root, |_, _| Err("non".into())).is_err());
    assert!(export_with(path, &root, |_, _| Ok(())).is_err());
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    assert!(is_powerpoint("a.ppsx") && !is_powerpoint("a.pdf"));
    std::fs::remove_dir_all(&d).unwrap();
}
