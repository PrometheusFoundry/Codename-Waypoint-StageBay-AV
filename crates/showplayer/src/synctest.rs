//! Sync test clip: a clip the operator supplies (for example a 60 fps
//! audio/video sync test sequence) that is checked with FFprobe and set up as a
//! one-cue show, so projector, sound card and 60 fps playback can be checked
//! with one menu click. The clip itself is never shipped or copied: the show
//! names its path, and its licence stays the operator's concern.

use serde_json::{Value, json};
use std::path::Path;

/// One line of the report: `level` is "ok", "warn" or "error".
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub level: &'static str,
    pub text: String,
}

fn f(level: &'static str, text: impl Into<String>) -> Finding {
    Finding {
        level,
        text: text.into(),
    }
}

/// What the file is, judged from `media::describe` output. Nothing is guessed:
/// a missing stream is reported, not filled in.
pub fn check(info: &Value) -> Vec<Finding> {
    let mut out = Vec::new();
    let (v, a) = (&info["video"], &info["audio"]);
    if v.is_null() {
        out.push(f(
            "error",
            "No video stream: this is not a picture sync test.",
        ));
    } else {
        let fps = v["fps"].as_f64().unwrap_or(0.0);
        if (fps - 60.0).abs() <= 0.5 {
            out.push(f("ok", format!("{fps} fps")));
        } else {
            out.push(f(
                "warn",
                format!("{fps} fps, not 60: a 60 fps check needs 60."),
            ));
        }
        if v["vfr"] == true {
            out.push(f(
                "warn",
                "Variable frame rate: frame timing is not constant.",
            ));
        }
        if v["interlaced"] == true {
            out.push(f("warn", "Interlaced picture."));
        }
        let (w, h) = (
            v["width"].as_u64().unwrap_or(0),
            v["height"].as_u64().unwrap_or(0),
        );
        if (w, h) == (1920, 1080) {
            out.push(f("ok", "1920 x 1080"));
        } else {
            out.push(f("warn", format!("{w} x {h}, not 1920 x 1080.")));
        }
    }
    if a.is_null() {
        out.push(f(
            "error",
            "No audio stream: audio/video sync cannot be checked.",
        ));
    } else {
        out.push(f(
            "ok",
            format!(
                "Audio {} {} Hz, {} ch",
                a["codec"].as_str().unwrap_or("?"),
                a["sampleRate"],
                a["channels"]
            ),
        ));
    }
    if info["duration"].as_f64().unwrap_or(0.0) <= 0.0 {
        out.push(f("error", "No length found."));
    }
    out
}

pub fn passes(findings: &[Finding]) -> bool {
    findings.iter().all(|x| x.level != "error")
}

pub fn report_text(findings: &[Finding]) -> String {
    findings
        .iter()
        .map(|x| {
            let mark = match x.level {
                "ok" => "OK   ",
                "warn" => "WARN ",
                _ => "ERROR",
            };
            format!("{mark} {}", x.text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// A show of one video cue on the main output. The page fills every other
/// field with its defaults when it opens the show.
pub fn show(clip: &Path, info: &Value) -> Value {
    let name = clip
        .file_stem()
        .map_or_else(|| "Sync test".into(), |s| s.to_string_lossy().into_owned());
    json!({
        "app": "Flashback Player", "version": 1, "name": "Sync test",
        "settings": { "outputs": [{ "id": "main", "name": "Main Output", "mode": "window", "displayId": "" }] },
        "cues": [{
            "id": "synctest1", "type": "video", "number": "1", "name": name,
            "file": clip.to_string_lossy(), "duration": info["duration"],
            "output": "main", "layer": 1, "fit": "contain",
            "notes": "Sync test: play on every output; flash and beep must land together.",
        }],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(fps: f64, audio: bool) -> Value {
        json!({
            "ok": true, "duration": 120.09,
            "video": { "fps": fps, "width": 1920, "height": 1080, "vfr": false, "interlaced": false },
            "audio": if audio { json!({ "codec": "aac", "sampleRate": 44100, "channels": 2 }) } else { Value::Null },
        })
    }

    #[test]
    fn a_60_fps_1080p_clip_with_sound_passes_clean() {
        let r = check(&clip(60.0, true));
        assert!(passes(&r));
        assert!(r.iter().all(|x| x.level == "ok"), "{r:?}");
    }

    #[test]
    fn wrong_rate_warns_and_missing_audio_fails() {
        let r = check(&clip(30.0, true));
        assert!(passes(&r) && r.iter().any(|x| x.level == "warn" && x.text.contains("30")));
        let r = check(&clip(60.0, false));
        assert!(!passes(&r));
        assert!(report_text(&r).contains("ERROR No audio"));
    }

    #[test]
    fn audio_only_or_empty_info_is_refused_not_filled_in() {
        let r = check(&json!({ "ok": true, "duration": 0.0, "video": null, "audio": null }));
        assert!(!passes(&r));
        assert_eq!(r.iter().filter(|x| x.level == "error").count(), 3);
    }

    #[test]
    fn the_show_names_the_clip_by_path_and_never_embeds_it() {
        let s = show(Path::new("/media/Twitch Sync.mp4"), &clip(60.0, true));
        let c = &s["cues"][0];
        assert_eq!(
            (c["type"].as_str(), c["file"].as_str()),
            (Some("video"), Some("/media/Twitch Sync.mp4"))
        );
        assert_eq!(c["name"], "Twitch Sync");
        assert!(s.to_string().len() < 2000);
    }

    /// Runs only with `STAGEBAY_SYNC_TEST_CLIP=<file>` and FFprobe on PATH; the
    /// clip is never in the repository.
    #[test]
    fn a_real_clip_when_one_is_supplied() {
        let Some(file) = std::env::var_os("STAGEBAY_SYNC_TEST_CLIP") else {
            return;
        };
        let info = crate::media::Media::new(vec![]).probe(&file.to_string_lossy());
        assert_eq!(info["ok"], true, "{info}");
        let r = check(&info);
        eprintln!("{}", report_text(&r));
        assert!(passes(&r));
    }
}
