//! Speaker remote rules (ADR-0018 phase 4): what the remote page may see and ask.
//! Pure: it takes a request already read off the network and says what to answer.
//! The socket lives in `cablepath-app-core`.

use serde::{Deserialize, Serialize};

/// Longest access code accepted from a request.
const MAX_CODE: usize = 64;

/// What the speaker sees. Never holds file paths or anything else of the project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SlideState {
    /// Place of the slide showing, from 1; 0 = none shown yet.
    pub current: u32,
    pub total: u32,
    pub name: String,
    pub notes: String,
    pub next_name: String,
    pub next_notes: String,
    /// Picture file of the next slide. Only the host reads it: the phone is
    /// never told this path (see `PhoneState`).
    pub next_file: String,
}

/// What the phone is told: the same as `SlideState`, but with a yes or no for
/// the next slide's picture instead of its file path.
#[derive(Serialize)]
struct PhoneState<'a> {
    current: u32,
    total: u32,
    name: &'a str,
    notes: &'a str,
    next_name: &'a str,
    next_notes: &'a str,
    next_picture: bool,
}

/// Picture file types the remote will hand to the phone.
pub fn picture_type(file: &str) -> Option<&'static str> {
    match file.rsplit('.').next()?.to_ascii_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        "gif" => Some("image/gif"),
        _ => None,
    }
}

/// A device that has reached the remote with the right code, as the operator
/// sees it in StageBay.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceInfo {
    /// The device's address on the local network.
    pub ip: String,
    /// "iPhone", "Android phone", ... from the browser's own name.
    pub label: String,
    /// "pending" (waiting for the operator), "allowed" or "refused".
    pub verdict: String,
    /// Seconds since it last asked for anything.
    pub seen_ago: u64,
}

/// A short, human name for the device behind a browser's `User-Agent` line.
/// Only a hint for the operator: it decides nothing.
pub fn device_label(user_agent: &str) -> String {
    let ua = user_agent.to_ascii_lowercase();
    let name = if ua.contains("iphone") {
        "iPhone"
    } else if ua.contains("ipad") {
        "iPad"
    } else if ua.contains("android") {
        if ua.contains("mobile") { "Android phone" } else { "Android tablet" }
    } else if ua.contains("windows") {
        "Windows computer"
    } else if ua.contains("macintosh") || ua.contains("mac os") {
        "Mac"
    } else if ua.contains("linux") {
        "Linux computer"
    } else {
        "Unknown device"
    };
    name.to_string()
}

/// One slide of the show, as the list holds it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlideRef {
    pub id: i64,
    pub name: String,
    pub notes: String,
    /// Picture path as the cue holds it (never sent to the phone).
    pub file: String,
}

/// The state the remote shows when `current` is the slide on screen.
pub fn slide_state(slides: &[SlideRef], current: Option<i64>) -> SlideState {
    let at = current.and_then(|id| slides.iter().position(|s| s.id == id));
    let next = match at {
        Some(i) => slides.get(i + 1),
        None => slides.first(),
    };
    let shown = at.map(|i| &slides[i]);
    SlideState {
        current: at.map_or(0, |i| i as u32 + 1),
        total: slides.len() as u32,
        name: shown.map(|s| s.name.clone()).unwrap_or_default(),
        notes: shown.map(|s| s.notes.clone()).unwrap_or_default(),
        next_name: next.map(|s| s.name.clone()).unwrap_or_default(),
        next_notes: next.map(|s| s.notes.clone()).unwrap_or_default(),
        next_file: next.map(|s| s.file.clone()).unwrap_or_default(),
    }
}

/// Which slide a Next or Previous press shows. `None` at either end, so a press
/// too many never wraps the deck around in front of an audience.
pub fn step_target(slides: &[i64], current: Option<i64>, forward: bool) -> Option<i64> {
    match current.and_then(|id| slides.iter().position(|s| *s == id)) {
        None => forward.then(|| slides.first().copied()).flatten(),
        Some(i) if forward => slides.get(i + 1).copied(),
        Some(i) => i.checked_sub(1).map(|j| slides[j]),
    }
}

/// A press on the remote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Next,
    Previous,
}

impl Press {
    pub fn text(self) -> &'static str {
        match self {
            Press::Next => "next",
            Press::Previous => "previous",
        }
    }

    pub fn parse(t: &str) -> Option<Self> {
        [Press::Next, Press::Previous]
            .into_iter()
            .find(|p| p.text() == t)
    }
}

