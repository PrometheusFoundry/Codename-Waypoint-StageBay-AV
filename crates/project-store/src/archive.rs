//! Project archive (spec §13): one `.zip` holding a consistent copy of the
//! database, the stored originals, the exports and a `MANIFEST.txt` with the
//! SHA-256 of every file. The archive is written to a temporary name, read
//! back and checked against the manifest, then renamed: a bad archive is
//! never left behind. Backups and earlier archives are not included, and an
//! existing file is never replaced.

use crate::{ProjectStore, StoreError, check_backup};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Folder (inside the project) archives go to when no destination is given.
pub const ARCHIVE_DIR: &str = "archives";
/// Name of the manifest inside the archive.
pub const MANIFEST: &str = "MANIFEST.txt";
const MANIFEST_HEADER: &str = "# CablePath AV archive v1";
/// Top-level project folders that go into an archive.
const INCLUDED: &[&str] = &["sources", "exports"];

/// What an archive holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchiveInfo {
    pub path: PathBuf,
    /// Files in the archive, the database and manifest included.
    pub files: u32,
    pub bytes: u64,
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

fn zip_err(e: zip::result::ZipError) -> StoreError {
    StoreError::Corrupt(format!("archive illisible ou invalide : {e}"))
}

/// `(relative path with '/', absolute path)` of every regular file under
/// the included folders, sorted.
fn project_files(dir: &Path) -> Result<Vec<(String, PathBuf)>, StoreError> {
    fn walk(base: &Path, cur: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), StoreError> {
        for e in std::fs::read_dir(cur)? {
            let e = e?;
            let t = e.file_type()?;
            if t.is_dir() {
                walk(base, &e.path(), out)?;
            } else if t.is_file() {
                let rel = e
                    .path()
                    .strip_prefix(base)
                    .expect("inside base")
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join("/");
                out.push((rel, e.path()));
            }
            // Links and special files are not archived.
        }
        Ok(())
    }
    let mut out = Vec::new();
    for top in INCLUDED {
        let p = dir.join(top);
        if p.is_dir() {
            walk(dir, &p, &mut out)?;
        }
    }
    out.sort();
    Ok(out)
}

impl ProjectStore {
    /// Writes the archive to `dest`, or to `<project>/archives/<name>.zip`
    /// (`dest: None`; `name` and `stamp` come from the caller, no clock
    /// here). `dest` must be an absolute `.zip` path that does not exist.
    pub fn create_archive(
        &self,
        dest: Option<&Path>,
        name: &str,
        stamp: &str,
    ) -> Result<ArchiveInfo, StoreError> {
        let dest = match dest {
            Some(p) => {
                if !p.is_absolute() || !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip"))
                {
                    return Err(StoreError::Corrupt(format!(
                        "chemin refusé : un fichier .zip avec un chemin absolu est attendu ({})",
                        p.display()
                    )));
                }
                if p.exists() {
                    return Err(StoreError::AlreadyExists(p.to_path_buf()));
                }
                p.to_path_buf()
            }
            None => {
                let dir = self.dir.join(ARCHIVE_DIR);
                std::fs::create_dir_all(&dir)?;
                let base = format!("{}-{}", safe(name), safe(stamp));
                (0..)
                    .map(|n| {
                        dir.join(if n == 0 {
                            format!("{base}.zip")
                        } else {
                            format!("{base}-{n}.zip")
                        })
                    })
                    .find(|p| !p.exists())
                    .expect("an unused archive name")
            }
        };
        if !dest.parent().is_some_and(Path::is_dir) {
            return Err(StoreError::ParentMissing(
                dest.parent().unwrap_or(&dest).to_path_buf(),
            ));
        }
        // The database as a consistent, checked copy in a temporary file.
        let tmp_db = self.dir.join(ARCHIVE_DIR);
        std::fs::create_dir_all(&tmp_db)?;
        let tmp_db = tmp_db.join(".archive-db.tmp");
        let _ = std::fs::remove_file(&tmp_db);
        let mut tmp_zip = dest.as_os_str().to_owned();
        tmp_zip.push(".part");
        let tmp_zip = PathBuf::from(tmp_zip);
        let _ = std::fs::remove_file(&tmp_zip);
        let result = self.write_archive(&tmp_db, &tmp_zip);
        let _ = std::fs::remove_file(&tmp_db);
        let info = match result {
            Ok(i) => i,
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_zip);
                return Err(e);
            }
        };
        // Never replace a file that appeared meanwhile.
        match publish_new_file(&tmp_zip, &dest) {
            Ok(()) => {}
            Err(e) => {
                let _ = std::fs::remove_file(&tmp_zip);
                return Err(if e.kind() == std::io::ErrorKind::AlreadyExists {
                    StoreError::AlreadyExists(dest)
                } else {
                    e.into()
                });
            }
        }
        Ok(ArchiveInfo { path: dest, ..info })
    }

    fn write_archive(&self, tmp_db: &Path, tmp_zip: &Path) -> Result<ArchiveInfo, StoreError> {
        let sql = format!(
            "VACUUM INTO '{}'",
            tmp_db.to_string_lossy().replace('\'', "''")
        );
        self.conn.execute_batch(&sql)?;
        let chk = check_backup(tmp_db);
        if !chk.ok {
            return Err(StoreError::Corrupt(format!(
                "la copie de la base ne passe pas la vérification : {}",
                chk.problem.unwrap_or_default()
            )));
        }
        let mut entries: Vec<(String, PathBuf)> =
            vec![("data/project.sqlite".into(), tmp_db.to_path_buf())];
        entries.extend(project_files(&self.dir)?);

        let file = std::fs::File::create(tmp_zip)?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        let mut manifest = format!("{MANIFEST_HEADER}\nschema={}\n", self.schema_version()?);
        let mut buf = vec![0u8; 64 * 1024];
        for (rel, abs) in &entries {
            let mut f = std::fs::File::open(abs)?;
            zip.start_file(rel.as_str(), opts).map_err(zip_err)?;
            let mut h = Sha256::new();
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                h.update(&buf[..n]);
                zip.write_all(&buf[..n])?;
            }
            manifest.push_str(&format!("{}  {rel}\n", hex(&h.finalize())));
        }
        zip.start_file(MANIFEST, opts).map_err(zip_err)?;
        zip.write_all(manifest.as_bytes())?;
        zip.finish().map_err(zip_err)?.sync_all()?;
        // Read it back before it is accepted.
        let checked = verify_archive(tmp_zip)?;
        Ok(ArchiveInfo {
            path: tmp_zip.to_path_buf(),
            files: checked,
            bytes: std::fs::metadata(tmp_zip)?.len(),
        })
    }
}

