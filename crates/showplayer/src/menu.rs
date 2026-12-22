//! The menus Flashback's page draws, as `main.js` built them. Each id maps to
//! one action; the page asks for the menu, then sends back an id.

use crate::store::AUTOSAVE_MINUTES;
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// A command for the page: name and argument.
    Page(&'static str, Option<String>),
    /// Open the sync test show; `true` asks for the clip again.
    SyncTest(bool),
    AutosaveEnabled(bool),
    AutosaveMinutes(u64),
    ExportSettings,
    ImportSettings,
    LogsFolder,
    LogFile,
    Report,
    Readme,
    Fullscreen,
    Quit,
}

#[derive(Default)]
struct Builder {
    actions: Vec<Action>,
}

impl Builder {
    fn item(&mut self, label: &str, accel: &str, action: Action) -> Value {
        self.actions.push(action);
        // `key`: the page runs this shortcut; without it, `accel` is only shown.
        let (accel, key) = accel
            .strip_prefix('~')
            .map_or((accel, !accel.is_empty()), |a| (a, false));
        json!({ "id": self.actions.len(), "type": "normal", "label": label, "accel": accel, "key": key, "enabled": true, "checked": false, "submenu": null })
    }
    fn page(&mut self, label: &str, accel: &str, cmd: &'static str) -> Value {
        self.item(label, accel, Action::Page(cmd, None))
    }
}

fn sep() -> Value {
    json!({ "id": 0, "type": "separator", "label": "", "accel": "", "enabled": true, "checked": false, "submenu": null })
}
fn sub(label: &str, items: Vec<Value>) -> Value {
    json!({ "id": 0, "type": "submenu", "label": label, "accel": "", "enabled": true, "checked": false, "submenu": items })
}

