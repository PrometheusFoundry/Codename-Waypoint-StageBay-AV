//! VST3 plug-ins, ported from Flashback `lib/vsthost.js`. They run in
//! Flashback's own helper program, never in StageBay: a plug-in that crashes
//! takes only the helper with it.
//!
//! Frames on its input and output: length (4 bytes, little endian, counts the
//! type byte), type (1 = JSON, 2 = sound), content. Sound: port, chain number
//! and frame count (4 bytes each), then stereo 32-bit samples.

use crate::media::Media;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender, SyncSender};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, Weak};
use std::time::{Duration, Instant};

#[cfg(windows)]
const EXE: &str = "sp-vsthost.exe";
#[cfg(not(windows))]
const EXE: &str = "sp-vsthost";

/// Bytes of one sound block: 256 frames, two channels, 4 bytes each.
const BLOCK: usize = 256 * 8;
const MAX_FRAME: usize = 64 * 1024 * 1024;
/// An answer waits this long for its last block; what is late comes with the
/// next one.
const LATE: Duration = Duration::from_millis(15);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The sound of one playing cue on its way back.
#[derive(Default)]
struct Port {
    chain: u32,
    back: Mutex<Back>,
    came: Condvar,
    /// Straight to the page, once it has connected (`link.rs`).
    live: Mutex<Option<SyncSender<Vec<u8>>>>,
}

impl Port {
    fn close(&self) {
        lock(&self.back).closed = true;
        *lock(&self.live) = None;
        self.came.notify_all();
    }
}

#[derive(Default)]
struct Back {
    bytes: Vec<u8>,
    /// Blocks sent and not yet returned.
    due: usize,
    closed: bool,
}

struct Running {
    /// Which start this is: a late exit must not clear the next one.
    turn: u64,
    to: SyncSender<Vec<u8>>,
    child: Arc<Mutex<Child>>,
}

#[derive(Default)]
struct State {
    run: Option<Running>,
    turn: u64,
    asked: u64,
    waiting: HashMap<u64, Sender<Value>>,
    ports: HashMap<u32, Arc<Port>>,
    last_port: u32,
    chains: HashMap<String, u32>,
}

type OnEvent = Box<dyn Fn(Value) + Send + Sync>;

pub struct Vst {
    me: Weak<Vst>,
    places: Vec<PathBuf>,
    state: Mutex<State>,
    on_event: OnEvent,
    link: OnceLock<Option<String>>,
}

fn frame(kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let len = 1 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut f = Vec::with_capacity(4 + len);
    f.extend((len as u32).to_le_bytes());
    f.push(kind);
    parts.iter().for_each(|p| f.extend(*p));
    f
}

fn read_frame(from: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut head = [0; 4];
    from.read_exact(&mut head).ok()?;
    let len = u32::from_le_bytes(head) as usize;
    if !(1..=MAX_FRAME).contains(&len) {
        return None;
    }
    let mut body = vec![0; len];
    from.read_exact(&mut body).ok()?;
    let kind = body.remove(0);
    Some((kind, body))
}

