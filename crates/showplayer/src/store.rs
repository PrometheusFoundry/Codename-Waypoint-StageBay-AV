//! Files the media engine keeps in its data folder: settings, crash-recovery copy,
//! versions, templates, waveform cache and log. Ported from its `main.js`,
//! `lib/versions.js`, `lib/settingsio.js`, `lib/midicfg.js` and `lib/applog.js`.

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// `2026-12-22T13:20:00.123Z`
pub fn iso(ms: u64) -> String {
    let (days, rest) = ((ms / 86_400_000) as i64, ms % 86_400_000);
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    let s = rest / 1000;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}.{:03}Z",
        s / 3600,
        s / 60 % 60,
        s % 60,
        rest % 1000
    )
}

pub fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Written beside the file then renamed: a crash never leaves half a file.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        fs::create_dir_all(d)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut f = fs::File::create(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    drop(f);
    fs::rename(&tmp, path).inspect_err(|_| {
        let _ = fs::remove_file(&tmp);
    })
}

pub fn read_json(path: &Path) -> Option<Value> {
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

// ---------- settings ----------

fn defaults() -> Value {
    json!({
        "recent": [],
        // Reachable from this computer only until the operator opens it in Settings > OSC.
        "osc": { "enabled": true, "port": 53100, "bindAddress": "127.0.0.1", "feedbackHost": "127.0.0.1", "feedbackPort": 53101 },
        "vstFolders": [], "vstPlugins": null, "vstFavorites": [],
        "autosave": { "enabled": true, "minutes": 5 },
        "watchdog": { "warnSecs": 3, "restartSecs": 0 },
        "midi": midi_config(&Value::Null),
        "net": { "allowPublic": false },
        "scripts": { "enabled": false },
    })
}

/// What a first start takes over from a previous media-engine installation on this
/// computer. Its own file is only read.
const TAKEN_OVER: [&str; 6] = [
    "recent",
    "osc",
    "autosave",
    "midi",
    "vstFolders",
    "vstFavorites",
];

pub fn load_prefs(dir: &Path, standalone: Option<&Path>, log: &Log) -> Value {
    let path = dir.join("prefs.json");
    let mut prefs = defaults();
    let (source, keys): (PathBuf, Option<&[&str]>) = if path.exists() {
        (path.clone(), None)
    } else if let Some(p) = standalone.filter(|p| p.exists()) {
        log.write(
            "INFO",
            &format!(
                "First start: recent shows and settings copied from {}",
                p.display()
            ),
        );
        (p.to_path_buf(), Some(&TAKEN_OVER))
    } else {
        return prefs;
    };
    match read_json(&source) {
        Some(Value::Object(m)) => {
            for (k, v) in m {
                if keys.is_none_or(|l| l.contains(&k.as_str())) && !v.is_null() {
                    prefs[k] = v;
                }
            }
        }
        _ if keys.is_none() => {
            let kept = dir.join(format!("prefs.corrupt-{}.json", now_ms()));
            let _ = fs::copy(&path, &kept);
            log.write(
                "ERROR",
                &format!(
                    "prefs.json is unreadable; using defaults. Copy kept at {}",
                    kept.display()
                ),
            );
        }
        _ => {}
    }
    prefs
}

const MIDI_COMMANDS: [&str; 10] = [
    "go",
    "stop",
    "panic",
    "hardstop",
    "pause",
    "resume",
    "togglepause",
    "next",
    "prev",
    "reset",
];
const MIDI_KINDS: [&str; 4] = ["noteon", "noteoff", "pc", "cc"];

fn as_text(v: &Value) -> String {
    v.as_str().map_or_else(
        || {
            if v.is_null() {
                String::new()
            } else {
                v.to_string()
            }
        },
        |s| s.trim().to_string(),
    )
}

/// Anything unknown is dropped, so a bad settings file cannot put odd values
/// into the MIDI mappings.
pub fn midi_config(c: &Value) -> Value {
    let channel = |v: &Value| match as_text(v).parse::<u8>() {
        Ok(n) if (1..=16).contains(&n) => json!(n),
        _ => json!("any"),
    };
    let byte = |v: &Value| {
        let s = as_text(v);
        let digits = s.strip_prefix(['<', '>']).unwrap_or(&s);
        let ok =
            !digits.is_empty() && digits.len() <= 3 && digits.parse::<u8>().is_ok_and(|n| n <= 127);
        if ok { json!(s) } else { json!("any") }
    };
    let device = as_text(&c["msc"]["device"])
        .parse::<u8>()
        .ok()
        .filter(|n| *n <= 127)
        .map_or(json!("all"), |n| json!(n));
    let mappings: Vec<Value> = c["mappings"].as_array().into_iter().flatten().take(64).filter_map(|m| {
        let (command, kind) = (m["command"].as_str()?, m["kind"].as_str()?);
        if !MIDI_COMMANDS.contains(&command) || !MIDI_KINDS.contains(&kind) {
            return None;
        }
        let mut e = json!({ "command": command, "kind": kind, "b1": byte(&m["b1"]), "b2": if kind == "pc" { json!("any") } else { byte(&m["b2"]) } });
        if !as_text(&m["channel"]).is_empty() {
            e["channel"] = channel(&m["channel"]);
        }
        Some(e)
    }).collect();
    json!({ "enabled": c["enabled"] == true, "listenChannel": channel(&c["listenChannel"]), "mappings": mappings, "msc": { "enabled": c["msc"]["enabled"] == true, "device": device } })
}

/// New settings exports use the StageBay Media Server identifier; imports also accept the previous identifier for compatibility.
const SETTINGS_APP: &str = "StageBay Media Server settings";
const LEGACY_SETTINGS_APP: &str = "Flashback Player settings";

/// Never carries what widens who can reach the app: bind address, write
/// access, other hosts and scripts stay on this computer.
pub fn export_settings(p: &Value) -> Value {
    let o = &p["osc"];
    let mut osc = json!({ "enabled": o["enabled"] == true, "port": o["port"], "feedbackHost": o["feedbackHost"].as_str().unwrap_or(""), "feedbackPort": o["feedbackPort"] });
    if let Some(a) = o["allow"].as_array() {
        osc["allow"] = a
            .iter()
            .filter(|s| s.is_string())
            .take(200)
            .cloned()
            .collect();
    }
    json!({ "app": SETTINGS_APP, "version": 1, "settings": { "osc": osc, "midi": p["midi"], "autosave": p["autosave"], "watchdog": p["watchdog"] } })
}

type Check<'a> = &'a dyn Fn(&Value) -> bool;

#[derive(Default, Debug)]
pub struct Import {
    pub change: Map<String, Value>,
    pub applied: Vec<&'static str>,
    pub skipped: Vec<String>,
}

pub fn import_settings(file: &Value, current: &Value) -> Import {
    let mut r = Import::default();
    let s = &file["settings"];
    if (file["app"] != SETTINGS_APP && file["app"] != LEGACY_SETTINGS_APP)
        || file["version"] != 1
        || !s.is_object()
    {
        r.skipped.push("not a StageBay Media settings file".into());
        return r;
    }
    for k in ["bindAddress", "allowWrite", "net", "scripts"] {
        if s["osc"].get(k).is_some() || s.get(k).is_some() {
            r.skipped.push(format!(
                "{k} is never imported (it changes who can reach the app)"
            ));
        }
    }
    let mut section = |name: &'static str, key: &str, checks: &[(&str, Check)]| {
        let Some(new) = s[key].as_object() else {
            return;
        };
        let mut next = current[key].as_object().cloned().unwrap_or_default();
        for (field, ok) in checks {
            match new.get(*field) {
                Some(v) if ok(v) => {
                    next.insert((*field).into(), v.clone());
                }
                Some(_) => r.skipped.push(format!("{name}: {field} is not valid")),
                None => {}
            }
        }
        r.change.insert(key.into(), Value::Object(next));
        r.applied.push(name);
    };
    let port = |v: &Value| v.as_u64().is_some_and(|n| (1024..=65535).contains(&n));
    let short = |v: &Value| v.as_str().is_some_and(|s| s.len() <= 255);
    let list = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.len() <= 200 && a.iter().all(|s| s.as_str().is_some_and(|s| s.len() <= 200))
        })
    };
    let flag = |v: &Value| v.is_boolean();
    let minutes = |v: &Value| v.as_u64().is_some_and(|n| AUTOSAVE_MINUTES.contains(&n));
    let warn = |v: &Value| v.as_u64().is_some_and(|n| (1..=120).contains(&n));
    let restart = |v: &Value| v.as_u64().is_some_and(|n| n <= 600);
    section(
        "OSC",
        "osc",
        &[
            ("enabled", &flag),
            ("port", &port),
            ("feedbackHost", &short),
            ("feedbackPort", &port),
            ("allow", &list),
        ],
    );
    section(
        "Autosave",
        "autosave",
        &[("enabled", &flag), ("minutes", &minutes)],
    );
    section(
        "Watchdog",
        "watchdog",
        &[("warnSecs", &warn), ("restartSecs", &restart)],
    );
    if s["midi"].is_object() {
        r.change.insert("midi".into(), midi_config(&s["midi"]));
        r.applied.push("MIDI");
    }
    r
}

