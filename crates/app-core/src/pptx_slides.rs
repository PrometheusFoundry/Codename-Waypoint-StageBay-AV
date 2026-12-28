//! A PowerPoint deck turned into slide pictures and speaker notes by the
//! PowerPoint already installed on this computer (Windows only). StageBay ships
//! nothing for it and nothing leaves the machine. Paths reach the script through
//! environment variables, never as script text, and macros are switched off.

use crate::pdf_slides::{Rendered, new_deck_folder};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Largest deck read (videos make real decks big).
const MAX_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// PowerPoint waiting on a dialog must not hang the import for ever.
const TIMEOUT: Duration = Duration::from_secs(600);
/// The export itself; see the file for what it does.
pub const SCRIPT: &str = include_str!("pptx_export.ps1");

/// Whether the path names a PowerPoint deck.
pub fn is_powerpoint(path: &str) -> bool {
    let p = path.trim().to_ascii_lowercase();
    [".pptx", ".ppt", ".ppsx", ".pps", ".pptm"]
        .iter()
        .any(|e| p.ends_with(e))
}

/// Export the deck at `path` into a new folder under `slides_root`.
pub fn render_pptx(path: &str, slides_root: &Path) -> Result<Rendered, String> {
    if !cfg!(windows) {
        return Err(
            "l\u{2019}import PowerPoint demande PowerPoint sous Windows : exportez en PDF".into(),
        );
    }
    export_with(path, slides_root, run_powershell)
}

/// The same with the program that does the export given by the caller.
pub fn export_with(
    path: &str,
    slides_root: &Path,
    run: impl FnOnce(&Path, &Path) -> Result<(), String>,
) -> Result<Rendered, String> {
    let source = Path::new(path.trim());
    let size = std::fs::metadata(source)
        .map_err(|e| format!("PowerPoint illisible : {e}"))?
        .len();
    if size > MAX_BYTES {
        return Err("pr\u{e9}sentation trop grosse (plus de 2 Go)".into());
    }
    let (deck, folder) = new_deck_folder(source, slides_root)?;
    let extension = source
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    let done = std::fs::copy(source, folder.join(format!("original.{extension}")))
        .map_err(|e| format!("copie de la pr\u{e9}sentation : {e}"))
        .and_then(|_| run(source, &folder))
        .and_then(|_| collect(&folder));
    match done {
        Ok((files, notes)) => Ok(Rendered { deck, files, notes }),
        Err(e) => {
            // Only the folder made just above.
            let _ = std::fs::remove_dir_all(&folder);
            Err(e)
        }
    }
}

/// The pictures the export wrote, in order, each with its notes.
fn collect(folder: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    let (mut files, mut notes) = (Vec::new(), Vec::new());
    for i in 1..=cablepath_showctl::slides::MAX_SLIDES {
        let picture = folder.join(format!("page-{i:03}.png"));
        if !picture.is_file() {
            break;
        }
        files.push(picture.to_string_lossy().into_owned());
        let text = std::fs::read_to_string(folder.join(format!("page-{i:03}.txt")));
        notes.push(clean_notes(&text.unwrap_or_default()));
    }
    if files.is_empty() {
        return Err("PowerPoint n\u{2019}a export\u{e9} aucune diapo".into());
    }
    Ok((files, notes))
}

/// PowerPoint ends lines with CR or a vertical tab. Too long a note is cut,
/// with a mark that shows it was.
fn clean_notes(text: &str) -> String {
    let t = text
        .trim_start_matches('\u{feff}')
        .replace("\r\n", "\n")
        .replace(['\r', '\u{b}'], "\n");
    let t = t.trim();
    let max = cablepath_showctl::slides::MAX_NOTES;
    if t.chars().count() <= max {
        return t.to_string();
    }
    let mut cut: String = t.chars().take(max - 1).collect();
    cut.push('\u{2026}');
    cut
}

fn run_powershell(source: &Path, folder: &Path) -> Result<(), String> {
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT])
        .env(
            "STAGEBAY_DECK",
            std::path::absolute(source).map_err(|e| e.to_string())?,
        )
        .env(
            "STAGEBAY_OUT",
            std::path::absolute(folder).map_err(|e| e.to_string())?,
        )
        .env(
            "STAGEBAY_MAX",
            cablepath_showctl::slides::MAX_SLIDES.to_string(),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // no console window
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("PowerShell introuvable : {e}"))?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            return match status.code() {
                Some(0) => Ok(()),
                Some(2) => {
                    Err("PowerPoint n\u{2019}est pas install\u{e9} : exportez en PDF".into())
                }
                Some(3) => Err("trop de diapos pour une seule pr\u{e9}sentation".into()),
                _ => Err(
                    "PowerPoint n\u{2019}a pas pu ouvrir ou exporter la pr\u{e9}sentation".into(),
                ),
            };
        }
        if start.elapsed() > TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            return Err(
                "PowerPoint ne r\u{e9}pond pas : regardez s\u{2019}il attend une r\u{e9}ponse"
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
