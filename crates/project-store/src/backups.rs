//! Manual project backups (spec §13). A backup is a consistent copy of the
//! project database written with `VACUUM INTO` under the connection's own
//! read lock, into `<project>/backups/`. Backups are never overwritten and
//! never deleted by the app; checking one opens it read-only.

use crate::{APPLICATION_ID, LATEST_SCHEMA_VERSION, ProjectStore, StoreError};
use rusqlite::{Connection, OpenFlags};
use std::path::{Path, PathBuf};

/// Folder (inside the project) that holds the backups.
pub const BACKUP_DIR: &str = "backups";
/// Extension of a backup file.
pub const BACKUP_EXT: &str = "cpbak";

/// One backup file and what a read-only check found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupInfo {
    pub path: PathBuf,
    pub file_name: String,
    pub bytes: u64,
    /// Schema version stored in the backup (`None`: unreadable).
    pub schema_version: Option<i64>,
    /// `true`: a CablePath database that passes SQLite's integrity check.
    pub ok: bool,
    /// Why it is not ok (French, shown as is).
    pub problem: Option<String>,
}

/// Characters allowed in a backup label; anything else becomes `_`.
fn safe(label: &str) -> String {
    let s: String = label
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "projet".into() } else { s }
}

impl ProjectStore {
    /// Writes a consistent copy of the project to
    /// `<project>/backups/<label>-<stamp>[-n].cpbak` and returns its check.
    /// `stamp` is supplied by the caller (no clock here). Never replaces an
    /// existing backup; on failure removes only the partial file.
    pub fn create_backup(&self, label: &str, stamp: &str) -> Result<BackupInfo, StoreError> {
        let dir = self.dir.join(BACKUP_DIR);
        std::fs::create_dir_all(&dir)?;
        let base = format!("{}-{}", safe(label), safe(stamp));
        let dest = (0..)
            .map(|n| {
                let name = if n == 0 {
                    format!("{base}.{BACKUP_EXT}")
                } else {
                    format!("{base}-{n}.{BACKUP_EXT}")
                };
                dir.join(name)
            })
            .find(|p| !p.exists())
            .expect("an unused backup name");
        let sql = format!(
            "VACUUM INTO '{}'",
            dest.to_string_lossy().replace('\'', "''")
        );
        if let Err(e) = self.conn.execute_batch(&sql) {
            let _ = std::fs::remove_file(&dest);
            return Err(e.into());
        }
        let info = check_backup(&dest);
        if !info.ok {
            let _ = std::fs::remove_file(&dest);
            return Err(StoreError::Corrupt(format!(
                "la sauvegarde ne passe pas la vérification : {}",
                info.problem.unwrap_or_default()
            )));
        }
        Ok(info)
    }

    /// Every file of `<project>/backups/` with the extension, sorted by file
    /// name (label then a sortable stamp), each checked read-only.
    pub fn list_backups(&self) -> Result<Vec<BackupInfo>, StoreError> {
        list_backups_in(&self.dir)
    }
}

/// What a restore produced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RestoreReport {
    /// The new project folder.
    pub dest: PathBuf,
    /// Copied originals brought over from the source project folder.
    pub copied_files: u32,
    /// Stored copies of originals that are missing or no longer match their
    /// SHA-256 (the restored project reports them on open).
    pub bad_copies: u32,
}

