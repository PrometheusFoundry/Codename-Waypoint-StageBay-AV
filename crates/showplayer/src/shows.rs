//! `.showplayer` files: open, save, collect and package, relink. Ported from
//! the original show-file implementation; the file format is unchanged, so a show moves freely
//! between supported StageBay installations.

use crate::store::write_atomic;
use serde_json::{Map, Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Every place of a show that names a media file: cues and output backgrounds.
fn each_file(show: &mut Value, f: &mut dyn FnMut(&mut Map<String, Value>)) {
    fn walk(cues: &mut Value, f: &mut dyn FnMut(&mut Map<String, Value>)) {
        for c in cues
            .as_array_mut()
            .into_iter()
            .flatten()
            .filter_map(Value::as_object_mut)
        {
            if c.get("file")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty())
            {
                f(c);
            }
            if let Some(k) = c.get_mut("children") {
                walk(k, f);
            }
        }
    }
    if let Some(c) = show.get_mut("cues") {
        walk(c, f);
    }
    let outs = show
        .get_mut("settings")
        .and_then(|s| s.get_mut("outputs"))
        .and_then(Value::as_array_mut);
    for bg in outs
        .into_iter()
        .flatten()
        .filter_map(|o| o.get_mut("bg"))
        .filter_map(Value::as_object_mut)
    {
        if bg
            .get("file")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty())
        {
            f(bg);
        }
    }
}

fn file_of(m: &Map<String, Value>) -> &str {
    m.get("file").and_then(Value::as_str).unwrap_or("")
}

/// `rel` (written with `/`) from `dir`, with `..` worked out.
fn resolve(dir: &Path, rel: &str) -> PathBuf {
    let mut out = dir.to_path_buf();
    for c in Path::new(rel).components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            c => out.push(c),
        }
    }
    out
}

/// `path` as seen from `dir`, with `/`; on another drive, the full path.
fn relative(dir: &Path, path: &Path) -> String {
    let (a, b): (Vec<_>, Vec<_>) = (dir.components().collect(), path.components().collect());
    let same = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let parts: Vec<String> = if same == 0 {
        return path.to_string_lossy().replace('\\', "/");
    } else {
        a[same..]
            .iter()
            .map(|_| "..".into())
            .chain(
                b[same..]
                    .iter()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned()),
            )
            .collect()
    };
    parts.join("/")
}

