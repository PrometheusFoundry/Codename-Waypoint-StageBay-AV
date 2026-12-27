//! Graphics cues of the one cue list (ADR-0018 phase 3): lower thirds and PNG
//! stills. Pure data and checks. A lower third becomes a text cue and a still
//! an image cue of the media player (`player_cue`), so no second renderer
//! exists. Nothing here reads a file: [`png_info`] works on bytes the caller
//! read. Messages are French, like the other core crates.

use serde::{Deserialize, Serialize};

/// Where a graphic sits on the output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Anchor {
    BottomLeft,
    BottomCenter,
    BottomRight,
    TopLeft,
    TopCenter,
    TopRight,
    Center,
}

impl Anchor {
    pub const ALL: [Anchor; 7] = [
        Self::BottomLeft,
        Self::BottomCenter,
        Self::BottomRight,
        Self::TopLeft,
        Self::TopCenter,
        Self::TopRight,
        Self::Center,
    ];

    pub fn text(self) -> &'static str {
        match self {
            Self::BottomLeft => "bottom_left",
            Self::BottomCenter => "bottom_center",
            Self::BottomRight => "bottom_right",
            Self::TopLeft => "top_left",
            Self::TopCenter => "top_center",
            Self::TopRight => "top_right",
            Self::Center => "center",
        }
    }

    pub fn parse(t: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|a| a.text() == t)
    }

    /// Text alignment and vertical place the player gives it.
    fn align(self) -> (&'static str, &'static str) {
        match self {
            Self::BottomLeft => ("left", "bottom"),
            Self::BottomCenter => ("center", "bottom"),
            Self::BottomRight => ("right", "bottom"),
            Self::TopLeft => ("left", "top"),
            Self::TopCenter => ("center", "top"),
            Self::TopRight => ("right", "top"),
            Self::Center => ("center", "middle"),
        }
    }

    /// Picture offset in percent of the output (player `posX`, `posY`; Y up).
    fn offset(self, margin_pct: f64) -> (f64, f64) {
        let (h, v) = self.align();
        let x = match h {
            "left" => -margin_pct,
            "right" => margin_pct,
            _ => 0.0,
        };
        let y = match v {
            "top" => margin_pct,
            "bottom" => -margin_pct,
            _ => 0.0,
        };
        (x, y)
    }
}

fn is_hex_colour(c: &str) -> bool {
    let b = c.as_bytes();
    b.len() == 7 && b[0] == b'#' && b[1..].iter().all(u8::is_ascii_hexdigit)
}

/// Name and title on a plate, for a speaker or a place.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LowerThird {
    /// Usually a name.
    pub line1: String,
    /// Usually a title or a company; may be empty.
    pub line2: String,
    pub anchor: Anchor,
    /// Text size, percent of the output height (the player's `fontSize`).
    pub size_pct: f64,
    pub text_colour: String,
    pub plate_colour: String,
    /// 0 = no plate, 1 = solid.
    pub plate_opacity: f64,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
    pub output: String,
    pub layer: u32,
}

impl Default for LowerThird {
    fn default() -> Self {
        Self {
            line1: String::new(),
            line2: String::new(),
            anchor: Anchor::BottomLeft,
            size_pct: 5.0,
            text_colour: "#ffffff".into(),
            plate_colour: "#101820".into(),
            plate_opacity: 0.8,
            fade_in_ms: 300,
            fade_out_ms: 300,
            output: "main".into(),
            layer: 5,
        }
    }
}

impl LowerThird {
    pub fn new(line1: &str, line2: &str) -> Self {
        Self {
            line1: line1.trim().into(),
            line2: line2.trim().into(),
            ..Self::default()
        }
    }

    pub fn problem(&self) -> Option<String> {
        if self.line1.trim().is_empty() {
            return Some("la premi\u{e8}re ligne est vide".into());
        }
        if !(1.0..=30.0).contains(&self.size_pct) {
            return Some("taille du texte hors de 1 \u{e0} 30 %".into());
        }
        if !is_hex_colour(&self.text_colour) || !is_hex_colour(&self.plate_colour) {
            return Some("couleur attendue au format #rrggbb".into());
        }
        if !(0.0..=1.0).contains(&self.plate_opacity) {
            return Some("opacit\u{e9} du fond hors de 0 \u{e0} 1".into());
        }
        if self.fade_in_ms < 0 || self.fade_out_ms < 0 {
            return Some("fondu n\u{e9}gatif".into());
        }
        if self.layer == 0 {
            return Some("la couche commence \u{e0} 1".into());
        }
        None
    }

