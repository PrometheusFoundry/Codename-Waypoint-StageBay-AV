//! Layout preferences kept on this computer: sidebar width, details width and
//! text size. Plain `key=value` lines (like the language file); unknown keys
//! are ignored and bad values fall back to the defaults, so an old or edited
//! file never breaks the start. Display only.

use crate::pane_resize::{
    CONTEXT_DEFAULT, CONTEXT_MAX, CONTEXT_MIN, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN,
};
use crate::typography::TextSize;
use crate::workspace_state::Space;

/// Longest layout name, in characters.
pub const NAME_MAX: usize = 24;
/// Most named layouts kept per workspace.
pub const PER_SPACE_MAX: usize = 8;

/// A named arrangement of the docked panes for one workspace. Display
/// geometry only: it never touches a calculation.
#[derive(Clone, Debug, PartialEq)]
pub struct NamedLayout {
    pub space: Space,
    pub name: String,
    pub sidebar: f64,
    pub context: f64,
    pub dock: f64,
    pub collapsed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameError {
    Empty,
    TooLong,
    /// Contains `|` or a control character (the saved file's separators).
    BadChar,
    /// The workspace already holds `PER_SPACE_MAX` other layouts.
    Full,
}

impl NamedLayout {
    fn to_line(&self) -> String {
        format!(
            "layout={}|{}|{:.0}|{:.0}|{:.0}|{}\n",
            self.space.code(),
            self.name,
            self.sidebar,
            self.context,
            self.dock,
            u8::from(self.collapsed)
        )
    }

    fn from_value(v: &str) -> Option<NamedLayout> {
        let mut it = v.split('|');
        let space = Space::from_code(it.next()?)?;
        let name = clean_name(it.next()?).ok()?;
        let num = |s: Option<&str>| s?.trim().parse::<f64>().ok().filter(|n| n.is_finite());
        let sidebar = num(it.next())?.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
        let context = num(it.next())?.clamp(CONTEXT_MIN, CONTEXT_MAX);
        let dock = num(it.next())?.clamp(DOCK_MIN, DOCK_MAX);
        let collapsed = it.next()? == "1";
        if it.next().is_some() {
            return None;
        }
        Some(NamedLayout {
            space,
            name,
            sidebar,
            context,
            dock,
            collapsed,
        })
    }
}

/// Dock height bounds kept when a layout is read back (the dock clamps again
/// to the window when shown).
pub const DOCK_MIN: f64 = 80.0;
pub const DOCK_MAX: f64 = 900.0;

/// Trims a layout name and checks it.
pub fn clean_name(raw: &str) -> Result<String, NameError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(NameError::Empty);
    }
    if name.chars().any(|c| c == '|' || c.is_control()) {
        return Err(NameError::BadChar);
    }
    if name.chars().count() > NAME_MAX {
        return Err(NameError::TooLong);
    }
    Ok(name.to_string())
}

/// Adds a layout, replacing the one of the same name (case-insensitive) in the
/// same workspace. A new name is refused once the workspace is full.
pub fn upsert(list: &mut Vec<NamedLayout>, new: NamedLayout) -> Result<(), NameError> {
    let name = clean_name(&new.name)?;
    let new = NamedLayout { name, ..new };
    let same =
        |l: &NamedLayout| l.space == new.space && l.name.to_lowercase() == new.name.to_lowercase();
    if let Some(slot) = list.iter_mut().find(|l| same(l)) {
        *slot = new;
        return Ok(());
    }
    if list.iter().filter(|l| l.space == new.space).count() >= PER_SPACE_MAX {
        return Err(NameError::Full);
    }
    list.push(new);
    Ok(())
}

