//! Slide cues of the one cue list (ADR-0018 phase 2): one cue per slide picture,
//! with the speaker's notes in the cue. A slide becomes an image cue of the media
//! player, so no second renderer exists. Pure data: nothing here reads a file.
//! Pictures only for now (PNG or JPEG, such as a presentation exported as
//! images); PDF and PowerPoint files are not read.

use serde::{Deserialize, Serialize};

/// Longest notes kept for one slide, in characters.
pub const MAX_NOTES: usize = 4000;
/// Most slides one import makes.
pub const MAX_SLIDES: usize = 500;

/// One slide of a deck.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Slide {
    /// Picture path as picked. Never read by this crate.
    pub file: String,
    /// The deck's name, normally its folder.
    pub deck: String,
    /// Place in the deck, from 1.
    pub number: u32,
    /// What the speaker says; never shown on the output.
    pub notes: String,
    pub fade_ms: i64,
    pub output: String,
    pub layer: u32,
}

impl Default for Slide {
    fn default() -> Self {
        Self {
            file: String::new(),
            deck: String::new(),
            number: 1,
            notes: String::new(),
            fade_ms: 0,
            output: "main".into(),
            layer: 2,
        }
    }
}

/// Whether a file name is a slide picture this module accepts.
pub fn is_slide_picture(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    [".png", ".jpg", ".jpeg"].iter().any(|e| n.ends_with(e))
}

impl Slide {
    pub fn problem(&self) -> Option<String> {
        if self.file.trim().is_empty() {
            return Some("aucune image de diapo".into());
        }
        if !is_slide_picture(self.file.trim()) {
            return Some("une diapo doit \u{ea}tre une image .png ou .jpg".into());
        }
        if self.notes.chars().count() > MAX_NOTES {
            return Some("notes trop longues".into());
        }
        if self.fade_ms < 0 {
            return Some("fondu n\u{e9}gatif".into());
        }
        if self.layer == 0 {
            return Some("la couche commence \u{e0} 1".into());
        }
        None
    }

    /// The slide as the media player's image cue holds it: fitted whole into the
    /// output, and held until something replaces or stops it.
    pub fn player_cue(&self, name: &str, hold_ms: i64) -> serde_json::Value {
        let fade = self.fade_ms as f64 / 1000.0;
        let props = serde_json::json!({
            "name": name,
            "file": self.file,
            "fit": "contain",
            "fadeIn": fade,
            "fadeOut": fade,
            "duration": hold_ms.max(0) as f64 / 1000.0,
            "output": self.output,
            "layer": self.layer,
        });
        serde_json::json!({ "type": "image", "props": props })
    }

    /// The player id all slides of one output share, so that the next slide
    /// takes the place of the one showing.
    pub fn player_id(&self) -> String {
        format!("slide-{}", self.output)
    }
}

/// Order file names the way a person reads them: `Slide2` before `Slide10`.
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (mut x, mut y) = (a.chars().peekable(), b.chars().peekable());
    loop {
        match (x.peek().copied(), y.peek().copied()) {
            (None, None) => return a.cmp(&b),
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(c), Some(d)) if c.is_ascii_digit() && d.is_ascii_digit() => {
                let take = |it: &mut std::iter::Peekable<std::str::Chars<'_>>| {
                    let mut n = String::new();
                    while let Some(c) = it.peek().filter(|c| c.is_ascii_digit()) {
                        n.push(*c);
                        it.next();
                    }
                    n.trim_start_matches('0').to_string()
                };
                let (m, n) = (take(&mut x), take(&mut y));
                match m.len().cmp(&n.len()).then_with(|| m.cmp(&n)) {
                    Ordering::Equal => {}
                    o => return o,
                }
            }
            (Some(c), Some(d)) => match c.cmp(&d) {
                Ordering::Equal => {
                    x.next();
                    y.next();
                }
                o => return o,
            },
        }
    }
}

fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

/// The slides of a deck from the pictures of one folder, in reading order.
/// Other files are skipped. Refuses an empty or oversized deck.
pub fn deck_from_files(deck: &str, files: &[String]) -> Result<Vec<Slide>, String> {
    let mut pictures: Vec<&String> = files.iter().filter(|f| is_slide_picture(f)).collect();
    if pictures.is_empty() {
        return Err("aucune image .png ou .jpg dans ce dossier".into());
    }
    if pictures.len() > MAX_SLIDES {
        return Err("trop d\u{2019}images pour une seule pr\u{e9}sentation".into());
    }
    pictures.sort_by(|a, b| natural_cmp(file_name(a), file_name(b)));
    Ok(pictures
        .into_iter()
        .zip(1u32..)
        .map(|(f, number)| Slide {
            file: f.clone(),
            deck: deck.trim().into(),
            number,
            ..Slide::default()
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| format!("C:\\deck\\{s}")).collect()
    }

    #[test]
    fn a_deck_is_in_reading_order_and_skips_other_files() {
        let d = deck_from_files(
            " Gala ",
            &files(&["Slide10.PNG", "notes.txt", "Slide2.PNG", "Slide1.jpg"]),
        )
        .unwrap();
        let names: Vec<&str> = d.iter().map(|s| file_name(&s.file)).collect();
        assert_eq!(names, ["Slide1.jpg", "Slide2.PNG", "Slide10.PNG"]);
        assert_eq!(d.iter().map(|s| s.number).collect::<Vec<_>>(), [1, 2, 3]);
        assert_eq!(d[0].deck, "Gala");
    }

    #[test]
    fn an_empty_or_huge_folder_is_refused() {
        assert!(deck_from_files("x", &files(&["a.pdf"])).is_err());
        let many: Vec<String> = (0..=MAX_SLIDES).map(|i| format!("{i}.png")).collect();
        assert!(deck_from_files("x", &many).is_err());
    }

    #[test]
    fn leading_zeros_and_ties_have_one_order() {
        use std::cmp::Ordering;
        assert_eq!(natural_cmp("s002", "s10"), Ordering::Less);
        assert_eq!(natural_cmp("a1", "A1"), Ordering::Equal);
        assert_eq!(natural_cmp("s1b", "s1a"), Ordering::Greater);
        assert_eq!(natural_cmp("s1", "s1x"), Ordering::Less);
    }

    #[test]
    fn a_slide_reaches_the_player_as_a_whole_picture_and_notes_stay_home() {
        let s = Slide {
            file: "a.png".into(),
            notes: "secret".into(),
            fade_ms: 250,
            ..Slide::default()
        };
        let v = s.player_cue("Gala 1", 0);
        assert_eq!(v["type"], "image");
        assert_eq!(v["props"]["fit"], "contain");
        assert_eq!(v["props"]["fadeIn"], 0.25);
        assert!(!v.to_string().contains("secret"));
        assert_eq!(s.player_id(), "slide-main");
    }

    #[test]
    fn bad_slides_say_why() {
        assert!(Slide::default().problem().is_some());
        let mut s = Slide {
            file: "a.pdf".into(),
            ..Slide::default()
        };
        assert!(s.problem().unwrap().contains(".png"));
        s.file = "a.png".into();
        assert_eq!(s.problem(), None);
        s.notes = "n".repeat(MAX_NOTES + 1);
        assert!(s.problem().is_some());
    }
}
