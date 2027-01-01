//! The host: one request in, one reply out, on any thread.

use crate::events::{Events, Role};
use crate::media::Media;
use crate::menu::{self, Action};
use crate::net::{self, Light, Limiter};
use crate::osc;
use crate::platform::{FileFilter, Placement, Platform, displays_json};
use crate::store::{self, Log, now_ms};
use crate::vst::Vst;
use crate::{shows, synctest, web};
use cablepath_showctl::wire;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Weak};
use std::time::{Duration, Instant};

mod safety;

pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    /// Without the `?`.
    pub query: &'a str,
    pub range: Option<&'a str>,
    pub body: &'a [u8],
}

pub struct Reply {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Reply {
    fn new(status: u16, mime: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![
                ("Content-Type", mime.into()),
                ("Cache-Control", "no-store".into()),
                ("X-Content-Type-Options", "nosniff".into()),
            ],
            body,
        }
    }
    fn json(status: u16, v: &Value) -> Self {
        Self::new(status, "application/json", v.to_string().into_bytes())
    }
    fn missing() -> Self {
        Self::new(404, "text/plain", b"not found".to_vec())
    }
}

/// How long an event request waits before it answers "nothing yet".
const POLL: Duration = Duration::from_secs(20);
/// One answer never carries more of a media file than this.
const MAX_PART: u64 = 4 * 1024 * 1024;
/// Closing again after this long without an answer closes anyway.
const CLOSE_GRACE: Duration = Duration::from_secs(3);

const MEDIA: &[FileFilter] = &[
    FileFilter {
        name: "Media",
        extensions: &[
            "mp4", "m4v", "mov", "webm", "mkv", "ogv", "avi", "mxf", "wmv", "mts", "m2ts", "ts",
            "mpg", "mpeg", "flv", "3gp", "hevc", "h264", "h265", "264", "265", "qt", "divx",
            "xvid", "asf", "vob", "m1v", "m2v", "mpe", "mpv", "m2p", "m2t", "mod", "tod", "trp",
            "tp", "dv", "dif", "f4v", "3g2", "mjpg", "mjpeg", "ivf", "obu", "gxf", "lxf", "nut",
            "y4m", "rm", "rmvb", "wtv", "dvr-ms", "mk3d", "mp3", "wav", "wave", "bwf", "aac",
            "m4a", "ogg", "oga", "flac", "opus", "aif", "aiff", "aifc", "wma", "caf", "ac3",
            "alac", "m4b", "m4r", "mp1", "mp2", "mpa", "mka", "weba", "rf64", "w64", "eac3", "ec3",
            "dts", "ape", "wv", "tta", "au", "snd", "amr", "dsf", "dff", "png", "jpg", "jpeg",
            "gif", "webp", "bmp", "svg", "avif", "jpe", "jfif", "tif", "tiff", "tga", "psd", "jp2",
            "dpx", "exr", "heic", "heif",
        ],
    },
    FileFilter {
        name: "All files",
        extensions: &["*"],
    },
];
/// A show's file extension. The show data uses the established playback format, so a show
/// goes back and forth by renaming it.
pub(crate) const SHOW: &str = "stagebay-media";
const SHOWS: &[FileFilter] = &[FileFilter {
    name: "StageBay Media show",
    extensions: &[SHOW, "showplayer", "json"],
}];
const SHOW_OUT: FileFilter = FileFilter {
    name: "StageBay Media show",
    extensions: &[SHOW],
};
const SETTINGS_FILE: &[FileFilter] = &[FileFilter {
    name: "StageBay Media settings",
    extensions: &["json"],
}];
const TEXT: FileFilter = FileFilter {
    name: "Text",
    extensions: &["txt"],
};

#[derive(Default)]
struct OscState {
    server: Option<osc::Server>,
    started: bool,
    status: Value,
    rejected: u64,
    reject_logged: HashMap<IpAddr, Instant>,
    replies: Option<UdpSocket>,
}

#[derive(Default)]
struct Closing {
    asked: Option<Instant>,
    answered: bool,
}

/// Paths of recent drops, by the page's own drop number.
type Drops = HashMap<String, (Instant, Vec<String>)>;

