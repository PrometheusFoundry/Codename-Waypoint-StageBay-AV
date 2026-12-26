//! The scratch project: where work goes while no named project is open, so
//! every workspace can be used on its own. It is a normal project folder kept
//! in the app's data folder, saved like any other, reopened at the next start
//! and never offered as "the last project". "Save as project" copies it to a
//! folder the operator chooses and sets the old one aside. Nothing here
//! deletes work.

use crate::{AppError, ProjectWorkspace};
use std::path::{Path, PathBuf};

/// Folder of the scratch project inside the scratch root.
pub const SCRATCH_NAME: &str = "Sans projet.cablepath";

fn io(e: std::io::Error) -> AppError {
    AppError::Store(format!("dossier de travail sans projet : {e}"))
}

/// Move the scratch folder to a free sibling name; it is never deleted.
fn set_aside(root: &Path) -> Result<Option<PathBuf>, AppError> {
    let from = root.join(SCRATCH_NAME);
    if !from.exists() {
        return Ok(None);
    }
    let to = (1..)
        .map(|n| root.join(format!("Sans projet (ancien {n}).cablepath")))
        .find(|p| !p.exists())
        .expect("an unused folder name");
    std::fs::rename(&from, &to).map_err(io)?;
    Ok(Some(to))
}

/// Open the scratch project under `root`, or create it. One that no longer
/// opens is set aside and named in the notices of the fresh one.
pub fn open_scratch(root: &Path) -> Result<ProjectWorkspace, AppError> {
    std::fs::create_dir_all(root).map_err(io)?;
    let dir = root.join(SCRATCH_NAME);
    let mut ws = if dir.exists() {
        match ProjectWorkspace::open(&dir) {
            Ok(ws) => ws,
            Err(e) => {
                let kept = set_aside(root)?.unwrap_or_default();
                let mut ws = ProjectWorkspace::create(&dir)?;
                ws.notices.push(format!(
                    "le travail sans projet ne s'ouvre plus ({e}) ; il est gard\u{e9} dans {}",
                    kept.display()
                ));
                ws
            }
        }
    } else {
        ProjectWorkspace::create(&dir)?
    };
    ws.scratch = true;
    Ok(ws)
}

/// Copy the open scratch project to the new project folder `dest` and open
/// that copy. The scratch is left as it is: call [`retire_scratch`] once its
/// workspace is closed. Files dropped and not applied yet move to the copy
/// with their session; on any failure they stay with the scratch.
pub fn save_scratch_as(
    ws: &mut ProjectWorkspace,
    dest: &Path,
    generated_at: &str,
) -> Result<ProjectWorkspace, AppError> {
    if !ws.scratch {
        return Err(AppError::Store(
            "un projet nomm\u{e9} est d\u{e9}j\u{e0} ouvert".into(),
        ));
    }
    let dest = crate::complete_new_project_path(dest);
    let dest = dest.as_path();
    crate::check_project_path(dest)?;
    let backup = ws.create_backup(generated_at)?;
    ws.restore_backup(&backup.file_name, dest)?;
    let mut saved = ProjectWorkspace::open(dest)?;
    // Fails here rather than in the caller, once the files have moved.
    saved.state()?;
    std::mem::swap(&mut saved.intake, &mut ws.intake);
    Ok(saved)
}

/// Set the saved scratch aside, so the next work without a project starts
/// empty. Its workspace must be closed first (Windows locks open files).
pub fn retire_scratch(root: &Path) -> Result<(), AppError> {
    set_aside(root).map(|_| ())
}