pub const AUTOSAVE_MINUTES: [u64; 6] = [1, 2, 5, 10, 15, 30];

// ---------- versions and templates ----------

const KEEP_VERSIONS: usize = 30;
const MAX_VERSION: usize = 64 * 1024 * 1024;
const MAX_TEMPLATES: usize = 100;
const MAX_TEMPLATE: usize = 4 * 1024 * 1024;

fn clean_label(s: &str) -> String {
    let mut out: String = s
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || " _.-".contains(*c))
        .collect();
    while out.contains("..") {
        out = out.replace("..", ".");
    }
    let out: String = out.trim().chars().take(40).collect();
    if out.is_empty() { "Save".into() } else { out }
}

/// `<milliseconds>-<label>.json`: the names come from the page, so they are
/// checked before any of them becomes a path.
fn version_parts(id: &str) -> Option<(u64, &str)> {
    let (at, label) = id.strip_suffix(".json")?.split_once('-')?;
    let ok = (10..=16).contains(&at.len())
        && at.bytes().all(|b| b.is_ascii_digit())
        && !label.is_empty()
        && clean_label(label) == label;
    ok.then(|| at.parse().ok()).flatten().map(|n| (n, label))
}

fn versions_dir(root: &Path, file: Option<&str>, name: &str) -> PathBuf {
    let key = file
        .filter(|f| !f.is_empty())
        .map_or_else(|| format!("name:{name}"), String::from);
    root.join("versions").join(&hash(&key)[..16])
}