fn number(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

impl Vst {
    pub fn new(places: Vec<PathBuf>, on_event: OnEvent) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            me: me.clone(),
            places,
            state: Mutex::default(),
            on_event,
            link: OnceLock::new(),
        })
    }

    /// Looked up each time, so installing it does not need a restart.
    fn exe(&self) -> Option<PathBuf> {
        self.places
            .iter()
            .map(|p| p.join(EXE))
            .find(|p| p.is_file())
    }

    pub fn status(&self) -> Value {
        let found = self.exe().is_some();
        json!({
            "available": found,
            "running": lock(&self.state).run.is_some(),
            "reason": if found { "" } else if cfg!(target_os = "macos") {
                "VST3 hosting is not available on macOS yet"
            } else {
                "sp-vsthost was not found. Put sp-vsthost.exe in a folder named vst beside StageBay."
            },
        })
    }

    fn start(&self, s: &mut State) -> Result<(), String> {
        if s.run.is_some() {
            return Ok(());
        }
        let exe = self.exe().ok_or("VST host not installed")?;
        let mut c = Command::new(exe);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // no console window
        }
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let (Some(mut stdin), Some(mut stdout)) = (child.stdin.take(), child.stdout.take()) else {
            return Err("VST host has no input or output".into());
        };
        // Its own thread: a helper that stops reading must not stop the caller.
        let (to, frames) = mpsc::sync_channel::<Vec<u8>>(512);
        std::thread::spawn(move || {
            for f in frames {
                if stdin.write_all(&f).and_then(|()| stdin.flush()).is_err() {
                    return;
                }
            }
        });
        s.turn += 1;
        let (turn, child) = (s.turn, Arc::new(Mutex::new(child)));
        s.run = Some(Running {
            turn,
            to,
            child: child.clone(),
        });
        let me = self.me.clone();
        std::thread::spawn(move || {
            while let Some((kind, body)) = read_frame(&mut stdout) {
                let Some(me) = me.upgrade() else { break };
                match kind {
                    1 => me.said(&body),
                    2 => me.sound(&body),
                    _ => {}
                }
            }
            // The output ended, or made no sense: either way it is over.
            let _ = lock(&child).kill();
            let code = lock(&child).wait().ok().and_then(|c| c.code());
            if let Some(me) = me.upgrade() {
                me.ended(turn, code);
            }
        });
        Ok(())
    }

    fn said(&self, body: &[u8]) {
        let Ok(v) = serde_json::from_slice::<Value>(body) else {
            return;
        };
        let asked = v["rid"]
            .as_u64()
            .and_then(|r| lock(&self.state).waiting.remove(&r));
        match asked {
            Some(a) => {
                let _ = a.send(v);
            }
            None if v["ev"].is_string() => (self.on_event)(v),
            None => {}
        }
    }

    fn sound(&self, body: &[u8]) {
        let (Some(port), Some(frames)) = (number(body, 0), number(body, 8)) else {
            return;
        };
        let Some(sound) = body.get(12..12 + frames as usize * 8) else {
            return;
        };
        let Some(p) = lock(&self.state).ports.get(&port).cloned() else {
            return;
        };
        if let Some(page) = lock(&p.live).as_ref() {
            // Full: the page no longer listens. Its end closes the port.
            let _ = page.try_send(sound.to_vec());
            return;
        }
        let mut b = lock(&p.back);
        b.bytes.extend(sound);
        b.due = b.due.saturating_sub(1);
        p.came.notify_all();
    }

    fn ended(&self, turn: u64, code: Option<i32>) {
        let mut s = lock(&self.state);
        if s.run.as_ref().is_none_or(|r| r.turn != turn) {
            return;
        }
        s.run = None;
        s.waiting.clear();
        for (_, p) in s.ports.drain() {
            p.close();
        }
        drop(s);
        let reason = match code {
            Some(c) if c != 0 => format!("(exit code {c})"),
            _ => String::new(),
        };
        (self.on_event)(json!({ "ev": "host-exit", "reason": reason }));
    }

    fn chain(s: &mut State, name: &str) -> u32 {
        let next = s.chains.len() as u32 + 1;
        *s.chains.entry(name.into()).or_insert(next)
    }

    pub fn cmd(&self, mut v: Value, limit: Duration) -> Value {
        let no = |e: &str| json!({ "ok": false, "error": e });
        if !v.is_object() {
            return no("bad command");
        }
        let (answer, wait) = mpsc::channel();
        let rid = {
            let mut s = lock(&self.state);
            // Nothing loaded: nothing to clear, no reason to start it.
            if v["cmd"] == "disposeAll" && s.run.is_none() {
                return json!({ "ok": true });
            }
            if let Err(e) = self.start(&mut s) {
                return no(&e);
            }
            if let Some(c) = v["chain"].as_str().map(str::to_string) {
                v["num"] = json!(Self::chain(&mut s, &c));
            }
            s.asked += 1;
            let rid = s.asked;
            v["rid"] = json!(rid);
            let f = frame(1, &[v.to_string().as_bytes()]);
            if s.run.as_ref().is_none_or(|r| r.to.try_send(f).is_err()) {
                return no("VST host did not respond");
            }
            s.waiting.insert(rid, answer);
            rid
        };
        match wait.recv_timeout(limit) {
            Ok(v) => v,
            Err(mpsc::RecvTimeoutError::Disconnected) => no("VST host exited"),
            Err(mpsc::RecvTimeoutError::Timeout) => {
                lock(&self.state).waiting.remove(&rid);
                no("VST host did not respond")
            }
        }
    }

    /// A way through the plug-ins of one cue.
    pub fn open_port(&self, chain: &str) -> Result<u32, String> {
        let mut s = lock(&self.state);
        self.start(&mut s)?;
        s.last_port += 1;
        let (id, chain) = (s.last_port, Self::chain(&mut s, chain));
        let port = Port {
            chain,
            ..Port::default()
        };
        s.ports.insert(id, Arc::new(port));
        Ok(id)
    }

    pub fn close_port(&self, id: u32) {
        if let Some(p) = lock(&self.state).ports.remove(&id) {
            p.close();
        }
    }

    /// Where the playback page connects for the sound of its ports; the port's
    /// number follows. `None`: only `exchange` is left.
    pub fn link(&self) -> Option<&str> {
        self.link
            .get_or_init(|| crate::link::open(self.me.clone()).ok())
            .as_deref()
    }

    /// The page connected: processed sound goes there from now on.
    pub(crate) fn attach(&self, id: u32, page: SyncSender<Vec<u8>>) -> bool {
        let s = lock(&self.state);
        let Some(p) = s.ports.get(&id) else {
            return false;
        };
        *lock(&p.live) = Some(page);
        true
    }

    /// Sound for the plug-ins. `false`: the port is closed.
    pub(crate) fn sound_in(&self, id: u32, sound: &[u8]) -> bool {
        self.put(id, sound).is_some()
    }

    fn put(&self, id: u32, sound: &[u8]) -> Option<Arc<Port>> {
        let (port, to) = {
            let s = lock(&self.state);
            (s.ports.get(&id)?.clone(), s.run.as_ref()?.to.clone())
        };
        for b in sound.chunks_exact(BLOCK) {
            let head = [id, port.chain, (BLOCK / 8) as u32].map(u32::to_le_bytes);
            lock(&port.back).due += 1;
            if to.try_send(frame(2, &[&head.concat(), b])).is_err() {
                lock(&port.back).due -= 1;
            }
        }
        Some(port)
    }

    /// Sound in, processed sound out. `None`: the port is closed.
    pub fn exchange(&self, id: u32, sound: &[u8]) -> Option<Vec<u8>> {
        let port = self.put(id, sound)?;
        let end = Instant::now() + LATE;
        let mut b = lock(&port.back);
        while b.due > 0 && !b.closed {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                break;
            }
            b = port
                .came
                .wait_timeout(b, left)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
        (!b.closed).then(|| std::mem::take(&mut b.bytes))
    }

    /// Lets the helper end by itself, as Flashback does.
    pub fn stop(&self) {
        lock(&self.state).run = None;
    }

    /// Every plug-in in these folders, each looked at by a helper of its own.
    pub fn scan(&self, media: &Media, folders: &[PathBuf]) -> Value {
        let Some(exe) = self.exe() else {
            return json!({ "plugins": [], "failed": 0 });
        };
        let mut files = Vec::new();
        for f in folders {
            find(f, 0, &mut files);
        }
        let look = |file: &PathBuf| -> Result<Vec<Value>, String> {
            let args = ["--scan".to_string(), file.to_string_lossy().into_owned()];
            let r = media.run(&exe, &args, Some(Duration::from_secs(20)), None)?;
            let text = String::from_utf8_lossy(&r.out);
            let v: Value = serde_json::from_str(text.trim().lines().last().unwrap_or(""))
                .map_err(|_| "no response".to_string())?;
            if v["ok"] != true {
                return Err(v["error"].as_str().unwrap_or("failed").into());
            }
            Ok(v["classes"].as_array().into_iter().flatten().map(|c| json!({ "path": args[1], "uid": c["uid"], "name": c["name"], "vendor": c["vendor"], "sub": c["sub"] })).collect())
        };
        let (mut plugins, mut failures) = (Vec::new(), Vec::new());
        for four in files.chunks(4) {
            let answers: Vec<_> = std::thread::scope(|s| {
                let l: Vec<_> = four.iter().map(|f| s.spawn(|| look(f))).collect();
                l.into_iter().map(|t| t.join()).collect()
            });
            for (file, a) in four.iter().zip(answers) {
                match a.unwrap_or_else(|_| Err("no response".into())) {
                    Ok(l) => plugins.extend(l),
                    Err(e) => failures.push(json!({ "file": file.to_string_lossy(), "error": e })),
                }
            }
        }
        // The same plug-in can sit in two folders: list it once.
        let mut seen = HashSet::new();
        plugins.retain(|p| {
            let file = Path::new(p["path"].as_str().unwrap_or("")).file_name();
            let file = file.map(|f| f.to_string_lossy().to_lowercase());
            seen.insert((p["uid"].to_string(), file))
        });
        plugins.sort_by_key(|p| p["name"].as_str().unwrap_or("").to_lowercase());
        json!({ "plugins": plugins, "failed": failures.len(), "failures": failures, "files": files.len() })
    }
}

/// `.vst3` is a file, or a folder that is one plug-in.
fn find(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(l) = std::fs::read_dir(dir) else {
        return;
    };
    for e in l.flatten() {
        let p = e.path();
        if e.file_name()
            .to_string_lossy()
            .to_lowercase()
            .ends_with(".vst3")
        {
            out.push(p);
        } else if depth < 4 && e.file_type().is_ok_and(|t| t.is_dir()) {
            find(&p, depth + 1, out);
        }
    }
}

impl Drop for Vst {
    fn drop(&mut self) {
        if let Some(r) = lock(&self.state).run.take() {
            let _ = lock(&r.child).kill();
        }
    }
}
