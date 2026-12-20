//! The last project opened on this computer, reopened at start. The saved
//! text is one absolute path on one line. A bad or empty file means "nothing
//! to reopen": the app then starts on the built-in sample as before. Whether
//! the path still opens is the core's call (`ws_open`); a failure is shown in
//! the toolbar and never deletes the saved path.

/// Longest path kept (characters).
pub const PATH_MAX: usize = 1024;

pub fn to_text(path: &str) -> String {
    format!("{}\n", path.trim())
}

/// The path in the saved text, `None` when the file holds none usable.
pub fn from_text(text: &str) -> Option<String> {
    let line = text.trim_start_matches('\u{feff}').lines().next()?.trim();
    if line.is_empty() || line.chars().count() > PATH_MAX || line.chars().any(char::is_control) {
        return None;
    }
    Some(line.to_string())
}
