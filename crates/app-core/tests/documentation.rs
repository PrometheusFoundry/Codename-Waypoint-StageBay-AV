//! Documentation set: one PDF of racks, IP list and gear list, and index records in the show
//! file. Synthetic data only.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::showfile::ShowInfoDto;
use cablepath_gear::Gear;
use cablepath_gearlist::{Content as GC, GearList};
use cablepath_ipplan::IpPlan;
use cablepath_rack::{Content, Face, Placement, Racks};

fn open() -> ProjectWorkspace {
    let dir = std::env::temp_dir().join(format!(
        "cpav-docs-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    ProjectWorkspace::create(&dir.join("docs.cablepath")).unwrap()
}

fn fill(w: &mut ProjectWorkspace) -> (Gear, Racks) {
    let mut g = Gear::default();
    g.add_item("SW", "Switch").unwrap();
    g.items[0].ip = "10.0.1.5".into();
    w.set_gear(Some(&serde_json::to_string(&g).unwrap()))
        .unwrap();
    let mut r = Racks::default();
    r.add_rack("r1", "Baie 1", 12).unwrap();
    r.place(
        "r1",
        Placement {
            id: "p1".into(),
            content: Content::Device("SW".into()),
            face: Face::Front,
            ru: 1,
            height: 1,
            parts: 1,
            slot: 0,
        },
        &g,
    )
    .unwrap();
    w.set_racks(Some(&serde_json::to_string(&r).unwrap()))
        .unwrap();
    let mut ip = IpPlan::default();
    ip.add_network("ctl", "Contrôle", "10.0.1.0/24", Some(20))
        .unwrap();
    w.set_ip_plan(Some(&serde_json::to_string(&ip).unwrap()))
        .unwrap();
    let mut l = GearList::default();
    l.add_case("c1", "Caisse 1", "Rack").unwrap();
    l.add_line("c1", GC::Device("SW".into()), 1, &g).unwrap();
    w.set_gear_list(Some(&serde_json::to_string(&l).unwrap()))
        .unwrap();
    (g, r)
}

#[test]
fn the_documentation_pdf_is_written_and_an_empty_project_is_refused() {
    let mut w = open();
    assert!(w.export_documentation("2026-12-23T10:00:00Z").is_err());
    fill(&mut w);
    let r = w.export_documentation("2026-12-23T10:00:00Z").unwrap();
    assert!(r.path.ends_with(".pdf"), "{}", r.path);
    assert!(std::fs::read(&r.path).unwrap().starts_with(b"%PDF-1.4"));
    assert!(
        r.route_count >= 3,
        "rack, IP list and gear list tables: {}",
        r.route_count
    );
}

#[test]
fn publishing_needs_a_master_then_adds_updates_and_removes_index_records() {
    let mut w = open();
    fill(&mut w);
    assert!(
        w.sf_publish_documentation(None, "td").is_err(),
        "no Master yet"
    );
    w.sf_create_master(
        &ShowInfoDto {
            name: "Gala".into(),
            status: "planning".into(),
            ..Default::default()
        },
        "td",
    )
    .unwrap();
    let a = w.sf_publish_documentation(None, "td").unwrap();
    assert_eq!((a.added, a.updated, a.unchanged, a.removed), (3, 0, 0, 0));
    let again = w.sf_publish_documentation(None, "td").unwrap();
    assert_eq!(
        (again.added, again.updated, again.unchanged),
        (0, 0, 3),
        "no empty revisions"
    );
    // A change in the source updates only its record; a deleted rack is tombstoned.
    let mut r = Racks::default();
    r.add_rack("r1", "Baie 1 bis", 12).unwrap();
    w.set_racks(Some(&serde_json::to_string(&r).unwrap()))
        .unwrap();
    let b = w.sf_publish_documentation(None, "td").unwrap();
    assert_eq!(b.updated, 1);
    w.set_racks(None).unwrap();
    let c = w.sf_publish_documentation(None, "td").unwrap();
    assert_eq!(c.removed, 1);
    let st = w.showfile_state().unwrap();
    assert!(
        st.records
            .iter()
            .any(|r| r.kind == "gear_case" && r.source_ref.as_deref() == Some("gear_list:c1"))
    );
    assert!(!st.records.iter().any(|r| r.kind == "rack" && !r.deleted));
}

#[test]
fn the_revision_moves_only_when_the_data_changes_and_stale_is_reported() {
    use cablepath_showfile::docstamp::DocState;
    let mut w = open();
    assert_eq!(w.documentation_state().unwrap(), DocState::NeverGenerated);
    let (g, _) = fill(&mut w);
    w.export_documentation("2026-12-23T10:00:00Z").unwrap();
    assert_eq!(
        w.documentation_state().unwrap(),
        DocState::Current { revision: 1 }
    );
    // Same data again: still revision 1 (letter A).
    w.export_documentation("2026-12-24T10:00:00Z").unwrap();
    assert_eq!(
        w.documentation_state().unwrap(),
        DocState::Current { revision: 1 }
    );
    // Change the data: stale until regenerated, then revision 2 (letter B).
    let mut l = GearList::default();
    l.add_case("c2", "Caisse 2", "Rack").unwrap();
    l.add_line("c2", GC::Device("SW".into()), 3, &g).unwrap();
    w.set_gear_list(Some(&serde_json::to_string(&l).unwrap()))
        .unwrap();
    assert_eq!(
        w.documentation_state().unwrap(),
        DocState::Stale { revision: 1 }
    );
    w.export_documentation("2026-12-25T10:00:00Z").unwrap();
    assert_eq!(
        w.documentation_state().unwrap(),
        DocState::Current { revision: 2 }
    );
}

#[test]
fn the_package_copies_what_can_be_made_lists_the_rest_and_numbers_itself() {
    let mut w = open();
    assert!(
        w.produce_package("2027-01-01T10:00:00Z").is_err(),
        "empty project"
    );
    fill(&mut w);
    let p = w.produce_package("2027-01-01T10:00:00Z").unwrap();
    assert_eq!(p.revision, "A");
    assert!(p.included.iter().any(|i| i.0 == "documentation"));
    assert!(
        p.skipped.iter().any(|s| s.0 == "cue-sheet"),
        "no cues: skipped, not filled"
    );
    let dir = std::path::Path::new(&p.folder);
    let manifest = std::fs::read_to_string(dir.join("MANIFEST.txt")).unwrap();
    assert!(manifest.contains("Package revision: A"));
    for (_, name, size, hash) in &p.included {
        assert!(dir.join(name).exists());
        assert!(manifest.contains(hash));
        assert!(*size > 0);
    }
    // Next package: next letter, a new folder (never overwritten).
    let again = w.produce_package("2027-01-02T10:00:00Z").unwrap();
    assert_eq!(again.revision, "B");
    assert_ne!(again.folder, p.folder);
}

#[test]
fn the_screens_see_never_current_and_stale_with_the_revision_letter() {
    let mut w = open();
    let s = w.document_states().unwrap();
    assert_eq!(
        (
            s[0].document.as_str(),
            s[0].state.as_str(),
            s[0].revision.clone()
        ),
        ("documentation", "never", None)
    );
    let (g, _) = fill(&mut w);
    w.export_documentation("2026-12-23T10:00:00Z").unwrap();
    let s = w.document_states().unwrap();
    assert_eq!(
        (s[0].state.as_str(), s[0].revision.as_deref()),
        ("current", Some("A"))
    );
    let mut l = GearList::default();
    l.add_case("c2", "Caisse 2", "Rack").unwrap();
    l.add_line("c2", GC::Device("SW".into()), 3, &g).unwrap();
    w.set_gear_list(Some(&serde_json::to_string(&l).unwrap()))
        .unwrap();
    let s = w.document_states().unwrap();
    assert_eq!(
        (s[0].state.as_str(), s[0].revision.as_deref()),
        ("stale", Some("A"))
    );
}