/// Media is found next to the show first (a moved folder keeps working), then
/// where it was.
pub fn open(path: &Path) -> Result<Value, String> {
    let mut data: Value = serde_json::from_slice(&fs::read(path).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    if !data.is_object() {
        return Err("not a show file".into());
    }
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
    each_file(&mut data, &mut |m| {
        if let Some(rel) = m
            .get("fileRel")
            .and_then(Value::as_str)
            .filter(|r| !r.is_empty())
        {
            let p = resolve(&dir, rel);
            if p.is_file() {
                m.insert("file".into(), json!(p.to_string_lossy()));
            }
        }
    });
    Ok(data)
}

pub fn save(path: &Path, mut data: Value) -> Result<(), String> {
    let dir = path.parent().unwrap_or(Path::new("")).to_path_buf();
    each_file(&mut data, &mut |m| {
        let rel = relative(&dir, Path::new(file_of(m)));
        m.insert("fileRel".into(), json!(rel));
    });
    let text = serde_json::to_vec_pretty(&data).map_err(|e| e.to_string())?;
    write_atomic(path, &text).map_err(|e| e.to_string())
}

fn safe_name(s: &str) -> String {
    let t: String = s
        .chars()
        .map(|c| {
            if "<>:\"/\\|?*".contains(c) || (c as u32) < 32 {
                '_'
            } else {
                c
            }
        })
        .collect();
    let t = t.trim();
    if t.is_empty() {
        "Show".into()
    } else {
        t.into()
    }
}

/// The show and a copy of every media file in one new folder under `into`.
pub fn package(
    into: &Path,
    mut data: Value,
    name: &str,
    progress: &mut dyn FnMut(Value),
) -> Result<Value, String> {
    let name = safe_name(name);
    let mut root = into.join(format!("{name} Package"));
    let mut n = 2;
    while root.exists() {
        root = into.join(format!("{name} Package {n}"));
        n += 1;
    }
    let media = root.join("Media");
    fs::create_dir_all(&media).map_err(|e| e.to_string())?;
    let mut files: Vec<String> = Vec::new();
    each_file(&mut data, &mut |m| {
        let f = file_of(m).to_string();
        if !files.contains(&f) {
            files.push(f);
        }
    });
    let sizes: Vec<Option<u64>> = files
        .iter()
        .map(|f| {
            fs::metadata(f)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len())
        })
        .collect();
    let total: u64 = sizes.iter().flatten().sum();
    let (mut map, mut used, mut missing, mut done) =
        (HashMap::new(), HashSet::new(), Vec::new(), 0u64);
    for (i, (src, size)) in files.iter().zip(&sizes).enumerate() {
        let Some(size) = size else {
            missing.push(src.clone());
            continue;
        };
        let p = Path::new(src);
        let part = |o: Option<&std::ffi::OsStr>| {
            o.map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let (stem, ext) = (
            part(p.file_stem()),
            p.extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default(),
        );
        let mut file = format!("{stem}{ext}");
        let mut n = 2;
        while !used.insert(file.to_lowercase()) {
            file = format!("{stem} ({n}){ext}");
            n += 1;
        }
        progress(
            json!({ "file": file, "index": i + 1, "count": files.len(), "done": done, "total": total }),
        );
        let dest = media.join(&file);
        fs::copy(p, &dest).map_err(|e| format!("{file}: {e}"))?;
        done += size;
        map.insert(src.clone(), dest);
    }
    each_file(&mut data, &mut |m| {
        if let Some(d) = map.get(file_of(m)) {
            m.insert("file".into(), json!(d.to_string_lossy()));
        }
    });
    let file = root.join(format!("{name}.{}", crate::host::SHOW));
    save(&file, data)?;
    progress(json!({ "done": total, "total": total, "finished": true }));
    Ok(
        json!({ "file": file.to_string_lossy(), "root": root.to_string_lossy(), "count": map.len(), "bytes": total, "missing": missing }),
    )
}

/// Look for lost files by name anywhere in a folder; `byBase` also accepts
/// another extension (a clip that was converted).
pub fn find(folder: &Path, names: &[String]) -> Value {
    let stem = |n: &str| n.rsplit_once('.').map_or(n, |(s, _)| s).to_string();
    let want: HashMap<String, &String> = names.iter().map(|n| (n.to_lowercase(), n)).collect();
    let want_stem: HashMap<String, &String> =
        names.iter().map(|n| (stem(&n.to_lowercase()), n)).collect();
    let (mut found, mut by_base, mut seen) = (Map::new(), Map::new(), 0u32);
    let mut todo = vec![(folder.to_path_buf(), 0)];
    while let Some((dir, depth)) = todo.pop() {
        for e in fs::read_dir(&dir).into_iter().flatten().flatten() {
            if seen >= 200_000 {
                todo.clear();
                break;
            }
            seen += 1;
            let name = e.file_name().to_string_lossy().to_lowercase();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                if depth < 8
                    && ![
                        "$recycle.bin",
                        "system volume information",
                        "node_modules",
                        ".git",
                    ]
                    .contains(&name.as_str())
                {
                    todo.push((e.path(), depth + 1));
                }
                continue;
            }
            let path = json!(e.path().to_string_lossy());
            if let Some(n) = want.get(&name) {
                found.entry(n.as_str()).or_insert_with(|| path.clone());
            }
            if let Some(n) = want_stem.get(&stem(&name)) {
                by_base.entry(n.as_str()).or_insert(path);
            }
        }
    }
    json!({ "found": found, "byBase": by_base, "scanned": seen })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp;

    fn show(file: &Path) -> Value {
        json!({ "name": "S", "unknown": { "kept": 1 }, "cues": [{ "type": "group", "children": [{ "type": "video", "file": file.to_string_lossy() }] }],
            "settings": { "outputs": [{ "id": "main", "bg": { "mode": "image", "file": file.to_string_lossy() } }] } })
    }

    #[test]
    fn a_moved_show_folder_finds_its_media() {
        let d = temp("shows");
        fs::create_dir_all(d.join("a/clips")).unwrap();
        fs::write(d.join("a/clips/é clip.mp4"), "x").unwrap();
        save(
            &d.join("a/s.showplayer"),
            show(&d.join("a/clips/é clip.mp4")),
        )
        .unwrap();
        fs::rename(d.join("a"), d.join("b")).unwrap();
        let s = open(&d.join("b/s.showplayer")).unwrap();
        let want = json!(
            d.join("b")
                .join("clips")
                .join("é clip.mp4")
                .to_string_lossy()
        );
        assert_eq!(s["cues"][0]["children"][0]["file"], want);
        assert_eq!(s["cues"][0]["children"][0]["fileRel"], "clips/é clip.mp4");
        assert_eq!(s["settings"]["outputs"][0]["bg"]["file"], want);
        assert_eq!(
            s["unknown"]["kept"], 1,
            "what this version does not know is kept"
        );
    }

    #[test]
    fn relative_paths() {
        assert_eq!(
            relative(Path::new("/s/a"), Path::new("/s/b/c.mp4")),
            "../b/c.mp4"
        );
        assert_eq!(
            resolve(Path::new("/s/a"), "../b/./c.mp4"),
            Path::new("/s/b/c.mp4")
        );
    }

    #[test]
    fn package_copies_once_reports_missing_and_keeps_same_names_apart() {
        let d = temp("package");
        fs::create_dir_all(d.join("x")).unwrap();
        fs::write(d.join("clip.mp4"), "one").unwrap();
        fs::write(d.join("x/Clip.mp4"), "two!").unwrap();
        let f = |p: &str| json!({ "file": d.join(p).to_string_lossy() });
        let data =
            json!({ "cues": [f("clip.mp4"), f("x/Clip.mp4"), f("clip.mp4"), f("gone.mp4")] });
        let mut steps = 0;
        let r = package(&d, data.clone(), "My: show", &mut |_| steps += 1).unwrap();
        assert_eq!((&r["count"], &r["bytes"], steps), (&json!(2), &json!(7), 3));
        assert_eq!(r["missing"].as_array().unwrap().len(), 1);
        let s = open(Path::new(r["file"].as_str().unwrap())).unwrap();
        let read = |i: usize| fs::read_to_string(s["cues"][i]["file"].as_str().unwrap()).unwrap();
        assert_eq!(
            (read(0), read(1), read(2)),
            ("one".into(), "two!".into(), "one".into())
        );
        assert!(
            s["cues"][0]["file"]
                .as_str()
                .unwrap()
                .contains("My_ show Package")
        );
        assert!(
            package(&d, data, "My: show", &mut |_| ()).unwrap()["root"]
                .as_str()
                .unwrap()
                .ends_with("Package 2")
        );
    }

    #[test]
    fn relink_by_name_then_by_stem() {
        let d = temp("find");
        fs::create_dir_all(d.join("a/b")).unwrap();
        fs::write(d.join("a/b/INTRO.MOV"), "").unwrap();
        let r = find(
            &d,
            &["intro.mov".into(), "intro.mp4".into(), "no.wav".into()],
        );
        assert_eq!(r["found"].as_object().unwrap().len(), 1);
        assert!(r["found"]["intro.mov"].is_string());
        assert_eq!(r["byBase"].as_object().unwrap().len(), 1);
    }
}
