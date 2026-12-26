//! Project intake (ADR-0016): files dropped on a project are copied to a staging folder
//! outside it, read by the rules of `cablepath-intake`, reviewed, and written only on apply.
//!
//! - A file name and a file are data: only the last component of a name is used.
//! - Nothing existing is overwritten or removed; an id or a name already there is skipped.
//! - What an apply writes to gear, video, projection, audio and the intake record goes in
//!   one transaction. Drawings, cable sheets and the app files use their own imports.
//! - No cable length is read here, and a projection distance stays 0 (unresolved).

use crate::intake_bounds::check_workbook;
use crate::workspace::{MAX_SHEET_BYTES, is_sheet_file};
use crate::{AppError, ProjectWorkspace};
use base64::Engine as _;
use cablepath_app_dto::SheetReadDto;
use cablepath_app_dto::intake::*;
use cablepath_audio::scene::{Scene, StripState};
use cablepath_domain::Length;
use cablepath_gear::{Gear, Item};
use cablepath_intake::{
    EquipmentList, FileKind, Kind, ListOptions, MAX_UNITS, ModelMatch, Product, RULES_VERSION,
};
use cablepath_ledwall::{LedProject, Wall, screen::Screen};
use cablepath_library::{DeviceModel, gear_link};
use cablepath_project_store::{IntakeDocs, SourcePolicy, sha256_file};
use cablepath_rigging::project::{ProjectorSetup, RiggingProject};
use cablepath_rigging::projector::{Aspect, Lens};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// Largest file that can be staged.
const MAX_FILE: u64 = 512 * 1024 * 1024;
/// Largest table (CSV, workbook, PDF) that is read for its lines.
const MAX_TABLE: u64 = 32 * 1024 * 1024;
const MAX_MICROPHONES: usize = 32;
/// Longest screen name `cablepath_ledwall` accepts, in bytes.
const MAX_SCREEN_NAME: usize = 80;
const MAX_WALL_SIDE: u32 = 500;
/// Most unit items a product already placed by units is grown to.
const MAX_EXPANDED: u32 = 500;
/// Most lines one equipment list may hold.
const MAX_LINES: usize = 5_000;
/// Most equipment items one list, and one apply, may ask for.
const MAX_ITEMS: usize = 5_000;

fn refuse(message: impl Into<String>) -> AppError {
    AppError::Rules(message.into())
}

fn temp_err(e: std::io::Error) -> AppError {
    refuse(format!("copie temporaire impossible ; détail : {e}"))
}

/// What a staged file gave when read as its kind.
#[derive(Default)]
struct Reading {
    problem: String,
    sheet: Option<String>,
    sheets: Vec<String>,
    header_line: Option<usize>,
    headers: Vec<String>,
    quantity_column: Option<usize>,
    name_column: Option<usize>,
    head: Vec<(usize, Vec<String>)>,
    line_count: u32,
    skipped: Vec<IntakeSkippedDto>,
    needs_columns: bool,
    /// Documents that are tables or PDFs: why they gave no equipment.
    note: String,
    /// Equipment lists only.
    list: Option<EquipmentList>,
}

struct Staged {
    /// Applied and reviewed. `None` until [`ProjectWorkspace::settle_ticks`] has decided.
    tick: Option<bool>,
    /// The operator ticked or unticked it: a new reading keeps that.
    by_hand: bool,
    id: String,
    /// Shown, and unique among the staged files: a second `a.csv` is `a.csv (2)`.
    name: String,
    path: PathBuf,
    size: u64,
    sha256: String,
    detected: FileKind,
    kind: FileKind,
    options: ListOptions,
    reading: Reading,
}

impl Staged {
    /// Ticked, and read without a problem.
    fn ticked_and_readable(&self) -> bool {
        self.tick == Some(true) && self.reading.problem.is_empty()
    }

    /// The name of the copy, with its real extension.
    fn file_name(&self) -> String {
        self.path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    }
}

struct Upload {
    id: String,
    name: String,
    path: PathBuf,
    received: u64,
}

/// The staging folder of one open project. Dropping it removes the copies.
pub(crate) struct Staging {
    /// Sent back with every command, so a late one never lands in another project.
    session: String,
    /// Grows with every change of the files, their reading or their ticks.
    revision: u64,
    dir: Option<PathBuf>,
    next: u32,
    files: Vec<Staged>,
    uploads: BTreeMap<String, Upload>,
}

impl Default for Staging {
    fn default() -> Self {
        static SESSIONS: AtomicU64 = AtomicU64::new(1);
        let n = SESSIONS.fetch_add(1, Ordering::Relaxed);
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        Staging {
            session: format!("{n}-{at}"),
            revision: 0,
            dir: None,
            next: 0,
            files: Vec::new(),
            uploads: BTreeMap::new(),
        }
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        self.clear();
    }
}