/// Restores `backup` as a NEW project folder `dest`. Never touches the
/// source project or an existing folder: `dest` must not exist. The backup
/// is checked first. Stored copies of originals (`sources/originals/`) are
/// copied from the project folder the backup sits in, when it is still
/// there; the restored project is then opened once (its own migration
/// backup applies) and removed again if that fails.
pub fn restore_backup(backup: &Path, dest: &Path) -> Result<RestoreReport, StoreError> {
    let info = check_backup(backup);
    if !info.ok {
        return Err(StoreError::Corrupt(format!(
            "sauvegarde inutilisable : {}",
            info.problem.unwrap_or_default()
        )));
    }
    let parent = match dest.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    if !parent.is_dir() {
        return Err(StoreError::ParentMissing(parent.to_path_buf()));
    }
    match std::fs::create_dir(dest) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(StoreError::AlreadyExists(dest.to_path_buf()));
        }
        Err(e) => return Err(e.into()),
    }
    let made = (|| {
        std::fs::create_dir(dest.join("data"))?;
        std::fs::copy(backup, crate::db_path(dest))?;
        // `<project>/backups/<file>`: the project folder is two levels up.
        // Only when it really sits in a `backups/` folder; a file kept
        // anywhere else brings no originals.
        let source_dir = backup
            .parent()
            .filter(|b| b.file_name().is_some_and(|n| n == BACKUP_DIR))
            .and_then(Path::parent);
        let mut copied = 0;
        if let Some(src) = source_dir.map(|d| d.join("sources").join("originals"))
            && src.is_dir()
            && source_dir != Some(dest)
        {
            copied = copy_tree(&src, &dest.join("sources").join("originals"))?;
        }
        let store = ProjectStore::open(dest)?;
        let missing = store.bad_stored_copies()?;
        Ok(RestoreReport {
            dest: dest.to_path_buf(),
            copied_files: copied,
            bad_copies: missing,
        })
    })();
    if made.is_err() {
        // Remove only what this call created (read-only copies first).
        make_writable(dest);
        let _ = std::fs::remove_dir_all(dest);
    }
    made
}

/// Copies a folder tree file by file (permissions kept, so read-only
/// originals stay read-only). Returns the number of files.
fn copy_tree(from: &Path, to: &Path) -> Result<u32, StoreError> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let target = to.join(e.file_name());
        let t = e.file_type()?;
        if t.is_dir() {
            n += copy_tree(&e.path(), &target)?;
        } else if t.is_file() {
            std::fs::copy(e.path(), &target)?;
            n += 1;
        }
        // Links and special files are not copied.
    }
    Ok(n)
}

fn make_writable(dir: &Path) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                make_writable(&p);
            } else if let Ok(meta) = e.metadata() {
                let mut perms = meta.permissions();
                #[allow(clippy::permissions_set_readonly_false)]
                perms.set_readonly(false);
                let _ = std::fs::set_permissions(&p, perms);
            }
        }
    }
}

/// Backups of the project folder `dir`, without opening the project.
pub fn list_backups_in(dir: &Path) -> Result<Vec<BackupInfo>, StoreError> {
    let folder = dir.join(BACKUP_DIR);
    if !folder.is_dir() {
        return Ok(Vec::new());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(&folder)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| {
            p.is_file()
                && p.extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case(BACKUP_EXT))
        })
        .collect();
    files.sort();
    Ok(files.iter().map(|p| check_backup(p)).collect())
}

/// Opens a backup read-only: CablePath file, schema not newer than this
/// app, SQLite integrity check passes. Never writes.
pub fn check_backup(path: &Path) -> BackupInfo {
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let bytes = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
    let bad = |problem: String, schema_version: Option<i64>| BackupInfo {
        path: path.to_path_buf(),
        file_name: file_name.clone(),
        bytes,
        schema_version,
        ok: false,
        problem: Some(problem),
    };
    let conn = match Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) {
        Ok(c) => c,
        Err(e) => return bad(format!("illisible ({e})"), None),
    };
    let app_id: i32 = match conn.query_row("PRAGMA application_id", [], |r| r.get(0)) {
        Ok(v) => v,
        Err(e) => return bad(format!("illisible ({e})"), None),
    };
    if app_id != APPLICATION_ID {
        return bad("ce n'est pas un projet CablePath".into(), None);
    }
    let version: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if version > LATEST_SCHEMA_VERSION {
        return bad(
            format!("écrite par une version plus récente (schéma {version})"),
            Some(version),
        );
    }
    match conn.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0)) {
        Ok(s) if s == "ok" => BackupInfo {
            path: path.to_path_buf(),
            file_name,
            bytes,
            schema_version: Some(version),
            ok: true,
            problem: None,
        },
        Ok(s) => bad(format!("intégrité : {s}"), Some(version)),
        Err(e) => bad(format!("intégrité illisible ({e})"), Some(version)),
    }
}
