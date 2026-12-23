//! The last project opened on this computer, reopened at start. The saved
//! text is one absolute path a line: the last project, then the earlier ones
//! (the "recent projects" of the project page). A bad or empty file means "nothing
//! to reopen": the app then starts on the built-in sample as before. Whether
//! the path still opens is the core's call (`ws_open`); a failure is shown in
//! the toolbar and never deletes the saved path.

/// Longest path kept (characters).
pub const PATH_MAX: usize = 1024;

/// Recent projects kept.
pub const RECENT_MAX: usize = 8;

/// The usable paths of the saved text, last opened first, each once.
pub fn recents(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.trim_start_matches('\u{feff}').lines() {
        if let Some(p) = from_text(line)
            && !out.contains(&p)
        {
            out.push(p);
        }
    }
    out.truncate(RECENT_MAX);
    out
}

/// The list after opening `path`: it comes first, the oldest drops out.
pub fn with_opened(list: &[String], path: &str) -> Vec<String> {
    let path = path.trim();
    let mut out = vec![path.to_string()];
    out.extend(list.iter().filter(|p| *p != path).cloned());
    out.truncate(RECENT_MAX);
    out
}

pub fn list_to_text(list: &[String]) -> String {
    list.iter().map(|p| to_text(p)).collect()
}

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