impl Staging {
    fn clear(&mut self) {
        self.revision += 1;
        self.files.clear();
        self.uploads.clear();
        if let Some(dir) = self.dir.take() {
            // Only our own copies; the operator's files are elsewhere.
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// `<temp>/stagebay-intake-<pid>-<counter>`, a folder that did not exist before.
    fn root(&mut self) -> Result<PathBuf, AppError> {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        if let Some(d) = &self.dir {
            return Ok(d.clone());
        }
        loop {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir =
                std::env::temp_dir().join(format!("stagebay-intake-{}-{n}", std::process::id()));
            let mut builder = std::fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            match builder.create(&dir) {
                Ok(()) => {
                    self.dir = Some(dir.clone());
                    return Ok(dir);
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(temp_err(e)),
            }
        }
    }

    /// A new file id and the path `<root>/<id>/<name>` of its copy.
    fn slot(&mut self, name: &str) -> Result<(String, PathBuf), AppError> {
        let root = self.root()?;
        self.next += 1;
        let id = format!("f{}", self.next);
        let dir = root.join(&id);
        std::fs::create_dir(&dir).map_err(temp_err)?;
        Ok((id, dir.join(name)))
    }

    fn check(&self, session: &str) -> Result<(), AppError> {
        if session == self.session {
            return Ok(());
        }
        Err(refuse(
            "ces fichiers appartiennent à un autre projet ou à une revue fermée : rien n’a été fait",
        ))
    }

    /// Only one cable sheet is applied: ticking one unticks the others.
    fn untick_other_cables(&mut self, id: &str) {
        for f in &mut self.files {
            if f.id != id && f.kind == FileKind::CableSheet {
                f.tick = Some(false);
            }
        }
    }

    fn file(&self, id: &str) -> Result<usize, AppError> {
        self.files
            .iter()
            .position(|f| f.id == id)
            .ok_or_else(|| refuse(format!("fichier inconnu dans l’import : {id}")))
    }

    /// Detect and read a complete copy, and list it.
    fn admit(&mut self, id: String, name: String, path: PathBuf) -> Result<(), AppError> {
        let size = std::fs::metadata(&path).map_err(temp_err)?.len();
        let sha256 = sha256_file(&path)?;
        let detected = detect(&name, &path, size);
        let mut shown = name.clone();
        let mut n = 2;
        while self.files.iter().any(|f| f.name == shown) {
            shown = format!("{name} ({n})");
            n += 1;
        }
        let mut f = Staged {
            tick: None,
            by_hand: false,
            id,
            name: shown,
            path,
            size,
            sha256,
            detected,
            kind: detected,
            options: ListOptions::default(),
            reading: Reading::default(),
        };
        f.reading = read(&f);
        self.files.push(f);
        self.revision += 1;
        Ok(())
    }

    fn delete_copy(path: &Path) {
        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// One chunk of a file sent by the page. Any refusal drops the partial upload.
    fn write(
        &mut self,
        upload: &str,
        name: &str,
        offset: u64,
        data: &str,
        last: bool,
        limit: u64,
    ) -> Result<(), AppError> {
        if upload.is_empty()
            || upload.len() > 64
            || !upload
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return Err(refuse("identifiant d’envoi refusé"));
        }
        let mut u = match self.uploads.remove(upload) {
            Some(u) => u,
            None => {
                let name = safe_name(name)?;
                if offset != 0 {
                    return Err(refuse(format!(
                        "envoi refusé : position {offset} au lieu de 0"
                    )));
                }
                let (id, path) = self.slot(&name)?;
                std::fs::File::create_new(&path).map_err(temp_err)?;
                Upload {
                    id,
                    name,
                    path,
                    received: 0,
                }
            }
        };
        let done = (|| {
            if offset != u.received {
                return Err(refuse(format!(
                    "envoi refusé : position {offset} au lieu de {}",
                    u.received
                )));
            }
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(data)
                .map_err(|_| refuse("envoi refusé : données illisibles"))?;
            u.received += bytes.len() as u64;
            if u.received > limit {
                return Err(refuse("fichier refusé : plus de 512 Mo"));
            }
            if last && u.received == 0 {
                return Err(refuse(format!("fichier vide refusé : {}", u.name)));
            }
            std::fs::OpenOptions::new()
                .append(true)
                .open(&u.path)
                .and_then(|mut f| f.write_all(&bytes))
                .map_err(temp_err)
        })();
        if let Err(e) = done {
            Self::delete_copy(&u.path);
            return Err(e);
        }
        if !last {
            self.uploads.insert(upload.to_string(), u);
            return Ok(());
        }
        let path = u.path.clone();
        self.admit(u.id, u.name, u.path).inspect_err(|_| {
            Self::delete_copy(&path);
        })
    }

    /// Copy files picked by the operator: all of them or none.
    fn add(&mut self, paths: &[String]) -> Result<(), AppError> {
        let mut checked = Vec::new();
        for p in paths {
            let path = Path::new(p);
            if !path.is_absolute() || crate::is_remote_path(path) {
                return Err(refuse(format!(
                    "chemin refusé : indiquez le chemin absolu d’un fichier local ({p})"
                )));
            }
            let meta = std::fs::metadata(path).map_err(|e| {
                refuse(format!(
                    "fichier introuvable ou illisible : {p} (détail : {e})"
                ))
            })?;
            if !meta.is_file() {
                return Err(refuse(format!(
                    "chemin refusé : indiquez le chemin absolu d’un fichier local ({p})"
                )));
            }
            if meta.len() == 0 {
                return Err(refuse(format!("fichier vide refusé : {p}")));
            }
            if meta.len() > MAX_FILE {
                return Err(refuse("fichier refusé : plus de 512 Mo"));
            }
            checked.push((path, safe_name(p)?));
        }
        let before = self.files.len();
        for (source, name) in checked {
            let done = (|| {
                let (id, path) = self.slot(&name)?;
                // Copied by content: the staged file never inherits a read-only flag.
                let copied = (|| {
                    let mut from = std::fs::File::open(source)?.take(MAX_FILE + 1);
                    let mut to = std::fs::File::create_new(&path)?;
                    std::io::copy(&mut from, &mut to)
                })();
                match copied {
                    Ok(n) if n <= MAX_FILE => self.admit(id, name, path.clone()),
                    Ok(_) => Err(refuse("fichier refusé : plus de 512 Mo")),
                    Err(e) => Err(temp_err(e)),
                }
                .inspect_err(|_| Self::delete_copy(&path))
            })();
            if let Err(e) = done {
                for f in self.files.drain(before..) {
                    Self::delete_copy(&f.path);
                }
                return Err(e);
            }
        }
        Ok(())
    }

    fn remove(&mut self, id: &str) -> Result<(), AppError> {
        let i = self.file(id)?;
        let f = self.files.remove(i);
        self.revision += 1;
        Self::delete_copy(&f.path);
        Ok(())
    }

    /// Ticked equipment files that can be read, in drop order, limited to `only` when given.
    fn lists<'a>(&'a self, only: Option<&[String]>) -> Vec<(&'a str, &'a EquipmentList)> {
        self.files
            .iter()
            .filter(|f| f.ticked_and_readable())
            .filter(|f| only.is_none_or(|ids| ids.contains(&f.id)))
            .filter_map(|f| Some((f.id.as_str(), f.reading.list.as_ref()?)))
            .collect()
    }

    fn name_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.files
            .iter()
            .find(|f| f.id == id)
            .map_or(id, |f| f.name.as_str())
    }
}

/// The last component of a written name, safe as a file name on every system.
fn safe_name(raw: &str) -> Result<String, AppError> {
    let bad = || refuse("nom de fichier refusé");
    if raw.contains('\0') {
        return Err(bad());
    }
    let last = raw.rsplit(['/', '\\']).next().unwrap_or("").trim();
    if last == ".." {
        return Err(bad());
    }
    let mut name: String = last
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    name.truncate(name.trim_end_matches(['.', ' ']).len());
    if name.is_empty() {
        return Err(bad());
    }
    if is_device_name(&name) {
        name.insert(0, '_');
    }
    if name.len() > 150 {
        let (stem, ext) = match name.rsplit_once('.') {
            Some((s, e)) if e.len() <= 16 => (s.to_string(), format!(".{e}")),
            _ => (name.clone(), String::new()),
        };
        name = format!("{}{ext}", cut(&stem, 150 - ext.len()));
    }
    Ok(name)
}

/// A name Windows keeps for a device, whatever its extension (`NUL.txt`).
fn is_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_uppercase();
    let numbered = ["COM", "LPT"].iter().any(|p| {
        stem.strip_prefix(p)
            .is_some_and(|n| n.chars().count() == 1 && "0123456789¹²³".contains(n))
    });
    numbered || ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&stem.as_str())
}

/// `text` cut to at most `max` bytes, on a character limit.
fn cut(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, e)| e.to_lowercase())
        .unwrap_or_default()
}

/// What a file is. Only tables of a readable size are read whole.
fn detect(name: &str, path: &Path, size: u64) -> FileKind {
    let mut head = Vec::new();
    let _ = std::fs::File::open(path).and_then(|f| f.take(1024).read_to_end(&mut head));
    let by_name = matches!(
        extension(name).as_str(),
        "dwg" | "dxf" | "avoffice" | "ledwall"
    );
    if by_name || !cablepath_intake::is_table(name, &head) {
        return cablepath_intake::detect(name, &head);
    }
    if size > MAX_TABLE {
        return FileKind::Document;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return FileKind::Document;
    };
    let kind = guarded(|| {
        check_workbook(&bytes)?;
        Ok(cablepath_intake::detect(name, &bytes))
    });
    // A refused workbook stays a list, so that its reading says why.
    kind.unwrap_or(FileKind::EquipmentList)
}

/// Run a file reader: a panic in it refuses the file, it never takes the application down.
fn guarded<T>(read: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(read))
        .unwrap_or_else(|_| Err("fichier illisible : structure non prise en charge".into()))
}

fn shown(cells: &[(usize, Vec<String>)]) -> Vec<(usize, Vec<String>)> {
    let short = |c: &String| match c.char_indices().nth(60) {
        Some((i, _)) => format!("{}…", &c[..i]),
        None => c.clone(),
    };
    cells
        .iter()
        .map(|(l, c)| (*l, c.iter().map(short).collect()))
        .collect()
}

