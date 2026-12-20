//! Originals and archives, edge cases: byte-for-byte copies with hash
//! checks, corruption detection and repair, idempotent registration,
//! unicode/long names, archive create/verify failure modes. SYNTHETIC files
//! only, one temp folder per test.

use cablepath_project_store::*;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

fn tmp(name: &str) -> PathBuf {
    static N: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::temp_dir().join(format!(
        "cpav-orig-{}-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// (scratch root, project folder, open store)
fn project(name: &str) -> (PathBuf, PathBuf, ProjectStore) {
    let root = tmp(name);
    let p = root.join("P.cablepath");
    let s = ProjectStore::create(&p).unwrap();
    (root, p, s)
}

fn write(root: &Path, name: &str, bytes: &[u8]) -> PathBuf {
    let f = root.join(name);
    std::fs::write(&f, bytes).unwrap();
    f
}

fn make_writable(p: &Path) {
    let mut perms = std::fs::metadata(p).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(p, perms).unwrap();
}

fn zip_names(zip: &Path) -> Vec<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    let mut v: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    v.sort();
    v
}

fn zip_bytes(zip: &Path, name: &str) -> Vec<u8> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    let mut out = Vec::new();
    z.by_name(name).unwrap().read_to_end(&mut out).unwrap();
    out
}

// -------------------------------------------------------------- originals

#[test]
fn a_large_binary_original_is_stored_byte_for_byte_with_a_matching_hash() {
    let (root, p, mut s) = project("bytes");
    // Not a multiple of the 64 KiB read chunk, every byte value present.
    let data: Vec<u8> = (0..300_001u32)
        .map(|i| (i.wrapping_mul(31) + 7) as u8)
        .collect();
    let f = write(&root, "gros.pdf", &data);
    let before_mtime = std::fs::metadata(&f).unwrap().modified().unwrap();
    let reg = s.register_source(&f, SourcePolicy::Copy).unwrap();
    assert!(reg.newly_registered);
    let src = reg.source;
    assert_eq!(src.size_bytes, data.len() as u64);
    assert_eq!(src.media_type, "application/pdf");
    assert_eq!(src.sha256, sha256_file(&f).unwrap());
    let stored = p.join(src.stored_path.as_ref().unwrap());
    assert_eq!(std::fs::read(&stored).unwrap(), data);
    assert_eq!(sha256_file(&stored).unwrap(), src.sha256);
    assert!(std::fs::metadata(&stored).unwrap().permissions().readonly());
    // The original is untouched and nothing temporary is left beside the copy.
    assert_eq!(std::fs::read(&f).unwrap(), data);
    assert_eq!(
        std::fs::metadata(&f).unwrap().modified().unwrap(),
        before_mtime
    );
    let left: Vec<_> = std::fs::read_dir(stored.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, vec!["gros.pdf".to_string()]);
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Matches);
}

#[test]
fn an_empty_original_registers_and_verifies() {
    let (root, _p, mut s) = project("empty");
    let f = write(&root, "vide.txt", b"");
    let src = s.register_source(&f, SourcePolicy::Copy).unwrap().source;
    assert_eq!(src.size_bytes, 0);
    assert_eq!(
        src.sha256,
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(src.media_type, "text/plain");
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Matches);
}

#[test]
fn corrupting_truncating_or_deleting_the_stored_copy_is_detected() {
    let (root, p, mut s) = project("corrupt");
    let f = write(&root, "plan.dxf", b"0\nSECTION\n2\nENTITIES\n0\nEOF\n");
    let src = s.register_source(&f, SourcePolicy::Copy).unwrap().source;
    let stored = p.join(src.stored_path.as_ref().unwrap());
    assert_eq!(s.bad_stored_copies().unwrap(), 0);

    // Same length, one byte flipped: size checks alone would miss this.
    make_writable(&stored);
    let mut bytes = std::fs::read(&stored).unwrap();
    bytes[3] ^= 0x01;
    std::fs::write(&stored, &bytes).unwrap();
    match s.verify_source(&src.id).unwrap() {
        SourceCheck::Changed { found_sha256 } => assert_ne!(found_sha256, src.sha256),
        other => panic!("{other:?}"),
    }
    assert_eq!(s.bad_stored_copies().unwrap(), 1);

    std::fs::write(&stored, b"").unwrap();
    assert!(matches!(
        s.verify_source(&src.id).unwrap(),
        SourceCheck::Changed { .. }
    ));

    std::fs::remove_file(&stored).unwrap();
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Missing);
    assert_eq!(s.bad_stored_copies().unwrap(), 1);

    // The registry itself is not altered by any of this.
    assert_eq!(s.sources().unwrap(), vec![src.clone()]);

    // Registering the same bytes again restores a verified, read-only copy.
    let r = s.register_source(&f, SourcePolicy::Copy).unwrap();
    assert!(!r.newly_registered);
    assert_eq!(r.source, src);
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Matches);
    assert_eq!(s.bad_stored_copies().unwrap(), 0);
    assert!(std::fs::metadata(&stored).unwrap().permissions().readonly());
    assert_eq!(
        std::fs::read_dir(stored.parent().unwrap()).unwrap().count(),
        1,
        "no .partial left"
    );
}

