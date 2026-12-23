//! StageBay's colours for the player's pages. The files in `web/` stay as they
//! are; colours are exchanged on the way out, and `host/stagebay.css` follows
//! the player's own sheet for what a colour table cannot say (tokens, font,
//! blue for "chosen" where the player uses one green for chosen and running).

/// Files whose colours belong to the interface. A colour written in any other
/// file can be content of a show, and is never touched.
const FILES: &[&str] = &["styles.css", "waveform.js", "cart.js"];

/// StageBay's tone, then the ones of the player it stands for.
const COLOURS: &[(&str, &[&str])] = &[
    // Fields, waveforms and empty squares.
    (
        "#161617",
        &["#07090c", "#0b0e12", "#151a21", "#0e1015", "#16181d"],
    ),
    ("#1a1b1c", &["#0b0e11"]),
    // Panels.
    (
        "#1f2022",
        &[
            "#090b0e", "#0a0c0f", "#0c0f13", "#0d1014", "#0f1216", "#181b22",
        ],
    ),
    // A row under the mouse, a square with a cue, a badge.
    (
        "#2a2b2e",
        &[
            "#0e1217", "#0f1318", "#10141a", "#12161c", "#141921", "#141920", "#161b22", "#262a33",
            "#232833",
        ],
    ),
    (
        "#303134",
        &[
            "#13171d", "#151a20", "#1a2028", "#1d222a", "#1d232c", "#222a34", "#2e333d",
        ],
    ),
    // Buttons, then the same under the mouse.
    (
        "#393b3f",
        &["#11151b", "#1f252e", "#1f2630", "#252a33", "#3a404c"],
    ),
    (
        "#474a50",
        &[
            "#171c23", "#171d25", "#2c3542", "#262d37", "#2a313b", "#353d48", "#3a4352",
        ],
    ),
    // Text.
    ("#6f7277", &["#4d5560", "#5a606b", "#56606c"]),
    ("#96989c", &["#6c7785", "#8b919d", "#7d8590"]),
    ("#d4d5d7", &["#d3dae2", "#aab4c0"]),
    ("#f0f0f1", &["#e6e8ec", "#e8edf2"]),
    // Chosen.
    ("#203446", &["#10271b", "#0f2219", "#122b1e"]),
    ("#ffffff", &["#04140b"]),
    ("#8cc6f5", &["#8ff0bd"]),
    ("#4ba3f0", &["#4f9dff"]),
    // Running and in order.
    ("#1f3329", &["#0f2a1b"]),
    ("#35b57b", &["#2fcf7d", "#2ecc71", "#1f8a4a"]),
    ("#5fcf9b", &["#4be89a", "#5fe6a0"]),
    // Check this.
    ("#3a3222", &["#2e2306", "#241d08", "#4b3b10"]),
    ("#7a6333", &["#6b5313"]),
    ("#dba94a", &["#ffb21e"]),
    // Wrong, or stops the show.
    ("#3d2527", &["#3a1215", "#2a0e10"]),
    ("#57292d", &["#4a171b"]),
    ("#7a3438", &["#6b2024", "#5c1b1f"]),
    ("#f5a3a3", &["#ffb3b5", "#ff9c9c", "#ff8a8d", "#ffd0d1"]),
];

/// The same for tones written as `rgba()` and for the number font.
const TEXTS: &[(&str, &str, &str)] = &[
    (
        "styles.css",
        "rgba(61, 139, 253, .12)",
        "rgba(37, 133, 216, .12)",
    ),
    (
        "styles.css",
        "rgba(56, 224, 138, .25)",
        "rgba(37, 133, 216, .45)",
    ),
    (
        "styles.css",
        "rgba(255, 178, 30, .55)",
        "rgba(219, 169, 74, .55)",
    ),
    ("waveform.js", "'FP Mono'", "'StageBay UI'"),
    ("waveform.js", "'FP Sans'", "'StageBay UI'"),
];

pub(crate) fn applies_to(name: &str) -> bool {
    FILES.contains(&name)
}

pub(crate) fn in_our_colours(name: &str, text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('#') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let digits = rest[1..].bytes().take_while(u8::is_ascii_hexdigit).count();
        let (colour, after) = rest.split_at(1 + digits);
        let ours = COLOURS.iter().find(|(_, theirs)| theirs.contains(&colour));
        out.push_str(ours.map_or(colour, |(ours, _)| ours));
        rest = after;
    }
    out.push_str(rest);
    TEXTS
        .iter()
        .filter(|t| t.0 == name)
        .fold(out, |t, (_, from, to)| t.replace(from, to))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web::page;
    use std::path::Path;

    fn theirs(name: &str) -> String {
        std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("web").join(name))
            .unwrap()
    }

    /// An update of the player may rename a colour: the table must follow.
    #[test]
    fn every_colour_of_the_table_is_still_in_the_player() {
        let all: String = FILES.iter().map(|f| theirs(f)).collect();
        for colour in COLOURS.iter().flat_map(|(_, theirs)| *theirs) {
            assert!(all.contains(colour), "{colour}");
        }
        for (file, from, _) in TEXTS {
            assert!(theirs(file).contains(from), "{file}: {from}");
        }
    }

    /// ... and may bring a new one. Its dark tones lean to blue or green;
    /// ours are neutral, except the four tints.
    #[test]
    fn no_dark_tone_of_the_player_is_left() {
        let css = String::from_utf8(page("styles.css").unwrap().body).unwrap();
        for part in css.split('#').skip(1) {
            let hex: String = part.chars().take_while(char::is_ascii_hexdigit).collect();
            if hex.len() != 6 || ["203446", "1f3329"].contains(&hex.as_str()) {
                continue;
            }
            let c = |i: usize| i32::from_str_radix(&hex[i..i + 2], 16).unwrap();
            let (r, g, b) = (c(0), c(2), c(4));
            assert!(
                r.max(g).max(b) > 0x40 || b.max(g) - r <= 6,
                "#{hex} has no StageBay tone"
            );
        }
    }

    #[test]
    fn a_show_keeps_its_own_colours() {
        for name in [
            "model.js",
            "outputs.js",
            "playback.js",
            "inspector.js",
            "engine.js",
        ] {
            assert!(!applies_to(name), "{name}");
        }
        assert_eq!(
            in_our_colours("styles.css", "#07090c1 #fff #07090c"),
            "#07090c1 #fff #161617"
        );
    }

    #[test]
    fn our_sheet_follows_the_players_own() {
        let html = String::from_utf8(page("index.html").unwrap().body).unwrap();
        let (theirs, ours) = (
            html.find("styles.css").unwrap(),
            html.find("/stagebay.css").unwrap(),
        );
        assert!(theirs < ours);
        assert!(page("stagebay.css").is_some());
        assert!(page("fonts/source-sans-3-latin.woff2").is_some());
    }
}
