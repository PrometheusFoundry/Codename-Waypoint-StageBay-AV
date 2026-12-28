//! NDI® video preview (ADR-0019 slice 4).
//!
//! StageBay ships no NDI file. It loads the NDI runtime already installed on
//! the computer, and only inside a **helper process** (the same program started
//! with `HELPER_ARG`), so a fault in that library or in these declarations ends
//! the preview, never the show.
//!
//! **UNVERIFIED:** the C layouts and function signatures below were written
//! without the SDK headers and have never run against a real NDI library. The
//! tests use a stand-in library built from the same declarations, which proves
//! the plumbing and nothing about NDI. French error text.

use cablepath_app_dto::NdiPreviewDto;
use std::ffi::{CString, c_char, c_void};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// First argument that turns the program into the preview helper.
pub const HELPER_ARG: &str = "--ndi-preview";
/// Widest preview picture sent to the screen.
const PREVIEW_WIDTH: usize = 480;
const FRAME_EVERY: Duration = Duration::from_millis(200);
const MAX_RECORD: usize = 4 * 1024 * 1024;

const REC_FRAME: u8 = 1;
const REC_ERROR: u8 = 2;

const FRAME_VIDEO: i32 = 1;
const FOURCC_BGRA: u32 = u32::from_le_bytes(*b"BGRA");
const FOURCC_BGRX: u32 = u32::from_le_bytes(*b"BGRX");
const COLOR_BGRX_BGRA: i32 = 0;
const BANDWIDTH_LOWEST: i32 = 0;

#[repr(C)]
struct Source {
    name: *const c_char,
    url: *const c_char,
}

#[repr(C)]
struct RecvCreate {
    source: Source,
    color_format: i32,
    bandwidth: i32,
    allow_video_fields: bool,
    recv_name: *const c_char,
}

#[repr(C)]
struct VideoFrame {
    xres: i32,
    yres: i32,
    fourcc: u32,
    frame_rate_n: i32,
    frame_rate_d: i32,
    picture_aspect_ratio: f32,
    frame_format_type: i32,
    timecode: i64,
    data: *const u8,
    line_stride: i32,
    metadata: *const c_char,
    timestamp: i64,
}

fn library_file() -> &'static str {
    if cfg!(windows) {
        "Processing.NDI.Lib.x64.dll"
    } else if cfg!(target_os = "macos") {
        "libndi.dylib"
    } else {
        "libndi.so.6"
    }
}

/// Where the installed runtime is, if it is installed. The environment
/// variables are set by the NDI installer on Windows.
pub fn find_runtime() -> Option<PathBuf> {
    let file = library_file();
    let mut places: Vec<PathBuf> = ["NDI_RUNTIME_DIR_V6", "NDI_RUNTIME_DIR_V5"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    if !cfg!(windows) {
        places.push("/usr/local/lib".into());
        places.push("/usr/lib".into());
    }
    places.iter().map(|d| d.join(file)).find(|p| p.is_file())
}

fn record(out: &mut impl Write, kind: u8, payload: &[u8]) -> std::io::Result<()> {
    out.write_all(&[kind])?;
    out.write_all(&(payload.len() as u32).to_le_bytes())?;
    out.write_all(payload)?;
    out.flush()
}

/// BGRA rows to a smaller RGBA picture (nearest pixel). `None` when the
/// numbers do not describe a picture that fits in `data`.
fn shrink(
    data: &[u8],
    w: usize,
    h: usize,
    stride: usize,
    opaque: bool,
) -> Option<(usize, usize, Vec<u8>)> {
    if w == 0 || h == 0 || stride < w * 4 || data.len() < stride * (h - 1) + w * 4 {
        return None;
    }
    let ow = w.min(PREVIEW_WIDTH);
    let oh = (h * ow / w).max(1);
    let mut out = Vec::with_capacity(ow * oh * 4);
    for y in 0..oh {
        let row = &data[(y * h / oh) * stride..];
        for x in 0..ow {
            let p = &row[(x * w / ow) * 4..][..4];
            out.extend_from_slice(&[p[2], p[1], p[0], if opaque { 255 } else { p[3] }]);
        }
    }
    Some((ow, oh, out))
}

fn png_of(w: usize, h: usize, rgba: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::Fast);
    enc.write_header().ok()?.write_image_data(rgba).ok()?;
    Some(out)
}