/// Read a staged file as its kind. A refusal is a `problem`, never a lost file.
fn read(f: &Staged) -> Reading {
    let bytes = |max: u64| -> Result<Vec<u8>, String> {
        if f.size > max {
            return Err("fichier de plus de 32 Mo : non lu".into());
        }
        let b = std::fs::read(&f.path).map_err(|e| format!("lecture impossible ; détail : {e}"))?;
        check_workbook(&b)?;
        Ok(b)
    };
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let done = guarded(|| -> Result<Reading, String> {
        Ok(match f.kind {
            FileKind::Document => Reading {
                // Only for a file the core kept as a document itself.
                note: if f.detected == FileKind::Document {
                    unread_list(f)
                } else {
                    String::new()
                },
                ..Default::default()
            },
            FileKind::Drawing => {
                if !matches!(extension(&f.file_name()).as_str(), "dwg" | "dxf") {
                    return Err("un plan doit être un fichier DWG ou DXF".into());
                }
                Reading::default()
            }
            FileKind::EquipmentList => {
                let b = bytes(MAX_TABLE)?;
                if !cablepath_intake::is_table(&f.file_name(), &b) {
                    return Err("ce fichier n’est pas un tableau (CSV, Excel ou PDF)".into());
                }
                let l = cablepath_intake::read_list(&b, &f.options)
                    .map_err(|e| format!("liste illisible ; détail : {e}"))?;
                if l.lines.len() > MAX_LINES {
                    return Err(format!(
                        "liste trop longue : {} lignes, au plus {MAX_LINES}",
                        l.lines.len()
                    ));
                }
                let items: usize = cablepath_intake::products(&[("", &l)])
                    .iter()
                    .map(|p| p.units().len())
                    .sum();
                if items > MAX_ITEMS {
                    return Err(format!(
                        "liste trop grosse : {items} équipements, au plus {MAX_ITEMS}"
                    ));
                }
                Reading {
                    problem: if l.lines.is_empty() {
                        "aucune ligne avec une quantité et un produit : choisissez la ligne d’en-tête et les colonnes".into()
                    } else {
                        String::new()
                    },
                    sheet: l.sheet.clone(),
                    sheets: l.sheets.clone(),
                    header_line: l.header_line,
                    headers: l.headers.clone(),
                    quantity_column: l.quantity_column,
                    name_column: l.name_column,
                    head: shown(&l.head),
                    line_count: count(l.lines.len()),
                    skipped: l
                        .skipped
                        .iter()
                        .map(|s| IntakeSkippedDto {
                            row: count(s.row),
                            text: s.text.clone(),
                            reason: s.reason.to_string(),
                        })
                        .collect(),
                    needs_columns: false,
                    note: String::new(),
                    list: Some(l),
                }
            }
            FileKind::CableSheet => {
                // The same limits as the pull sheet import, said when the file arrives.
                if !is_sheet_file(&f.path) {
                    return Err(
                        "feuille de câbles en format non pris en charge : enregistrez-la en CSV, Excel, OpenDocument ou PDF".into(),
                    );
                }
                if f.size > MAX_SHEET_BYTES {
                    return Err("feuille de câbles de plus de 16 Mo : non lue".into());
                }
                let b = bytes(MAX_TABLE)?;
                let options = cablepath_pullsheet::ReadOptions {
                    sheet: f.options.sheet.clone(),
                    header_line: f.options.header_line,
                    mapping: None,
                };
                let s = cablepath_pullsheet::read(&b, &options)
                    .map_err(|e| format!("feuille de câbles illisible ; détail : {e}"))?;
                Reading {
                    sheet: s.sheet.clone(),
                    sheets: s.sheets.clone(),
                    header_line: Some(s.header_line),
                    headers: s.headers.clone(),
                    head: shown(&s.head),
                    line_count: count(s.rows.len()),
                    needs_columns: !s.missing.is_empty()
                        || s.auto_mapped && !s.ambiguous.is_empty(),
                    ..Default::default()
                }
            }
            FileKind::AvOffice => {
                let p = cablepath_avoffice::parse(&bytes(MAX_TABLE)?)
                    .map_err(|e| format!("fichier AV OFFICE refusé ; détail : {e}"))?;
                Reading {
                    line_count: count(p.nodes.len()),
                    ..Default::default()
                }
            }
            FileKind::LedWall => {
                if extension(&f.file_name()) != "ledwall" {
                    return Err("fichier .ledwall attendu".into());
                }
                let b = bytes(MAX_TABLE)?;
                let text = String::from_utf8_lossy(&b);
                let r = cablepath_ledwall::import::import_ledwall(&text)
                    .map_err(|e| format!("fichier .ledwall refusé ; détail : {e}"))?;
                Reading {
                    line_count: count(r.project.walls.len() + r.project.screens.len()),
                    ..Default::default()
                }
            }
        })
    });
    done.unwrap_or_else(|problem| Reading {
        problem,
        ..Default::default()
    })
}

/// Why a table or a PDF kept as a document gave no equipment; empty for any other file.
fn unread_list(f: &Staged) -> String {
    let mut head = Vec::new();
    let _ = std::fs::File::open(&f.path).and_then(|x| x.take(1024).read_to_end(&mut head));
    if !cablepath_intake::is_table(&f.file_name(), &head) {
        return String::new();
    }
    if f.size > MAX_TABLE {
        return "fichier de plus de 32 Mo : non lu".into();
    }
    let read = std::fs::read(&f.path)
        .map_err(|e| format!("lecture impossible ; détail : {e}"))
        .and_then(|b| {
            check_workbook(&b)?;
            cablepath_intake::read_list(&b, &ListOptions::default()).map_err(|e| e.to_string())
        });
    match read {
        Err(why) => why,
        Ok(l) if l.lines.is_empty() => "aucune liste d’équipement trouvée dans ce fichier".into(),
        Ok(_) => String::new(),
    }
}

/// [`guarded`] for a step of the apply: a parser that panics there fails its file, and the
/// page still gets its reply.
fn guarded_apply<T>(run: impl FnOnce() -> Result<T, AppError>) -> Result<T, AppError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .unwrap_or_else(|_| Err(refuse("fichier illisible : structure non prise en charge")))
}

/// The library models, built once.
fn models() -> &'static [DeviceModel] {
    static MODELS: OnceLock<Vec<DeviceModel>> = OnceLock::new();
    MODELS.get_or_init(gear_link::models)
}

fn model_dto(id: &str) -> IntakeModelDto {
    let name = models()
        .iter()
        .find(|m| m.id == id)
        .map_or_else(|| id.to_string(), |m| m.name.clone());
    IntakeModelDto {
        id: id.to_string(),
        name,
    }
}

struct ScreenFound {
    id: String,
    product_key: String,
    name: String,
    size: Option<(i64, i64)>,
    pixels: (u32, u32),
}

struct ProjectorFound {
    id: String,
    product_key: String,
    label: String,
    lens: Lens,
    wanted_width: Option<i64>,
}

struct LedFound {
    product_key: String,
    name: String,
    quantity: u32,
    tile_id: Option<String>,
}

/// What a set of equipment files would give. Pure: no project data.
struct Review {
    products: Vec<Product>,
    screens: Vec<ScreenFound>,
    projectors: Vec<ProjectorFound>,
    led: Vec<LedFound>,
    microphones: Vec<String>,
}

/// A name not used yet, at most `MAX_SCREEN_NAME` bytes.
fn distinct(used: &mut BTreeSet<String>, name: &str) -> String {
    // A lot or numbered name keeps its end, which tells it apart.
    let fit = |suffix: &str| {
        let room = MAX_SCREEN_NAME - suffix.len();
        if name.len() <= room {
            return format!("{name}{suffix}");
        }
        let tail = name.rfind(' ').map_or("", |i| &name[i..]);
        let tail = if tail.len() < 16 { tail } else { "" };
        format!("{}{tail}{suffix}", cut(name, room - tail.len()).trim_end())
    };
    let mut out = fit("");
    let mut n = 2;
    while !used.insert(out.clone()) {
        out = fit(&format!(" ({n})"));
        n += 1;
    }
    out
}

fn review(lists: &[(&str, &EquipmentList)], files: &Staging) -> Review {
    let products = cablepath_intake::products(lists);
    let of = |k: Kind| products.iter().filter(move |p| p.identity.kind == k);
    let unit_id =
        |prefix: &str, id: &str| format!("{prefix}{}", id.strip_prefix("ps").unwrap_or(id));

    // The one projector lens and the one screen size of the sheet, never a choice among two:
    // a second lens product counts even when its throw cannot be read.
    let mut lenses = of(Kind::ProjectorLens);
    let only = match (lenses.next(), lenses.next()) {
        (Some(p), None) => cablepath_intake::throw_range(&p.name).map(|t| (p, t)),
        _ => None,
    };
    let lens = match only {
        Some((p, (min, max))) => Lens {
            name: p.name.clone(),
            throw_min_milli: min,
            throw_max_milli: max,
            shift_up_milli: None,
            shift_down_milli: None,
            shift_side_milli: None,
            source: p
                .sources
                .first()
                .map(|s| format!("{}, ligne {}", files.name_of(&s.file), s.row))
                .unwrap_or_default(),
        },
        None => Lens {
            name: String::new(),
            throw_min_milli: 0,
            throw_max_milli: 0,
            shift_up_milli: None,
            shift_down_milli: None,
            shift_side_milli: None,
            source: String::new(),
        },
    };
    let sizes: BTreeSet<Option<(i64, i64)>> = of(Kind::ProjectionScreen)
        .map(|p| cablepath_intake::feet_size(&p.name))
        .collect();
    let wanted_width = match sizes.iter().collect::<Vec<_>>().as_slice() {
        [Some((w, _))] => Some(*w),
        _ => None,
    };
    let rasters: BTreeSet<Option<(u32, u32)>> = of(Kind::Projector)
        .map(|p| cablepath_intake::pixels(&p.name))
        .collect();
    let pixels = match rasters.iter().collect::<Vec<_>>().as_slice() {
        [Some(p)] => *p,
        _ => (1920, 1080),
    };

    let mut used = BTreeSet::new();
    let screens = of(Kind::ProjectionScreen)
        .flat_map(|p| p.units().into_iter().map(move |u| (p, u)))
        .map(|(p, (id, name))| ScreenFound {
            id: unit_id("psc", &id),
            product_key: p.key.clone(),
            name: distinct(&mut used, &name),
            size: cablepath_intake::feet_size(&p.name),
            pixels,
        })
        .collect();
    let mut used = BTreeSet::new();
    let projectors = of(Kind::Projector)
        .flat_map(|p| p.units().into_iter().map(move |u| (p, u)))
        .map(|(p, (id, name))| ProjectorFound {
            id: unit_id("psp", &id),
            product_key: p.key.clone(),
            label: distinct(&mut used, &name),
            lens: lens.clone(),
            wanted_width,
        })
        .collect();
    let mut used = BTreeSet::new();
    let led = of(Kind::LedTile)
        .map(|p| LedFound {
            product_key: p.key.clone(),
            name: distinct(&mut used, &p.short),
            quantity: p.quantity,
            tile_id: match &p.model {
                ModelMatch::Exact(id) => cablepath_avolib::tile(id).map(|t| t.id.to_string()),
                _ => None,
            },
        })
        .collect();
    let microphones = of(Kind::Microphone)
        .flat_map(|p| p.units())
        .map(|u| u.1)
        .take(MAX_MICROPHONES)
        .collect();
    Review {
        screens,
        projectors,
        led,
        microphones,
        products,
    }
}