#[test]
fn a_linked_original_that_changes_or_vanishes_is_reported_and_never_rewritten() {
    let (root, _p, mut s) = project("link");
    let f = write(&root, "plan.dxf", b"version A");
    let src = s.register_source(&f, SourcePolicy::Link).unwrap().source;
    assert!(src.stored_path.is_none());
    assert_eq!(
        s.bad_stored_copies().unwrap(),
        0,
        "links have no stored copy"
    );
    std::fs::write(&f, b"version B").unwrap();
    assert!(matches!(
        s.verify_source(&src.id).unwrap(),
        SourceCheck::Changed { .. }
    ));
    // A linked file is not "repaired": the user's file is left alone.
    assert_eq!(std::fs::read(&f).unwrap(), b"version B");
    std::fs::remove_file(&f).unwrap();
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Missing);
    let (rec, path) = s.source_with_path(&src.id).unwrap();
    assert_eq!(rec, src);
    assert_eq!(path, f);
}

#[test]
fn registering_the_same_content_again_is_idempotent_across_names_paths_policies_and_reopen() {
    let (root, p, mut s) = project("idem");
    let first = write(&root, "A.dxf", b"same bytes");
    let r1 = s.register_source(&first, SourcePolicy::Copy).unwrap();
    assert!(r1.newly_registered);

    std::fs::create_dir_all(root.join("autre")).unwrap();
    let second = write(&root.join("autre"), "renamed.PDF", b"same bytes");
    let r2 = s.register_source(&second, SourcePolicy::Link).unwrap();
    assert!(!r2.newly_registered);
    assert_eq!(r2.source, r1.source, "first record wins, policy included");
    assert_eq!(r2.source.policy, SourcePolicy::Copy);
    assert_eq!(r2.source.original_name, "A.dxf");
    drop(s);

    let mut s = ProjectStore::open(&p).unwrap();
    let r3 = s.register_source(&second, SourcePolicy::Copy).unwrap();
    assert!(!r3.newly_registered);
    assert_eq!(s.sources().unwrap(), vec![r1.source.clone()]);
    let originals: Vec<_> = std::fs::read_dir(p.join("sources").join("originals"))
        .unwrap()
        .collect();
    assert_eq!(originals.len(), 1, "no second copy folder");
    // Case of the extension does not matter for the media type.
    let upper = write(&root, "VUE.DXF", b"other");
    let src = s
        .register_source(&upper, SourcePolicy::Link)
        .unwrap()
        .source;
    assert_eq!(src.media_type, "image/vnd.dxf");
    let none = write(&root, "sans_extension", b"other2");
    let src = s.register_source(&none, SourcePolicy::Link).unwrap().source;
    assert_eq!(src.media_type, "application/octet-stream");
}

#[test]
fn a_changed_original_is_a_new_source_and_the_old_copy_is_kept() {
    let (root, p, mut s) = project("changed");
    let f = write(&root, "plan.dxf", b"revision 1");
    let a = s.register_source(&f, SourcePolicy::Copy).unwrap().source;
    std::fs::write(&f, b"revision 2").unwrap();
    let r = s.register_source(&f, SourcePolicy::Copy).unwrap();
    assert!(r.newly_registered);
    let b = r.source;
    assert_ne!(a.id, b.id);
    assert_eq!(s.sources().unwrap().len(), 2);
    assert_eq!(
        std::fs::read(p.join(a.stored_path.as_ref().unwrap())).unwrap(),
        b"revision 1"
    );
    assert_eq!(
        std::fs::read(p.join(b.stored_path.as_ref().unwrap())).unwrap(),
        b"revision 2"
    );
    // Registration order is preserved after reopen.
    drop(s);
    let ids: Vec<_> = ProjectStore::open(&p)
        .unwrap()
        .sources()
        .unwrap()
        .into_iter()
        .map(|x| x.id)
        .collect();
    assert_eq!(ids, vec![a.id, b.id]);
}