    /// The cue as the media player's text cue holds it. `hold_ms` is how long
    /// it stays (0 = until stopped); times go to the player in seconds.
    pub fn player_cue(&self, name: &str, hold_ms: i64) -> serde_json::Value {
        let (align, valign) = self.anchor.align();
        let text = if self.line2.trim().is_empty() {
            self.line1.trim().to_string()
        } else {
            format!("{}\n{}", self.line1.trim(), self.line2.trim())
        };
        let props = serde_json::json!({
            "name": name,
            "text": text,
            "fontSize": self.size_pct,
            "textColor": self.text_colour,
            "bgColor": self.plate_colour,
            "bgOpacity": self.plate_opacity,
            "align": align,
            "valign": valign,
            "bold": true,
            "margin": 4,
            "fadeIn": self.fade_in_ms as f64 / 1000.0,
            "fadeOut": self.fade_out_ms as f64 / 1000.0,
            "duration": hold_ms.max(0) as f64 / 1000.0,
            "output": self.output,
            "layer": self.layer,
        });
        serde_json::json!({ "type": "text", "props": props })
    }
}

/// A PNG (usually with transparency) laid over the picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Still {
    /// File path as typed or picked. Never read by this crate.
    pub file: String,
    pub anchor: Anchor,
    /// Size, percent of the file's own size on the output (100 = as is).
    pub scale_pct: f64,
    pub opacity: f64,
    pub fade_in_ms: i64,
    pub fade_out_ms: i64,
    pub output: String,
    pub layer: u32,
}

impl Default for Still {
    fn default() -> Self {
        Self {
            file: String::new(),
            anchor: Anchor::Center,
            scale_pct: 100.0,
            opacity: 1.0,
            fade_in_ms: 200,
            fade_out_ms: 200,
            output: "main".into(),
            layer: 4,
        }
    }
}

impl Still {
    pub fn new(file: &str) -> Self {
        Self {
            file: file.trim().into(),
            ..Self::default()
        }
    }

    pub fn problem(&self) -> Option<String> {
        let f = self.file.trim();
        if f.is_empty() {
            return Some("aucun fichier PNG".into());
        }
        if !f.to_ascii_lowercase().ends_with(".png") {
            return Some("une image fixe doit \u{ea}tre un fichier .png".into());
        }
        if !(1.0..=400.0).contains(&self.scale_pct) {
            return Some("taille hors de 1 \u{e0} 400 %".into());
        }
        if !(0.0..=1.0).contains(&self.opacity) {
            return Some("opacit\u{e9} hors de 0 \u{e0} 1".into());
        }
        if self.fade_in_ms < 0 || self.fade_out_ms < 0 {
            return Some("fondu n\u{e9}gatif".into());
        }
        if self.layer == 0 {
            return Some("la couche commence \u{e0} 1".into());
        }
        None
    }

    /// The cue as the media player's image cue holds it. Transparency is kept
    /// (`alpha: keep`), never flattened onto black.
    pub fn player_cue(&self, name: &str, hold_ms: i64) -> serde_json::Value {
        let (x, y) = self.anchor.offset(5.0);
        let s = self.scale_pct / 100.0;
        let props = serde_json::json!({
            "name": name,
            "file": self.file,
            "alpha": "keep",
            "fit": "contain",
            "opacity": self.opacity,
            "posX": x,
            "posY": y,
            "scaleX": s,
            "scaleY": s,
            "fadeIn": self.fade_in_ms as f64 / 1000.0,
            "fadeOut": self.fade_out_ms as f64 / 1000.0,
            "duration": hold_ms.max(0) as f64 / 1000.0,
            "output": self.output,
            "layer": self.layer,
        });
        serde_json::json!({ "type": "image", "props": props })
    }
}

/// What the first bytes of a PNG say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PngInfo {
    pub width: u32,
    pub height: u32,
    /// Has an alpha channel or a transparency chunk.
    pub has_alpha: bool,
}

const PNG_SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];