pub struct Host {
    me: Weak<Host>,
    dir: PathBuf,
    platform: Box<dyn Platform>,
    log: Arc<Log>,
    events: Events,
    prefs: Mutex<Value>,
    actions: Mutex<Vec<Action>>,
    osc: Mutex<OscState>,
    wire: wire::Shared,
    dmx_limit: Mutex<Limiter>,
    /// The open StageBay project's lighting patch, as last read.
    patch: Mutex<Value>,
    net_limit: Mutex<Limiter>,
    /// A recovery copy found at start belongs to a session that did not close
    /// well: it is set aside, never overwritten.
    recovery_owned: Mutex<bool>,
    media: Media,
    vst: Arc<Vst>,
    vst_plugins: Vec<PathBuf>,
    drops: (Mutex<Drops>, Condvar),
    /// Files the operator picked or dropped this session. They may be served
    /// whatever their extension (the picker offers "All files").
    chosen: Mutex<HashSet<String>>,
    fonts: Mutex<Option<Value>>,
    closing: Mutex<Closing>,
    safety: safety::Safety,
    /// The operator page is up, and a show to open once it is.
    asked: Mutex<(bool, Option<String>)>,
    /// The file of the show on the operator screen, for the screen that comes
    /// after a crash.
    show_file: Mutex<Option<String>>,
    /// Sound devices, as the playback page sees them.
    devices: Mutex<Value>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%')
            .then(|| b.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        match hex {
            Some(v) => {
                out.push(v);
                i += 3;
            }
            None => {
                out.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn query<'a>(q: &'a str, key: &str) -> Option<&'a str> {
    q.split('&')
        .find_map(|p| p.split_once('=').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

/// `bytes=a-b`, `bytes=a-` or `bytes=-n` to first and last byte.
fn byte_range(h: &str, size: u64) -> Option<(u64, u64)> {
    let (a, b) = h.strip_prefix("bytes=")?.split_once('-')?;
    let last = size.checked_sub(1)?;
    let (from, to) = match (a.trim(), b.trim()) {
        ("", n) => (size.saturating_sub(n.parse().ok()?), last),
        (a, "") => (a.parse().ok()?, last),
        (a, b) => (a.parse().ok()?, b.parse::<u64>().ok()?.min(last)),
    };
    (from <= to && from < size).then_some((from, to))
}

/// A file name with a media extension, by the same list as the media picker.
fn is_media_name(file: &str) -> bool {
    let ext = Path::new(file)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("");
    MEDIA[0]
        .extensions
        .iter()
        .any(|m| m.eq_ignore_ascii_case(ext))
}

/// By its name only.
pub fn is_show(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        SHOWS[0]
            .extensions
            .iter()
            .any(|s| s.eq_ignore_ascii_case(e))
    })
}

fn str_of(v: &Value) -> &str {
    v.as_str().unwrap_or("")
}

fn or_error(r: Result<Value, String>) -> Value {
    r.unwrap_or_else(|e| json!({ "error": e }))
}

/// Only the texts of a list.
fn strings(v: &Value) -> Value {
    let l = v.as_array().into_iter().flatten();
    l.filter(|t| t.is_string()).cloned().collect()
}

fn done(r: Result<(), String>) -> Value {
    or_error(r.map(|()| json!({ "ok": true })))
}

/// Where media helper programs may be, best first.
#[derive(Default)]
pub struct Tools {
    /// Folders with ffmpeg and ffprobe; `PATH` comes last.
    pub ffmpeg: Vec<PathBuf>,
    /// Folders with `sp-vsthost`.
    pub vst: Vec<PathBuf>,
    /// Where this computer keeps its VST3 plug-ins, and the media engine test plug-in.
    pub vst_plugins: Vec<PathBuf>,
}

impl Host {
    /// `dir` is the player's own data folder. `standalone` is the settings
    /// legacy settings file from a previous standalone installation, read once on the
    /// first start. `wire` is the lighting output shared with the Cues page.
    pub fn new(
        dir: PathBuf,
        standalone: Option<&Path>,
        tools: Tools,
        wire: wire::Shared,
        platform: Box<dyn Platform>,
    ) -> Arc<Self> {
        let log = Arc::new(Log::open(dir.join("logs")));
        log.write(
            "INFO",
            &format!(
                "==== StageBay Media Server start ==== {} {}",
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
        );
        let prefs = store::load_prefs(&dir, standalone, &log);
        let host = Arc::new_cyclic(|me| Self {
            me: me.clone(),
            dir,
            platform,
            log,
            events: Events::default(),
            prefs: Mutex::new(prefs),
            actions: Mutex::default(),
            osc: Mutex::default(),
            wire,
            dmx_limit: Mutex::new(Limiter::new(1200)),
            patch: Mutex::new(json!([])),
            net_limit: Mutex::new(Limiter::new(200)),
            recovery_owned: Mutex::new(false),
            media: Media::new(tools.ffmpeg),
            vst: Vst::new(tools.vst, {
                let me = me.clone();
                Box::new(move |v| {
                    if let Some(h) = me.upgrade() {
                        h.vst_said(v);
                    }
                })
            }),
            vst_plugins: tools.vst_plugins,
            drops: Default::default(),
            chosen: Mutex::default(),
            fonts: Mutex::default(),
            closing: Mutex::default(),
            safety: Default::default(),
            asked: Mutex::default(),
            show_file: Mutex::default(),
            devices: Mutex::default(),
        });
        Self::keep_looking(&host);
        host
    }

    pub fn handle(&self, r: &Request) -> Reply {
        let path = r.path.trim_start_matches('/');
        if let Some(op) = path.strip_prefix("__rpc/") {
            if r.method != "POST" {
                return Reply::missing();
            }
            let args: Vec<Value> = match serde_json::from_slice(r.body) {
                Ok(a) => a,
                Err(e) => return Reply::json(400, &json!({ "error": e.to_string() })),
            };
            return match self.call(op, args) {
                Ok(v) => Reply::json(200, &v),
                Err(e) => {
                    self.log.write("ERROR", &format!("{op}: {e}"));
                    Reply::json(500, &json!({ "error": e }))
                }
            };
        }
        match path {
            "__events" => {
                let role = if query(r.query, "role") == Some("pb") {
                    Role::Playback
                } else {
                    Role::Ui
                };
                let after = query(r.query, "after")
                    .and_then(|a| a.parse().ok())
                    .unwrap_or(-1);
                Reply::json(200, &self.events.poll(role, after, POLL))
            }
            "__vst" => {
                let id = query(r.query, "port").and_then(|p| p.parse().ok());
                match id.and_then(|id| self.vst.exchange(id, r.body)) {
                    Some(b) => Reply::new(200, "application/octet-stream", b),
                    None => Reply::missing(),
                }
            }
            "__picture" => match self.picture(&percent_decode(query(r.query, "w").unwrap_or(""))) {
                Some(b) => Reply::new(200, "application/octet-stream", b),
                None => Reply::missing(),
            },
            "__media" => self.media(&percent_decode(query(r.query, "p").unwrap_or("")), r.range),
            _ => match web::page(path) {
                Some(p) => {
                    let mut out = Reply::new(200, p.mime, p.body);
                    out.headers.push(("Content-Security-Policy", p.csp.into()));
                    out
                }
                None => Reply::missing(),
            },
        }
    }

    /// Part of a local file. `<video>` asks for it piece by piece.
    fn media(&self, file: &str, range: Option<&str>) -> Reply {
        let Ok(mut f) = fs::File::open(file) else {
            return Reply::missing();
        };
        let Ok(m) = f.metadata() else {
            return Reply::missing();
        };
        if !m.is_file() {
            return Reply::missing();
        }
        // Only media files, or a file the operator picked or dropped this
        // session. A page cannot use this door to read a document or a key.
        if !is_media_name(file) && !lock(&self.chosen).contains(file) {
            self.log.write(
                "WARN",
                "Refused a file that is not media and was not picked",
            );
            return Reply::new(403, "text/plain", vec![]);
        }
        let size = m.len();
        let part = match range {
            None => (size > 0).then(|| (0, size - 1)),
            Some(h) => match byte_range(h, size) {
                Some((a, b)) => Some((a, b.min(a + MAX_PART - 1))),
                None => {
                    let mut r = Reply::new(416, "text/plain", vec![]);
                    r.headers.push(("Content-Range", format!("bytes */{size}")));
                    return r;
                }
            },
        };
        let mut body = Vec::new();
        if let Some((a, b)) = part {
            let read = f
                .seek(SeekFrom::Start(a))
                .and_then(|_| f.take(b - a + 1).read_to_end(&mut body));
            if let Err(e) = read {
                self.log.write("ERROR", &format!("read {file}: {e}"));
                return Reply::missing();
            }
        }
        let mut r = Reply::new(
            if range.is_some() { 206 } else { 200 },
            web::mime(file),
            body,
        );
        r.headers.push(("Accept-Ranges", "bytes".into()));
        // A file from disk is only ever a picture or a sound, never a page.
        r.headers.push((
            "Content-Security-Policy",
            "sandbox; default-src 'none'; style-src 'unsafe-inline'".into(),
        ));
        if let (Some(_), Some((a, _))) = (range, part) {
            r.headers.push((
                "Content-Range",
                format!("bytes {a}-{}/{size}", a + r.body.len() as u64 - 1),
            ));
        }
        r
    }

    // ---------- from the shell ----------

    /// The operator closed StageBay. True: close now. False: the page has been
    /// asked, and answers with `close_confirmed` once nothing is unsaved.
    pub fn may_close(&self) -> bool {
        if !self.events.live(Role::Ui) {
            return true;
        }
        let mut c = lock(&self.closing);
        if let Some(t) = c.asked {
            if !c.answered && t.elapsed() > CLOSE_GRACE {
                self.log
                    .write("WARN", "The player page did not answer; closing without it");
                return true;
            }
            if !c.answered {
                return false;
            }
        }
        *c = Closing {
            asked: Some(Instant::now()),
            answered: false,
        };
        drop(c);
        self.events.send(Role::Ui, "app:request-close", json!([]));
        false
    }

    /// A line in the player's log, from the shell.
    pub fn log(&self, level: &str, text: &str) {
        self.log.write(level, text);
    }

    pub fn window_closed(&self, name: &str) {
        let role = if name.starts_with("out:") {
            Role::Playback
        } else {
            Role::Ui
        };
        self.log.write("INFO", &format!("Window closed: {name}"));
        self.events.send(role, "output:closed", json!([name]));
    }

    pub fn displays_changed(&self) {
        self.events
            .send(Role::Playback, "displays:changed", json!([]));
    }

    pub fn shut_down(&self) {
        lock(&self.osc).server = None;
        self.media.stop_all();
        self.vst.stop();
        self.platform.keep_awake(false);
        self.log
            .write("INFO", "==== StageBay Media Server stop ====");
    }

    /// Both pages follow the helper: one shows it, the other plays through it.
    fn vst_said(&self, v: Value) {
        if v["ev"] == "host-exit" {
            self.log
                .write("WARN", &format!("VST host ended {}", str_of(&v["reason"])));
        }
        for r in [Role::Ui, Role::Playback] {
            self.events.send(r, "vst:event", json!([v]));
        }
    }

    fn vst_folders(&self) -> Vec<String> {
        let own = self.vst_plugins.iter().map(|p| p.to_string_lossy().into());
        let p = lock(&self.prefs);
        let more = p["vstFolders"].as_array().into_iter().flatten();
        let mut l: Vec<String> = Vec::new();
        for f in own.chain(more.filter_map(|f| f.as_str().map(String::from))) {
            if !l.contains(&f) {
                l.push(f);
            }
        }
        l
    }

    // ---------- settings ----------

    fn change_prefs(&self, f: impl FnOnce(&mut Value)) {
        let mut p = lock(&self.prefs);
        f(&mut p);
        let text = serde_json::to_vec_pretty(&*p).unwrap_or_default();
        if let Err(e) = store::write_atomic(&self.dir.join("prefs.json"), &text) {
            self.log.write("ERROR", &format!("Settings not saved: {e}"));
        }
    }

    fn add_recent(&self, file: &str) {
        self.change_prefs(|p| {
            let mut l = vec![json!(file)];
            l.extend(
                p["recent"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|f| *f != file)
                    .cloned(),
            );
            l.truncate(10);
            p["recent"] = json!(l);
        });
        self.events.send(Role::Ui, "menu:changed", json!([]));
    }

    fn set_autosave(&self, key: &str, v: Value) {
        self.change_prefs(|p| p["autosave"][key] = v);
        let cfg = lock(&self.prefs)["autosave"].clone();
        self.events.send(Role::Ui, "menu:changed", json!([]));
        self.events.send(Role::Ui, "autosave:config", json!([cfg]));
    }

    fn allow_public(&self) -> bool {
        lock(&self.prefs)["net"]["allowPublic"] == true
    }

    fn export_settings(&self) {
        let Some(path) = self.platform.save_file(
            "Export settings",
            "stagebay-media-settings.json",
            &SETTINGS_FILE[0],
        ) else {
            return;
        };
        let v = store::export_settings(&lock(&self.prefs));
        match store::write_atomic(&path, &serde_json::to_vec_pretty(&v).unwrap_or_default()) {
            Ok(()) => self.platform.message("Settings exported", "OSC, MIDI, autosave and watchdog. Not included: OSC bind address and write access, \"allow other hosts\", recent shows, VST folders.", false),
            Err(e) => self.platform.message("Export failed", &e.to_string(), true),
        }
    }

    fn import_settings(&self) {
        let Some(path) = self
            .platform
            .pick_files("Import settings", SETTINGS_FILE, false)
            .pop()
        else {
            return;
        };
        let small = fs::metadata(&path).is_ok_and(|m| m.len() <= 1024 * 1024);
        let Some(file) = small.then(|| store::read_json(&path)).flatten() else {
            return self
                .platform
                .message("Import failed", "Could not read that file.", true);
        };
        let r = store::import_settings(&file, &lock(&self.prefs));
        let skipped = r.skipped.join("\n");
        if r.applied.is_empty() {
            return self.platform.message("Nothing to import", &skipped, true);
        }
        let detail = if skipped.is_empty() {
            "Nothing is skipped.".into()
        } else {
            format!("Skipped:\n{skipped}")
        };
        let ask = format!(
            "Replace your {} settings with this file?",
            r.applied.join(", ")
        );
        if self
            .platform
            .confirm(&ask, &detail, &["Import".into(), "Cancel".into()])
            != 0
        {
            return;
        }
        let (osc, midi, autosave) = (
            r.change.contains_key("osc"),
            r.change.get("midi").cloned(),
            r.change.get("autosave").cloned(),
        );
        self.change_prefs(|p| r.change.into_iter().for_each(|(k, v)| p[k] = v));
        if let Some(m) = midi {
            self.events.send(Role::Playback, "midi:config", json!([m]));
        }
        if let Some(a) = autosave {
            self.events.send(Role::Ui, "autosave:config", json!([a]));
            self.events.send(Role::Ui, "menu:changed", json!([]));
        }
        if osc {
            self.start_osc();
        }
    }

    // ---------- OSC ----------

    fn osc_status(&self, s: &mut OscState, running: bool, error: Option<String>) {
        let cfg = lock(&self.prefs)["osc"].clone();
        s.status = json!({ "running": running, "port": cfg["port"], "bindAddress": cfg["bindAddress"], "rejected": s.rejected });
        if let Some(e) = error {
            s.status["error"] = json!(e);
        }
        self.events.send(Role::Ui, "osc:status", json!([s.status]));
    }

    fn start_osc(&self) {
        let cfg = lock(&self.prefs)["osc"].clone();
        let mut s = lock(&self.osc);
        s.started = true;
        // Listener threads never wait on this lock, so closing them here is safe.
        s.server = None;
        s.rejected = 0;
        if cfg["enabled"] != true {
            return self.osc_status(&mut s, false, None);
        }
        let port = cfg["port"]
            .as_u64()
            .and_then(|p| u16::try_from(p).ok())
            .unwrap_or(53100);
        let bind = str_of(&cfg["bindAddress"]).trim().parse::<Ipv4Addr>();
        let bind = match (bind, str_of(&cfg["bindAddress"]).trim()) {
            (Ok(b), _) => b,
            (Err(_), "") => Ipv4Addr::UNSPECIFIED,
            (Err(_), a) => {
                return self.osc_status(&mut s, false, Some(format!("{a} is not an address")));
            }
        };
        let allow: Vec<String> = cfg["allow"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
        let write = cfg["allowWrite"] == true;
        let (me, list) = (self.me.clone(), allow.clone());
        let on_message = move |m: osc::Message, from: osc::From| {
            let Some(h) = me.upgrade() else { return };
            if !osc::allowed(from.addr.ip(), &list) {
                return h.osc_rejected(from.addr.ip());
            }
            let from = from
                .tcp
                .map_or_else(|| from.addr.to_string(), |id| format!("tcp:{id}"));
            h.events.send(
                Role::Playback,
                "osc:message",
                json!([{ "address": m.address, "args": m.args, "from": from, "write": write }]),
            );
        };
        let log = self.log.clone();
        let warn = move |t: String| log.write("WARN", &t);
        match osc::Server::start(bind, port, on_message, warn, move |ip| {
            osc::allowed(ip, &allow)
        }) {
            Ok(server) => {
                if let Some(e) = &server.tcp_error {
                    self.log.write("WARN", &format!("OSC TCP unavailable: {e}"));
                }
                s.server = Some(server);
                self.osc_status(&mut s, true, None);
            }
            Err(e) => {
                self.log.write("ERROR", &format!("OSC port {port}: {e}"));
                self.osc_status(&mut s, false, Some(e));
            }
        }
    }

    fn osc_rejected(&self, ip: IpAddr) {
        // `try_lock`: a listener must never hold up `start_osc`, which waits for it.
        let Ok(mut s) = self.osc.try_lock() else {
            return;
        };
        s.rejected += 1;
        if s.reject_logged
            .get(&ip)
            .is_none_or(|t| t.elapsed() > Duration::from_secs(60))
        {
            s.reject_logged.insert(ip, Instant::now());
            self.log.write(
                "WARN",
                &format!("OSC: rejected sender not on the allow list: {ip}"),
            );
        }
        if s.rejected % 50 == 1 {
            self.osc_status(&mut s, true, None);
        }
    }

    fn osc_send(s: &mut OscState, to: impl std::net::ToSocketAddrs, address: &str, args: &[Value]) {
        if s.replies.is_none() {
            s.replies = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok();
        }
        if let Some(u) = &s.replies {
            let _ = u.send_to(&osc::encode(address, args), to);
        }
    }

    /// Only a plain `ip:port` that may send to us gets an answer.
    fn osc_reply(&self, to: &str, address: &str, args: &[Value]) {
        let allow: Vec<String> = lock(&self.prefs)["osc"]["allow"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(String::from)
            .collect();
        let mut s = lock(&self.osc);
        let Some(server) = &s.server else { return };
        if let Some(id) = to.strip_prefix("tcp:").and_then(|i| i.parse().ok()) {
            server.reply_tcp(id, address, args);
        } else if let Ok(a) = to.parse::<SocketAddr>()
            && osc::allowed(a.ip(), &allow)
        {
            Self::osc_send(&mut s, a, address, args);
        }
    }

    fn osc_feedback(&self, messages: &Value) {
        let cfg = lock(&self.prefs)["osc"].clone();
        let (host, port) = (
            str_of(&cfg["feedbackHost"]),
            cfg["feedbackPort"].as_u64().unwrap_or(0) as u16,
        );
        let mut s = lock(&self.osc);
        if s.server.is_none() || host.is_empty() || port == 0 {
            return;
        }
        for m in messages
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_array)
        {
            if let Some((a, args)) = m.split_first() {
                Self::osc_send(&mut s, (host, port), str_of(a), args);
            }
        }
    }

    // ---------- windows ----------

    fn place(&self, o: &Value) -> Value {
        let name = str_of(&o["frameName"]);
        let title = o["title"].as_str();
        let all = self.platform.displays();
        let wanted = str_of(&o["displayId"]);
        let found = all.iter().find(|d| d.id == wanted);
        if found.is_none() && o["keepIfMissing"] == true {
            self.log.write(
                "WARN",
                &format!("Output display missing; window hidden: {name}"),
            );
            self.platform.place_window(name, title, Placement::Hide);
            return json!("missing");
        }
        let Some(display) = found
            .or_else(|| all.iter().find(|d| d.primary))
            .or(all.first())
            .cloned()
        else {
            return json!(false);
        };
        // A show made on another computer names a display this one does not
        // have. Full screen would then cover the operator, so it gets a window.
        let lost = found.is_none() && !wanted.is_empty();
        let to = if o["mode"] == "fullscreen" && !lost {
            Placement::Fullscreen {
                on_top: !display.primary,
                display,
            }
        } else {
            Placement::Window { display }
        };
        json!(self.platform.place_window(name, title, to))
    }

    // ---------- files ----------

    fn recovery(&self) -> PathBuf {
        self.dir.join("recovery.showplayer")
    }

    fn recovery_put(&self, rec: &Value) -> Result<(), String> {
        let mut owned = lock(&self.recovery_owned);
        let p = self.recovery();
        if !*owned && p.exists() {
            let kept = self.dir.join(format!("recovery-{}.showplayer", now_ms()));
            fs::rename(&p, &kept).map_err(|e| e.to_string())?;
            self.log.write(
                "WARN",
                &format!("Previous recovery copy kept as {}", kept.display()),
            );
        }
        *owned = true;
        store::write_atomic(&p, rec.to_string().as_bytes()).map_err(|e| e.to_string())
    }

    /// A show opened from outside: a double-click in the file manager.
    pub fn open_show(&self, file: &Path) {
        let file = file.to_string_lossy().into_owned();
        let mut asked = lock(&self.asked);
        if asked.0 {
            self.events.send(Role::Ui, "show:asked", json!([file]));
        } else {
            asked.1 = Some(file);
        }
    }

    fn show_open(&self, file: Option<&str>) -> Value {
        let path = match file.filter(|f| !f.is_empty()) {
            Some(f) => PathBuf::from(f),
            None => match self.platform.pick_files("Open show", SHOWS, false).pop() {
                Some(p) => p,
                None => return Value::Null,
            },
        };
        let name = path.to_string_lossy().into_owned();
        match shows::open(&path) {
            Ok(data) => {
                self.add_recent(&name);
                self.log.write("INFO", &format!("Show opened: {name}"));
                json!({ "file": name, "data": data })
            }
            Err(e) => {
                self.log
                    .write("ERROR", &format!("Could not open show {name}: {e}"));
                self.platform
                    .message("Could not open show", &format!("{name}\n\n{e}"), true);
                Value::Null
            }
        }
    }

    fn show_save(&self, o: Value) -> Result<Value, String> {
        let file = o["file"].as_str().filter(|f| !f.is_empty());
        let path = match file {
            Some(f) if o["saveAs"] != true => PathBuf::from(f),
            _ => {
                // "Save as" turns an legacy show into one of ours.
                let old = Path::new(file.unwrap_or("Untitled")).with_extension(SHOW);
                let to = self
                    .platform
                    .save_file("Save show", &old.to_string_lossy(), &SHOW_OUT);
                match to {
                    Some(p) if is_show(&p) => p,
                    Some(p) => {
                        let mut name = p.into_os_string();
                        name.push(".");
                        name.push(SHOW);
                        name.into()
                    }
                    None => return Ok(Value::Null),
                }
            }
        };
        shows::save(&path, o["data"].clone())?;
        let name = path.to_string_lossy().into_owned();
        self.log.write("INFO", &format!("Show saved: {name}"));
        self.add_recent(&name);
        Ok(json!(name))
    }

    /// Where something made from a media file is kept. A changed file gets a new place.
    fn cached(&self, file: &str, folder: &str, tag: &str, ext: &str) -> Option<PathBuf> {
        let m = fs::metadata(file).ok()?;
        let t = m
            .modified()
            .ok()?
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_millis();
        Some(self.dir.join(folder).join(format!(
            "{}.{ext}",
            store::hash(&format!("{file}|{}|{t}|{tag}", m.len()))
        )))
    }
    fn peaks_file(&self, file: &str) -> Option<PathBuf> {
        self.cached(file, "peaks", "v1", "json")
    }

    fn convert(&self, job: &Value) -> Value {
        let mut progress = |p: f64| {
            let e = json!([{ "id": job["id"], "progress": p }]);
            self.events.send(Role::Ui, "media:progress", e);
        };
        let r = self.media.convert(job, &self.log.dir, &mut progress);
        let from = str_of(&job["input"]);
        if r["ok"] == true {
            let (to, by) = (str_of(&r["output"]), str_of(&r["encoder"]));
            self.log
                .write("INFO", &format!("Converted {from} to {to} ({by})"));
        } else {
            let (e, report) = (str_of(&r["error"]), str_of(&r["log"]));
            self.log.write(
                "ERROR",
                &format!("Conversion failed: {from}: {e} (FFmpeg report: {report})"),
            );
        }
        r
    }

    fn peaks(&self, file: &str) -> Value {
        let info = self.media.probe(file);
        if info["ok"] != true {
            return json!({ "error": info["error"] });
        }
        let mut progress = |p: f64| {
            let e = json!([{ "file": file, "progress": p }]);
            self.events.send(Role::Ui, "peaks:progress", e);
        };
        let r = self.media.peaks(file, &info, &mut progress);
        if r["error"].is_null()
            && let Some(p) = self.peaks_file(file)
        {
            let _ = store::write_atomic(&p, r.to_string().as_bytes());
        }
        r
    }

    fn remember(&self, paths: &[String]) {
        lock(&self.chosen).extend(paths.iter().cloned());
    }

    /// The shell found where the files of one drop are on disk.
    pub fn dropped(&self, id: &str, paths: Vec<String>) {
        let mut d = lock(&self.drops.0);
        d.retain(|_, (t, _)| t.elapsed() < Duration::from_secs(60));
        self.remember(&paths);
        d.insert(id.into(), (Instant::now(), paths));
        self.drops.1.notify_all();
    }

    fn wait_for_drop(&self, id: &str) -> Value {
        let d = lock(&self.drops.0);
        let (mut d, _) = self
            .drops
            .1
            .wait_timeout_while(d, Duration::from_secs(3), |d| !d.contains_key(id))
            .unwrap_or_else(|e| e.into_inner());
        json!(d.remove(id).map(|(_, p)| p).unwrap_or_default())
    }

    fn report(&self) -> Value {
        let stamp = store::iso(now_ms())[..16].replace([':', 'T'], "-");
        let Some(path) = self.platform.save_file(
            "Save feedback report",
            &format!("StageBay player feedback {stamp}.txt"),
            &TEXT,
        ) else {
            return Value::Null;
        };
        let displays: Vec<String> = self
            .platform
            .displays()
            .iter()
            .map(|d| format!("{}x{} @{}x", d.width, d.height, d.scale))
            .collect();
        let p = lock(&self.prefs).clone();
        let text = [
            "StageBay player feedback report".into(),
            format!("Created {}", store::iso(now_ms())),
            String::new(),
            "Describe what happened (what you did, what you expected, what you saw):".into(),
            String::new(),
            String::new(),
            "---- System ----".into(),
            format!(
                "StageBay player {} | {} {}",
                env!("CARGO_PKG_VERSION"),
                std::env::consts::OS,
                std::env::consts::ARCH
            ),
            format!("Displays: {}", displays.join(", ")),
            format!("OSC: {} | Autosave: {}", p["osc"]["enabled"], p["autosave"]),
            String::new(),
            "---- Last 400 log lines ----".into(),
            self.log.tail(400),
        ]
        .join("\r\n");
        if let Err(e) = fs::write(&path, text) {
            self.platform
                .message("Feedback report", &e.to_string(), true);
            return Value::Null;
        }
        self.platform.reveal(&path);
        json!(path.to_string_lossy())
    }

    fn fonts(&self) -> Value {
        lock(&self.fonts)
            .get_or_insert_with(|| json!(installed_fonts()))
            .clone()
    }

    /// Show > Open Sync Test Clip: check the operator's clip with FFprobe, write
    /// a one-cue show that points at it, and have the page open that show. The
    /// clip's path is remembered; the clip is neither copied nor shipped.
    fn sync_test(&self, choose: bool) {
        let title = "Sync test clip";
        let saved = lock(&self.prefs)["syncTest"]["file"]
            .as_str()
            .map(PathBuf::from)
            .filter(|p| p.is_file());
        let clip = match saved.filter(|_| !choose) {
            Some(p) => p,
            None => match self
                .platform
                .pick_files("Choose the sync test clip", MEDIA, false)
                .pop()
            {
                Some(p) => p,
                None => return,
            },
        };
        let fail = |text: &str| {
            self.log.write("ERROR", &format!("Sync test: {text}"));
            self.platform.message(title, text, true);
        };
        let info = self.media.probe(&clip.to_string_lossy());
        if info["ok"] != true {
            return fail(
                info["error"]
                    .as_str()
                    .unwrap_or("The clip could not be read."),
            );
        }
        let findings = synctest::check(&info);
        let report = synctest::report_text(&findings);
        self.log
            .write("INFO", &format!("Sync test {}:\n{report}", clip.display()));
        if !synctest::passes(&findings) {
            return fail(&format!("{}\n\n{report}", clip.display()));
        }
        let file = self.dir.join("sync-test").join("Sync test.showplayer");
        if let Err(e) = fs::create_dir_all(file.parent().unwrap_or(&self.dir))
            .map_err(|e| e.to_string())
            .and_then(|_| shows::save(&file, synctest::show(&clip, &info)))
        {
            return fail(&e);
        }
        self.change_prefs(|p| p["syncTest"] = json!({ "file": clip.to_string_lossy() }));
        if findings.iter().any(|x| x.level == "warn") {
            self.platform.message(title, &report, false);
        }
        self.events.send(
            Role::Ui,
            "menu",
            json!(["open-path", file.to_string_lossy()]),
        );
    }

    fn run(&self, a: Action) {
        match a {
            Action::Page(cmd, arg) => self.events.send(Role::Ui, "menu", json!([cmd, arg])),
            Action::SyncTest(choose) => self.sync_test(choose),
            Action::AutosaveEnabled(on) => self.set_autosave("enabled", json!(on)),
            Action::AutosaveMinutes(m) => self.set_autosave("minutes", json!(m)),
            Action::ExportSettings => self.export_settings(),
            Action::ImportSettings => self.import_settings(),
            Action::LogsFolder => self.platform.open_path(&self.log.dir),
            Action::LogFile => self.platform.open_path(&self.log.file()),
            Action::Report => {
                self.report();
            }
            Action::Readme => {
                let p = self.dir.join("README.md");
                let _ = fs::write(&p, web::README);
                self.platform.open_path(&p);
            }
            Action::Fullscreen => self.platform.toggle_fullscreen(),
            Action::Quit => self.platform.request_quit(),
        }
    }

    /// One call of the page. The names are the channels of the media engine's
    /// `preload.js`.
    fn call(&self, op: &str, mut args: Vec<Value>) -> Result<Value, String> {
        args.resize(args.len().max(3), Value::Null);
        let mut args = args.into_iter();
        let mut next = || args.next().unwrap_or(Value::Null);
        let a = next();
        let text = || str_of(&a).to_string();
        let paths = |l: Vec<PathBuf>| {
            l.iter()
                .map(|p| json!(p.to_string_lossy()))
                .collect::<Vec<_>>()
        };
        let key = || (a["file"].as_str(), str_of(&a["name"]));
        Ok(match op {
            "batch" => {
                let mut out = Vec::new();
                for item in a.as_array().into_iter().flatten() {
                    let r = match (item[0].as_str(), item[1].as_array()) {
                        (Some(op), Some(args)) if op != "batch" => self.call(op, args.clone()),
                        _ => Err("bad call".into()),
                    };
                    out.push(or_error(r));
                }
                json!(out)
            }
            "page:ready" => {
                self.log
                    .write("INFO", &format!("Page ready: {}", str_of(&a)));
                if a == "ui" {
                    self.covers_go_soon();
                    let mut asked = lock(&self.asked);
                    asked.0 = true;
                    if let Some(file) = asked.1.take() {
                        self.events.send(Role::Ui, "show:asked", json!([file]));
                    }
                    drop(asked);
                    let (started, status) = {
                        let s = lock(&self.osc);
                        (s.started, s.status.clone())
                    };
                    if started {
                        self.events.send(Role::Ui, "osc:status", json!([status]));
                    } else {
                        self.start_osc();
                    }
                } else {
                    self.playback_ready();
                }
                Value::Null
            }
            // Windows
            "displays:list" => displays_json(&self.platform.displays()),
            "window:next" => {
                let name = text();
                let ok = name.starts_with("out:") || name.starts_with("cart:");
                if ok {
                    self.log.write("INFO", &format!("Window opened: {name}"));
                    self.platform.expect_window(&name);
                    if name.starts_with("out:") {
                        self.covers_go_soon();
                    }
                }
                json!(ok)
            }
            "output:place" => self.place(&a),
            "output:close" => {
                self.platform.close_window(str_of(&a));
                Value::Null
            }
            // Dialogs
            "dialog:media" => {
                let l = paths(self.platform.pick_files("Add media", MEDIA, true));
                self.remember(
                    &l.iter()
                        .filter_map(|v| v.as_str().map(String::from))
                        .collect::<Vec<_>>(),
                );
                json!(l)
            }
            "dialog:file" => {
                let f = paths(self.platform.pick_files("", &[], false)).pop();
                if let Some(f) = f.as_ref().and_then(Value::as_str) {
                    self.remember(&[f.to_string()]);
                }
                f.into()
            }
            "dialog:folder" => self
                .platform
                .pick_folder("")
                .map(|p| p.to_string_lossy().into_owned())
                .into(),
            "confirm" => {
                let buttons: Vec<String> = a["buttons"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                json!(
                    self.platform
                        .confirm(str_of(&a["message"]), str_of(&a["detail"]), &buttons)
                )
            }
            // Shows
            "show:open" => self.show_open(a.as_str()),
            "show:save" => self.show_save(a)?,
            "show:autosave" => {
                store::write_atomic(
                    &self.dir.join("autosave.showplayer"),
                    a.to_string().as_bytes(),
                )
                .map_err(|e| e.to_string())?;
                Value::Null
            }
            "show:package" => {
                let Some(into) = self
                    .platform
                    .pick_folder("Choose where to create the show package")
                else {
                    return Ok(Value::Null);
                };
                let r = shows::package(&into, a["data"].clone(), str_of(&a["name"]), &mut |p| {
                    self.events.send(Role::Ui, "package:progress", json!([p]))
                })?;
                self.platform.reveal(Path::new(str_of(&r["file"])));
                r
            }
            "recovery:put" => {
                self.recovery_put(&a)?;
                Value::Null
            }
            "recovery:get" => store::read_json(&self.recovery()).unwrap_or(Value::Null),
            "recovery:clear" => {
                let _ = fs::remove_file(self.recovery());
                Value::Null
            }
            "ver:save" => or_error(
                store::version_save(
                    &self.dir,
                    key().0,
                    key().1,
                    str_of(&a["label"]),
                    &a["data"],
                    now_ms(),
                )
                .map(|id| json!({ "id": id })),
            ),
            "ver:list" => json!({ "list": store::version_list(&self.dir, key().0, key().1) }),
            "ver:read" => or_error(
                store::version_read(&self.dir, key().0, key().1, str_of(&a["id"]))
                    .map(|d| json!({ "data": d })),
            ),
            "tpl:list" => store::template_names(&store::templates(&self.dir)),
            "tpl:read" => store::templates(&self.dir)
                .into_iter()
                .find(|t| t["id"] == a)
                .map_or(Value::Null, |t| t["cues"].clone()),
            "tpl:save" => or_error(
                store::template_save(&self.dir, str_of(&a["name"]), &a["cues"], now_ms())
                    .map(|l| json!({ "list": l })),
            ),
            "tpl:delete" => or_error(
                store::template_delete(&self.dir, str_of(&a)).map(|l| json!({ "list": l })),
            ),
            // Media files
            "files:exist" => a
                .as_array()
                .into_iter()
                .flatten()
                .map(|f| json!(f.as_str().is_some_and(|f| Path::new(f).is_file())))
                .collect(),
            "media:exists" => json!(Path::new(str_of(&a)).exists()),
            "media:size" => or_error(
                fs::metadata(str_of(&a))
                    .map(|m| json!({ "size": m.len() }))
                    .map_err(|e| e.to_string()),
            ),
            "media:find" => {
                let names: Vec<String> = a["names"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect();
                shows::find(Path::new(str_of(&a["folder"])), &names)
            }
            "peaks:get" => self
                .peaks_file(str_of(&a))
                .and_then(|p| store::read_json(&p))
                .unwrap_or(Value::Null),
            "peaks:put" => {
                if let Some(p) = self.peaks_file(str_of(&a)) {
                    let _ = store::write_atomic(&p, next().to_string().as_bytes());
                }
                Value::Null
            }
            "media:available" => json!(self.media.available()),
            "media:probe" => self.media.probe(str_of(&a)),
            "media:convert" => self.convert(&a),
            "peaks:ffmpeg" => self.peaks(str_of(&a)),
            "media:hw" => json!(self.media.hardware()),
            "media:thumb" => {
                let at = next().as_f64().unwrap_or(0.0);
                self.cached(str_of(&a), "thumbs", "t1", "jpg")
                    .filter(|p| self.media.thumb(str_of(&a), p, at))
                    .map(|p| p.to_string_lossy().into_owned())
                    .into()
            }
            "show:file-is" => {
                *lock(&self.show_file) = a.as_str().map(Into::into);
                Value::Null
            }
            // Taken, not read: a screen that starts empty must not leave the
            // name of an earlier show behind.
            "show:file-was" => json!(lock(&self.show_file).take()),
            "drop:paths" => self.wait_for_drop(str_of(&a)),
            // The preview: a picture now means there will be more.
            "output:source-id" => match self.platform.picture(str_of(&a), 16) {
                Some(_) => a.clone(),
                None => Value::Null,
            },
            "outputs:restored" => {
                self.outputs_restored();
                Value::Null
            }
            "devices:put" => {
                let changed = std::mem::replace(&mut *lock(&self.devices), a.clone()) != a;
                if changed {
                    self.events.send(Role::Ui, "devices:changed", json!([]));
                }
                Value::Null
            }
            "devices:get" => match &*lock(&self.devices) {
                l @ Value::Array(_) => l.clone(),
                _ => json!([]),
            },
            "pb:beat" => {
                self.beat();
                Value::Null
            }
            // Settings
            "prefs:get" => lock(&self.prefs).clone(),
            "prefs:set-osc" => {
                self.change_prefs(|p| {
                    for (k, v) in a.as_object().into_iter().flatten() {
                        p["osc"][k] = v.clone();
                    }
                });
                self.start_osc();
                lock(&self.prefs)["osc"].clone()
            }
            "script:get" => json!({ "enabled": lock(&self.prefs)["scripts"]["enabled"] == true }),
            "script:set" => {
                let v = json!({ "enabled": a["enabled"] == true });
                self.change_prefs(|p| p["scripts"] = v.clone());
                v
            }
            "net:get" => json!({ "allowPublic": self.allow_public() }),
            "net:set" => {
                let v = json!({ "allowPublic": a["allowPublic"] == true });
                self.change_prefs(|p| p["net"] = v.clone());
                v
            }
            "midi:get" => store::midi_config(&lock(&self.prefs)["midi"]),
            "midi:set" => {
                let v = store::midi_config(&a);
                self.change_prefs(|p| p["midi"] = v.clone());
                self.events.send(Role::Playback, "midi:config", json!([v]));
                v
            }
            // Network
            "net:send" => {
                if !lock(&self.net_limit).allow() {
                    return Ok(json!({ "error": "Too many network messages per second" }));
                }
                done(net::send(&a, self.allow_public()))
            }
            "dmx:send" => {
                if !lock(&self.dmx_limit).allow() {
                    return Ok(json!({ "error": "Too many lighting frames per second" }));
                }
                done(Light::read(&a, self.allow_public()).and_then(|l| {
                    let sent = lock(&self.wire).send(wire::Part::MediaServer, &l.frame());
                    sent.map_err(|e| e.to_string())
                }))
            }
            "patch:get" => lock(&self.patch).clone(),
            "osc:reply" => {
                let (address, list) = (next(), next());
                self.osc_reply(
                    str_of(&a),
                    str_of(&address),
                    list.as_array().map_or(&[], |l| l),
                );
                Value::Null
            }
            "osc:feedback" => {
                self.osc_feedback(&a);
                Value::Null
            }
            // The program
            "menu:get" => {
                let (menu, actions) = menu::build(&lock(&self.prefs));
                *lock(&self.actions) = actions;
                menu
            }
            "menu:click" => {
                let i = a.as_u64().unwrap_or(0) as usize;
                let action = i
                    .checked_sub(1)
                    .and_then(|i| lock(&self.actions).get(i).cloned());
                if let (Some(action), Some(me)) = (action, self.me.upgrade()) {
                    // A dialog may stay open for minutes; the page's queue must not wait for it.
                    std::thread::spawn(move || me.run(action));
                }
                Value::Null
            }
            "log:write" => {
                let level = ["INFO", "WARN", "ERROR"]
                    .into_iter()
                    .find(|l| a == *l)
                    .unwrap_or("INFO");
                self.log.write(
                    level,
                    &format!(
                        "page: {}",
                        str_of(&next()).chars().take(2000).collect::<String>()
                    ),
                );
                Value::Null
            }
            "logs:open" => {
                self.platform.open_path(&if a == "file" {
                    self.log.file()
                } else {
                    self.log.dir.clone()
                });
                Value::Null
            }
            "logs:dir" => json!(self.log.dir.to_string_lossy()),
            "logs:report" => self.report(),
            "power:block" => {
                self.platform.keep_awake(a == true);
                Value::Null
            }
            "fonts:list" => self.fonts(),
            "app:metrics" => json!({ "procs": [], "pids": {}, "gpu": {} }),
            "app:close-seen" => {
                lock(&self.closing).answered = true;
                Value::Null
            }
            "app:close-confirmed" => {
                self.platform.close_confirmed();
                Value::Null
            }
            // VST3
            "vst:status" => {
                let mut v = self.vst.status();
                let p = lock(&self.prefs);
                v["plugins"] = p["vstPlugins"].as_array().cloned().into();
                v["userFolders"] = p["vstFolders"].as_array().cloned().into();
                v["favorites"] = p["vstFavorites"].as_array().cloned().into();
                drop(p);
                v["folders"] = json!(self.vst_folders());
                v
            }
            "vst:scan" => {
                let folders: Vec<_> = self.vst_folders().iter().map(PathBuf::from).collect();
                let r = self.vst.scan(&self.media, &folders);
                self.change_prefs(|p| p["vstPlugins"] = r["plugins"].clone());
                r
            }
            "vst:cmd" => self.vst.cmd(a, Duration::from_secs(30)),
            "vst:open-port" => match self.vst.open_port(str_of(&a)) {
                Ok(id) => json!(id),
                Err(e) => {
                    self.log.write("ERROR", &format!("VST host: {e}"));
                    Value::Null
                }
            },
            "vst:link" => {
                let link = self.vst.link();
                if link.is_none() {
                    self.log
                        .write("WARN", "No direct sound link: plug-in sound may have gaps");
                }
                json!(link)
            }
            "vst:close-port" => {
                self.vst
                    .close_port(a.as_u64().and_then(|n| n.try_into().ok()).unwrap_or(0));
                Value::Null
            }
            "vst:set-folders" => {
                self.change_prefs(|p| p["vstFolders"] = strings(&a));
                json!(self.vst_folders())
            }
            "vst:set-favorites" => {
                let l = strings(&a);
                self.change_prefs(|p| p["vstFavorites"] = l.clone());
                l
            }
            _ => return Err(format!("unknown call {op}")),
        })
    }
}

/// Font family names, for text cues.
fn installed_fonts() -> Vec<String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut text = String::new();
        for root in ["HKLM", "HKCU"] {
            let out = std::process::Command::new("reg")
                .args([
                    "query",
                    &format!("{root}\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts"),
                ])
                .creation_flags(0x0800_0000)
                .output();
            if let Ok(o) = out {
                text.push_str(&String::from_utf8_lossy(&o.stdout));
            }
        }
        font_families(&text)
    }
    #[cfg(not(windows))]
    Vec::new()
}

/// `    Arial Bold (TrueType)    REG_SZ    arialbd.ttf` to `Arial`.
#[cfg_attr(not(windows), allow(dead_code))]
fn font_families(reg: &str) -> Vec<String> {
    const STYLES: [&str; 18] = [
        "bold",
        "italic",
        "oblique",
        "light",
        "semibold",
        "semilight",
        "black",
        "medium",
        "thin",
        "extralight",
        "extrabold",
        "condensed",
        "regular",
        "heavy",
        "demibold",
        "narrow",
        "demi",
        "book",
    ];
    let mut out: Vec<String> = Vec::new();
    for line in reg.lines().filter(|l| l.starts_with("    ")) {
        let Some((names, _)) = line.trim().split_once("    REG_SZ") else {
            continue;
        };
        let names = names.split(" (").next().unwrap_or(names);
        for n in names.split('&') {
            let words: Vec<&str> = n.split_whitespace().collect();
            let keep = words
                .iter()
                .skip(1)
                .position(|w| STYLES.contains(&w.to_lowercase().as_str()))
                .map_or(words.len(), |i| i + 1);
            let n = words[..keep].join(" ");
            if !n.is_empty()
                && n.len() < 48
                && !n.starts_with(|c: char| c.is_ascii_digit())
                && !out.contains(&n)
            {
                out.push(n);
            }
        }
    }
    out.sort_by_key(|n| n.to_lowercase());
    out
}

#[cfg(test)]
mod tests;
