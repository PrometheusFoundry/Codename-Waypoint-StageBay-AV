//! FFmpeg: what a file holds, conversion, still pictures and waveforms,
//! implemented for the StageBay media engine. FFmpeg is a separate program; without
//! it these calls say so and the page falls back to the browser's decoder.

use serde_json::{Value, json};
use std::collections::HashMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

pub const MISSING: &str = "FFmpeg was not found. Install FFmpeg, or put ffmpeg and ffprobe in a folder named ffmpeg beside StageBay.";

pub struct Media {
    /// Folders to look in, best first.
    places: Vec<PathBuf>,
    tools: Mutex<Option<(PathBuf, PathBuf)>>,
    /// `Some(None)`: tested, no hardware encoder.
    hw: Mutex<Option<Option<&'static str>>>,
    running: Mutex<HashMap<u32, Arc<Mutex<Child>>>>,
    thumbs: Mutex<()>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) struct Done {
    ok: bool,
    pub(crate) out: Vec<u8>,
    err: String,
}

impl Done {
    fn last_line(&self, otherwise: &str) -> String {
        self.err
            .trim()
            .lines()
            .last()
            .filter(|l| !l.is_empty())
            .unwrap_or(otherwise)
            .into()
    }
}

pub(crate) type Sink<'a> = &'a mut dyn FnMut(&[u8]);

impl Media {
    pub fn new(places: Vec<PathBuf>) -> Self {
        Self {
            places,
            tools: Mutex::default(),
            hw: Mutex::default(),
            running: Mutex::default(),
            thumbs: Mutex::default(),
        }
    }

    /// `ffmpeg` and `ffprobe` from one folder. Looked up again until found, so
    /// installing it does not need a restart.
    fn tools(&self) -> Result<(PathBuf, PathBuf), String> {
        let mut t = lock(&self.tools);
        if t.is_none() {
            let exe = std::env::consts::EXE_SUFFIX;
            let path = std::env::var_os("PATH").unwrap_or_default();
            *t = self
                .places
                .iter()
                .cloned()
                .chain(std::env::split_paths(&path).filter(|p| p.is_absolute()))
                .map(|d| {
                    (
                        d.join(format!("ffmpeg{exe}")),
                        d.join(format!("ffprobe{exe}")),
                    )
                })
                .find(|(a, b)| a.is_file() && b.is_file());
        }
        t.clone().ok_or_else(|| MISSING.into())
    }

    pub fn available(&self) -> bool {
        self.tools().is_ok()
    }