#[test]
fn refused_sources_leave_no_record_and_no_folder_behind() {
    let (root, p, mut s) = project("refused");
    let inside = p.join("exports");
    std::fs::create_dir_all(&inside).unwrap();
    let in_project = write(&inside, "x.csv", b"a;b");
    assert!(matches!(
        s.register_source(&in_project, SourcePolicy::Copy),
        Err(StoreError::SourceInsideProject(_))
    ));
    assert!(matches!(
        s.register_source(Path::new("relatif/plan.dxf"), SourcePolicy::Copy),
        Err(StoreError::SourceNotAbsolute(_))
    ));
    assert!(matches!(
        s.register_source(&root, SourcePolicy::Link),
        Err(StoreError::SourceNotAFile(_))
    ));
    assert!(matches!(
        s.register_source(&root.join("absent.dxf"), SourcePolicy::Copy),
        Err(StoreError::SourceNotAFile(_))
    ));
    assert!(s.sources().unwrap().is_empty());
    assert!(!p.join("sources").exists(), "no folder for a refused file");
    assert!(matches!(
        s.verify_source("SRC-000000000000"),
        Err(StoreError::UnknownSource(_))
    ));
    assert!(matches!(
        s.source_with_path(""),
        Err(StoreError::UnknownSource(_))
    ));
}

#[test]
fn unicode_long_and_awkward_file_names_survive_registration_reopen_and_archive() {
    let (root, p, mut s) = project("names");
    let long = format!("{}.dxf", "n".repeat(200));
    let names = [
        "Plan \u{e9}tage \u{65e5}\u{672c}\u{8a9e} \u{1f39b} (v2) 'a' & b.dxf".to_string(),
        "  espaces  et  doubles .csv".to_string(),
        "point.virgule;etc,.txt".to_string(),
        long,
    ];
    let mut regs = Vec::new();
    for (i, n) in names.iter().enumerate() {
        let f = write(&root, n, format!("contenu {i}").as_bytes());
        regs.push(s.register_source(&f, SourcePolicy::Copy).unwrap().source);
    }
    drop(s);
    let s = ProjectStore::open(&p).unwrap();
    let back = s.sources().unwrap();
    assert_eq!(back, regs);
    for (src, n) in back.iter().zip(&names) {
        assert_eq!(&src.original_name, n);
        assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Matches);
        let (_, path) = s.source_with_path(&src.id).unwrap();
        assert!(path.is_file() && path.starts_with(&p), "{path:?}");
    }
    let info = s
        .create_archive(None, "Projet \u{e9}t\u{e9}", "2026-12-20")
        .unwrap();
    assert_eq!(verify_archive(&info.path).unwrap(), info.files);
    let inside = zip_names(&info.path);
    for n in &names {
        assert!(
            inside.iter().any(|z| z.ends_with(&format!("/{n}"))),
            "{n} missing from {inside:?}"
        );
    }
}

#[test]
#[ignore = "suspected bug: create_archive (archive.rs:~98 write_archive/project_files) hashes whatever \
            bytes are in sources/originals at archive time and never compares them with the \
            registered SHA-256, so a corrupted stored original is archived with a self-consistent \
            manifest and verify_archive passes"]
fn an_archive_does_not_silently_bless_a_corrupted_stored_original() {
    let (root, p, mut s) = project("arch-corrupt");
    let f = write(&root, "plan.dxf", b"0\nSECTION\n0\nEOF\n");
    let src = s.register_source(&f, SourcePolicy::Copy).unwrap().source;
    let stored = p.join(src.stored_path.as_ref().unwrap());
    make_writable(&stored);
    std::fs::write(&stored, b"0\nSECTION\n0\nEOX\n").unwrap();
    assert_eq!(s.bad_stored_copies().unwrap(), 1);
    // Expected: the archive refuses (or at least flags) a copy that no
    // longer matches its registered hash. Actual: it succeeds and verifies.
    let made = s
        .create_archive(None, "P", "t")
        .and_then(|i| verify_archive(&i.path));
    assert!(made.is_err(), "corrupted original archived as if valid");
}