pub fn version_list(root: &Path, file: Option<&str>, name: &str) -> Value {
    let dir = versions_dir(root, file, name);
    let mut ids: Vec<String> = fs::read_dir(&dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| version_parts(n).is_some())
        .collect();
    ids.sort_by(|a, b| b.cmp(a));
    ids.iter()
        .filter_map(|id| {
            let (at, label) = version_parts(id)?;
            let bytes = fs::metadata(dir.join(id)).ok()?.len();
            Some(json!({ "id": id, "at": at, "label": label, "bytes": bytes }))
        })
        .collect()
}

pub fn version_save(
    root: &Path,
    file: Option<&str>,
    name: &str,
    label: &str,
    data: &Value,
    now: u64,
) -> Result<String, String> {
    let text = data.to_string();
    if text.len() > MAX_VERSION {
        return Err("show too large to keep a version".into());
    }
    let dir = versions_dir(root, file, name);
    let id = format!("{now}-{}.json", clean_label(label));
    write_atomic(&dir.join(&id), text.as_bytes()).map_err(|e| e.to_string())?;
    for old in version_list(root, file, name)
        .as_array()
        .into_iter()
        .flatten()
        .skip(KEEP_VERSIONS)
    {
        if let Some(id) = old["id"].as_str() {
            let _ = fs::remove_file(dir.join(id));
        }
    }
    Ok(id)
}

pub fn version_read(
    root: &Path,
    file: Option<&str>,
    name: &str,
    id: &str,
) -> Result<Value, String> {
    version_parts(id).ok_or("bad version id")?;
    let b = fs::read(versions_dir(root, file, name).join(id)).map_err(|e| e.to_string())?;
    serde_json::from_slice(&b).map_err(|e| e.to_string())
}

