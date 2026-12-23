//! Flashback's own pages (`web/`, copied unchanged) and the few files that
//! stand in for Electron (`host/`).

use crate::look;

macro_rules! files {
    ($dir:literal: $($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../", $dir, "/", $name)) as &[u8])),*]
    };
}

static WEB: &[(&str, &[u8])] = files!("web":
    "app.js", "bufferplayer.js", "cart.js", "cuecheck.js", "deess-worklet.js", "denoise-worklet.js",
    "engine.js", "feedback.js", "icon.ico", "icons.js", "index.html", "inspector.js", "knob.js",
    "lights.js", "lightui.js", "mediatools.js", "midifile.js", "midimap.js", "midiout.js", "model.js",
    "oscaddr.js", "oscprops.js", "outputs.js", "patch.js", "pbcmd.js", "pbproxy.js", "playback.html",
    "playback.js", "preshow.js", "preview.js", "sccomp-worklet.js", "scriptworker.js", "scrub.js",
    "styles.css", "timecode.js", "titlebar.js", "transport.js", "versionsui.js", "vst-worklet.js",
    "vst.js", "waveform.js",
    "fonts/inter-latin-ext-wght-normal.woff2", "fonts/inter-latin-wght-normal.woff2",
    "fonts/jetbrains-mono-latin-ext-wght-normal.woff2", "fonts/jetbrains-mono-latin-wght-normal.woff2",
);

static HOST: &[(&str, &[u8])] = files!("host": "host.html", "host.css", "host.js", "bridge.js", "model-patch.js", "light-patch.js", "vst-link.js", "stagebay.css");

/// The font of StageBay's own pages.
const FONT: (&str, &[u8]) = (
    "fonts/source-sans-3-latin.woff2",
    include_bytes!("../../../apps/desktop-ui/fonts/source-sans-3-latin.woff2"),
);

/// What the operator reads says StageBay. The files stay as Flashback has them;
/// the words change on the way out: file, text there, text here.
const WORDS: &[(&str, &str, &str)] = &[
    ("index.html", ">CUE LIST<", ">Cue List<"),
    ("scrub.js", "'SCRUB'", "'Scrub'"),
    ("index.html", "Flashback Player", "StageBay Media Server"),
    ("playback.html", "Flashback Player", "StageBay Media Server"),
    ("outputs.js", "`Flashback Player –", "`StageBay –"),
    ("app.js", "<title>Flashback Player –", "<title>StageBay –"),
    ("app.js", "`Flashback Player —", "`StageBay Media Server —"),
    (
        "app.js",
        "Welcome to Flashback Player",
        "StageBay Media Server",
    ),
    ("app.js", "(Flashback Player didn't", "(StageBay didn't"),
    (
        "app.js",
        "Choose a .showplayer file",
        "Choose a StageBay Media or Flashback show",
    ),
    (
        "app.js",
        "Open that .showplayer on",
        "Open that .stagebay-media show in StageBay on",
    ),
    (
        "app.js",
        r"replace(/\.showplayer$/i",
        r"replace(/\.(showplayer|stagebay-media)$/i",
    ),
    (
        "mediatools.js",
        "restart Flashback Player",
        "restart StageBay",
    ),
    (
        "mediatools.js",
        "(ShowPlayer|Flashback Player) Converted",
        "(ShowPlayer|Flashback Player|StageBay) Converted",
    ),
    (
        "mediatools.js",
        "'Flashback Player Converted'",
        "'StageBay Converted'",
    ),
    (
        "mediatools.js",
        "\"Flashback Player Converted\"",
        "\"StageBay Converted\"",
    ),
];

/// Flashback's own manual, for File › Open README.
pub const README: &str = concat!(
    "# StageBay Media Server\n\nThe Media Server page is Flashback Player, built into StageBay. Its manual follows.\nStarting, installing and updating it as a program of its own do not apply here, and shows are saved as `.stagebay-media`. Old `.showplayer` shows open as before.\n\n---\n\n",
    include_str!("../web/README.md")
);

/// The pages may load and call nothing but this host.
const PAGE_CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' blob:; connect-src 'self'; font-src 'self'; frame-src 'self'; object-src 'none'; base-uri 'self'; form-action 'none'";
/// A script cue compiles the operator's code, and may reach nothing at all.
const SCRIPT_WORKER_CSP: &str = "default-src 'none'; script-src 'unsafe-eval'";
/// The sound link (`link.rs`) has a port number of its own at every start.
const LINK_CSP: &str = "default-src 'none'; connect-src 'self' ws://127.0.0.1:*";

pub struct Page {
    pub mime: &'static str,
    pub csp: &'static str,
    pub body: Vec<u8>,
}

pub fn page(path: &str) -> Option<Page> {
    let name = match path.trim_start_matches('/') {
        "" => "host.html",
        n => n,
    };
    let body = WEB
        .iter()
        .chain(HOST)
        .chain([&FONT])
        .find(|(n, _)| *n == name)?
        .1;
    let body = if matches!(name, "index.html" | "playback.html") {
        with_bridge(&in_our_words(name, std::str::from_utf8(body).ok()?)).into_bytes()
    } else if look::applies_to(name) {
        look::in_our_colours(name, std::str::from_utf8(body).ok()?).into_bytes()
    } else if WORDS.iter().any(|w| w.0 == name) {
        in_our_words(name, std::str::from_utf8(body).ok()?).into_bytes()
    } else {
        body.to_vec()
    };
    let csp = match name {
        "scriptworker.js" => SCRIPT_WORKER_CSP,
        "vst-link.js" => LINK_CSP,
        _ => PAGE_CSP,
    };
    Some(Page {
        mime: mime(name),
        csp,
        body,
    })
}

fn in_our_words(name: &str, text: &str) -> String {
    let mine = WORDS.iter().filter(|w| w.0 == name);
    mine.fold(text.to_string(), |t, w| t.replace(w.1, w.2))
}

/// The pages stay byte for byte Flashback's on disk; what differs is added
/// here: no `file:` policy (the header above replaces it), the `sp` bridge
/// first, StageBay's sheet last, and local files read through the host.
fn with_bridge(html: &str) -> String {
    let mut out = String::with_capacity(html.len() + 200);
    for line in html.lines() {
        if line.contains("http-equiv=\"Content-Security-Policy\"") {
            continue;
        }
        if line.contains("src=\"app.js\"") || line.contains("src=\"playback.js\"") {
            out.push_str("  <script src=\"/light-patch.js\"></script>\n");
        }
        out.push_str(line);
        out.push('\n');
        if line.contains("href=\"styles.css\"") {
            out.push_str("  <link rel=\"stylesheet\" href=\"/stagebay.css\">\n");
        }
        if line.contains("<title>") {
            out.push_str("  <script src=\"/bridge.js\"></script>\n");
        }
        if line.contains("src=\"model.js\"") {
            out.push_str("  <script src=\"/model-patch.js\"></script>\n");
        }
    }
    out
}

pub fn mime(name: &str) -> &'static str {
    match name
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "woff2" => "font/woff2",
        "ico" => "image/x-icon",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "mp4" | "m4v" => "video/mp4",
        "mov" => "video/quicktime",
        "webm" => "video/webm",
        "mkv" => "video/x-matroska",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "ogg" => "audio/ogg",
        "opus" => "audio/ogg",
        "flac" => "audio/flac",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_script_a_page_asks_for_is_served() {
        for p in ["index.html", "playback.html", "host.html"] {
            let html = String::from_utf8(page(p).unwrap().body).unwrap();
            assert!(!html.contains("file:"), "{p}");
            for part in html.split("src=\"").skip(1) {
                let src = part.split(['"', '?']).next().unwrap();
                assert!(page(src).is_some(), "{p} asks for {src}");
            }
        }
    }

    /// An update of Flashback may word something new.
    #[test]
    fn the_operator_never_reads_flashback() {
        for (file, from, _) in WORDS {
            let body = WEB.iter().find(|(n, _)| n == file).unwrap().1;
            let text = std::str::from_utf8(body).unwrap();
            assert!(text.contains(from), "{file}: {from}");
        }
        for (name, _) in WEB
            .iter()
            .filter(|(n, _)| n.ends_with("js") || n.ends_with("html"))
        {
            let text = String::from_utf8(page(name).unwrap().body).unwrap();
            for l in text.lines().filter(|l| l.contains("Flashback Player")) {
                let hidden = l.trim_start().starts_with("//")
                    // The mark inside a show file: Flashback reads our shows too.
                    || l.contains("app: 'Flashback Player'")
                    || l.contains("(ShowPlayer|Flashback Player|StageBay)");
                assert!(hidden, "{name}: {l}");
            }
        }
    }

    #[test]
    fn the_bridge_comes_before_flashbacks_scripts() {
        for p in ["index.html", "playback.html"] {
            let html = String::from_utf8(page(p).unwrap().body).unwrap();
            let first = html.split("<script src=\"").nth(1).unwrap();
            assert!(first.starts_with("/bridge.js"), "{p}");
            assert!(html.contains("model-patch.js"), "{p}");
        }
        assert!(page("/../Cargo.toml").is_none());
        assert_eq!(page("scriptworker.js").unwrap().csp, SCRIPT_WORKER_CSP);
    }

    /// `web/` holds every file, so an update from Flashback cannot be half made.
    #[test]
    fn every_file_in_web_is_listed() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("web");
        for dir in ["", "fonts/"] {
            for e in std::fs::read_dir(root.join(dir)).unwrap() {
                let e = e.unwrap();
                let name = format!("{dir}{}", e.file_name().to_string_lossy());
                if e.path().is_file() && !name.ends_with(".md") && !name.ends_with(".txt") {
                    assert!(WEB.iter().any(|(n, _)| *n == name), "{name} is not served");
                }
            }
        }
    }
}