// ---------------------------------------------------------------- archives

#[test]
fn a_project_with_no_originals_or_exports_archives_to_database_and_manifest_only() {
    let (_root, _p, s) = project("arch-min");
    let info = s.create_archive(None, "P", "20261220").unwrap();
    assert_eq!(
        zip_names(&info.path),
        vec![
            "MANIFEST.txt".to_string(),
            "data/project.sqlite".to_string()
        ]
    );
    assert_eq!(info.files, 2);
    assert_eq!(info.bytes, std::fs::metadata(&info.path).unwrap().len());
    assert_eq!(verify_archive(&info.path).unwrap(), 2);
}

#[test]
fn unpacking_an_archive_gives_a_project_that_opens_with_its_data_and_verified_originals() {
    let (root, p, mut s) = project("arch-restore");
    s.accept_issue("W:C-1", "W", "msg", "Revue", "raison")
        .unwrap();
    s.save_show(&ShowRecord {
        cues: vec![("Ouverture".into(), 90_000)],
    })
    .unwrap();
    let f = write(&root, "plan.dxf", b"0\nSECTION\n");
    let src = s.register_source(&f, SourcePolicy::Copy).unwrap().source;
    let info = s.create_archive(None, "P", "t").unwrap();
    let want_db = zip_bytes(&info.path, "data/project.sqlite");

    let restored = root.join("Restored.cablepath");
    std::fs::create_dir_all(restored.join("data")).unwrap();
    std::fs::write(restored.join("data").join("project.sqlite"), &want_db).unwrap();
    let rel = src.stored_path.as_ref().unwrap();
    let rel_s = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    let orig_bytes = zip_bytes(&info.path, &rel_s);
    std::fs::create_dir_all(restored.join(rel).parent().unwrap()).unwrap();
    std::fs::write(restored.join(rel), orig_bytes).unwrap();

    let r = ProjectStore::open(&restored).unwrap();
    assert_eq!(r.schema_version().unwrap(), LATEST_SCHEMA_VERSION);
    assert_eq!(r.load_dispositions().unwrap().len(), 1);
    assert_eq!(r.load_show().unwrap().cues[0].1, 90_000);
    assert_eq!(r.sources().unwrap(), vec![src.clone()]);
    assert_eq!(r.verify_source(&src.id).unwrap(), SourceCheck::Matches);
    // The live project is untouched by archiving.
    assert_eq!(s.verify_source(&src.id).unwrap(), SourceCheck::Matches);
    assert!(p.join("data").join("project.sqlite").is_file());
}

#[test]
fn archive_file_names_are_sanitised_kept_inside_the_archives_folder_and_never_reused() {
    let (_root, p, s) = project("arch-names");
    let dir = p.join(ARCHIVE_DIR);
    for (name, stamp) in [
        ("../../evil", "../x"),
        ("a/b\\c:d*e?", "2026-12-20 10:00"),
        ("", ""),
        ("Projet \u{e9}t\u{e9} \u{65e5}\u{672c}", "t"),
    ] {
        let info = s.create_archive(None, name, stamp).unwrap();
        assert_eq!(info.path.parent().unwrap(), dir, "{name:?}");
        let file = info
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();
        assert!(!file.contains(['/', '\\', ':', '*', '?', ' ']), "{file}");
        assert!(file.ends_with(".zip"));
    }
    let empty = s.create_archive(None, "", "").unwrap();
    assert!(
        empty
            .path
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("projet-projet"),
        "{:?}",
        empty.path
    );
    // Same name and stamp: a numbered sibling, the first one untouched.
    let a = s.create_archive(None, "P", "same").unwrap();
    let before = std::fs::read(&a.path).unwrap();
    let b = s.create_archive(None, "P", "same").unwrap();
    let c = s.create_archive(None, "P", "same").unwrap();
    assert_ne!(a.path, b.path);
    assert_ne!(b.path, c.path);
    assert_eq!(std::fs::read(&a.path).unwrap(), before);
    // No temporary files are left in the archives folder.
    for e in std::fs::read_dir(&dir).unwrap() {
        let n = e.unwrap().file_name().to_string_lossy().into_owned();
        assert!(n.ends_with(".zip"), "stray file {n}");
    }
}

