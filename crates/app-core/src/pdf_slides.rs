//! A PDF presentation turned into slide pictures (ADR-0018 phase 2), with
//! `hayro`, a rasterizer written in Rust: no outside program and no network.
//! The PDF is data only; scripts and links in it are never run or followed.
//! Each import writes into a new folder and never overwrites an earlier one.

use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::Pdf;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Largest PDF read.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// Most pages of one presentation (the same as the slide limit).
const MAX_PAGES: usize = cablepath_showctl::slides::MAX_SLIDES;
/// The pictures fit inside this, the usual size of a show screen.
const WIDTH: f32 = 1920.0;
const HEIGHT: f32 = 1080.0;

/// The pictures of one imported PDF.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rendered {
    /// The PDF's own name, without `.pdf`.
    pub deck: String,
    /// One PNG per page, in page order, as full paths.
    pub files: Vec<String>,
    /// Speaker notes, in the same order; empty for a PDF.
    pub notes: Vec<String>,
}

/// Draw every page of `pdf` into a new folder under `slides_root`, keeping a
/// copy of the PDF beside the pictures. Nothing is left behind on failure.
pub fn render_pdf(pdf: &str, slides_root: &Path) -> Result<Rendered, String> {
    let source = Path::new(pdf.trim());
    let mut bytes = Vec::new();
    std::fs::File::open(source)
        .map_err(|e| format!("PDF illisible : {e}"))?
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!("PDF illisible : {e}"))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err("PDF trop gros (plus de 200 Mo)".into());
    }
    let (deck, folder) = new_deck_folder(source, slides_root)?;
    // A damaged file must not take the window down with it.
    let drawn = std::panic::catch_unwind(|| draw(bytes, &folder))
        .unwrap_or_else(|_| Err("ce PDF ne peut pas \u{ea}tre dessin\u{e9}".into()));
    match drawn {
        Ok(files) => Ok(Rendered {
            deck,
            notes: vec![String::new(); files.len()],
            files,
        }),
        Err(e) => {
            // Only the folder made just above.
            let _ = std::fs::remove_dir_all(&folder);
            Err(e)
        }
    }
}

/// The deck's name (the file's, without extension) and a new folder for it.
pub(crate) fn new_deck_folder(
    source: &Path,
    slides_root: &Path,
) -> Result<(String, PathBuf), String> {
    let deck = source
        .file_stem()
        .map(|s| s.to_string_lossy().trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "Diapos".to_string());
    let unique = uuid::Uuid::new_v4().simple().to_string();
    let folder = slides_root.join(format!("{}-{}", safe_name(&deck), &unique[..8]));
    std::fs::create_dir_all(&folder).map_err(|e| format!("dossier des diapos : {e}"))?;
    Ok((deck, folder))
}

/// The deck's name as a folder name on any system.
fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(60)
        .collect();
    clean.trim().to_string()
}

fn draw(bytes: Vec<u8>, folder: &PathBuf) -> Result<Vec<String>, String> {
    std::fs::write(folder.join("original.pdf"), &bytes)
        .map_err(|e| format!("copie du PDF : {e}"))?;
    let pdf = Pdf::new(bytes)
        .map_err(|_| "PDF ab\u{ee}m\u{e9} ou prot\u{e9}g\u{e9} par mot de passe".to_string())?;
    let pages = pdf.pages();
    if pages.is_empty() {
        return Err("ce PDF n\u{2019}a aucune page".into());
    }
    if pages.len() > MAX_PAGES {
        return Err("trop de pages pour une seule pr\u{e9}sentation".into());
    }
    let cache = RenderCache::new();
    let interpreter = InterpreterSettings::default();
    let settings = RenderSettings::default();
    let mut files = Vec::with_capacity(pages.len());
    for (i, page) in pages.iter().enumerate() {
        let (w, h) = page.render_dimensions();
        if !(w.is_finite() && h.is_finite() && w >= 1.0 && h >= 1.0) {
            return Err(format!("page {} sans dimension", i + 1));
        }
        let scale = (WIDTH / w).min(HEIGHT / h);
        if w * scale < 1.0 || h * scale < 1.0 {
            return Err(format!("page {} trop allong\u{e9}e", i + 1));
        }
        let picture = render(
            page,
            &cache,
            &interpreter,
            &settings,
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let png = picture
            .into_png()
            .map_err(|_| format!("page {} : image impossible", i + 1))?;
        let path = folder.join(format!("page-{:03}.png", i + 1));
        std::fs::write(&path, png).map_err(|e| format!("page {} : {e}", i + 1))?;
        files.push(path.to_string_lossy().into_owned());
    }
    Ok(files)
}