/// The unit number of `id` when it is an item of the product `key`.
fn unit_number(id: &str, key: &str) -> Option<u32> {
    let n = id
        .strip_prefix("ps-")?
        .strip_prefix(key)?
        .strip_prefix('-')?;
    n.chars()
        .all(|c| c.is_ascii_digit())
        .then(|| n.parse().ok())
        .flatten()
}

fn lot_id(p: &Product) -> String {
    format!("ps-{}-lot", p.key)
}

fn unit_numbers(p: &Product, gear: &Gear) -> Vec<u32> {
    gear.items
        .iter()
        .filter_map(|i| unit_number(&i.id, &p.key))
        .collect()
}

/// The quantity a lot item stands for, read from its default name (`… ×60`); `None` once
/// the operator renamed it.
fn lot_quantity(p: &Product, gear: &Gear) -> Option<u32> {
    let (_, n) = gear.item(&lot_id(p))?.name.rsplit_once(" ×")?;
    n.parse().ok()
}

/// (new, present, beyond the sheet). An existing lot item covers the product; existing unit
/// items are grown by units; a lot item is only made for a product with no item yet.
fn presence(p: &Product, gear: &Gear) -> (u32, u32, u32) {
    let len = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    if gear.item(&lot_id(p)).is_some() {
        let beyond = lot_quantity(p, gear).map_or(0, |q| q.saturating_sub(p.quantity));
        return (0, 1, beyond);
    }
    let numbers = unit_numbers(p, gear);
    if numbers.is_empty() {
        let new = if p.quantity > MAX_UNITS {
            1
        } else {
            p.quantity
        };
        return (new, 0, 0);
    }
    let present = len(numbers.iter().filter(|n| **n <= p.quantity).count());
    (
        p.quantity.saturating_sub(present),
        present,
        len(numbers.len()) - present,
    )
}

/// The items a product adds to `gear`: none for an id already there.
fn new_items(p: &Product, gear: &Gear) -> Vec<(String, String)> {
    if presence(p, gear).0 == 0 {
        return Vec::new();
    }
    if unit_numbers(p, gear).is_empty() {
        return p.units();
    }
    (1..=p.quantity.min(MAX_EXPANDED))
        .map(|n| {
            let name = if p.quantity == 1 {
                p.short.clone()
            } else {
                format!("{} {n}", p.short)
            };
            (format!("ps-{}-{n}", p.key), name)
        })
        .filter(|(id, _)| gear.item(id).is_none())
        .collect()
}

/// The item every unit of a product is copied from: the library model with its default cards,
/// as the catalogue of the Gear page places it, or a device without ports.
fn template(model: Option<&str>) -> Result<Item, AppError> {
    let mut g = Gear::default();
    match model.and_then(|id| models().iter().find(|m| m.id == id)) {
        Some(m) => {
            let cards = cablepath_library::default_config(m).cards;
            gear_link::place_device(&mut g, "t", "t", &m.id, cards, None).map_err(refuse)?;
        }
        None => g.add_item("t", "t").map_err(refuse)?,
    }
    g.items.pop().ok_or_else(|| refuse("modèle introuvable"))
}

fn parsed<T: serde::de::DeserializeOwned + Default>(
    json: Option<String>,
    unreadable: &str,
) -> Result<T, AppError> {
    match json {
        None => Ok(T::default()),
        Some(j) => serde_json::from_str(&j).map_err(|e| refuse(format!("{unreadable} : {e}"))),
    }
}

fn json<T: serde::Serialize>(value: &T) -> Result<String, AppError> {
    serde_json::to_string(value)
        .map_err(|e| refuse(format!("enregistrement impossible ; détail : {e}")))
}

fn result(subject: &str, done: Result<u32, AppError>) -> IntakeResultDto {
    match done {
        Ok(added) => IntakeResultDto {
            ok: true,
            subject: subject.to_string(),
            added,
            message: String::new(),
        },
        Err(e) => IntakeResultDto {
            ok: false,
            subject: subject.to_string(),
            added: 0,
            message: e.to_string(),
        },
    }
}

/// A screen, projector or wall an apply made: its id in the review, and the name it had.
#[derive(serde::Serialize)]
struct Made {
    id: String,
    name: String,
}

/// What the equipment part of an apply created.
#[derive(Default, serde::Serialize)]
struct Created {
    gear: Vec<String>,
    screens: Vec<Made>,
    projectors: Vec<Made>,
    walls: Vec<Made>,
    microphones: Vec<String>,
}

/// The ids any earlier apply created under `what`. One the operator has since removed or
/// renamed stays applied: it is never made again without a word.
fn applied_ids(record: &serde_json::Value, what: &str) -> BTreeSet<String> {
    let applies = record["applies"].as_array().into_iter().flatten();
    applies
        .flat_map(|a| a["created"][what].as_array().into_iter().flatten())
        .filter_map(|m| m["id"].as_str().map(str::to_string))
        .collect()
}

/// Digits only, as our own folder names write them.
fn number(text: &str) -> Option<u64> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    digits.then(|| text.parse().ok()).flatten()
}

/// Is this folder laid out exactly as a staging folder: `f<n>` folders of plain files?
fn is_our_layout(dir: &Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.into_iter().all(|e| {
        let Ok(e) = e else { return false };
        let name = e.file_name();
        let ours = name
            .to_str()
            .and_then(|n| n.strip_prefix('f'))
            .is_some_and(|n| number(n).is_some());
        // `file_type` of an entry never follows a link.
        ours && e.file_type().is_ok_and(|t| t.is_dir())
            && std::fs::read_dir(e.path()).is_ok_and(|files| {
                files
                    .into_iter()
                    .all(|f| f.is_ok_and(|f| f.file_type().is_ok_and(|t| t.is_file())))
            })
    })
}