/// Reads size and transparency from PNG bytes. Only chunk headers are read,
/// never the pixels, so a large file needs only its first part (up to the
/// first image data chunk).
pub fn png_info(bytes: &[u8]) -> Result<PngInfo, String> {
    if bytes.len() < 8 || bytes[..8] != PNG_SIGNATURE {
        return Err("ce n\u{2019}est pas un fichier PNG".into());
    }
    let mut pos = 8usize;
    let mut size: Option<(u32, u32, u8)> = None;
    let mut trns = false;
    while pos + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[pos..pos + 4].try_into().expect("4 bytes")) as usize;
        let kind = &bytes[pos + 4..pos + 8];
        let body = pos + 8;
        match kind {
            b"IHDR" => {
                if len != 13 || body + 13 > bytes.len() {
                    return Err("en-t\u{ea}te PNG illisible".into());
                }
                let w = u32::from_be_bytes(bytes[body..body + 4].try_into().expect("4 bytes"));
                let h = u32::from_be_bytes(bytes[body + 4..body + 8].try_into().expect("4 bytes"));
                if w == 0 || h == 0 {
                    return Err("image PNG sans dimension".into());
                }
                size = Some((w, h, bytes[body + 9]));
            }
            b"tRNS" => trns = true,
            // Palette and transparency chunks come before the pixels.
            b"IDAT" | b"IEND" => break,
            _ => {}
        }
        pos = body.saturating_add(len).saturating_add(4);
    }
    let (width, height, colour) = size.ok_or("en-t\u{ea}te PNG introuvable")?;
    Ok(PngInfo {
        width,
        height,
        has_alpha: matches!(colour, 4 | 6) || trns,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = (body.len() as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v.extend_from_slice(&[0, 0, 0, 0]); // CRC is not read
        v
    }

    fn png(w: u32, h: u32, colour: u8, trns: bool) -> Vec<u8> {
        let mut v = PNG_SIGNATURE.to_vec();
        let mut ihdr = w.to_be_bytes().to_vec();
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
        v.extend(chunk(b"IHDR", &ihdr));
        if trns {
            v.extend(chunk(b"tRNS", &[0, 0]));
        }
        v.extend(chunk(b"IDAT", &[1, 2, 3]));
        v.extend(chunk(b"IEND", &[]));
        v
    }

    #[test]
    fn png_alpha_comes_from_colour_type_or_trns() {
        let rgba = png_info(&png(1920, 200, 6, false)).unwrap();
        assert_eq!((rgba.width, rgba.height, rgba.has_alpha), (1920, 200, true));
        assert!(png_info(&png(4, 4, 4, false)).unwrap().has_alpha);
        assert!(!png_info(&png(4, 4, 2, false)).unwrap().has_alpha);
        assert!(png_info(&png(4, 4, 2, true)).unwrap().has_alpha);
    }

    #[test]
    fn png_refuses_other_bytes_and_cut_files() {
        assert!(png_info(b"GIF89a....").is_err());
        assert!(png_info(&[]).is_err());
        let mut cut = png(4, 4, 6, false);
        cut.truncate(20);
        assert!(png_info(&cut).is_err());
        assert!(png_info(&png(0, 4, 6, false)).is_err());
    }

    #[test]
    fn lower_third_needs_a_first_line_and_valid_style() {
        assert!(LowerThird::new("", "Directrice").problem().is_some());
        assert_eq!(LowerThird::new("Ana Roy", "").problem(), None);
        let mut l = LowerThird::new("Ana Roy", "Directrice");
        l.plate_colour = "rouge".into();
        assert!(l.problem().unwrap().contains("#rrggbb"));
        l.plate_colour = "#aabbcc".into();
        l.plate_opacity = 1.5;
        assert!(l.problem().is_some());
    }

    #[test]
    fn lower_third_reaches_the_player_as_a_text_cue() {
        let mut l = LowerThird::new("Ana Roy", "Directrice");
        l.anchor = Anchor::BottomRight;
        let v = l.player_cue("LT 1", 5000);
        assert_eq!(v["type"], "text");
        assert_eq!(v["props"]["text"], "Ana Roy\nDirectrice");
        assert_eq!(v["props"]["align"], "right");
        assert_eq!(v["props"]["valign"], "bottom");
        assert_eq!(v["props"]["duration"], 5.0);
        assert_eq!(v["props"]["fadeIn"], 0.3);
        let one = LowerThird::new("Ana Roy", "").player_cue("", 0);
        assert_eq!(one["props"]["text"], "Ana Roy");
        assert_eq!(one["props"]["duration"], 0.0);
    }

    #[test]
    fn still_must_be_a_png_and_keeps_transparency() {
        assert!(Still::new("").problem().is_some());
        assert!(Still::new("logo.jpg").problem().unwrap().contains(".png"));
        assert_eq!(Still::new("C:/gfx/logo.PNG").problem(), None);
        let mut s = Still::new("logo.png");
        s.anchor = Anchor::TopLeft;
        s.scale_pct = 50.0;
        let v = s.player_cue("Logo", 0);
        assert_eq!(v["type"], "image");
        assert_eq!(v["props"]["alpha"], "keep");
        assert_eq!(v["props"]["scaleX"], 0.5);
        assert_eq!(v["props"]["posX"], -5.0);
        assert_eq!(v["props"]["posY"], 5.0);
        s.scale_pct = 0.0;
        assert!(s.problem().is_some());
    }

    #[test]
    fn anchors_round_trip_by_name() {
        for a in Anchor::ALL {
            assert_eq!(Anchor::parse(a.text()), Some(a));
        }
        assert_eq!(Anchor::parse("middle"), None);
    }
}