pub fn templates(root: &Path) -> Vec<Value> {
    match read_json(&root.join("templates.json")) {
        Some(Value::Array(a)) => a
            .into_iter()
            .filter(|t| t["id"].is_string() && t["name"].is_string() && t["cues"].is_array())
            .collect(),
        _ => vec![],
    }
}

pub fn template_names(list: &[Value]) -> Value {
    list.iter()
        .map(|t| json!({ "id": t["id"], "name": t["name"] }))
        .collect()
}

fn save_templates(root: &Path, list: &[Value]) -> Result<Value, String> {
    write_atomic(
        &root.join("templates.json"),
        json!(list).to_string().as_bytes(),
    )
    .map_err(|e| e.to_string())?;
    Ok(template_names(list))
}

pub fn template_save(root: &Path, name: &str, cues: &Value, now: u64) -> Result<Value, String> {
    if cues.as_array().is_none_or(Vec::is_empty) {
        return Err("no cues to save".into());
    }
    if cues.to_string().len() > MAX_TEMPLATE {
        return Err("template too large".into());
    }
    let name = clean_label(name);
    let mut all = templates(root);
    all.retain(|t| t["name"] != name.as_str());
    all.insert(
        0,
        json!({ "id": now.to_string(), "name": name, "cues": cues }),
    );
    all.truncate(MAX_TEMPLATES);
    save_templates(root, &all)
}

pub fn template_delete(root: &Path, id: &str) -> Result<Value, String> {
    let mut all = templates(root);
    all.retain(|t| t["id"] != id);
    save_templates(root, &all)
}

// ---------- log ----------

const MAX_LOG: u64 = 2 * 1024 * 1024;

#[derive(Default)]
struct LogState {
    last: String,
    repeats: u32,
    minute: u64,
    in_minute: u32,
}

/// One text file, rotated at 2 MB; repeated lines are counted, not repeated.
pub struct Log {
    pub dir: PathBuf,
    state: Mutex<LogState>,
}

impl Log {
    pub fn open(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        let log = Self {
            dir,
            state: Mutex::default(),
        };
        if fs::metadata(log.file()).is_ok_and(|m| m.len() > MAX_LOG) {
            let _ = fs::rename(log.file(), log.dir.join("stagebay-media.old.log"));
        }
        log
    }

    pub fn file(&self) -> PathBuf {
        self.dir.join("stagebay-media.log")
    }

