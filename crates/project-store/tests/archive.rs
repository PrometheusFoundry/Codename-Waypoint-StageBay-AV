//! Project archive (spec §13): one checked .zip with the database, stored
//! originals, exports and a SHA-256 manifest. Synthetic data only.

use cablepath_project_store::*;
use std::io::Read;

fn tmp(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-ar-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(name: &str) -> (std::path::PathBuf, ProjectStore) {
    let root = tmp(name);
    let p = root.join("A.cablepath");
    let mut s = ProjectStore::create(&p).unwrap();
    s.accept_issue("W:C-1", "W", "msg", "Revue", "raison")
        .unwrap();
    let original = root.join("venue.dxf");
    std::fs::write(&original, b"0\nSECTION\n").unwrap();
    s.register_source(&original, SourcePolicy::Copy).unwrap();
    std::fs::create_dir_all(p.join("exports")).unwrap();
    std::fs::write(p.join("exports").join("liste.csv"), b"a;b\n1;2\n").unwrap();
    (p, s)
}

fn names(zip: &std::path::Path) -> Vec<String> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip).unwrap()).unwrap();
    let mut v: Vec<String> = (0..z.len())
        .map(|i| z.by_index(i).unwrap().name().unwrap().to_string())
        .collect();
    v.sort();
    v
}

#[test]
fn the_archive_holds_database_originals_exports_and_a_manifest() {
    let (p, s) = project("content");
    s.create_backup("A", "1").unwrap(); // backups are not archived
    let a = s.create_archive(None, "A", "20261219-120000").unwrap();
    assert!(a.path.starts_with(p.join(ARCHIVE_DIR)) && a.path.is_file());
    assert_eq!(a.path.file_name().unwrap(), "A-20261219-120000.zip");
    let n = names(&a.path);
    assert_eq!(a.files as usize, n.len());
    assert!(n.contains(&"data/project.sqlite".to_string()));
    assert!(n.contains(&"MANIFEST.txt".to_string()));
    assert!(n.contains(&"exports/liste.csv".to_string()));
    assert!(
        n.iter().any(|x| x.starts_with("sources/originals/SRC-")),
        "{n:?}"
    );
    assert!(
        !n.iter()
            .any(|x| x.starts_with("backups/") || x.starts_with("archives/"))
    );
    assert_eq!(verify_archive(&a.path).unwrap(), a.files);
    // No temporary file is left behind.
    let left: Vec<_> = std::fs::read_dir(p.join(ARCHIVE_DIR))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, vec!["A-20261219-120000.zip".to_string()], "{left:?}");
    // A second archive does not include the first and never replaces it.
    let b = s.create_archive(None, "A", "20261219-120000").unwrap();
    assert_eq!(b.path.file_name().unwrap(), "A-20261219-120000-1.zip");
    assert!(!names(&b.path).iter().any(|x| x.starts_with("archives/")));
}

#[test]
fn a_chosen_destination_must_be_a_new_absolute_zip() {
    let (p, s) = project("dest");
    let out = tmp("dest-out");
    let ok = out.join("copie.zip");
    let a = s.create_archive(Some(&ok), "A", "1").unwrap();
    assert_eq!(a.path, ok);
    assert!(matches!(
        s.create_archive(Some(&ok), "A", "1"),
        Err(StoreError::AlreadyExists(_))
    ));
    for bad in [out.join("x.txt"), std::path::PathBuf::from("rel.zip")] {
        assert!(s.create_archive(Some(&bad), "A", "1").is_err(), "{bad:?}");
    }
    assert!(matches!(
        s.create_archive(Some(&out.join("nope").join("x.zip")), "A", "1"),
        Err(StoreError::ParentMissing(_))
    ));
    // Refusals leave no partial files.
    let mut left: Vec<_> = std::fs::read_dir(&out)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, vec!["copie.zip".to_string()]);
    assert!(!p.join(ARCHIVE_DIR).join(".archive-db.tmp").exists());
}

fn rewrite(
    zip_in: &std::path::Path,
    out: &std::path::Path,
    f: impl Fn(&str, Vec<u8>) -> Option<Vec<u8>>,
) {
    let mut z = zip::ZipArchive::new(std::fs::File::open(zip_in).unwrap()).unwrap();
    let mut w = zip::ZipWriter::new(std::fs::File::create(out).unwrap());
    let opts = zip::write::SimpleFileOptions::default();
    for i in 0..z.len() {
        let mut e = z.by_index(i).unwrap();
        let name = e.name().unwrap().to_string();
        let mut b = Vec::new();
        e.read_to_end(&mut b).unwrap();
        if let Some(b) = f(&name, b) {
            use std::io::Write;
            w.start_file(name, opts).unwrap();
            w.write_all(&b).unwrap();
        }
    }
    w.finish().unwrap();
}

#[test]
fn a_tampered_missing_extra_or_foreign_archive_is_refused() {
    let (_p, s) = project("tamper");
    let good = s
        .create_archive(Some(&tmp("tamper-out").join("g.zip")), "A", "1")
        .unwrap();
    let dir = tmp("tamper-bad");
    // A changed original.
    let changed = dir.join("changed.zip");
    rewrite(&good.path, &changed, |n, b| {
        Some(if n.starts_with("sources/") {
            b"tampered".to_vec()
        } else {
            b
        })
    });
    assert!(
        matches!(verify_archive(&changed), Err(StoreError::Corrupt(m)) if m.contains("empreinte"))
    );
    // A missing file.
    let missing = dir.join("missing.zip");
    rewrite(&good.path, &missing, |n, b| {
        (n != "exports/liste.csv").then_some(b)
    });
    assert!(
        matches!(verify_archive(&missing), Err(StoreError::Corrupt(m)) if m.contains("manquant"))
    );
    // An extra file not in the manifest.
    let extra = dir.join("extra.zip");
    {
        use std::io::Write;
        rewrite(&good.path, &extra, |_, b| Some(b));
        let mut z = zip::ZipWriter::new_append(
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(&extra)
                .unwrap(),
        )
        .unwrap();
        z.start_file("evil.txt", zip::write::SimpleFileOptions::default())
            .unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
    }
    assert!(
        matches!(verify_archive(&extra), Err(StoreError::Corrupt(m)) if m.contains("absent du manifeste"))
    );
    // No manifest, not a zip, a damaged database.
    let nomani = dir.join("nomani.zip");
    rewrite(&good.path, &nomani, |n, b| {
        (n != "MANIFEST.txt").then_some(b)
    });
    assert!(verify_archive(&nomani).is_err());
    let text = dir.join("text.zip");
    std::fs::write(&text, b"not a zip").unwrap();
    assert!(verify_archive(&text).is_err());
}