    /// Runs a tool to its end. `on_out` sees its output as it arrives; without
    /// it the output is collected.
    pub(crate) fn run(
        &self,
        tool: &Path,
        args: &[String],
        limit: Option<Duration>,
        mut on_out: Option<Sink<'_>>,
    ) -> Result<Done, String> {
        let mut c = Command::new(tool);
        c.args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            c.creation_flags(0x0800_0000); // no console window
        }
        let mut child = c.spawn().map_err(|e| e.to_string())?;
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let id = child.id();
        let child = Arc::new(Mutex::new(child));
        lock(&self.running).insert(id, child.clone());
        let err = std::thread::spawn(move || {
            let mut e = Vec::new();
            if let Some(mut s) = stderr {
                let _ = s.read_to_end(&mut e);
            }
            String::from_utf8_lossy(&e).into_owned()
        });
        if let Some(limit) = limit {
            let child = Arc::downgrade(&child);
            let end = Instant::now() + limit;
            std::thread::spawn(move || {
                while let Some(c) = child.upgrade() {
                    if Instant::now() > end {
                        let _ = lock(&c).kill();
                        return;
                    }
                    drop(c);
                    std::thread::sleep(Duration::from_millis(200));
                }
            });
        }
        let mut out = Vec::new();
        if let Some(mut s) = stdout {
            let mut buf = vec![0; 256 * 1024];
            while let Ok(n @ 1..) = s.read(&mut buf) {
                match &mut on_out {
                    Some(f) => f(&buf[..n]),
                    None => out.extend_from_slice(&buf[..n]),
                }
            }
        }
        // Output is closed, so the program is ending: this does not block a kill for long.
        let status = lock(&child).wait();
        lock(&self.running).remove(&id);
        Ok(Done {
            ok: status.is_ok_and(|s| s.success()),
            out,
            err: err.join().unwrap_or_default(),
        })
    }

    /// StageBay is closing: conversions stop with it.
    pub fn stop_all(&self) {
        for c in lock(&self.running).values() {
            let _ = lock(c).kill();
        }
    }

    pub fn probe(&self, file: &str) -> Value {
        let r = self.tools().and_then(|(_, probe)| {
            let args = strings(&[
                "-v",
                "error",
                "-print_format",
                "json",
                "-show_format",
                "-show_streams",
                file,
            ]);
            self.run(&probe, &args, Some(Duration::from_secs(30)), None)
        });
        match r {
            Err(e) => json!({ "ok": false, "error": e }),
            Ok(d) if !d.ok => {
                json!({ "ok": false, "error": d.last_line("FFprobe could not read this file") })
            }
            Ok(d) => match serde_json::from_slice(&d.out) {
                Ok(j) => describe(&j),
                Err(e) => json!({ "ok": false, "error": e.to_string() }),
            },
        }
    }

    /// The first hardware H.264 encoder that really works on this computer.
    pub fn hardware(&self) -> Option<&'static str> {
        let mut hw = lock(&self.hw);
        if let Some(h) = *hw {
            return h;
        }
        let (ffmpeg, _) = self.tools().ok()?;
        let list: &[&'static str] = if cfg!(target_os = "macos") {
            &["h264_videotoolbox"]
        } else {
            &["h264_qsv", "h264_nvenc", "h264_amf"]
        };
        let found = list.iter().copied().find(|enc| {
            let args = strings(&[
                "-hide_banner",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=1280x720:rate=30:duration=0.5",
                "-c:v",
                enc,
                "-f",
                "null",
                "-",
            ]);
            self.run(&ffmpeg, &args, Some(Duration::from_secs(20)), None)
                .is_ok_and(|d| d.ok)
        });
        *hw = Some(found);
        found
    }

    /// One conversion. When FFmpeg fails, it is tried again without what is
    /// likely to have caused it: the audio track, the merge of two mono
    /// tracks, then the hardware encoder.
    pub fn convert(&self, job: &Value, logs: &Path, progress: &mut dyn FnMut(f64)) -> Value {
        let fail = |e: String| json!({ "ok": false, "error": e, "log": "" });
        let (ffmpeg, _) = match self.tools() {
            Ok(t) => t,
            Err(e) => return fail(e),
        };
        let mut job = job.clone();
        let (input, output) = (text(&job, "input"), PathBuf::from(text(&job, "output")));
        if output.as_os_str().is_empty() || Path::new(&input) == output {
            return fail("The converted file needs a name of its own".into());
        }
        if let Some(Err(e)) = output.parent().map(fs::create_dir_all) {
            return fail(e.to_string());
        }
        let ext = output
            .extension()
            .map(|e| e.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut part = output.clone().into_os_string();
        part.push(format!(".part.{ext}"));
        let part = PathBuf::from(part);
        let encodes = job["video"] == "encode";
        if on(&job, "keepAlpha") || on(&job, "flattenAlpha") {
            job["premultiplied"] = json!(self.premultiplied(&ffmpeg, &job));
            job["alphaMode"] = json!(self.marks_alpha(&ffmpeg));
        }
        let mut hardware = if encodes && !on(&job, "keepAlpha") {
            self.hardware()
        } else {
            None
        };
        let duration = job["duration"].as_f64().unwrap_or(0.0);
        let smaller = (encodes && shrink(&job) < 1.0 && !job["maxHeight"].is_number())
            .then_some("larger than 4K, so the converted copy is smaller than the original");
        let mut note = None;
        loop {
            let mut args = convert_args(&job, hardware);
            args.push(part.to_string_lossy().into_owned());
            let mut seen = |b: &[u8]| {
                let t = String::from_utf8_lossy(b);
                let us = t.lines().rev().find_map(|l| {
                    l.strip_prefix("out_time_us=")
                        .and_then(|n| n.trim().parse::<f64>().ok())
                });
                if let Some(us) = us
                    && duration > 0.0
                {
                    progress((us / 1e6 / duration).clamp(0.0, 1.0));
                }
            };
            let d = match self.run(&ffmpeg, &args, None, Some(&mut seen)) {
                Ok(d) => d,
                Err(e) => return fail(e),
            };
            if d.ok {
                if let Err(e) = fs::rename(&part, &output) {
                    return fail(e.to_string());
                }
                let encoder = hardware.unwrap_or(if encodes { "libx264" } else { "copy" });
                let mut r =
                    json!({ "ok": true, "output": output.to_string_lossy(), "encoder": encoder });
                let notes: Vec<&str> = [note, smaller].into_iter().flatten().collect();
                if !notes.is_empty() {
                    r["note"] = json!(notes.join("; "));
                }
                return r;
            }
            let _ = fs::remove_file(&part);
            let e = d.err.to_lowercase();
            let has = |l: &[&str]| l.iter().any(|t| e.contains(t));
            let no_sound = has(&[
                "no packets",
                "does not contain any stream",
                "invalid data found when processing input",
            ]) && !has(&[
                "error while filtering",
                "swscaler",
                "could not open encoder",
            ]);
            if no_sound && job["audio"].is_string() && !on(&job, "audioOnly") {
                job["audio"] = Value::Null;
                job["mergeMono"] = json!(false);
                note = Some("the audio track was empty or unreadable — converted without audio");
            } else if on(&job, "hdr") && !on(&job, "untagged") && e.contains("no path between") {
                // The file says HDR, its pictures do not say which.
                job["untagged"] = json!(true);
            } else if on(&job, "mergeMono") {
                job["mergeMono"] = json!(false);
            } else if hardware.is_some() {
                hardware = None;
            } else {
                let name: String = Path::new(&input)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .chars()
                    .map(|c| {
                        if c.is_ascii_alphanumeric() || "._-".contains(c) {
                            c
                        } else {
                            '_'
                        }
                    })
                    .collect();
                let log = logs.join(format!("{name}-convert.log"));
                let _ = fs::create_dir_all(logs);
                let kept = fs::write(&log, format!("ffmpeg {args:?}\n\n{}", d.err)).is_ok();
                return json!({
                    "ok": false,
                    "error": if out_of_memory(&d.err) {
                        "This computer ran out of memory. Close other programs and convert it again.".into()
                    } else {
                        d.last_line("FFmpeg stopped")
                    },
                    "log": if kept { log.to_string_lossy().into_owned() } else { String::new() },
                });
            }
        }
    }

    /// Newer FFmpeg versions take every picture for straight unless it is marked
    /// as premultiplied, and `unpremultiply` then changes nothing. Older ones
    /// do not know the mark and refuse it.
    fn marks_alpha(&self, ffmpeg: &Path) -> bool {
        let mut seen = Vec::new();
        let mut keep = |b: &[u8]| seen.extend_from_slice(b);
        let args = strings(&["-hide_banner", "-h", "filter=setparams"]);
        let done = self.run(
            ffmpeg,
            &args,
            Some(Duration::from_secs(20)),
            Some(&mut keep),
        );
        done.is_ok() && String::from_utf8_lossy(&seen).contains("alpha_mode")
    }

    fn premultiplied(&self, ffmpeg: &Path, job: &Value) -> bool {
        let every = (job["duration"].as_f64().unwrap_or(0.0) / 24.0).max(0.04);
        let mut args = strings(&["-hide_banner", "-loglevel", "error"]);
        args.extend(alpha_decoder(job));
        args.extend(strings(&[
            "-i",
            &text(job, "input"),
            "-an",
            "-vf",
            &format!("fps=1/{every},scale=192:-2:flags=neighbor,format=rgba"),
            "-frames:v",
            "24",
            "-f",
            "rawvideo",
            "-",
        ]));
        let mut seen = Vec::new();
        let mut keep = |b: &[u8]| seen.extend_from_slice(b);
        let done = self.run(
            ffmpeg,
            &args,
            Some(Duration::from_secs(120)),
            Some(&mut keep),
        );
        done.is_ok_and(|d| d.ok) && is_premultiplied(&seen)
    }

    /// Waveform: lowest and highest sample of each short slice, while FFmpeg
    /// decodes. Memory stays small however long the file is.
    pub fn peaks(&self, file: &str, info: &Value, progress: &mut dyn FnMut(f64)) -> Value {
        let a = &info["audio"];
        if !a.is_object() {
            return json!({ "error": "No audio track to draw" });
        }
        let (ffmpeg, _) = match self.tools() {
            Ok(t) => t,
            Err(e) => return json!({ "error": e }),
        };
        let rate = a["sampleRate"]
            .as_f64()
            .filter(|r| *r > 0.0)
            .unwrap_or(48000.0);
        let chans = a["channels"].as_u64().unwrap_or(2).clamp(1, 2) as usize;
        let mut fold = Fold::new(rate, chans, info["duration"].as_f64().unwrap_or(0.0));
        let args = strings(&[
            "-hide_banner",
            "-v",
            "error",
            "-i",
            file,
            "-map",
            "0:a:0",
            "-vn",
            "-ac",
            &chans.to_string(),
            "-f",
            "f32le",
            "-",
        ]);
        let mut last = -1;
        let mut seen = |b: &[u8]| {
            fold.add(b);
            let pct = (fold.progress() * 100.0) as i32;
            if pct != last {
                last = pct;
                progress(f64::from(pct) / 100.0);
            }
        };
        match self.run(&ffmpeg, &args, None, Some(&mut seen)) {
            Err(e) => json!({ "error": e }),
            Ok(d) if fold.frame == 0 => {
                json!({ "error": if d.ok { "No audio track to draw".into() } else { d.last_line("FFmpeg failed") } })
            }
            Ok(_) => fold.finish(),
        }
    }

    /// One still picture, 320 wide. One at a time, so that it stays light.
    pub fn thumb(&self, file: &str, out: &Path, at: f64) -> bool {
        let _one = lock(&self.thumbs);
        if out.is_file() {
            return true;
        }
        let Ok((ffmpeg, _)) = self.tools() else {
            return false;
        };
        let part = out.with_extension("part.jpg");
        if let Some(d) = out.parent() {
            let _ = fs::create_dir_all(d);
        }
        // Past the end of a short file: try its first picture.
        [at.max(0.0), 0.0].iter().any(|at| {
            let args = strings(&[
                "-hide_banner",
                "-loglevel",
                "error",
                "-y",
                "-ss",
                &at.to_string(),
                "-i",
                file,
                "-frames:v",
                "1",
                "-an",
                "-vf",
                "scale=320:-2:flags=bilinear",
                "-q:v",
                "5",
                &part.to_string_lossy(),
            ]);
            let done = self
                .run(&ffmpeg, &args, Some(Duration::from_secs(20)), None)
                .is_ok_and(|d| d.ok);
            (done && fs::rename(&part, out).is_ok()) || {
                let _ = fs::remove_file(&part);
                false
            }
        })
    }
}