/// The helper's work: connect to one source and write preview records to `out`
/// until the parent goes away. Call only in the helper process.
pub fn run_helper(
    library: &Path,
    source: &str,
    url: &str,
    out: &mut impl Write,
    stop: &dyn Fn() -> bool,
) -> Result<(), String> {
    let name = CString::new(source).map_err(|_| "Nom de source invalide.".to_owned())?;
    let url = CString::new(url).map_err(|_| "Adresse de source invalide.".to_owned())?;
    let receiver = c"StageBay preview";
    let fail = |e: libloading::Error| format!("Biblioth\u{e8}que NDI inutilisable : {e}");
    // SAFETY: loading and calling a foreign library. The declarations are
    // UNVERIFIED (see the module note); this runs in a disposable process.
    unsafe {
        let lib = libloading::Library::new(library).map_err(fail)?;
        let initialize: libloading::Symbol<unsafe extern "C" fn() -> bool> =
            lib.get(b"NDIlib_initialize\0").map_err(fail)?;
        let destroy: libloading::Symbol<unsafe extern "C" fn()> =
            lib.get(b"NDIlib_destroy\0").map_err(fail)?;
        let create: libloading::Symbol<unsafe extern "C" fn(*const RecvCreate) -> *mut c_void> =
            lib.get(b"NDIlib_recv_create_v3\0").map_err(fail)?;
        let recv_destroy: libloading::Symbol<unsafe extern "C" fn(*mut c_void)> =
            lib.get(b"NDIlib_recv_destroy\0").map_err(fail)?;
        let capture: libloading::Symbol<
            unsafe extern "C" fn(
                *mut c_void,
                *mut VideoFrame,
                *mut c_void,
                *mut c_void,
                u32,
            ) -> i32,
        > = lib.get(b"NDIlib_recv_capture_v3\0").map_err(fail)?;
        let free_video: libloading::Symbol<unsafe extern "C" fn(*mut c_void, *const VideoFrame)> =
            lib.get(b"NDIlib_recv_free_video_v2\0").map_err(fail)?;

        if !initialize() {
            return Err("NDI ne d\u{e9}marre pas sur ce processeur.".into());
        }
        let settings = RecvCreate {
            source: Source {
                name: name.as_ptr(),
                url: url.as_ptr(),
            },
            color_format: COLOR_BGRX_BGRA,
            bandwidth: BANDWIDTH_LOWEST,
            allow_video_fields: false,
            recv_name: receiver.as_ptr(),
        };
        let recv = create(&settings);
        if recv.is_null() {
            destroy();
            return Err("NDI refuse de cr\u{e9}er le r\u{e9}cepteur.".into());
        }
        let mut sent: Option<Instant> = None;
        while !stop() {
            let mut f: VideoFrame = std::mem::zeroed();
            let kind = capture(
                recv,
                &mut f,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                250,
            );
            if kind != FRAME_VIDEO {
                continue;
            }
            let mut picture = None;
            if sent.is_none_or(|t| t.elapsed() >= FRAME_EVERY)
                && !f.data.is_null()
                && (1..=7680).contains(&f.xres)
                && (1..=4320).contains(&f.yres)
                && (f.fourcc == FOURCC_BGRA || f.fourcc == FOURCC_BGRX)
                && f.line_stride >= f.xres * 4
                && f.line_stride <= 7680 * 4 + 256
            {
                let (w, h, stride) = (f.xres as usize, f.yres as usize, f.line_stride as usize);
                let data = std::slice::from_raw_parts(f.data, stride * (h - 1) + w * 4);
                picture = shrink(data, w, h, stride, f.fourcc == FOURCC_BGRX);
            }
            let head = [f.xres, f.yres, f.frame_rate_n, f.frame_rate_d];
            let alpha = u8::from(f.fourcc == FOURCC_BGRA);
            free_video(recv, &f);
            if let Some((w, h, rgba)) = picture
                && let Some(png) = png_of(w, h, &rgba)
            {
                let mut payload = Vec::with_capacity(17 + png.len());
                for v in head {
                    payload.extend_from_slice(&(v.max(0) as u32).to_le_bytes());
                }
                payload.push(alpha);
                payload.extend_from_slice(&png);
                if record(out, REC_FRAME, &payload).is_err() {
                    break;
                }
                sent = Some(Instant::now());
            }
        }
        recv_destroy(recv);
        destroy();
    }
    Ok(())
}