/// What to send back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub content_type: &'static str,
    pub body: String,
    pub press: Option<Press>,
    /// The phone asked for the next slide's picture (right code): the caller
    /// reads `SlideState::next_file` and answers with the file.
    pub picture: bool,
    /// The code was wrong: the caller counts these and locks the sender out.
    pub refused_code: bool,
}

fn reply(status: u16, body: &str) -> Reply {
    Reply {
        status,
        content_type: "text/plain; charset=utf-8",
        body: body.into(),
        press: None,
        picture: false,
        refused_code: false,
    }
}

/// Compare without stopping at the first different byte.
fn same_code(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Answer one request. `code` is the value of the `X-Code` header. The page
/// itself is public and holds no data; everything else needs the code, and a
/// press must be a POST (a browser elsewhere on the network cannot send that
/// header across sites without permission, which is never given).
pub fn respond(
    method: &str,
    path: &str,
    code: Option<&str>,
    expected: &str,
    state: &SlideState,
) -> Reply {
    if method == "GET" && path == "/" {
        return Reply {
            content_type: "text/html; charset=utf-8",
            ..reply(200, PAGE)
        };
    }
    let press = match (method, path) {
        ("GET", "/state") | ("GET", "/next-picture") => None,
        ("POST", p) => match p.strip_prefix('/').and_then(Press::parse) {
            Some(press) => Some(press),
            None => return reply(404, "not found"),
        },
        _ => return reply(404, "not found"),
    };
    let given = code.unwrap_or("").trim();
    if given.is_empty() || given.len() > MAX_CODE || !same_code(&given.to_uppercase(), expected) {
        return Reply {
            refused_code: true,
            ..reply(403, "wrong code")
        };
    }
    match press {
        Some(p) => Reply {
            press: Some(p),
            ..reply(200, "ok")
        },
        None if path == "/next-picture" => Reply {
            picture: true,
            ..reply(200, "")
        },
        None => Reply {
            content_type: "application/json",
            ..reply(200, &serde_json::to_string(&PhoneState {
                current: state.current,
                total: state.total,
                name: &state.name,
                notes: &state.notes,
                next_name: &state.next_name,
                next_notes: &state.next_notes,
                next_picture: picture_type(&state.next_file).is_some(),
            })
            .unwrap_or_default())
        },
    }
}

/// The remote page: no outside file, font or script.
pub const PAGE: &str = include_str!("remote.html");

/// The address as a QR code, drawn as an SVG, so the phone camera opens the
/// remote with its code already in the address and nothing is typed. `None`
/// when the text is too long for a code. Pure: no network, no image library.
pub fn qr_svg(text: &str) -> Option<String> {
    use qrcode::{Color, EcLevel, QrCode};
    let code = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::M).ok()?;
    let n = code.width();
    let quiet = 4; // the white border a camera needs
    let size = n + 2 * quiet;
    let mut path = String::new();
    for (i, c) in code.to_colors().into_iter().enumerate() {
        if c == Color::Dark {
            let (x, y) = (i % n + quiet, i / n + quiet);
            path.push_str(&format!("M{x} {y}h1v1h-1z"));
        }
    }
    Some(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"240\" height=\"240\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\">\
         <rect width=\"{size}\" height=\"{size}\" fill=\"#fff\"/><path d=\"{path}\" fill=\"#000\"/></svg>"
    ))
}

#[cfg(test)]
mod qr_tests {
    use super::qr_svg;

    #[test]
    fn a_remote_address_becomes_an_svg() {
        let svg = qr_svg("http://192.168.1.20:43210/#ABCD2345").expect("fits");
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("<path"));
        // A fixed size: without it a browser stretches the picture to the whole panel.
        assert!(svg.contains("width=\"240\" height=\"240\""));
    }

    #[test]
    fn same_text_gives_same_picture() {
        let a = qr_svg("http://10.0.0.5:1234/#ZZZZ2222");
        assert_eq!(a, qr_svg("http://10.0.0.5:1234/#ZZZZ2222"));
        assert_ne!(a, qr_svg("http://10.0.0.5:1234/#ZZZZ2223"));
    }

    #[test]
    fn text_too_long_gives_none() {
        assert!(qr_svg(&"x".repeat(5000)).is_none());
    }
}