fn strings(l: &[&str]) -> Vec<String> {
    l.iter().map(|s| (*s).to_string()).collect()
}
fn text(v: &Value, k: &str) -> String {
    v[k].as_str().unwrap_or("").into()
}
fn on(v: &Value, k: &str) -> bool {
    v[k] == true
}
/// FFprobe writes many numbers as text.
fn number(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
        .unwrap_or(0.0)
}
fn rounded(v: f64, steps: f64) -> f64 {
    (v * steps).round() / steps
}
fn ratio(v: &Value, sep: char) -> f64 {
    let pair = v.as_str().and_then(|s| s.split_once(sep));
    let (Some(n), Some(d)) = (
        pair.and_then(|p| p.0.parse::<f64>().ok()),
        pair.and_then(|p| p.1.parse::<f64>().ok()),
    ) else {
        return 0.0;
    };
    if d == 0.0 { 0.0 } else { n / d }
}

/// FFprobe's report in the shape Media Tools reads.
fn describe(j: &Value) -> Value {
    let streams: Vec<&Value> = j["streams"].as_array().into_iter().flatten().collect();
    // A track listed first may be an empty placeholder.
    let has_data = |s: &&&Value| {
        s["nb_frames"].is_null() || s["nb_frames"] == "N/A" || number(&s["nb_frames"]) > 0.0
    };
    let videos: Vec<&Value> = streams
        .iter()
        .copied()
        .filter(|s| {
            s["codec_type"] == "video"
                && s["disposition"]["attached_pic"].as_i64().unwrap_or(0) == 0
        })
        .collect();
    let v = videos.iter().find(has_data).or(videos.first()).copied();
    let audios: Vec<&Value> = streams
        .iter()
        .filter(|s| s["codec_type"] == "audio")
        .filter(has_data)
        .copied()
        .collect();
    let video = v.map_or(Value::Null, |v| {
        let (fps, base) = (ratio(&v["avg_frame_rate"], '/'), ratio(&v["r_frame_rate"], '/'));
        // A raw DV stream claims 60000 pictures a second.
        let fps = if fps > 300.0 && base > 0.0 && base <= 300.0 { base } else { fps };
        let (pix, codec, transfer) = (text(v, "pix_fmt"), text(v, "codec_name"), text(v, "color_transfer"));
        let tags = &v["tags"];
        let alpha_tag = ["alpha_mode", "ALPHA_MODE"].iter().any(|k| tags[*k] == "1" || tags[*k] == 1);
        let alpha_pix = ["yuva", "rgba", "argb", "bgra", "abgr", "gbrap", "ya8", "ya16"].iter().any(|p| pix.starts_with(p));
        let shape = ratio(&v["sample_aspect_ratio"], ':');
        let sar = if shape > 0.2 && shape < 5.0 { rounded(shape, 10000.0) } else { 1.0 };
        let turn = v["side_data_list"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|d| !d["rotation"].is_null())
            .map_or_else(|| number(&tags["rotate"]), |d| number(&d["rotation"]));
        let rotated = (turn.abs() as i64) % 180 == 90;
        let (w, h) = (number(&v["width"]), number(&v["height"]));
        let dar = if h == 0.0 { 0.0 } else { w * sar / h };
        let dar = if rotated && dar > 0.0 { 1.0 / dar } else { dar };
        json!({
            "index": v["index"], "codec": codec, "profile": text(v, "profile"), "pix": pix,
            "width": v["width"], "height": v["height"], "fps": rounded(fps, 1000.0), "tag": v["codec_tag_string"],
            "alpha": alpha_pix || alpha_tag,
            "interlaced": (["tt", "bb", "tb", "bt"].contains(&text(v, "field_order").as_str())),
            "hdr": (["smpte2084", "arib-std-b67"].contains(&transfer.as_str())),
            // Phones and screen recordings: the base rate is far from the average.
            "vfr": fps > 0.0 && base > 0.0 && (base - fps).abs() / fps > 0.05 && !["vp8", "vp9", "av1"].contains(&codec.as_str()),
            "transfer": transfer, "matrix": text(v, "color_space"), "fieldOrder": text(v, "field_order"),
            "sar": sar, "rotation": if rotated { 90 } else { 0 }, "dar": rounded(dar, 1000.0),
        })
    });
    let track = |i: usize, a: &Value| {
        json!({
            "track": i, "title": text(&a["tags"], "title"), "language": text(&a["tags"], "language"),
            "index": a["index"], "codec": a["codec_name"], "sampleRate": number(&a["sample_rate"]) as u64,
            "channels": a["channels"].as_u64().unwrap_or(0), "layout": text(a, "channel_layout"), "tracks": audios.len(),
            "monoPair": audios.len() >= 2 && audios[..2].iter().all(|a| a["channels"] == 1),
        })
    };
    let tracks: Vec<Value> = audios
        .iter()
        .enumerate()
        .map(|(i, a)| track(i, a))
        .collect();
    let audio = tracks.first().cloned().unwrap_or(Value::Null);
    json!({
        "ok": true, "container": text(&j["format"], "format_name"), "duration": number(&j["format"]["duration"]),
        "size": number(&j["format"]["size"]) as u64, "video": video, "audio": audio, "audioTracks": tracks,
    })
}

