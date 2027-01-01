//! Operator preferences kept per computer, outside any project (stage 11b:
//! keyboard shortcuts). The UI owns the format; this module only reads and
//! writes a small UTF-8 text file safely: bounded size, written to a
//! temporary file then renamed, so a crash never leaves half a file.

use crate::AppError;
use std::path::Path;

/// Largest preference file read or written (bytes).
pub const MAX_PREFS_BYTES: usize = 16 * 1024;

/// The file's text, or `None` when it does not exist yet.
pub fn load_text(path: &Path) -> Result<Option<String>, AppError> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(AppError::Prefs(format!(
                "pr\u{e9}f\u{e9}rences illisibles ({}) ; d\u{e9}tail : {e}",
                path.display()
            )));
        }
    };
    if bytes.len() > MAX_PREFS_BYTES {
        return Err(AppError::Prefs(format!(
            "fichier de pr\u{e9}f\u{e9}rences trop gros ({} octets, maximum {MAX_PREFS_BYTES}) : {}",
            bytes.len(),
            path.display()
        )));
    }
    String::from_utf8(bytes).map(Some).map_err(|_| {
        AppError::Prefs(format!(
            "fichier de pr\u{e9}f\u{e9}rences non UTF-8 : {}",
            path.display()
        ))
    })
}

/// Replaces the file with `text` (parent folders are created).
pub fn save_text(path: &Path, text: &str) -> Result<(), AppError> {
    if text.len() > MAX_PREFS_BYTES {
        return Err(AppError::Prefs(format!(
            "pr\u{e9}f\u{e9}rences trop longues ({} octets, maximum {MAX_PREFS_BYTES})",
            text.len()
        )));
    }
    let fail = |e: std::io::Error| {
        AppError::Prefs(format!(
            "pr\u{e9}f\u{e9}rences non enregistr\u{e9}es ({}) ; d\u{e9}tail : {e}",
            path.display()
        ))
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(fail)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, text.as_bytes()).map_err(fail)?;
    std::fs::rename(&tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        fail(e)
    })
}

/// The user's library corrections on this computer (`library-overrides.json`): read,
/// applied from now on, and returned. `None` before the first one.
pub fn load_library_overrides(path: &Path) -> Result<Option<String>, AppError> {
    use cablepath_library::overrides::{self, Overrides};
    let text = load_text(path)?;
    if let Some(t) = &text {
        overrides::set_current(Overrides::parse(t).map_err(AppError::Prefs)?);
    }
    Ok(text)
}

/// Replace the library corrections. Refused while the stored file is unreadable, so it is
/// never lost under a new one.
pub fn save_library_overrides(path: &Path, text: &str) -> Result<(), AppError> {
    use cablepath_library::overrides::{self, Overrides};
    let next = Overrides::parse(text).map_err(AppError::Prefs)?;
    if let Some(old) = load_text(path)? {
        Overrides::parse(&old).map_err(AppError::Prefs)?;
    }
    save_text(path, &next.to_text())?;
    overrides::set_current(next);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("cablepath-prefs-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn missing_file_is_none_and_saving_creates_folders() {
        let d = dir("roundtrip");
        let p = d.join("nested").join("shortcuts.txt");
        assert_eq!(load_text(&p).unwrap(), None);
        save_text(&p, "a=1\n").unwrap();
        assert_eq!(load_text(&p).unwrap().as_deref(), Some("a=1\n"));
        save_text(&p, "b=\u{e9}\n").unwrap();
        assert_eq!(load_text(&p).unwrap().as_deref(), Some("b=\u{e9}\n"));
        assert!(!p.with_extension("txt.tmp").exists());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn oversized_and_non_utf8_files_are_refused() {
        let d = dir("refused");
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("shortcuts.txt");
        let big = "x".repeat(MAX_PREFS_BYTES + 1);
        assert!(matches!(save_text(&p, &big), Err(AppError::Prefs(_))));
        assert!(!p.exists(), "nothing written");
        std::fs::write(&p, big.as_bytes()).unwrap();
        assert!(matches!(load_text(&p), Err(AppError::Prefs(_))));
        std::fs::write(&p, [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(load_text(&p), Err(AppError::Prefs(_))));
        let _ = std::fs::remove_dir_all(&d);
    }
}