/// Entry point of the helper process: `HELPER_ARG <source> <host:port>`.
/// The parent's closed stdin ends it.
pub fn helper_main(args: &[String]) {
    let mut out = std::io::stdout().lock();
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let g = gone.clone();
    std::thread::spawn(move || {
        let mut sink = [0u8; 64];
        let mut stdin = std::io::stdin();
        while matches!(stdin.read(&mut sink), Ok(n) if n > 0) {}
        g.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let result = match (args.first(), args.get(1), find_runtime()) {
        (Some(source), Some(url), Some(lib)) => run_helper(&lib, source, url, &mut out, &|| {
            gone.load(std::sync::atomic::Ordering::Relaxed)
        }),
        (_, _, None) => Err("NDI n\u{2019}est pas install\u{e9} sur cet ordinateur.".into()),
        _ => Err("Source \u{e0} afficher manquante.".into()),
    };
    if let Err(e) = result {
        let _ = record(&mut out, REC_ERROR, e.as_bytes());
    }
}

/// Read one record written by the helper.
fn read_record(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut head = [0u8; 5];
    r.read_exact(&mut head).ok()?;
    let n = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
    if n > MAX_RECORD {
        return None;
    }
    let mut payload = vec![0; n];
    r.read_exact(&mut payload).ok()?;
    Some((head[0], payload))
}

fn apply(state: &mut NdiPreviewDto, kind: u8, payload: &[u8]) {
    if kind == REC_ERROR {
        state.error = Some(String::from_utf8_lossy(payload).into_owned());
        return;
    }
    if kind != REC_FRAME || payload.len() < 17 {
        return;
    }
    let word =
        |i: usize| u32::from_le_bytes([payload[i], payload[i + 1], payload[i + 2], payload[i + 3]]);
    state.width = word(0);
    state.height = word(4);
    state.rate_num = word(8);
    state.rate_den = word(12);
    state.alpha = payload[16] != 0;
    state.frames += 1;
    use base64::Engine;
    state.png_base64 = base64::engine::general_purpose::STANDARD.encode(&payload[17..]);
}

/// A running preview: the helper process and the latest picture it sent.
pub struct Preview {
    child: Child,
    /// Held so the helper sees it close when this program goes away.
    _stdin: Option<ChildStdin>,
    state: Arc<Mutex<NdiPreviewDto>>,
}

impl Preview {
    /// `program` is this application's own executable.
    pub fn start(program: &Path, source: &str, url: &str) -> Result<Self, String> {
        if source.trim().is_empty() || url.trim().is_empty() {
            return Err("Source \u{e0} afficher manquante.".into());
        }
        let mut child = Command::new(program)
            .args([HELPER_ARG, source, url])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| format!("Aper\u{e7}u impossible : {e}"))?;
        let state = Arc::new(Mutex::new(NdiPreviewDto {
            source: source.to_owned(),
            ..Default::default()
        }));
        if let Some(mut out) = child.stdout.take() {
            let s = state.clone();
            std::thread::spawn(move || {
                while let Some((kind, payload)) = read_record(&mut out) {
                    if let Ok(mut st) = s.lock() {
                        apply(&mut st, kind, &payload);
                    }
                }
            });
        }
        let stdin = child.stdin.take();
        Ok(Self {
            child,
            _stdin: stdin,
            state,
        })
    }

    pub fn status(&mut self) -> NdiPreviewDto {
        let ended = matches!(self.child.try_wait(), Ok(Some(_)));
        let mut st = self.state.lock().map(|s| s.clone()).unwrap_or_default();
        st.running = !ended;
        if ended && st.error.is_none() {
            st.error = Some("L\u{2019}aper\u{e7}u s\u{2019}est arr\u{ea}t\u{e9}.".into());
        }
        st
    }
}

impl Drop for Preview {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(test)]
mod tests;