const HDR_TO_SDR: &str = "zscale=t=linear:npl=100,format=gbrpf32le,zscale=p=bt709,tonemap=tonemap=hable:desat=0,zscale=t=bt709:m=bt709:r=tv,format=yuv420p";

/// FFmpeg ends such a report with a line that says nothing about memory.
fn out_of_memory(err: &str) -> bool {
    let e = err.to_lowercase();
    e.contains("cannot allocate memory") || (e.contains("malloc of size") && e.contains("failed"))
}

/// The largest picture a conversion makes, in pixels: a DCI 4K frame, or a wide
/// LED strip with as many. Beyond it, H.264 has no hardware decoder, and turning
/// one 8K HDR film to SDR takes more than 7 GB of memory.
const MAX_PIXELS: f64 = 4096.0 * 2304.0;

/// How much the picture is made smaller before anything else is done to it.
fn shrink(job: &Value) -> f64 {
    let n = |k: &str| job[k].as_f64().unwrap_or(0.0);
    let (pixels, max, height) = (n("dispW") * n("dispH"), n("maxHeight"), n("height"));
    let mut k = 1.0_f64;
    if pixels > MAX_PIXELS {
        // 8K becomes exactly 4K, not the odd size the limit alone would give.
        let fit = (MAX_PIXELS / pixels).sqrt();
        k = [0.5, 0.25]
            .into_iter()
            .find(|h| *h <= fit && *h > fit * 0.8)
            .unwrap_or(fit);
    }
    if max > 0.0 && height > max {
        k = k.min(max / height);
    }
    k
}

