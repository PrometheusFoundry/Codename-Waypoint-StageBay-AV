//! M1.3 source registration. An original is fingerprinted with SHA-256 and
//! either copied into `sources/originals/<id>/` (read-only) or linked in
//! place. Originals are opened read-only and never modified; files are data,
//! never executed. One record per distinct content (by SHA-256).

use crate::{ProjectStore, StoreError};
use rusqlite::{OptionalExtension, params};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Whether the project keeps its own copy of the original.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcePolicy {
    /// Copied into the project folder (read-only copy).
    Copy,
    /// Recorded in place; later changes are detected by `verify_source`.
    Link,
}

impl SourcePolicy {
    fn as_str(self) -> &'static str {
        match self {
            SourcePolicy::Copy => "copy",
            SourcePolicy::Link => "link",
        }
    }
}

/// A registered original (data dictionary: SourceFile).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    /// Stable id derived from the content: `SRC-` + first 12 hex of SHA-256.
    pub id: String,
    pub sha256: String,
    pub original_name: String,
    /// The absolute path given at registration.
    pub original_path: PathBuf,
    pub policy: SourcePolicy,
    /// Relative to the project folder; `Some` exactly for `Copy`.
    pub stored_path: Option<PathBuf>,
    pub media_type: String,
    pub size_bytes: u64,
    /// UTC, `YYYY-MM-DDTHH:MM:SSZ`, set by the database.
    pub registered_at: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Registration {
    pub source: SourceFile,
    /// False when the same content was already registered (the earlier
    /// record is returned and nothing is copied again).
    pub newly_registered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SourceCheck {
    Matches,
    Changed { found_sha256: String },
    Missing,
}

const CHUNK: usize = 64 * 1024;

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Lower-case hex SHA-256 of a file, read in chunks (read-only).
pub fn sha256_file(path: &Path) -> Result<String, StoreError> {
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Copy `from` to a new file `to` in one read pass; returns the SHA-256 and
/// byte count of what was read.
fn copy_hashing(from: &Path, to: &Path) -> Result<(String, u64), StoreError> {
    let mut src = std::fs::File::open(from)?;
    let mut dst = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(to)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; CHUNK];
    let mut size = 0u64;
    loop {
        let n = src.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        dst.write_all(&buf[..n])?;
        size += n as u64;
    }
    dst.sync_all()?;
    Ok((hex(&hasher.finalize()), size))
}

/// Recorded media type, from the extension only (never from content).
fn media_type(name: &str) -> &'static str {
    let ext = Path::new(name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("dxf") => "image/vnd.dxf",
        Some("dwg") => "image/vnd.dwg",
        Some("pdf") => "application/pdf",
        Some("csv") => "text/csv",
        Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        Some("xls") => "application/vnd.ms-excel",
        Some("txt") => "text/plain",
        _ => "application/octet-stream",
    }
}