    pub fn write(&self, level: &str, text: &str) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let line: String = format!("[{level}] {}", text.replace(['\r', '\n'], " "))
            .chars()
            .take(4000)
            .collect();
        if line == s.last {
            s.repeats += 1;
            return;
        }
        let now = now_ms();
        if now / 60_000 != s.minute {
            s.minute = now / 60_000;
            s.in_minute = 0;
        }
        s.in_minute += 1;
        if s.in_minute > 300 {
            return;
        }
        let mut out = String::new();
        if s.repeats > 0 {
            out = format!(
                "{} (previous line repeated {} more times)\n",
                iso(now),
                s.repeats
            );
        }
        out.push_str(&format!("{} {line}\n", iso(now)));
        s.repeats = 0;
        s.last = line;
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.file())
        {
            let _ = f.write_all(out.as_bytes());
        }
    }

    pub fn tail(&self, lines: usize) -> String {
        let t = fs::read_to_string(self.file()).unwrap_or_else(|_| "(no log yet)".into());
        let all: Vec<&str> = t.lines().collect();
        all[all.len().saturating_sub(lines)..].join("\r\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp;

    #[test]
    fn dates() {
        assert_eq!(iso(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso(1_709_210_096_789), "2024-02-29T12:34:56.789Z");
    }

    #[test]
    fn versions_keep_the_newest_thirty_and_check_names() {
        let d = temp("versions");
        for i in 0..35 {
            version_save(
                &d,
                Some("a.showplayer"),
                "",
                "../Save é",
                &json!({ "n": i }),
                1_700_000_000_000 + i,
            )
            .unwrap();
        }
        let l = version_list(&d, Some("a.showplayer"), "");
        assert_eq!(l.as_array().unwrap().len(), 30);
        let id = l[0]["id"].as_str().unwrap();
        assert_eq!(l[0]["label"], ".Save");
        assert_eq!(
            version_read(&d, Some("a.showplayer"), "", id).unwrap()["n"],
            34
        );
        for bad in [
            "../../x.json",
            "1700000000000-../x.json",
            "1700000000000-a",
            "x-a.json",
        ] {
            assert!(
                version_read(&d, Some("a.showplayer"), "", bad).is_err(),
                "{bad}"
            );
        }
        assert_eq!(version_list(&d, None, "Other"), json!([]));
    }

    #[test]
    fn templates_replace_by_name() {
        let d = temp("templates");
        assert!(template_save(&d, "A", &json!([]), 1).is_err());
        template_save(&d, "A", &json!([{ "type": "wait" }]), 1).unwrap();
        let l = template_save(&d, "A", &json!([{ "type": "memo" }]), 2).unwrap();
        assert_eq!(l, json!([{ "id": "2", "name": "A" }]));
        assert_eq!(templates(&d)[0]["cues"][0]["type"], "memo");
        assert_eq!(template_delete(&d, "2").unwrap(), json!([]));
    }

    #[test]
    fn first_start_takes_over_settings_but_never_opens_the_network() {
        let d = temp("prefs");
        let log = Log::open(d.join("logs"));
        let old = d.join("old.json");
        fs::write(&old, json!({ "recent": ["x"], "net": { "allowPublic": true }, "scripts": { "enabled": true } }).to_string()).unwrap();
        let p = load_prefs(&d, Some(&old), &log);
        assert_eq!(p["recent"], json!(["x"]));
        assert_eq!(
            (&p["net"]["allowPublic"], &p["scripts"]["enabled"]),
            (&json!(false), &json!(false))
        );
        assert_eq!(p["osc"]["bindAddress"], "127.0.0.1");
        fs::write(d.join("prefs.json"), "{ half").unwrap();
        assert_eq!(load_prefs(&d, Some(&old), &log)["recent"], json!([]));
        assert!(fs::read_dir(&d).unwrap().flatten().any(|e| {
            e.file_name()
                .to_string_lossy()
                .starts_with("prefs.corrupt-")
        }));
    }

    #[test]
    fn settings_files_cannot_widen_access() {
        let mut p = defaults();
        p["osc"]["allowWrite"] = json!(true);
        let mut f = export_settings(&p);
        assert!(
            f["settings"]["osc"].get("bindAddress").is_none()
                && f["settings"]["osc"].get("allowWrite").is_none()
        );
        f["settings"]["osc"]["bindAddress"] = json!("0.0.0.0");
        f["settings"]["osc"]["port"] = json!(80);
        f["settings"]["autosave"]["minutes"] = json!(10);
        let r = import_settings(&f, &defaults());
        assert_eq!(r.applied, ["OSC", "Autosave", "Watchdog", "MIDI"]);
        assert_eq!(
            (&r.change["osc"]["bindAddress"], &r.change["osc"]["port"]),
            (&json!("127.0.0.1"), &json!(53100))
        );
        assert_eq!(r.change["autosave"]["minutes"], 10);
        assert_eq!(r.skipped.len(), 2);
        assert!(import_settings(&json!({}), &defaults()).applied.is_empty());
    }

    #[test]
    fn midi_settings_are_cleaned() {
        let m = midi_config(
            &json!({ "enabled": true, "listenChannel": 17, "msc": { "enabled": true, "device": "5" }, "mappings": [
            { "command": "go", "kind": "noteon", "b1": 60, "b2": ">0", "channel": "2" }, { "command": "rm", "kind": "cc" }, { "command": "stop", "kind": "pc", "b1": "200", "b2": 4 } ] }),
        );
        assert_eq!(
            m,
            json!({ "enabled": true, "listenChannel": "any", "msc": { "enabled": true, "device": 5 }, "mappings": [
            { "command": "go", "kind": "noteon", "b1": "60", "b2": ">0", "channel": 2 }, { "command": "stop", "kind": "pc", "b1": "any", "b2": "any" } ] })
        );
    }

    #[test]
    fn log_counts_repeats() {
        let l = Log::open(temp("log"));
        l.write("INFO", "one");
        l.write("INFO", "one");
        l.write("WARN", "two\nlines");
        let t = l.tail(10);
        assert!(
            t.contains("repeated 1 more") && t.contains("[WARN] two lines"),
            "{t}"
        );
    }
}