pub fn build(prefs: &Value) -> (Value, Vec<Action>) {
    let mut b = Builder::default();
    let mut recent: Vec<Value> = prefs["recent"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|f| b.item(f, "", Action::Page("open-path", Some(f.into()))))
        .collect();
    if recent.is_empty() {
        let mut none = sep();
        none["type"] = json!("normal");
        none["label"] = json!("(none)");
        none["enabled"] = json!(false);
        recent.push(none);
    }
    let on = prefs["autosave"]["enabled"] != false;
    let every = prefs["autosave"]["minutes"].as_u64().unwrap_or(5);
    let mut enabled = b.item("Autosave enabled", "", Action::AutosaveEnabled(!on));
    enabled["type"] = json!("checkbox");
    enabled["checked"] = json!(on);
    let mut autosave = vec![enabled, sep()];
    for m in AUTOSAVE_MINUTES {
        let mut i = b.item(
            &format!("Every {m} minute{}", if m > 1 { "s" } else { "" }),
            "",
            Action::AutosaveMinutes(m),
        );
        i["type"] = json!("radio");
        i["checked"] = json!(m == every);
        i["enabled"] = json!(on);
        autosave.push(i);
    }
    let file = vec![
        b.page("New Show", "Ctrl+N", "new"),
        b.page("Open…", "Ctrl+O", "open"),
        sub("Open Recent", recent),
        sep(),
        b.page("Save", "Ctrl+S", "save"),
        b.page("Save As…", "Ctrl+Shift+S", "save-as"),
        sub("Autosave", autosave),
        sep(),
        b.page("Add Media Files…", "Ctrl+I", "import"),
        b.page("Relink Missing Media…", "", "relink"),
        b.page("Collect and Package Show…", "", "package"),
        sep(),
        b.item("Quit StageBay", "", Action::Quit),
    ];
    let edit = vec![
        b.page("Undo", "~Ctrl+Z", "undo"),
        b.page("Redo", "~Ctrl+Y", "redo"),
        sep(),
        b.page("Cut", "~Ctrl+X", "cut"),
        b.page("Copy", "~Ctrl+C", "copy"),
        b.page("Paste", "~Ctrl+V", "paste"),
        b.page("Duplicate Cue", "Ctrl+D", "duplicate"),
        b.page("Group Selected Cues", "Ctrl+G", "group"),
        b.page("Ungroup", "Ctrl+Shift+G", "ungroup"),
        b.page("Renumber Cues", "", "renumber"),
        b.page("Save Selected Cues as Template…", "", "tpl-save"),
        b.page("Insert Template…", "", "tpl-insert"),
    ];
    let patterns = [
        ("", "Off"),
        ("bars", "Colour bars"),
        ("grid", "Alignment grid"),
        ("ramp", "Grey ramp"),
        ("ident", "Name & resolution"),
        ("white", "White"),
        ("black", "Black"),
        ("red", "Red"),
        ("green", "Green"),
        ("blue", "Blue"),
    ]
    .map(|(k, l)| b.item(l, "", Action::Page("pattern", Some(k.into()))))
    .to_vec();
    let show = vec![
        b.page("Settings (Outputs, Audio, OSC)…", "Ctrl+,", "settings"),
        b.page(
            "Media Tools (formats & sample rate)…",
            "Ctrl+M",
            "media-tools",
        ),
        b.page("Reset Cues (clear played state)", "Ctrl+R", "reset-cues"),
        b.item("Export Settings…", "", Action::ExportSettings),
        b.item("Import Settings…", "", Action::ImportSettings),
        sep(),
        b.page("Save Version…", "", "ver-save"),
        b.page("Versions (restore an earlier save)…", "", "ver-list"),
        b.item("Open Sync Test Clip", "", Action::SyncTest(false)),
        b.item("Choose Sync Test Clip…", "", Action::SyncTest(true)),
        b.page("Pre-show Check…", "Ctrl+Shift+P", "preshow"),
        b.page("Lighting Patch…", "", "light-patch"),
        b.page("Lighting Dashboard…", "Ctrl+Shift+L", "light-dash"),
        sep(),
        b.page("Open All Outputs", "", "open-outputs"),
        b.page("Identify Outputs", "", "identify"),
        b.page("Video Black (B)", "", "black"),
        sub("Test Pattern (all outputs)", patterns),
        b.page("Close All Outputs", "", "close-outputs"),
    ];
    let view = vec![
        b.page("Edit Page", "Ctrl+1", "page-edit"),
        b.page("Show Page", "Ctrl+2", "page-show"),
        sep(),
        b.page("Actual Size", "Ctrl+0", "zoom-reset"),
        b.page("Zoom In", "Ctrl+=", "zoom-in"),
        b.page("Zoom Out", "Ctrl+-", "zoom-out"),
        sep(),
        b.item("Toggle Full Screen", "", Action::Fullscreen),
    ];
    let logs = vec![
        b.item("Open Logs Folder", "", Action::LogsFolder),
        b.item("Open Current Log", "", Action::LogFile),
        sep(),
        b.item("Create Feedback Report…", "", Action::Report),
    ];
    let help = vec![
        b.page("Keyboard & OSC Reference", "", "help"),
        b.item("Open README", "", Action::Readme),
        sep(),
        sub("Logs", logs),
    ];
    (
        json!([
            sub("File", file),
            sub("Edit", edit),
            sub("Show", show),
            sub("View", view),
            sub("Help", help)
        ]),
        b.actions,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_point_at_their_action_and_every_page_command_is_known_to_flashback() {
        let (m, actions) = build(
            &json!({ "recent": ["C:\\a.showplayer"], "autosave": { "enabled": true, "minutes": 10 } }),
        );
        let recent = &m[0]["submenu"][2]["submenu"][0];
        let id = recent["id"].as_u64().unwrap() as usize;
        assert_eq!(
            actions[id - 1],
            Action::Page("open-path", Some("C:\\a.showplayer".into()))
        );
        let app = include_str!("../web/app.js");
        for a in &actions {
            if let Action::Page(c, _) = a {
                assert!(
                    c.starts_with("zoom-") || app.contains(&format!("case '{c}':")),
                    "{c}"
                );
            }
        }
    }
}
