//! The player in an ordinary browser, for tests: `serve <port> <data folder>`.
//! Windows and dialogs are pretend. `PICK` answers every "choose a file" box
//! (`;` between files), `SAVE` every "save as" box. `PATCH` is a file with the
//! StageBay project's fixtures.

use cablepath_showplayer::platform::{Cover, Display, FileFilter, Part, Picture, Placement};
use cablepath_showplayer::{Host, Platform, Request, Tools};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};

const SLOT: &str = include_str!("../../../apps/desktop-ui/media-server-slot.js");
const STAGEBAY: &str = "<!doctype html><title>StageBay</title><style>html,body{margin:0;height:100%}stagebay-media-slot{height:100%}</style>
<script>window.__TAURI_INTERNALS__ = { convertFileSrc: (_, s) => `http://${s}.localhost:${location.port}/` };</script>
<script>SLOT</script><body><stagebay-media-slot data-loading='Loading'><!--StageBay's framework puts this here--></stagebay-media-slot>";

struct Pretend;
impl Platform for Pretend {
    fn displays(&self) -> Vec<Display> {
        let d = |id: &str, x, primary| Display {
            id: id.into(),
            label: id.into(),
            x,
            y: 0,
            width: 1920,
            height: 1080,
            scale: 1.0,
            primary,
        };
        vec![d("Operator", 0, true), d("Projector", 1920, false)]
    }
    fn expect_window(&self, name: &str) {
        println!("expect {name}");
    }
    fn place_window(&self, name: &str, title: Option<&str>, to: Placement) -> bool {
        println!("place {name} {title:?} {to:?}");
        true
    }
    fn close_window(&self, name: &str) {
        println!("close {name}");
    }
    fn outputs(&self) -> (Vec<(String, Display)>, Option<String>) {
        let projector = self.displays().remove(1);
        (
            vec![("out:main".into(), projector)],
            Some("Operator".into()),
        )
    }
    fn cover(&self, why: Cover, on: &[Display]) {
        println!("cover {why:?} {}", on.len());
    }
    fn reload(&self, part: Part) {
        println!("reload {part:?}");
    }
    fn end_playback(&self) {}
    fn patch(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&std::fs::read(std::env::var_os("PATCH")?).ok()?).ok()
    }
    fn picture(&self, _: &str, _: u32) -> Option<Picture> {
        Some(Picture {
            width: 160,
            height: 90,
            rgba: [200, 30, 10, 255].repeat(160 * 90),
        })
    }
    fn pick_files(&self, _: &str, _: &[FileFilter], _: bool) -> Vec<PathBuf> {
        std::env::var("PICK")
            .unwrap_or_default()
            .split(';')
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .collect()
    }
    fn pick_folder(&self, _: &str) -> Option<PathBuf> {
        std::env::var_os("FOLDER").map(PathBuf::from)
    }
    fn save_file(&self, _: &str, _: &str, _: &FileFilter) -> Option<PathBuf> {
        std::env::var_os("SAVE").map(PathBuf::from)
    }
    fn confirm(&self, message: &str, _: &str, buttons: &[String]) -> usize {
        println!("confirm {message} {buttons:?}");
        0
    }
    fn message(&self, title: &str, detail: &str, _: bool) {
        println!("message {title}: {detail}");
    }
    fn open_path(&self, p: &Path) {
        println!("open {}", p.display());
    }
    fn reveal(&self, p: &Path) {
        println!("reveal {}", p.display());
    }
    fn keep_awake(&self, on: bool) {
        println!("awake {on}");
    }
    fn toggle_fullscreen(&self) {}
    fn request_quit(&self) {}
    fn close_confirmed(&self) {
        println!("closed");
    }
}

fn answer(host: &Host, mut stream: TcpStream) -> std::io::Result<()> {
    let mut lines = BufReader::new(stream.try_clone()?);
    let (mut first, mut range, mut length) = (String::new(), None, 0);
    lines.read_line(&mut first)?;
    loop {
        let mut l = String::new();
        if lines.read_line(&mut l)? == 0 || l == "\r\n" {
            break;
        }
        if let Some((k, v)) = l.split_once(':') {
            match k.to_ascii_lowercase().as_str() {
                "range" => range = Some(v.trim().to_string()),
                "content-length" => length = v.trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    let mut body = vec![0; length];
    lines.read_exact(&mut body)?;
    let mut parts = first.split(' ');
    let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or("/"));
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    // Stands in for the shell, which learns the paths from WebView2.
    if let Some(id) = path.strip_prefix("/__test/dropped/") {
        host.dropped(id, vec![std::env::var("PICK").unwrap_or_default()]);
    }
    if let Some(part) = path.strip_prefix("/__test/lost/") {
        host.lost(
            if part == "ui" {
                Part::Ui
            } else {
                Part::Playback
            },
            "test",
        );
    }
    if let Some(file) = path.strip_prefix("/__test/open/") {
        host.open_show(Path::new(&file.replace("%2F", "/")));
    }
    // StageBay's own page, as far as the player can tell.
    if path == "/__test/stagebay" {
        let page = STAGEBAY.replace("SLOT", SLOT);
        let head = "HTTP/1.1 200 x\r\nConnection: close\r\nContent-Type: text/html\r\n\r\n";
        return stream.write_all(format!("{head}{page}").as_bytes());
    }
    let r = host.handle(&Request {
        method,
        path,
        query,
        range: range.as_deref(),
        body: &body,
    });
    let mut head = format!(
        "HTTP/1.1 {} x\r\nConnection: close\r\nContent-Length: {}\r\n",
        r.status,
        r.body.len()
    );
    for (k, v) in &r.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    stream.write_all(format!("{head}\r\n").as_bytes())?;
    stream.write_all(&r.body)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let port: u16 = args.next().and_then(|p| p.parse().ok()).expect("port");
    let dir = PathBuf::from(args.next().expect("data folder"));
    let from = |k| std::env::var_os(k).map(PathBuf::from).into_iter().collect();
    let tools = Tools {
        vst: from("VST"),
        vst_plugins: from("PLUGINS"),
        ..Tools::default()
    };
    let host = Host::new(dir, None, tools, Default::default(), Box::new(Pretend));
    let l = TcpListener::bind(("127.0.0.1", port)).expect("listen");
    println!("ready http://127.0.0.1:{port}/");
    for s in l.incoming().flatten() {
        let host = host.clone();
        std::thread::spawn(move || answer(&host, s));
    }
}