fn filters(job: &Value) -> Vec<String> {
    let n = |k: &str| job[k].as_f64().unwrap_or(0.0);
    let mut f = Vec::new();
    // Capture cards write colour tags the scaler refuses: set the usual ones.
    // The film's own YUV matrix stays when it is a usual one. Without a tag, SD
    // size means BT.601, but an LED strip is HD even when it is low.
    // Not for HDR, whose conversion needs the real tags.
    if !on(job, "hdr") {
        let own = text(job, "matrix");
        let sd = n("height") > 0.0 && n("height") <= 576.0 && n("width") < 1280.0;
        let matrix = match own.as_str() {
            "bt709" | "smpte170m" | "bt470bg" => own.as_str(),
            _ if sd => "smpte170m",
            _ => "bt709",
        };
        f.push(format!(
            "setparams=color_primaries=bt709:color_trc=bt709:colorspace={matrix}"
        ));
    }
    if on(job, "deinterlace") {
        f.push("bwdif=mode=send_frame:parity=auto:deint=all".into());
    }
    // First, so that the slow and heavy steps below work on the smaller picture.
    let k = shrink(job);
    if k < 1.0 {
        // A factor, not a height: FFmpeg has already turned a portrait film upright.
        f.push(format!(
            "scale=2*round(iw*{k}/2):2*round(ih*{k}/2):flags=lanczos"
        ));
    }
    if on(job, "hdr") {
        if on(job, "untagged") {
            let t = match text(job, "transfer").as_str() {
                "arib-std-b67" => "arib-std-b67",
                _ => "smpte2084",
            };
            f.push(format!(
                "setparams=color_primaries=bt2020:color_trc={t}:colorspace=bt2020nc"
            ));
        }
        f.push(HDR_TO_SDR.into());
    }
    // Black shows through where the film is transparent. A premultiplied film already has it mixed in.
    if on(job, "flattenAlpha") && !on(job, "premultiplied") {
        f.push("premultiply=inplace=1".into());
    }
    // The WebM copy holds plain colours: the page mixes them with what is below.
    if on(job, "keepAlpha") && on(job, "premultiplied") {
        if on(job, "alphaMode") {
            f.push("setparams=alpha_mode=premultiplied".into());
        }
        f.push("format=gbrap,unpremultiply=inplace=1".into());
    }
    let sar = n("sar");
    if sar > 0.0 && (sar - 1.0).abs() > 0.01 {
        f.push(format!(
            "scale=w=2*round(iw*{sar}/2):h=ih:flags=lanczos,setsar=1"
        ));
    }
    let (dw, dh) = (n("dispW") * k, n("dispH") * k);
    if dw > 0.0 && dh > 0.0 {
        // The same 16:9 frame for all three ways of filling it.
        let even = |x: f64| ((x / 2.0).round() * 2.0).max(2.0) as u64;
        let ar = dw / dh;
        let (w, h) = if (1.0..16.0 / 9.0).contains(&ar) {
            (even(dh * 16.0 / 9.0), even(dh))
        } else {
            (even(dw.max(dh)), even(dw.max(dh) * 9.0 / 16.0))
        };
        match job["shape"].as_str() {
            Some("pad") => f.push(format!("scale={w}:{h}:force_original_aspect_ratio=decrease:flags=lanczos,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black,setsar=1")),
            Some("crop") => f.push(format!("scale={w}:{h}:force_original_aspect_ratio=increase:flags=lanczos,crop={w}:{h},setsar=1")),
            Some("stretch") => f.push(format!("scale={w}:{h}:flags=lanczos,setsar=1")),
            _ => {}
        }
    }
    let max = n("maxHeight");
    if max > 0.0 && n("height") > max {
        f.push(format!("scale=-2:{max}:flags=lanczos"));
    }
    f
}

fn encoder_args(hw: Option<&str>, height: f64) -> &'static [&'static str] {
    match hw {
        Some("h264_qsv") => &[
            "-c:v",
            "h264_qsv",
            "-preset",
            "slow",
            "-global_quality",
            "20",
            "-look_ahead",
            "0",
            "-pix_fmt",
            "nv12",
        ],
        Some("h264_nvenc") => &[
            "-c:v",
            "h264_nvenc",
            "-preset",
            "p5",
            "-cq",
            "19",
            "-pix_fmt",
            "yuv420p",
        ],
        Some("h264_videotoolbox") => &[
            "-c:v",
            "h264_videotoolbox",
            "-q:v",
            "70",
            "-pix_fmt",
            "yuv420p",
        ],
        Some("h264_amf") => &[
            "-c:v", "h264_amf", "-quality", "quality", "-rc", "cqp", "-qp_i", "18", "-qp_p", "20",
            "-pix_fmt", "yuv420p",
        ],
        _ if height > 1200.0 => &[
            "-c:v", "libx264", "-preset", "faster", "-crf", "18", "-pix_fmt", "yuv420p",
        ],
        _ => &[
            "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p",
        ],
    }
}

fn alpha_decoder(job: &Value) -> Vec<String> {
    match text(job, "vcodec").as_str() {
        "vp9" => strings(&["-c:v", "libvpx-vp9"]),
        "vp8" => strings(&["-c:v", "libvpx"]),
        _ => vec![],
    }
}

/// AAC knows only these sample rates. Anything else gets the next best one.
fn aac_rate(rate: &str) -> &str {
    match rate.parse().unwrap_or(0) {
        96000 | 88200 | 64000 | 48000 | 44100 | 32000 | 24000 | 22050 | 16000 | 12000 | 11025
        | 8000 => rate,
        r if r > 96000 => "96000",
        _ => "48000",
    }
}

/// Looks at small RGBA pictures of a film: is the colour already mixed with
/// black (premultiplied)? Then no colour is ever brighter than its alpha.
fn is_premultiplied(rgba: &[u8]) -> bool {
    let (mut partial, mut over, mut near) = (0_usize, 0_usize, 0_usize);
    for p in rgba.chunks_exact(4) {
        let (c, a) = (i32::from(p[0].max(p[1]).max(p[2])), i32::from(p[3]));
        if !(16..=239).contains(&a) {
            continue;
        }
        partial += 1;
        over += usize::from(c > a + 12);
        near += usize::from(2 * c > a);
    }
    // Shadows are dark in both kinds: without colour near its limit there is no proof.
    partial >= 20 && over * 200 <= partial && near * 100 >= partial
}

