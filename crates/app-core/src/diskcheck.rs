//! Reading a slide folder for Live Operations (ADR-0018 phase 2). Read only:
//! it lists names and never opens or changes a file.

/// The regular files directly inside `dir` (no subfolders), as full paths,
/// sorted by path. Read only; stops with a reason past `max` entries.
pub fn files_in(dir: &str, max: usize) -> Result<Vec<String>, String> {
    let dir = dir.trim();
    let read = std::fs::read_dir(dir).map_err(|e| format!("dossier illisible : {e}"))?;
    let mut out = Vec::new();
    for entry in read {
        let path = entry.map_err(|e| format!("dossier illisible : {e}"))?.path();
        if path.is_file()
            && let Some(p) = path.to_str()
        {
            if out.len() >= max {
                return Err("trop de fichiers dans ce dossier".into());
            }
            out.push(p.to_string());
        }
    }
    out.sort();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_files_only_and_refuses_a_missing_or_crowded_folder() {
        let dir = std::env::temp_dir().join(format!("sb-slides-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("b.png"), b"x").unwrap();
        std::fs::write(dir.join("a.png"), b"x").unwrap();
        let d = dir.to_string_lossy().to_string();
        let got = files_in(&d, 10).unwrap();
        assert_eq!(got.len(), 2);
        assert!(got[0].ends_with("a.png"));
        assert!(files_in(&d, 1).is_err());
        assert!(files_in(&format!("{d}-gone"), 10).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