/// Removes one layout by workspace and name; true when something was removed.
pub fn remove(list: &mut Vec<NamedLayout>, space: Space, name: &str) -> bool {
    let before = list.len();
    list.retain(|l| !(l.space == space && l.name == name));
    list.len() != before
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayoutPrefs {
    pub sidebar: f64,
    pub context: f64,
    pub text: TextSize,
    pub named: Vec<NamedLayout>,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        LayoutPrefs {
            sidebar: SIDEBAR_DEFAULT,
            context: CONTEXT_DEFAULT,
            text: TextSize::Standard,
            named: Vec::new(),
        }
    }
}

impl LayoutPrefs {
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "sidebar={:.0}\ncontext={:.0}\ntext={}\n",
            self.sidebar,
            self.context,
            self.text.code()
        );
        for l in &self.named {
            out.push_str(&l.to_line());
        }
        out
    }

    pub fn from_text(text: &str) -> LayoutPrefs {
        let mut p = LayoutPrefs::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "sidebar" => {
                    if let Ok(n) = v.parse::<f64>()
                        && n.is_finite()
                    {
                        p.sidebar = n.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
                    }
                }
                "context" => {
                    if let Ok(n) = v.parse::<f64>()
                        && n.is_finite()
                    {
                        p.context = n.clamp(CONTEXT_MIN, CONTEXT_MAX);
                    }
                }
                "layout" => {
                    // Bad lines are skipped; the per-workspace cap still holds.
                    if let Some(l) = NamedLayout::from_value(v) {
                        let _ = upsert(&mut p.named, l);
                    }
                }
                "text" => {
                    if let Some(t) = TextSize::from_code(v) {
                        p.text = t;
                    }
                }
                _ => {}
            }
        }
        p
    }
}

/// Applies the saved layout at start and saves it half a second after the last
/// change (desktop app only). A save error is shown in the console, never
/// blocking: the layout stays as set for this session.
pub fn install(ws: crate::workspace_state::Workspace) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        use leptos::prelude::*;
        let loaded = RwSignal::new(false);
        leptos::task::spawn_local(async move {
            if let Ok(Some(text)) = crate::api::load_layout().await {
                let p = LayoutPrefs::from_text(&text);
                ws.sidebar_width.set(p.sidebar);
                ws.context_width.set(p.context);
                ws.layouts.set(p.named);
                crate::typography::set(p.text);
            }
            loaded.set(true);
        });
        let pending: StoredValue<Option<TimeoutHandle>> = StoredValue::new(None);
        Effect::new(move |_| {
            let p = LayoutPrefs {
                sidebar: ws.sidebar_width.get(),
                context: ws.context_width.get(),
                text: crate::typography::signal().get(),
                named: ws.layouts.get(),
            };
            if !loaded.get() {
                return;
            }
            if let Some(h) = pending.get_value() {
                h.clear();
            }
            let h = set_timeout_with_handle(
                move || {
                    leptos::task::spawn_local(async move {
                        if let Err(e) = crate::api::save_layout(&p.to_text()).await {
                            leptos::logging::warn!("layout not saved: {e}");
                        }
                    });
                },
                std::time::Duration::from_millis(500),
            );
            pending.set_value(h.ok());
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = ws;
}

/// What a layout holds right now, for saving under `name`.
pub fn capture(ws: &crate::workspace_state::Workspace, space: Space, name: &str) -> NamedLayout {
    use leptos::prelude::GetUntracked;
    NamedLayout {
        space,
        name: name.to_string(),
        sidebar: ws.sidebar_width.get_untracked(),
        context: ws.context_width.get_untracked(),
        dock: ws.dock_height.get_untracked(),
        collapsed: ws.sidebar_collapsed.get_untracked(),
    }
}

/// Puts a saved layout on screen.
pub fn apply(ws: &crate::workspace_state::Workspace, l: &NamedLayout) {
    use leptos::prelude::Set;
    ws.sidebar_width.set(l.sidebar);
    ws.context_width.set(l.context);
    ws.dock_height.set(l.dock);
    ws.sidebar_collapsed.set(l.collapsed);
}