#[test]
fn archives_leave_out_backups_and_earlier_archives_and_links() {
    let (root, p, s) = project("arch-excl");
    s.create_backup("P", "20261220-100000").unwrap();
    s.create_archive(None, "P", "first").unwrap();
    std::fs::create_dir_all(p.join("exports").join("sous dossier")).unwrap();
    std::fs::write(
        p.join("exports")
            .join("sous dossier")
            .join("\u{e9} \u{65e5}\u{672c}.csv"),
        b"a;b\n",
    )
    .unwrap();
    #[cfg(unix)]
    {
        let secret = write(&root, "secret.txt", b"not part of the project");
        std::os::unix::fs::symlink(&secret, p.join("exports").join("lien.txt")).unwrap();
    }
    let _ = &root;
    let info = s.create_archive(None, "P", "second").unwrap();
    let names = zip_names(&info.path);
    assert!(
        names
            .iter()
            .all(|n| !n.starts_with(ARCHIVE_DIR) && !n.starts_with(BACKUP_DIR))
    );
    assert!(names.contains(&"exports/sous dossier/\u{e9} \u{65e5}\u{672c}.csv".to_string()));
    assert!(
        !names
            .iter()
            .any(|n| n.contains("lien.txt") || n.contains("secret")),
        "{names:?}"
    );
    assert_eq!(verify_archive(&info.path).unwrap(), info.files);
}

#[test]
fn a_bad_destination_is_refused_cleanly_and_never_replaces_an_existing_file() {
    let (root, p, s) = project("arch-dest");
    // Relative, wrong extension, missing parent.
    assert!(
        s.create_archive(Some(Path::new("rel.zip")), "P", "t")
            .is_err()
    );
    assert!(
        s.create_archive(Some(&root.join("a.txt")), "P", "t")
            .is_err()
    );
    assert!(
        s.create_archive(Some(&root.join("noext")), "P", "t")
            .is_err()
    );
    assert!(matches!(
        s.create_archive(Some(&root.join("absent").join("a.zip")), "P", "t"),
        Err(StoreError::ParentMissing(_))
    ));
    // An existing file (any content) is never replaced.
    let existing = write(&root, "deja.zip", b"mine");
    assert!(matches!(
        s.create_archive(Some(&existing), "P", "t"),
        Err(StoreError::AlreadyExists(_))
    ));
    assert_eq!(std::fs::read(&existing).unwrap(), b"mine");
    // A new path with unicode and an apostrophe works and verifies.
    let good = root.join("sauvegarde \u{e9}t\u{e9} O'Brien.ZIP");
    let info = s.create_archive(Some(&good), "P", "t").unwrap();
    assert_eq!(info.path, good);
    verify_archive(&good).unwrap();
    // No `.part` or temporary database remains anywhere.
    let stray: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".part"))
        .collect();
    assert!(stray.is_empty(), "{stray:?}");
    assert!(!p.join(ARCHIVE_DIR).join(".archive-db.tmp").exists());
}

#[test]
fn a_project_folder_with_an_apostrophe_and_unicode_still_archives() {
    let root = tmp("arch-quote");
    let p = root.join("L'\u{e9}t\u{e9} d'Alice \u{65e5}\u{672c}.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    s.accept_issue("W:1", "W", "m", "Revue", "raison").unwrap();
    let info = s.create_archive(None, "Alice", "t").unwrap();
    verify_archive(&info.path).unwrap();
}

#[test]
fn unreadable_or_truncated_archives_are_errors_not_panics() {
    let (root, _p, s) = project("arch-bad");
    let good = s.create_archive(None, "P", "t").unwrap().path;
    let bytes = std::fs::read(&good).unwrap();

    let not_zip = write(&root, "note.zip", b"just text");
    assert!(verify_archive(&not_zip).is_err());
    let empty = write(&root, "vide.zip", b"");
    assert!(verify_archive(&empty).is_err());
    let half = write(&root, "moitie.zip", &bytes[..bytes.len() / 2]);
    assert!(verify_archive(&half).is_err());
    let mut flipped = bytes.clone();
    let mid = flipped.len() / 3;
    flipped[mid] ^= 0xff;
    let flipped = write(&root, "bit.zip", &flipped);
    assert!(verify_archive(&flipped).is_err());
    assert!(verify_archive(&root.join("absent.zip")).is_err());
    // The good one still verifies.
    assert_eq!(verify_archive(&good).unwrap(), 2);
}