/// Remove the staging folders left in `temp` by processes that no longer live (a crash, a
/// kill). Strict: only a real folder named `stagebay-intake-<pid>-<n>`, private as we create
/// it, holding only what we put there, whose `alive(pid)` is false. Anything else stays.
pub fn sweep_intake_staging(temp: &Path, alive: &dyn Fn(u32) -> bool) {
    let Ok(entries) = std::fs::read_dir(temp) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some((pid, n)) = name
            .to_str()
            .and_then(|n| n.strip_prefix("stagebay-intake-"))
            .and_then(|n| n.split_once('-'))
        else {
            continue;
        };
        let (Some(pid), Some(_)) = (number(pid).and_then(|p| u32::try_from(p).ok()), number(n))
        else {
            continue;
        };
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        #[cfg(unix)]
        if std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777 != 0o700 {
            continue;
        }
        if meta.is_dir() && pid != std::process::id() && !alive(pid) && is_our_layout(&path) {
            // Removes links themselves, never what they point to.
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

impl ProjectWorkspace {
    /// Remove the dropped copies: the application is closing and nothing will be applied.
    pub fn release_intake(&mut self) {
        self.intake.clear();
    }

    /// Everything the review shows. Reads the project; writes nothing.
    pub fn intake_state(&self) -> Result<IntakeStateDto, AppError> {
        let known: BTreeSet<String> = self
            .store_ref()
            .sources()?
            .into_iter()
            .map(|s| s.sha256)
            .collect();
        // An unreadable document shows as empty here; apply refuses it.
        let gear = self.stored_gear().unwrap_or_default();
        let led = self.stored_led_project("").unwrap_or_default();
        let rigging: RiggingProject =
            parsed(self.store_ref().load_rigging()?, "rigging illisible").unwrap_or_default();
        let microphones_free = self.strips_free().unwrap_or(false);
        let record: serde_json::Value = parsed(
            self.store_ref().load_intake()?,
            "journal d’import illisible",
        )
        .unwrap_or_default();
        let made = |what| applied_ids(&record, what);
        let (made_screens, made_projectors, made_walls) =
            (made("screens"), made("projectors"), made("walls"));

        let staging = &self.intake;
        let files = staging
            .files
            .iter()
            .map(|f| {
                let r = &f.reading;
                IntakeFileDto {
                    id: f.id.clone(),
                    name: f.name.clone(),
                    path: f.path.to_string_lossy().into_owned(),
                    size: f.size,
                    kind: f.kind.key().into(),
                    detected: f.detected.key().into(),
                    problem: r.problem.clone(),
                    note: r.note.clone(),
                    sheet: r.sheet.clone(),
                    sheets: r.sheets.clone(),
                    header_line: r.header_line,
                    headers: r.headers.clone(),
                    quantity_column: r.quantity_column,
                    name_column: r.name_column,
                    head: r.head.clone(),
                    line_count: r.line_count,
                    skipped: r.skipped.clone(),
                    ticked: self.applies(f),
                    review: self.sheet_review(f).into(),
                    adds: self.adds(f),
                    already_known: known.contains(&f.sha256),
                }
            })
            .collect();

        let found = review(&staging.lists(None), staging);
        let products = found
            .products
            .iter()
            .map(|p| {
                let (new_count, present_count, extra_count) = presence(p, &gear);
                let (matched, model, suggestions) = match &p.model {
                    ModelMatch::Exact(id) => ("exact", Some(model_dto(id)), Vec::new()),
                    ModelMatch::Generic(id) => ("generic", Some(model_dto(id)), Vec::new()),
                    ModelMatch::Close(ids) => {
                        ("close", None, ids.iter().map(|i| model_dto(i)).collect())
                    }
                    ModelMatch::None => ("none", None, Vec::new()),
                };
                IntakeProductDto {
                    key: p.key.clone(),
                    name: p.name.clone(),
                    short: p.short.clone(),
                    quantity: p.quantity,
                    kind: p.identity.kind.key().into(),
                    department: p.identity.department.key().into(),
                    sure: p.identity.sure,
                    matched: matched.into(),
                    model,
                    suggestions,
                    sources: p
                        .sources
                        .iter()
                        .map(|s| IntakeSourceDto {
                            file: staging.name_of(&s.file).to_string(),
                            row: u32::try_from(s.row).unwrap_or(u32::MAX),
                            page: s.page,
                            quantity: s.quantity,
                        })
                        .collect(),
                    in_several_files: p.in_several_files,
                    new_count,
                    present_count,
                    extra_count,
                    preselected: p.preselected,
                }
            })
            .collect();
        let led_dto: Vec<IntakeLedDto> = found
            .led
            .into_iter()
            .map(|w| IntakeLedDto {
                present: made_walls.contains(&w.product_key)
                    || led.walls.iter().any(|x| x.name == w.name),
                product_key: w.product_key,
                name: w.name,
                quantity: w.quantity,
                tile_id: w.tile_id,
            })
            .collect();
        Ok(IntakeStateDto {
            rules_version: RULES_VERSION.into(),
            session: staging.session.clone(),
            revision: staging.revision,
            files,
            products,
            screens: found
                .screens
                .into_iter()
                .map(|s| IntakeScreenDto {
                    present: made_screens.contains(&s.id)
                        || led.screens.iter().any(|x| x.name == s.name),
                    id: s.id,
                    product_key: s.product_key,
                    name: s.name,
                    width_um: s.size.map(|s| s.0),
                    height_um: s.size.map(|s| s.1),
                    px_w: s.pixels.0,
                    px_h: s.pixels.1,
                    pixels_assumed: true,
                })
                .collect(),
            projectors: found
                .projectors
                .into_iter()
                .map(|p| IntakeProjectorDto {
                    present: made_projectors.contains(&p.id)
                        || rigging.projectors.iter().any(|x| x.label == p.label),
                    id: p.id,
                    product_key: p.product_key,
                    label: p.label,
                    lens_name: p.lens.name,
                    throw_min_milli: p.lens.throw_min_milli,
                    throw_max_milli: p.lens.throw_max_milli,
                    wanted_width_um: p.wanted_width,
                })
                .collect(),
            led_tiles: if led_dto.is_empty() && staging.files.is_empty() {
                Vec::new()
            } else {
                cablepath_avolib::tiles()
                    .iter()
                    .map(|t| IntakeModelDto {
                        id: t.id.into(),
                        name: t.name.into(),
                    })
                    .collect()
            },
            led: led_dto,
            microphones: found.microphones,
            microphones_free,
        })
    }

    fn strips_free(&self) -> Result<bool, AppError> {
        Ok(match self.store_ref().load_audio_strips()? {
            None => true,
            Some(j) => Scene::parse(&j)
                .map_err(|e| refuse(format!("audio illisible : {e}")))?
                .is_empty(),
        })
    }

    /// Why the intake leaves a cable sheet to the sheet review, decided from the lines
    /// the project has now: a sheet is never applied over lines without its diff.
    fn sheet_review(&self, f: &Staged) -> &'static str {
        if f.kind != FileKind::CableSheet || !f.reading.problem.is_empty() {
            ""
        } else if f.reading.needs_columns {
            "columns"
        } else if !self.planned.is_empty() {
            "replaces"
        } else {
            ""
        }
    }

    /// The one condition of a file that "Apply" writes: its box, the page's count and the
    /// apply all come from here.
    fn applies(&self, f: &Staged) -> bool {
        f.ticked_and_readable() && self.sheet_review(f).is_empty()
    }

    /// What an `.avoffice` file would add now, without the zero counts.
    fn adds(&self, f: &Staged) -> Vec<(String, u32)> {
        if f.kind != FileKind::AvOffice || !f.reading.problem.is_empty() {
            return Vec::new();
        }
        let Ok(p) = guarded_apply(|| self.avoffice_preview(&f.path)) else {
            return Vec::new();
        };
        [
            ("gear", p.new_items.len()),
            ("cables", p.patches.len()),
            ("racks", p.racks.len()),
            ("walls", p.walls.len()),
            ("networks", p.networks.len()),
        ]
        .into_iter()
        .filter(|(_, n)| *n > 0)
        .map(|(what, n)| (what.to_string(), u32::try_from(n).unwrap_or(u32::MAX)))
        .collect()
    }

    /// The starting tick of every file that has none yet (on arrival, or read again).
    fn settle_ticks(&mut self) -> Result<(), AppError> {
        let has_led = self.store_ref().load_led_project()?.is_some();
        for i in 0..self.intake.files.len() {
            let files = &self.intake.files;
            let f = &files[i];
            if f.tick.is_some() {
                continue;
            }
            let tick = f.reading.problem.is_empty()
                && match f.kind {
                    FileKind::CableSheet => {
                        self.sheet_review(f).is_empty()
                            && !files
                                .iter()
                                .any(|x| x.kind == FileKind::CableSheet && self.applies(x))
                    }
                    FileKind::LedWall => !has_led,
                    _ => true,
                };
            self.intake.files[i].tick = Some(tick);
        }
        Ok(())
    }

    pub fn intake_write(
        &mut self,
        session: &str,
        upload: &str,
        name: &str,
        offset: u64,
        data: &str,
        last: bool,
    ) -> Result<(), AppError> {
        self.intake.check(session)?;
        self.intake
            .write(upload, name, offset, data, last, MAX_FILE)?;
        self.settle_ticks()
    }

    pub fn intake_add(
        &mut self,
        session: &str,
        paths: &[String],
    ) -> Result<IntakeStateDto, AppError> {
        self.intake.check(session)?;
        self.intake.add(paths)?;
        self.settle_ticks()?;
        self.intake_state()
    }

    /// The operator's reading of a file; `None` everywhere is automatic.
    #[allow(clippy::too_many_arguments)]
    pub fn intake_set(
        &mut self,
        session: &str,
        file: &str,
        kind: Option<&str>,
        sheet: Option<&str>,
        header: Option<u32>,
        quantity: Option<u32>,
        name: Option<u32>,
    ) -> Result<IntakeStateDto, AppError> {
        self.intake.check(session)?;
        let i = self.intake.file(file)?;
        let kind = kind
            .map(|k| {
                FileKind::from_key(k)
                    .ok_or_else(|| refuse(format!("type de fichier inconnu : {k}")))
            })
            .transpose()?;
        let f = &mut self.intake.files[i];
        f.kind = kind.unwrap_or(f.detected);
        f.options = ListOptions {
            sheet: sheet.map(str::to_string),
            header_line: header.map(|h| h as usize),
            quantity: quantity.map(|c| c as usize),
            name: name.map(|c| c as usize),
        };
        f.reading = read(f);
        let f = &self.intake.files[i];
        let usable = f.reading.problem.is_empty() && self.sheet_review(f).is_empty();
        let f = &mut self.intake.files[i];
        if !usable {
            // It keeps no tick, so it unticks no other sheet either.
            if f.tick == Some(true) {
                f.by_hand = false;
            }
            f.tick = Some(false);
        } else if !f.by_hand {
            f.tick = None;
        } else if f.kind == FileKind::CableSheet && f.tick == Some(true) {
            self.intake.untick_other_cables(file);
        }
        self.settle_ticks()?;
        self.intake.revision += 1;
        self.intake_state()
    }

    pub fn intake_tick(
        &mut self,
        session: &str,
        file: &str,
        on: bool,
    ) -> Result<IntakeStateDto, AppError> {
        self.intake.check(session)?;
        let i = self.intake.file(file)?;
        let f = &self.intake.files[i];
        match self.sheet_review(f) {
            "replaces" if on => return Err(refuse(replaces(&f.name))),
            "columns" if on => return Err(refuse(choose_columns(&f.name))),
            _ => {}
        }
        if on && !f.reading.problem.is_empty() {
            return Err(refuse(f.reading.problem.clone()));
        }
        self.intake.revision += 1;
        let f = &mut self.intake.files[i];
        f.tick = Some(on);
        f.by_hand = true;
        if on && f.kind == FileKind::CableSheet {
            self.intake.untick_other_cables(file);
        }
        self.intake_state()
    }

    pub fn intake_remove(&mut self, session: &str, file: &str) -> Result<IntakeStateDto, AppError> {
        self.intake.check(session)?;
        self.intake.remove(file)?;
        self.intake_state()
    }

    pub fn intake_discard(&mut self, session: &str) -> Result<IntakeStateDto, AppError> {
        self.intake.check(session)?;
        self.intake.clear();
        self.intake_state()
    }

    /// Refuse, before anything is written, a choice that names nothing staged or that no
    /// document would accept.
    fn check_choices(&self, c: &IntakeChoicesDto) -> Result<(), AppError> {
        self.intake.check(&c.session)?;
        if c.revision != self.intake.revision {
            return Err(refuse(
                "la liste des fichiers a changé depuis cette revue : relisez-la puis appliquez",
            ));
        }
        let all = review(&self.intake.lists(None), &self.intake);
        let product = |key: &str| {
            all.products
                .iter()
                .find(|p| p.key == key)
                .ok_or_else(|| refuse(format!("produit inconnu dans l’import : {key}")))
        };
        for key in &c.products {
            product(key)?;
        }
        for (key, model) in &c.models {
            if !matches!(&product(key)?.model, ModelMatch::Close(ids) if ids.contains(model)) {
                return Err(refuse(format!(
                    "modèle {model} non proposé pour le produit {key}"
                )));
            }
        }
        for s in &c.screens {
            let found = all
                .screens
                .iter()
                .find(|x| x.id == s.id)
                .ok_or_else(|| refuse(format!("écran inconnu dans l’import : {}", s.id)))?;
            screen(&found.name, s)?;
        }
        for id in &c.projectors {
            if !all.projectors.iter().any(|p| p.id == *id) {
                return Err(refuse(format!("projecteur inconnu dans l’import : {id}")));
            }
        }
        for w in &c.walls {
            if !all.led.iter().any(|l| l.product_key == w.product_key) {
                return Err(refuse(format!(
                    "mur LED inconnu dans l’import : {}",
                    w.product_key
                )));
            }
            if cablepath_avolib::tile(&w.tile_id).is_none() {
                return Err(refuse(format!("tuile LED inconnue : {}", w.tile_id)));
            }
            let side = 1..=MAX_WALL_SIDE;
            if !side.contains(&w.cols) || !side.contains(&w.rows) {
                return Err(refuse(format!(
                    "mur LED {} : colonnes et rangées de 1 à 500",
                    w.product_key
                )));
            }
        }
        if c.microphones && all.microphones.is_empty() {
            return Err(refuse("aucun microphone dans les fichiers cochés"));
        }
        Ok(())
    }

    /// Import one file that is not an equipment list; returns what it added.
    fn apply_file(&mut self, i: usize) -> Result<u32, AppError> {
        let f = &self.intake.files[i];
        if !f.reading.problem.is_empty() {
            return Err(refuse(f.reading.problem.clone()));
        }
        let (kind, path, name) = (f.kind, f.path.clone(), f.name.clone());
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        // Asked again here: a sheet may have been imported since the review was shown.
        if self.sheet_review(f) == "replaces" {
            return Err(refuse(replaces(&name)));
        }
        Ok(match kind {
            // Equipment lists go with the documents transaction.
            FileKind::EquipmentList => 0,
            FileKind::Document => {
                let done = self
                    .store_mut()
                    .register_source(&path, SourcePolicy::Copy)?;
                u32::from(done.newly_registered)
            }
            FileKind::Drawing => {
                // The same content is one source: a plan the project has is left as it
                // is, and the plan that is open stays open. A new one is parsed before it
                // is registered, so a file that is no drawing leaves nothing behind.
                let sha256 = &self.intake.files[i].sha256;
                let held = self.store_ref().sources()?;
                if held
                    .iter()
                    .any(|s| s.sha256 == *sha256 && self.drawings.contains(&s.id))
                {
                    0
                } else {
                    self.add_drawing(&path, true)?;
                    1
                }
            }
            FileKind::CableSheet => {
                let f = &self.intake.files[i];
                let read = SheetReadDto {
                    sheet: f.options.sheet.clone(),
                    header_line: f.options.header_line.map(|l| l as u32),
                    ..Default::default()
                };
                let preview = self.preview_pullsheet_with(&path, &read)?;
                let columns = !preview.missing.is_empty()
                    || preview.auto_mapped && !preview.ambiguous.is_empty();
                let done = if columns {
                    Err(refuse(choose_columns(&name)))
                } else if preview.row_count == 0 {
                    Err(refuse("feuille de câbles sans ligne : rien n’est remplacé"))
                } else {
                    self.apply_pullsheet().map(|_| preview.row_count)
                };
                self.cancel_pullsheet();
                done?
            }
            FileKind::AvOffice => {
                let p = self.avoffice_preview(&path)?;
                self.store_mut()
                    .register_source(&path, SourcePolicy::Copy)?;
                self.avoffice_apply(&path, &[])?;
                count(
                    p.new_items.len()
                        + p.patches.len()
                        + p.racks.len()
                        + p.walls.len()
                        + p.networks.len(),
                )
            }
            FileKind::LedWall => {
                let added = self.intake.files[i].reading.line_count;
                self.import_ledwall(&path, false)?;
                added
            }
        })
    }

    /// Write what the operator accepted. Each file reports its own result; a file that fails
    /// stays staged.
    pub fn intake_apply(
        &mut self,
        c: &IntakeChoicesDto,
        at: &str,
    ) -> Result<IntakeReportDto, AppError> {
        self.check_choices(c)?;
        // Every document this apply will change must be readable before anything is written.
        let found = review(&self.intake.lists(None), &self.intake);
        if let Some(gear) = self.equipment_docs(c, &found)?.gear {
            let asked: usize = found
                .products
                .iter()
                .filter(|p| c.products.contains(&p.key))
                .map(|p| new_items(p, &gear).len())
                .sum();
            if asked > MAX_ITEMS {
                return Err(refuse(format!(
                    "{asked} équipements à créer, au plus {MAX_ITEMS} à la fois : décochez des fichiers"
                )));
            }
            for p in found
                .products
                .iter()
                .filter(|p| c.products.contains(&p.key))
            {
                if p.quantity > MAX_EXPANDED
                    && gear.item(&lot_id(p)).is_none()
                    && !unit_numbers(p, &gear).is_empty()
                {
                    return Err(refuse(format!(
                        "{} : {} unités demandées, au plus {MAX_EXPANDED} quand le projet les a déjà une par une",
                        p.short, p.quantity
                    )));
                }
            }
        }

        let ticked: Vec<String> = self
            .intake
            .files
            .iter()
            .filter(|f| f.tick == Some(true))
            .map(|f| f.id.clone())
            .collect();
        // A safe copy first (spec §13): if it cannot be saved, nothing changes.
        if !ticked.is_empty() {
            self.create_backup(at)?;
        }
        let mut results: BTreeMap<String, IntakeResultDto> = BTreeMap::new();
        let mut equipment: Vec<String> = Vec::new();
        for id in &ticked {
            let i = self.intake.file(id)?;
            let f = &self.intake.files[i];
            let (name, path) = (f.name.clone(), f.path.clone());
            if f.kind == FileKind::EquipmentList && f.reading.problem.is_empty() {
                // The original is kept first, so what is created always has its source.
                match self.store_mut().register_source(&path, SourcePolicy::Copy) {
                    Ok(_) => equipment.push(id.clone()),
                    Err(e) => {
                        results.insert(id.clone(), result(&name, Err(e.into())));
                    }
                }
                continue;
            }
            let done = guarded_apply(|| self.apply_file(i));
            results.insert(id.clone(), result(&name, done));
        }

        let mut destinations = Vec::new();
        if let Err(e) = self.apply_equipment(c, &equipment, &mut results, &mut destinations) {
            for id in &equipment {
                let name = self.intake.name_of(id).to_string();
                results.insert(id.clone(), result(&name, Err(e.clone())));
            }
            // What the other files wrote stays written, so it is still recorded.
            let recorded = self.record_alone(c, &results);
            if equipment.is_empty() {
                destinations.push(result("intake", Err(e)));
            } else if let Err(r) = recorded {
                destinations.push(result("intake", Err(r)));
            }
        }

        let mut out = Vec::new();
        for id in &ticked {
            if let Some(r) = results.remove(id) {
                if r.ok {
                    self.intake.remove(id)?;
                }
                out.push(r);
            }
        }
        out.extend(destinations);
        Ok(IntakeReportDto {
            results: out,
            left: self.intake_state()?,
        })
    }

    /// The stored documents the equipment choices change. `None`: not touched.
    fn equipment_docs(
        &self,
        c: &IntakeChoicesDto,
        found: &Review,
    ) -> Result<EquipmentDocs, AppError> {
        let gear = !found.products.is_empty() && !c.products.is_empty();
        let led = !found.screens.is_empty() && !c.screens.is_empty()
            || !found.led.is_empty() && !c.walls.is_empty();
        let rigging = !found.projectors.is_empty() && !c.projectors.is_empty();
        let audio = !found.microphones.is_empty() && c.microphones;
        let record = self.store_ref().load_intake()?;
        Ok(EquipmentDocs {
            gear: gear.then(|| self.stored_gear()).transpose()?,
            led: led
                .then(|| self.stored_led_project(&self.name()))
                .transpose()?,
            rigging: rigging
                .then(|| {
                    let p: RiggingProject =
                        parsed(self.store_ref().load_rigging()?, "rigging illisible")?;
                    if p.format != cablepath_rigging::project::FORMAT {
                        return Err(refuse(format!(
                            "rigging : format {} non pris en charge",
                            p.format
                        )));
                    }
                    Ok(p)
                })
                .transpose()?,
            audio_free: audio.then(|| self.strips_free()).transpose()?,
            record: match record {
                None => serde_json::json!({ "format": 1, "applies": [] }),
                Some(j) => serde_json::from_str(&j)
                    .ok()
                    .filter(|v: &serde_json::Value| v["applies"].is_array())
                    .ok_or_else(|| refuse("journal d’import illisible"))?,
            },
        })
    }

    /// Gear, video, projection, audio and the intake record, in one transaction.
    fn apply_equipment(
        &mut self,
        c: &IntakeChoicesDto,
        equipment: &[String],
        results: &mut BTreeMap<String, IntakeResultDto>,
        destinations: &mut Vec<IntakeResultDto>,
    ) -> Result<(), AppError> {
        let found = review(&self.intake.lists(Some(equipment)), &self.intake);
        // Read again: the other files of this apply may have changed the documents.
        let mut docs = self.equipment_docs(c, &found)?;
        let made_screens = applied_ids(&docs.record, "screens");
        let made_projectors = applied_ids(&docs.record, "projectors");
        let made_walls = applied_ids(&docs.record, "walls");
        let mut created = Created::default();
        let mut by_file: BTreeMap<String, u32> = BTreeMap::new();
        // A lot item is never changed: a sheet asking for more than it holds is only said.
        let stored = self.stored_gear().unwrap_or_default();
        let notes: Vec<IntakeResultDto> = found
            .products
            .iter()
            .filter_map(|p| {
                let has = lot_quantity(p, &stored).filter(|has| p.quantity > *has)?;
                let message = format!(
                    "{} : la feuille en indique {}, le lot du projet en compte {has} ; il n’est pas modifié",
                    p.short, p.quantity
                );
                Some(result("gear", Err(refuse(message))))
            })
            .collect();

        if let Some(gear) = &mut docs.gear {
            for p in found
                .products
                .iter()
                .filter(|p| c.products.contains(&p.key))
            {
                let items = new_items(p, gear);
                if items.is_empty() {
                    continue;
                }
                let model = c
                    .models
                    .iter()
                    .find(|m| m.0 == p.key)
                    .map(|m| m.1.as_str())
                    .or(match &p.model {
                        ModelMatch::Exact(id) => Some(id.as_str()),
                        ModelMatch::Generic(id) => Some(*id),
                        _ => None,
                    });
                let mut base = template(model)?;
                base.group = p.identity.department.label().to_string();
                base.notes = p
                    .sources
                    .iter()
                    .map(|s| {
                        let page = s.page.map(|p| format!(", page {p}")).unwrap_or_default();
                        format!("{}, ligne {}{page}", self.intake.name_of(&s.file), s.row)
                    })
                    .collect::<Vec<_>>()
                    .join("; ");
                // Each item is counted once: to the files in drop order, up to what each asks.
                let mut left = u32::try_from(items.len()).unwrap_or(u32::MAX);
                for f in equipment {
                    let asked = p
                        .sources
                        .iter()
                        .filter(|s| s.file == *f)
                        .fold(0u32, |n, s| n.saturating_add(s.quantity));
                    let taken = asked.min(left);
                    left -= taken;
                    *by_file.entry(f.clone()).or_default() += taken;
                }
                for (id, name) in items {
                    created.gear.push(id.clone());
                    gear.items.push(Item {
                        id,
                        name,
                        ..base.clone()
                    });
                }
            }
        }
        if let Some(led) = &mut docs.led {
            for choice in &c.screens {
                let Some(s) = found.screens.iter().find(|s| s.id == choice.id) else {
                    continue;
                };
                if !made_screens.contains(&s.id) && led.screens.iter().all(|x| x.name != s.name) {
                    led.screens.push(screen(&s.name, choice)?);
                    created.screens.push(Made {
                        id: s.id.clone(),
                        name: s.name.clone(),
                    });
                }
            }
            for choice in &c.walls {
                let Some(w) = found
                    .led
                    .iter()
                    .find(|w| w.product_key == choice.product_key)
                else {
                    continue;
                };
                let Some(tile) = cablepath_avolib::tile(&choice.tile_id) else {
                    continue;
                };
                if made_walls.contains(&w.product_key) || led.walls.iter().any(|x| x.name == w.name)
                {
                    continue;
                }
                let panel = crate::avoffice_import::panel_spec(tile);
                let index = match led
                    .panel_types
                    .iter()
                    .position(|x| x.mfr == panel.mfr && x.name == panel.name)
                {
                    Some(i) => i,
                    None => {
                        led.panel_types.push(panel);
                        led.panel_types.len() - 1
                    }
                };
                led.walls
                    .push(Wall::new(&w.name, index, choice.cols, choice.rows));
                created.walls.push(Made {
                    id: w.product_key.clone(),
                    name: w.name.clone(),
                });
            }
        }
        if let Some(rigging) = &mut docs.rigging {
            for p in found
                .projectors
                .iter()
                .filter(|p| c.projectors.contains(&p.id))
            {
                if made_projectors.contains(&p.id)
                    || rigging.projectors.iter().any(|x| x.label == p.label)
                {
                    continue;
                }
                rigging.projectors.push(ProjectorSetup {
                    label: p.label.clone(),
                    lens: p.lens.clone(),
                    aspect: Aspect::SIXTEEN_NINE,
                    // Never guessed: the projection page shows it as unresolved.
                    distance: Length::from_um(0),
                    wanted_width: Length::from_um(p.wanted_width.unwrap_or(0)),
                    offset_up_um: 0,
                    offset_side_um: 0,
                });
                created.projectors.push(Made {
                    id: p.id.clone(),
                    name: p.label.clone(),
                });
            }
        }
        let mut scene = None;
        if docs.audio_free == Some(true) {
            created.microphones = found.microphones.clone();
            let s = Scene {
                strips: found
                    .microphones
                    .iter()
                    .enumerate()
                    .map(|(i, name)| StripState {
                        kind: "ch".into(),
                        n: i + 1,
                        name: Some(name.clone()),
                        ..Default::default()
                    })
                    .collect(),
                ..Default::default()
            };
            scene = Some(
                Scene::parse(&s.to_json())
                    .map_err(|e| refuse(format!("audio refusé : {e}")))?
                    .to_json(),
            );
        }

        if let Some(apply) = self.record_entry(c, equipment, results, &created)? {
            if let Some(list) = docs.record["applies"].as_array_mut() {
                list.push(apply);
            }
            let gear = docs.gear.as_ref().filter(|_| !created.gear.is_empty());
            let gear = gear.map(json).transpose()?;
            let led = docs
                .led
                .as_ref()
                .filter(|_| !created.screens.is_empty() || !created.walls.is_empty());
            let led = led.map(json).transpose()?;
            let rigging = docs
                .rigging
                .as_ref()
                .filter(|_| !created.projectors.is_empty());
            let rigging = rigging.map(json).transpose()?;
            let record = json(&docs.record)?;
            self.store_mut().save_intake(IntakeDocs {
                gear: gear.as_deref(),
                racks: None,
                ip_plan: None,
                led_project: led.as_deref(),
                rigging: rigging.as_deref(),
                audio_strips: scene.as_deref(),
                intake: Some(&record),
            })?;
        }

        for id in equipment {
            let added = by_file.get(id).copied().unwrap_or(0);
            results.insert(id.clone(), result(self.intake.name_of(id), Ok(added)));
        }
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        for (subject, asked, made) in [
            ("gear", docs.gear.is_some(), count(created.gear.len())),
            (
                "screens",
                !c.screens.is_empty(),
                count(created.screens.len()),
            ),
            (
                "projectors",
                docs.rigging.is_some(),
                count(created.projectors.len()),
            ),
            ("walls", !c.walls.is_empty(), count(created.walls.len())),
        ] {
            if asked && !equipment.is_empty() {
                destinations.push(result(subject, Ok(made)));
            }
        }
        if let Some(free) = docs.audio_free {
            destinations.push(result(
                "microphones",
                if free {
                    Ok(count(created.microphones.len()))
                } else {
                    Err(refuse(
                        "le projet a déjà des tranches audio : elles sont laissées telles quelles",
                    ))
                },
            ));
        }
        destinations.extend(notes);
        Ok(())
    }
}

impl ProjectWorkspace {
    /// What the record keeps of one apply: every file it took in, equipment or not.
    /// `None`: it took in nothing.
    fn record_entry(
        &self,
        c: &IntakeChoicesDto,
        equipment: &[String],
        results: &BTreeMap<String, IntakeResultDto>,
        created: &Created,
    ) -> Result<Option<serde_json::Value>, AppError> {
        let applied: Vec<&Staged> = self
            .intake
            .files
            .iter()
            .filter(|f| equipment.contains(&f.id) || results.get(&f.id).is_some_and(|r| r.ok))
            .collect();
        if applied.is_empty() {
            return Ok(None);
        }
        let mut choices = c.clone();
        // They only meant something while the files were staged.
        choices.session.clear();
        choices.revision = 0;
        let lines: Vec<serde_json::Value> = applied
            .iter()
            .filter(|f| equipment.contains(&f.id))
            .flat_map(|f| {
                let lines = f.reading.list.as_ref().map(|l| l.lines.as_slice());
                lines.unwrap_or_default().iter().map(|l| {
                    serde_json::json!({
                        "file": f.name, "row": l.row, "page": l.page,
                        "quantity_raw": l.quantity_raw, "name": l.name, "raw": l.raw,
                    })
                })
            })
            .collect();
        Ok(Some(serde_json::json!({
            "rules": RULES_VERSION,
            "files": applied
                .iter()
                .map(|f| serde_json::json!({
                    "name": f.name, "sha256": f.sha256, "kind": f.kind.key(),
                }))
                .collect::<Vec<_>>(),
            "lines": lines,
            "choices": choices,
            "created": created,
        })))
    }

    /// Record the files that were written when the equipment part failed.
    fn record_alone(
        &mut self,
        c: &IntakeChoicesDto,
        results: &BTreeMap<String, IntakeResultDto>,
    ) -> Result<(), AppError> {
        let none = IntakeChoicesDto {
            session: c.session.clone(),
            ..Default::default()
        };
        let Some(apply) = self.record_entry(&none, &[], results, &Created::default())? else {
            return Ok(());
        };
        let mut record = self
            .equipment_docs(&none, &review(&[], &self.intake))?
            .record;
        if let Some(list) = record["applies"].as_array_mut() {
            list.push(apply);
        }
        let record = json(&record)?;
        self.store_mut().save_intake(IntakeDocs {
            intake: Some(&record),
            ..Default::default()
        })?;
        Ok(())
    }
}

struct EquipmentDocs {
    gear: Option<Gear>,
    led: Option<LedProject>,
    rigging: Option<RiggingProject>,
    /// `None`: microphones not asked; else whether the strips are free.
    audio_free: Option<bool>,
    record: serde_json::Value,
}

fn replaces(name: &str) -> String {
    format!(
        "le projet a déjà des lignes de câbles : comparez la feuille {name} dans la revue de la feuille"
    )
}

fn choose_columns(name: &str) -> String {
    format!("choisissez les colonnes de la feuille de câbles {name} dans la revue des colonnes")
}

/// A screen of the video project from the operator's figures, or why it is refused.
fn screen(name: &str, c: &IntakeScreenChoiceDto) -> Result<Screen, AppError> {
    Screen::new(
        name,
        Length::from_um(c.width_um),
        Length::from_um(c.height_um),
        c.px_w,
        c.px_h,
    )
    .map_err(|e| {
        use cablepath_ledwall::screen::ScreenError;
        refuse(match e {
            ScreenError::Pixels => format!("écran {name} : nombre de pixels refusé"),
            _ => format!("écran {name} : taille refusée (plus de 0 et au plus 100 m par côté)"),
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_over_the_limit_is_refused_and_its_partial_copy_removed() {
        let mut s = Staging::default();
        s.write("u", "a.bin", 0, "YWJj", false, 4).unwrap();
        let path = s.uploads["u"].path.clone();
        assert!(s.write("u", "a.bin", 3, "ZGU=", true, 4).is_err());
        assert!(!path.exists() && s.uploads.is_empty() && s.files.is_empty());
    }

    #[test]
    fn a_panic_in_a_reader_refuses_the_file() {
        let e = guarded(|| -> Result<(), String> { panic!("boum") }).unwrap_err();
        assert!(e.contains("illisible"), "{e}");
    }

    #[test]
    fn a_panic_during_apply_is_an_error_of_that_file() {
        let e = guarded_apply(|| -> Result<(), AppError> { panic!("boum") }).unwrap_err();
        assert!(e.to_string().contains("illisible"), "{e}");
    }

    #[test]
    fn a_name_keeps_only_its_last_safe_component() {
        assert_eq!(safe_name("C:\\x\\a?.pdf").unwrap(), "a_.pdf");
        assert_eq!(safe_name("/etc/passwd").unwrap(), "passwd");
        let long = format!("{}.pdf", "é".repeat(200));
        let cut = safe_name(&long).unwrap();
        assert!(cut.len() <= 150 && cut.ends_with(".pdf"));
        for bad in ["", ".", "..", "a/..", "a\0b", "a/"] {
            assert!(safe_name(bad).is_err(), "{bad:?}");
        }
    }
}