/// Make a stored copy writable again so it can be removed (Windows refuses
/// to delete read-only files).
fn remove_copy_dir(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            if let Ok(meta) = e.metadata() {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(e.path(), perms);
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Stored relative paths use `/` on every platform.
fn rel_to_text(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn text_to_rel(s: &str) -> PathBuf {
    s.split('/').collect()
}

const SELECT: &str = "SELECT id, sha256, original_name, original_path, policy, stored_path,
        media_type, size_bytes, registered_at FROM source_files";

fn row_to_source(row: &rusqlite::Row<'_>) -> rusqlite::Result<(SourceFile, String)> {
    let policy: String = row.get(4)?;
    let stored: Option<String> = row.get(5)?;
    let size: i64 = row.get(7)?;
    Ok((
        SourceFile {
            id: row.get(0)?,
            sha256: row.get(1)?,
            original_name: row.get(2)?,
            original_path: PathBuf::from(row.get::<_, String>(3)?),
            policy: SourcePolicy::Link, // fixed below
            stored_path: stored.as_deref().map(text_to_rel),
            media_type: row.get(6)?,
            size_bytes: size.max(0) as u64,
            registered_at: row.get(8)?,
        },
        policy,
    ))
}

fn finish(pair: (SourceFile, String)) -> Result<SourceFile, StoreError> {
    let (mut s, policy) = pair;
    s.policy = match policy.as_str() {
        "copy" => SourcePolicy::Copy,
        "link" => SourcePolicy::Link,
        other => {
            return Err(StoreError::Corrupt(format!(
                "source {}: unknown policy {other}",
                s.id
            )));
        }
    };
    Ok(s)
}

impl ProjectStore {
    /// Register an original. Refuses relative paths, non-files and files
    /// inside the project folder before anything is written.
    pub fn register_source(
        &mut self,
        original: &Path,
        policy: SourcePolicy,
    ) -> Result<Registration, StoreError> {
        if !original.is_absolute() {
            return Err(StoreError::SourceNotAbsolute(original.to_path_buf()));
        }
        let not_a_file = || StoreError::SourceNotAFile(original.to_path_buf());
        let meta = std::fs::metadata(original).map_err(|_| not_a_file())?;
        if !meta.is_file() {
            return Err(not_a_file());
        }
        let canon = std::fs::canonicalize(original).map_err(|_| not_a_file())?;
        let project = std::fs::canonicalize(&self.dir)?;
        if canon.starts_with(&project) {
            return Err(StoreError::SourceInsideProject(original.to_path_buf()));
        }
        let name = original
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .ok_or_else(not_a_file)?;

        let sha = sha256_file(original)?;
        if let Some(existing) = self.source_by_sha(&sha)? {
            // Same content as a registered copy that went missing or was
            // altered: put the verified bytes back (the record is unchanged,
            // so the project's evidence stays the same).
            if let Some(rel) = &existing.stored_path
                && self.verify_source(&existing.id)? != SourceCheck::Matches
            {
                let dest = self.dir.join(rel);
                let copy_dir = dest.parent().map(Path::to_path_buf).unwrap_or_default();
                std::fs::create_dir_all(&copy_dir)?;
                let partial = copy_dir.join(".partial");
                let (read_sha, _) = copy_hashing(original, &partial)?;
                if read_sha != sha || sha256_file(&partial)? != sha {
                    let _ = std::fs::remove_file(&partial);
                    return Err(StoreError::Corrupt(format!(
                        "{} changed while it was being registered",
                        original.display()
                    )));
                }
                let set_readonly = |p: &Path, ro: bool| -> std::io::Result<()> {
                    let mut perms = std::fs::metadata(p)?.permissions();
                    #[allow(clippy::permissions_set_readonly_false)]
                    perms.set_readonly(ro);
                    std::fs::set_permissions(p, perms)
                };
                let replaced = (|| {
                    if dest.exists() {
                        set_readonly(&dest, false)?;
                    }
                    std::fs::rename(&partial, &dest)
                })();
                if let Err(e) = replaced {
                    // Leave no stray temp file and no writable copy behind.
                    let _ = std::fs::remove_file(&partial);
                    if dest.exists() {
                        let _ = set_readonly(&dest, true);
                    }
                    return Err(e.into());
                }
                set_readonly(&dest, true)?;
            }
            return Ok(Registration {
                source: existing,
                newly_registered: false,
            });
        }
        let id = format!("SRC-{}", &sha[..12]);

        let (stored, size) = match policy {
            SourcePolicy::Link => (None, meta.len()),
            SourcePolicy::Copy => {
                let rel = Path::new("sources").join("originals").join(&id).join(&name);
                let copy_dir = self.dir.join("sources").join("originals").join(&id);
                std::fs::create_dir_all(&copy_dir)?;
                let copied = (|| {
                    let partial = copy_dir.join(".partial");
                    let (read_sha, size) = copy_hashing(original, &partial)?;
                    if read_sha != sha {
                        return Err(StoreError::Corrupt(format!(
                            "{} changed while it was being registered",
                            original.display()
                        )));
                    }
                    // Verify what landed on disk, not only what was read.
                    if sha256_file(&partial)? != sha {
                        return Err(StoreError::Corrupt("stored copy does not match".into()));
                    }
                    let dest = self.dir.join(&rel);
                    std::fs::rename(&partial, &dest)?;
                    let mut perms = std::fs::metadata(&dest)?.permissions();
                    perms.set_readonly(true);
                    std::fs::set_permissions(&dest, perms)?;
                    Ok(size)
                })();
                match copied {
                    Ok(size) => (Some(rel), size),
                    Err(e) => {
                        remove_copy_dir(&copy_dir);
                        return Err(e);
                    }
                }
            }
        };

        let inserted = self.conn.execute(
            "INSERT INTO source_files (id, sha256, original_name, original_path, policy,
                 stored_path, media_type, size_bytes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                sha,
                name,
                original.to_string_lossy(),
                policy.as_str(),
                stored.as_deref().map(rel_to_text),
                media_type(&name),
                i64::try_from(size).map_err(|_| StoreError::Corrupt("file too large".into()))?,
            ],
        );
        if let Err(e) = inserted {
            if stored.is_some() {
                remove_copy_dir(&self.dir.join("sources").join("originals").join(&id));
            }
            return Err(e.into());
        }
        let source = self
            .source_by_sha(&sha)?
            .ok_or_else(|| StoreError::Corrupt("registered source not found".into()))?;
        Ok(Registration {
            source,
            newly_registered: true,
        })
    }

    /// All registered sources, in registration order.
    pub fn sources(&self) -> Result<Vec<SourceFile>, StoreError> {
        let mut stmt = self.conn.prepare(&format!("{SELECT} ORDER BY pk"))?;
        let rows = stmt
            .query_map([], row_to_source)?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter().map(finish).collect()
    }

    /// How many stored copies of originals are missing or no longer match
    /// their SHA-256 (linked originals are outside the project and not
    /// counted).
    pub fn bad_stored_copies(&self) -> Result<u32, StoreError> {
        let mut n = 0;
        for s in self.sources()? {
            if s.stored_path.is_some() && self.verify_source(&s.id)? != SourceCheck::Matches {
                n += 1;
            }
        }
        Ok(n)
    }

    /// Re-hash the stored copy (or the linked original) against the record.
    pub fn verify_source(&self, id: &str) -> Result<SourceCheck, StoreError> {
        let source = self
            .conn
            .query_row(&format!("{SELECT} WHERE id = ?1"), [id], row_to_source)
            .optional()?
            .map(finish)
            .transpose()?
            .ok_or_else(|| StoreError::UnknownSource(id.to_string()))?;
        let path = match &source.stored_path {
            Some(rel) => self.dir.join(rel),
            None => source.original_path.clone(),
        };
        if !path.is_file() {
            return Ok(SourceCheck::Missing);
        }
        let found = sha256_file(&path)?;
        Ok(if found == source.sha256 {
            SourceCheck::Matches
        } else {
            SourceCheck::Changed {
                found_sha256: found,
            }
        })
    }

    /// One registered source and the absolute path to read it from (the
    /// stored copy, or the linked original). The caller verifies it first.
    pub fn source_with_path(&self, id: &str) -> Result<(SourceFile, PathBuf), StoreError> {
        let source = self
            .conn
            .query_row(&format!("{SELECT} WHERE id = ?1"), [id], row_to_source)
            .optional()?
            .map(finish)
            .transpose()?
            .ok_or_else(|| StoreError::UnknownSource(id.to_string()))?;
        let path = match &source.stored_path {
            Some(rel) => self.dir.join(rel),
            None => source.original_path.clone(),
        };
        Ok((source, path))
    }

    fn source_by_sha(&self, sha: &str) -> Result<Option<SourceFile>, StoreError> {
        self.conn
            .query_row(&format!("{SELECT} WHERE sha256 = ?1"), [sha], row_to_source)
            .optional()?
            .map(finish)
            .transpose()
    }
}