/// Moves the finished file `tmp` to `dest` without ever replacing a file:
/// `dest` is first claimed with `create_new` (fails with `AlreadyExists`),
/// then `tmp` is renamed over that empty claim. No hard links are used, so
/// it also works on exFAT/FAT USB drives and network shares that refuse
/// them. On failure the claim is removed; `tmp` is left to the caller.
pub fn publish_new_file(tmp: &Path, dest: &Path) -> std::io::Result<()> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(dest)?;
    std::fs::rename(tmp, dest).inspect_err(|_| {
        let _ = std::fs::remove_file(dest);
    })
}

/// Characters allowed in an archive name; anything else becomes `_`.
fn safe(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if t.is_empty() { "projet".into() } else { t }
}

/// Reads an archive back and checks every file against its manifest line:
/// no missing, extra or changed file, and a database that passes the
/// backup check. Returns the number of files (manifest included).
pub fn verify_archive(path: &Path) -> Result<u32, StoreError> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path)?).map_err(zip_err)?;
    let mut manifest = String::new();
    zip.by_name(MANIFEST)
        .map_err(|_| StoreError::Corrupt("archive sans MANIFEST.txt".into()))?
        .read_to_string(&mut manifest)?;
    let mut lines = manifest.lines();
    if lines.next() != Some(MANIFEST_HEADER) {
        return Err(StoreError::Corrupt("manifeste d'un autre format".into()));
    }
    let mut want: Vec<(String, String)> = Vec::new();
    for l in lines {
        if l.starts_with("schema=") || l.trim().is_empty() {
            continue;
        }
        let (h, name) = l
            .split_once("  ")
            .ok_or_else(|| StoreError::Corrupt(format!("ligne de manifeste invalide : {l}")))?;
        want.push((name.to_string(), h.to_string()));
    }
    let names: Vec<String> = (0..zip.len())
        .map(|i| {
            zip.by_index(i)
                .and_then(|f| f.name().map(|n| n.into_owned()))
        })
        .collect::<Result<_, _>>()
        .map_err(zip_err)?;
    let mut extra: Vec<&String> = names
        .iter()
        .filter(|n| n.as_str() != MANIFEST && !want.iter().any(|(w, _)| w == *n))
        .collect();
    extra.sort();
    if let Some(n) = extra.first() {
        return Err(StoreError::Corrupt(format!(
            "fichier absent du manifeste : {n}"
        )));
    }
    let mut buf = vec![0u8; 64 * 1024];
    for (name, expected) in &want {
        let mut f = zip.by_name(name).map_err(|_| {
            StoreError::Corrupt(format!("fichier manquant dans l'archive : {name}"))
        })?;
        let mut h = Sha256::new();
        let mut db_bytes: Option<Vec<u8>> = (name == "data/project.sqlite").then(Vec::new);
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            h.update(&buf[..n]);
            if let Some(b) = db_bytes.as_mut() {
                b.extend_from_slice(&buf[..n]);
            }
        }
        if hex(&h.finalize()) != *expected {
            return Err(StoreError::Corrupt(format!(
                "empreinte différente pour {name}"
            )));
        }
        if let Some(bytes) = db_bytes {
            let tmp = std::env::temp_dir().join(format!(
                "cpav-arch-check-{}-{}.sqlite",
                std::process::id(),
                &hex(&Sha256::digest(path.to_string_lossy().as_bytes()))[..12]
            ));
            std::fs::write(&tmp, bytes)?;
            let chk = check_backup(&tmp);
            let _ = std::fs::remove_file(&tmp);
            if !chk.ok {
                return Err(StoreError::Corrupt(format!(
                    "base de données de l'archive : {}",
                    chk.problem.unwrap_or_default()
                )));
            }
        }
    }
    if !want.iter().any(|(n, _)| n == "data/project.sqlite") {
        return Err(StoreError::Corrupt("archive sans base de données".into()));
    }
    Ok(names.len() as u32)
}
