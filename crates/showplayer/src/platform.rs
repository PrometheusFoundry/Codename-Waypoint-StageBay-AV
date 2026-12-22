//! What the host needs from the program that embeds it: windows, displays and
//! native dialogs. The Tauri shell implements it for real; tests use a fake.

use serde_json::Value;
use std::path::{Path, PathBuf};

/// One screen, in physical pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Display {
    /// Stable for as long as the screen stays plugged in; stored in shows.
    pub id: String,
    pub label: String,
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale: f64,
    pub primary: bool,
}

/// Where an output window goes.
#[derive(Clone, Debug, PartialEq)]
pub enum Placement {
    /// Cover the whole display, on top of everything when `on_top`.
    Fullscreen { display: Display, on_top: bool },
    /// A 16:9 window in the middle of the display.
    Window { display: Display },
    /// The chosen display is unplugged: hide the window so it cannot land on
    /// the operator's screen.
    Hide,
}

pub struct FileFilter {
    pub name: &'static str,
    pub extensions: &'static [&'static str],
}

pub trait Platform: Send + Sync + 'static {
    fn displays(&self) -> Vec<Display>;
    /// The next `window.open` of the page is this window (`out:<id>`, `cart:<id>`).
    fn expect_window(&self, name: &str);
    /// Returns false when no such window is open.
    fn place_window(&self, name: &str, title: Option<&str>, to: Placement) -> bool;
    fn close_window(&self, name: &str);
    fn pick_files(&self, title: &str, filters: &[FileFilter], multiple: bool) -> Vec<PathBuf>;
    fn pick_folder(&self, title: &str) -> Option<PathBuf>;
    fn save_file(&self, title: &str, default: &str, filter: &FileFilter) -> Option<PathBuf>;
    /// Index of the button pressed; closing the box counts as the last one.
    fn confirm(&self, message: &str, detail: &str, buttons: &[String]) -> usize;
    fn message(&self, title: &str, detail: &str, error: bool);
    /// Open a file or folder with the system's own program.
    fn open_path(&self, path: &Path);
    /// Show a file in the file manager.
    fn reveal(&self, path: &Path);
    fn keep_awake(&self, on: bool);
    fn toggle_fullscreen(&self);
    /// Ask to close StageBay, as its own close button does.
    fn request_quit(&self);
    /// Flashback has nothing unsaved: StageBay may close now.
    fn close_confirmed(&self);
}

/// `displays:list`, in the shape Electron gave the page.
pub fn displays_json(list: &[Display]) -> Value {
    Value::Array(
        list.iter()
            .enumerate()
            .map(|(i, d)| {
                let logical = |v: f64| (v / d.scale.max(0.1)).round() as i64;
                serde_json::json!({
                    "id": d.id, "index": i + 1,
                    "label": if d.label.is_empty() { format!("Display {}", i + 1) } else { d.label.clone() },
                    "bounds": { "x": d.x, "y": d.y, "width": logical(d.width as f64), "height": logical(d.height as f64) },
                    "scaleFactor": d.scale, "primary": d.primary,
                })
            })
            .collect(),
    )
}