/// Everything but the output file.
fn convert_args(job: &Value, hw: Option<&str>) -> Vec<String> {
    let mut args = strings(&["-hide_banner", "-loglevel", "error", "-y"]);
    let mut add = |l: &[&str]| args.extend(strings(l));
    if on(job, "image") {
        add(&["-i", &text(job, "input"), "-frames:v", "1", "-update", "1"]);
        return args;
    }
    let (audio, video, vcodec) = (
        job["audio"].as_str(),
        job["video"].as_str(),
        text(job, "vcodec"),
    );
    let only_audio = on(job, "audioOnly");
    let height = job["height"].as_f64().filter(|h| *h > 0.0);
    let rate = job["sampleRate"]
        .as_u64()
        .filter(|r| *r > 0)
        .map(|r| r.to_string());
    // Only libvpx keeps the transparency of VP8 and VP9 when it decodes.
    if on(job, "keepAlpha") || on(job, "flattenAlpha") {
        args.extend(alpha_decoder(job));
    }
    let mut add = |l: &[&str]| args.extend(strings(l));
    add(&["-i", &text(job, "input")]);
    let track = |k: &str, first: &str| {
        job[k]
            .as_u64()
            .map_or_else(|| first.to_string(), |i| format!("0:{i}"))
    };
    if on(job, "mergeMono") && audio.is_some() {
        add(&[
            "-filter_complex",
            "[0:a:0][0:a:1]amerge=inputs=2[spa]",
            "-map",
            "0:v:0?",
            "-map",
            "[spa]",
        ]);
    } else {
        if !only_audio {
            add(&["-map", &track("vIndex", "0:v:0?")]);
        }
        if audio.is_some() || only_audio {
            add(&["-map", &track("aIndex", "0:a:0?")]);
        }
    }
    add(&[
        "-max_muxing_queue_size",
        "4096",
        "-sn",
        "-dn",
        "-map_metadata",
        "-1",
    ]);
    let filter = filters(job).join(",");
    let cfr = job["cfr"]
        .as_f64()
        .filter(|f| *f > 0.0)
        .map(|f| f.to_string());
    let shape = |add: &mut dyn FnMut(&[&str])| {
        if !filter.is_empty() {
            add(&["-vf", &filter]);
        }
        if let Some(f) = &cfr {
            add(&["-fps_mode", "cfr", "-r", f]);
        }
    };
    if only_audio {
        add(&["-vn", "-c:a", "pcm_s24le"]);
        if let Some(r) = &rate {
            add(&["-ar", r]);
        }
    } else if on(job, "keepAlpha") {
        shape(&mut add);
        let crf = if height.unwrap_or(0.0) > 1200.0 {
            "30"
        } else {
            "26"
        };
        add(&[
            "-c:v",
            "libvpx-vp9",
            "-pix_fmt",
            "yuva420p",
            "-b:v",
            "0",
            "-crf",
            crf,
            "-row-mt",
            "1",
            "-deadline",
            "good",
            "-cpu-used",
            "4",
            "-auto-alt-ref",
            "0",
        ]);
        if audio.is_some() {
            add(&["-c:a", "libopus", "-b:a", "256k", "-ar", "48000"]);
        }
    } else {
        match video {
            Some("copy") => add(&["-c:v", "copy"]),
            Some("encode") => {
                shape(&mut add);
                let max = job["maxHeight"]
                    .as_f64()
                    .filter(|m| *m > 0.0)
                    .unwrap_or(99999.0);
                let h = height.unwrap_or(1080.0) * shrink(job);
                add(encoder_args(hw, h.min(max)));
            }
            _ => {}
        }
        match audio {
            Some("copy") => add(&["-c:a", "copy"]),
            Some("encode") => {
                add(&["-c:a", "aac", "-b:a", "320k"]);
                if let Some(r) = &rate {
                    add(&["-ar", aac_rate(r)]);
                }
            }
            _ => {}
        }
        add(&["-movflags", "+faststart"]);
        if video == Some("copy") && (vcodec.contains("hevc") || vcodec.contains("h265")) {
            add(&["-tag:v", "hvc1"]);
        }
    }
    add(&["-progress", "pipe:1", "-nostats"]);
    args
}

/// Folds 32-bit samples into lowest and highest per slice.
struct Fold {
    chans: usize,
    sample_rate: f64,
    duration: f64,
    rate: f64,
    n: usize,
    out: Vec<Vec<u8>>,
    lo: [f32; 2],
    hi: [f32; 2],
    frame: u64,
    bucket: usize,
    edge: f64,
    carry: Vec<u8>,
}

impl Fold {
    fn new(sample_rate: f64, chans: usize, duration: f64) -> Self {
        let rate = (200_000.0 / duration.max(0.001)).min(100.0);
        let n = ((duration * rate).ceil() as usize).max(1);
        Self {
            chans,
            sample_rate,
            duration,
            rate,
            n,
            out: vec![vec![0; n * 2]; chans],
            lo: [0.0; 2],
            hi: [0.0; 2],
            frame: 0,
            bucket: 0,
            edge: sample_rate / rate,
            carry: Vec::new(),
        }
    }
    fn progress(&self) -> f64 {
        if self.duration > 0.0 {
            (self.frame as f64 / self.sample_rate / self.duration).min(1.0)
        } else {
            0.0
        }
    }
    fn add(&mut self, bytes: &[u8]) {
        let mut all = std::mem::take(&mut self.carry);
        all.extend_from_slice(bytes);
        let frames = all.chunks_exact(4 * self.chans);
        self.carry = frames.remainder().to_vec();
        for f in frames {
            for (c, s) in f.chunks_exact(4).enumerate() {
                let v = f32::from_le_bytes([s[0], s[1], s[2], s[3]]);
                self.lo[c] = self.lo[c].min(v);
                self.hi[c] = self.hi[c].max(v);
            }
            self.frame += 1;
            if self.frame as f64 >= self.edge {
                self.flush();
            }
        }
    }
    fn flush(&mut self) {
        if self.bucket < self.n {
            let byte = |v: f32| (v * 127.0).round().clamp(-127.0, 127.0) as i8 as u8;
            for c in 0..self.chans {
                self.out[c][self.bucket * 2] = byte(self.lo[c]);
                self.out[c][self.bucket * 2 + 1] = byte(self.hi[c]);
            }
        }
        self.lo = [0.0; 2];
        self.hi = [0.0; 2];
        self.bucket += 1;
        self.edge = (self.bucket + 1) as f64 * self.sample_rate / self.rate;
    }
    fn finish(mut self) -> Value {
        if self.bucket < self.n {
            self.flush();
        }
        let duration = if self.duration > 0.0 {
            self.duration
        } else {
            self.frame as f64 / self.sample_rate
        };
        json!({ "duration": duration, "rate": self.rate, "n": self.n, "ch": self.out.iter().map(|c| base64(c)).collect::<Vec<_>>(), "source": "ffmpeg" })
    }
}

fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = Vec::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = c.iter().fold(0u32, |n, b| n << 8 | u32::from(*b)) << (8 * (3 - c.len()));
        let four = [18, 12, 6, 0].map(|s| T[(n >> s & 63) as usize]);
        let _ = out.write_all(&four[..=c.len()]);
        out.resize(out.len() + 3 - c.len(), b'=');
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp;

    #[test]
    fn base64_padding() {
        assert_eq!(
            ["", "f", "fo", "foo", "foob"].map(|s| base64(s.as_bytes())),
            ["", "Zg==", "Zm8=", "Zm9v", "Zm9vYg=="]
        );
    }

    #[test]
    fn peaks_fold_whatever_the_chunks() {
        // 1 s at 1000 Hz, mono, 100 slices of 10 samples; the third slice peaks.
        let mut s = vec![0f32; 1000];
        (s[25], s[26]) = (1.0, -0.5);
        let bytes: Vec<u8> = s.iter().flat_map(|v| v.to_le_bytes()).collect();
        let mut f = Fold::new(1000.0, 1, 1.0);
        bytes.chunks(7).for_each(|c| f.add(c));
        assert_eq!((f.n, f.bucket, f.frame), (100, 100, 1000));
        assert_eq!(
            (f.out[0][4] as i8, f.out[0][5] as i8, f.out[0][6]),
            (-64, 127, 0)
        );
    }

    #[test]
    fn a_probe_report_becomes_what_media_tools_reads() {
        let v = describe(
            &json!({ "format": { "format_name": "mov", "duration": "10.5", "size": "99" }, "streams": [
            { "codec_type": "video", "index": 0, "nb_frames": "0" },
            { "codec_type": "video", "index": 1, "codec_name": "prores", "pix_fmt": "yuva444p10le", "width": 720, "height": 480, "avg_frame_rate": "30000/1001", "r_frame_rate": "30000/1001", "field_order": "bb", "sample_aspect_ratio": "8:9", "side_data_list": [{ "rotation": -90 }] },
            { "codec_type": "audio", "index": 2, "codec_name": "pcm_s16le", "sample_rate": "48000", "channels": 1 },
            { "codec_type": "audio", "index": 3, "codec_name": "pcm_s16le", "sample_rate": "48000", "channels": 1 } ] }),
        );
        assert_eq!(
            (v["duration"].as_f64(), v["size"].as_u64()),
            (Some(10.5), Some(99))
        );
        let p = &v["video"];
        assert_eq!(
            (
                p["index"].as_i64(),
                p["fps"].as_f64(),
                p["sar"].as_f64(),
                p["dar"].as_f64()
            ),
            (Some(1), Some(29.97), Some(0.8889), Some(0.75))
        );
        assert_eq!(
            [&p["alpha"], &p["interlaced"], &p["hdr"], &p["vfr"]],
            [&json!(true), &json!(true), &json!(false), &json!(false)]
        );
        assert_eq!(
            (&v["audio"]["monoPair"], v["audio"]["tracks"].as_u64()),
            (&json!(true), Some(2))
        );
    }

    #[test]
    fn conversion_arguments() {
        let line = |j: Value, hw| convert_args(&j, hw).join(" ");
        let a = line(
            json!({ "input": "a.mov", "video": "encode", "audio": "encode", "sampleRate": 48000, "height": 2160, "vIndex": 1, "shape": "pad", "dispW": 1440, "dispH": 1080, "cfr": 29.97 }),
            None,
        );
        for part in [
            "-map 0:1 -map 0:a:0?",
            "pad=1920:1080",
            "-r 29.97",
            "-preset faster",
            "-ar 48000",
            "+faststart",
        ] {
            assert!(a.contains(part), "{part} in {a}");
        }
        assert!(
            line(
                json!({ "input": "a.mkv", "video": "copy", "audio": null, "vcodec": "hevc" }),
                None
            )
            .contains("-c:v copy -movflags +faststart -tag:v hvc1")
        );
        assert!(
            line(
                json!({ "input": "a", "audioOnly": true, "audio": "encode" }),
                None
            )
            .contains("-vn -c:a pcm_s24le")
        );
        assert!(
            line(
                json!({ "input": "a", "video": "encode" }),
                Some("h264_nvenc")
            )
            .contains("h264_nvenc")
        );
    }

    #[test]
    fn odd_sources() {
        let v = describe(&json!({ "format": {}, "streams": [
            { "index": 0, "codec_type": "video", "codec_name": "dvvideo", "width": 720, "height": 576, "avg_frame_rate": "60000/1", "r_frame_rate": "25/1" },
            { "index": 1, "codec_type": "audio", "codec_name": "aac", "channels": 2 },
            { "index": 2, "codec_type": "audio", "codec_name": "aac", "channels": 6, "tags": { "language": "fra" } },
        ] }));
        assert_eq!(
            (v["video"]["fps"].as_f64(), &v["video"]["vfr"]),
            (Some(25.0), &json!(false))
        );
        assert_eq!(
            (
                &v["audioTracks"][1]["index"],
                &v["audioTracks"][1]["language"]
            ),
            (&json!(2), &json!("fra"))
        );
        assert_eq!(
            ["192000", "50000", "44100"].map(aac_rate),
            ["96000", "48000", "44100"]
        );
    }

    #[test]
    fn the_colour_matrix_of_the_film_is_kept() {
        let of = |w: u32, h: u32, m: &str| {
            let f = filters(&json!({ "width": w, "height": h, "matrix": m })).join(",");
            f.split("colorspace=").nth(1).map(str::to_string)
        };
        assert_eq!(of(320, 180, "bt709").as_deref(), Some("bt709"));
        assert_eq!(of(1920, 1080, "smpte170m").as_deref(), Some("smpte170m"));
        assert_eq!(of(720, 576, "").as_deref(), Some("smpte170m"));
        assert_eq!(of(1920, 180, "").as_deref(), Some("bt709"), "LED strip");
        assert_eq!(of(720, 480, "gbr").as_deref(), Some("smpte170m"));
        assert_eq!(of(0, 0, "").as_deref(), Some("bt709"));
    }

    #[test]
    fn premultiplied_colour_is_recognised() {
        let film = |p: [u8; 4]| p.repeat(100);
        assert!(is_premultiplied(&film([128, 0, 0, 128])));
        assert!(!is_premultiplied(&film([255, 0, 0, 128])), "straight");
        assert!(
            !is_premultiplied(&film([0, 0, 0, 128])),
            "a shadow is no proof"
        );
        assert!(
            !is_premultiplied(&film([200, 0, 0, 255])),
            "nothing transparent"
        );
        let keep = filters(&json!({ "keepAlpha": true, "premultiplied": true })).join(",");
        assert!(keep.contains("unpremultiply"), "{keep}");
        assert!(
            !keep.contains("alpha_mode"),
            "an old FFmpeg refuses it: {keep}"
        );
        let new = json!({ "keepAlpha": true, "premultiplied": true, "alphaMode": true });
        let new = filters(&new).join(",");
        assert!(
            new.contains("alpha_mode=premultiplied,format=gbrap,unpremultiply"),
            "{new}"
        );
        let flat = filters(&json!({ "flattenAlpha": true, "premultiplied": true })).join(",");
        assert!(!flat.contains("premultiply"), "{flat}");
    }

    #[test]
    fn a_report_about_memory_is_recognised() {
        assert!(out_of_memory(
            "x264 [error]: malloc of size 69153575 failed\nNothing was written into output file"
        ));
        assert!(!out_of_memory("moov atom not found"));
    }

    #[test]
    fn huge_pictures_are_made_smaller_first() {
        let job = |w: u32, h: u32| json!({ "input": "a", "video": "encode", "height": h, "dispW": w, "dispH": h, "hdr": true });
        let vf = |j: &Value| filters(j).join(",");
        let eight = vf(&job(7680, 4320));
        assert!(
            eight.starts_with(
                "scale=2*round(iw*0.5/2):2*round(ih*0.5/2):flags=lanczos,zscale=t=linear"
            ),
            "{eight}"
        );
        for (w, h) in [(3840, 2160), (4096, 2160), (7680, 1080)] {
            assert!(
                !vf(&job(w, h)).contains("round(iw"),
                "{w}x{h} keeps its size"
            );
        }
        let mut lighter = job(7680, 4320);
        lighter["maxHeight"] = json!(1080);
        assert!(vf(&lighter).starts_with("scale=2*round(iw*0.25/2)"));
        // A portrait film: its display size is turned, its height is not.
        let turned = json!({ "height": 4320, "dispW": 4320, "dispH": 7680 });
        assert_eq!(shrink(&turned), 0.5);
        let mut cut = job(8192, 4320);
        cut["shape"] = json!("crop");
        assert!(vf(&cut).contains("crop=4096:2304"), "{}", vf(&cut));
    }

    /// Needs FFmpeg on the test computer.
    #[test]
    fn real_files() {
        let m = Media::new(vec![]);
        let Ok((ffmpeg, _)) = m.tools() else {
            eprintln!("SKIPPED: no FFmpeg here");
            return;
        };
        let d = temp("ffmpeg");
        let f = d.join("é clip.mov");
        let file = f.to_string_lossy().into_owned();
        let made = m
            .run(
                &ffmpeg,
                &strings(&[
                    "-v",
                    "error",
                    "-f",
                    "lavfi",
                    "-i",
                    "testsrc2=s=640x480:r=25:d=2",
                    "-f",
                    "lavfi",
                    "-i",
                    "sine=440:d=2",
                    "-c:v",
                    "prores_ks",
                    "-c:a",
                    "pcm_s16le",
                    &file,
                ]),
                None,
                None,
            )
            .unwrap();
        assert!(made.ok, "{}", made.err);
        let info = m.probe(&file);
        assert_eq!(
            (&info["video"]["codec"], &info["audio"]["codec"]),
            (&json!("prores"), &json!("pcm_s16le"))
        );
        let out = d.join("Converted").join("clip.mp4");
        let mut steps = 0;
        let r = m.convert(&json!({ "input": file, "output": out.to_string_lossy(), "video": "encode", "audio": "encode", "sampleRate": 48000, "height": 480, "duration": 2, "shape": "pad", "dispW": 640, "dispH": 480 }), &d, &mut |_| steps += 1);
        assert_eq!(r["ok"], true, "{r}");
        assert!(steps > 0);
        let new = m.probe(&out.to_string_lossy());
        assert_eq!(
            (&new["video"]["codec"], new["video"]["width"].as_u64()),
            (&json!("h264"), Some(854))
        );
        let p = m.peaks(&file, &info, &mut |_| {});
        assert_eq!(
            (p["n"].as_u64(), p["ch"].as_array().map(Vec::len)),
            (Some(200), Some(1)),
            "{}",
            p["error"]
        );
        assert!(
            m.thumb(&file, &d.join("t.jpg"), 60.0),
            "past the end falls back to the start"
        );
        let bad = d.join("bad.mov");
        fs::write(&bad, "no film").unwrap();
        assert_eq!(m.probe(&bad.to_string_lossy())["ok"], false);
        let r = m.convert(&json!({ "input": bad.to_string_lossy(), "output": out.to_string_lossy(), "video": "encode", "audio": "encode" }), &d, &mut |_| {});
        assert_eq!(r["ok"], false);
        assert!(Path::new(r["log"].as_str().unwrap()).is_file(), "{r}");
        assert!(
            out.is_file(),
            "a failed conversion leaves the earlier file alone"
        );
    }
}
