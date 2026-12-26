//! Project intake on the Projects page (ADR-0016): three drop areas and the review of what
//! would be added. The core reads the files and writes; this page only sends the files over,
//! keeps the operator's ticks and typed values, and shows what the core says.
//! The page is rebuilt on every save, so the staged state and the choices live outside the
//! component. They belong to the core's staging `session` and start clean when it changes.
//! Which files are ticked is the core's: what it lists is what will be applied.

use crate::format::{format_feet_inches, parse_length_text};
use crate::i18n::{decimal, fr, tr};
use crate::i18n_msg::tr_msg;
use crate::project_ui::ProjectCtl;
use crate::workspace_state::Section;
use cablepath_app_dto::intake::*;
use leptos::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

/// Bytes per upload chunk: a multiple of 3, so base64 has no inner padding.
pub const CHUNK: u64 = 2_097_150;

/// `(offset, length, last)` of every chunk of a file of `len` bytes (an empty file is one chunk).
pub fn chunk_plan(len: u64) -> Vec<(u64, u64, bool)> {
    let n = len.div_ceil(CHUNK).max(1);
    (0..n)
        .map(|i| {
            let off = i * CHUNK;
            (off, (len - off).min(CHUNK), i + 1 == n)
        })
        .collect()
}

/// Standard base64 with padding.
pub fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = c
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | u32::from(*b) << (16 - 8 * i));
        for i in 0..4 {
            out.push(if i <= c.len() {
                T[(n >> (18 - 6 * i)) as usize & 63] as char
            } else {
                '='
            });
        }
    }
    out
}

/// The kinds a file can be read as, in the order of the list.
pub const FILE_KINDS: [&str; 6] = [
    "drawing",
    "cables",
    "equipment",
    "avoffice",
    "ledwall",
    "document",
];

pub fn file_kind_label(kind: &str) -> &'static str {
    match kind {
        "drawing" => tr("Plan"),
        "cables" => tr("Pull sheet de c\u{e2}bles"),
        "equipment" => tr("Liste d'\u{e9}quipement"),
        "avoffice" => tr("AV OFFICE"),
        "ledwall" => tr("Mur LED"),
        _ => tr("Document"),
    }
}

/// Label of a product kind (`cablepath_intake::Kind::key()`).
pub fn kind_label(kind: &str) -> &'static str {
    match kind {
        "projector" => tr("Projecteur vid\u{e9}o"),
        "projector_lens" => tr("Lentille de projecteur"),
        "projection_screen" => tr("\u{c9}cran de projection"),
        "led_tile" => tr("Tuile LED"),
        "led_processor" => tr("Processeur LED"),
        "display" => tr("Moniteur"),
        "camera" => tr("Cam\u{e9}ra"),
        "switcher" => tr("M\u{e9}langeur"),
        "converter" => tr("Convertisseur"),
        "matrix" => tr("Matrice"),
        "media_server" => tr("Serveur m\u{e9}dia"),
        "recorder" => tr("Enregistreur"),
        "computer" => tr("Ordinateur"),
        "audio_console" => tr("Console audio"),
        "stage_box" => tr("Bo\u{ee}tier de sc\u{e8}ne"),
        "speaker" => tr("Haut-parleur"),
        "amplifier" => tr("Amplificateur"),
        "microphone" => tr("Microphone"),
        "intercom" => tr("Intercom"),
        "audio_device" => tr("Appareil audio"),
        "video_device" => tr("Appareil vid\u{e9}o"),
        "lighting_console" => tr("Console d'\u{e9}clairage"),
        "fixture" => tr("Projecteur"),
        "dimmer" => tr("Gradateur"),
        "power_distro" => tr("Distribution \u{e9}lectrique"),
        "network_switch" => tr("Commutateur r\u{e9}seau"),
        "rigging" => tr("Accrochage"),
        "cable" => tr("C\u{e2}ble"),
        "accessory" => tr("Accessoire"),
        "service" => tr("Service"),
        _ => tr("Inconnu"),
    }
}

/// Kinds listed apart: a pull sheet names them, but they are not placed by default.
fn apart(kind: &str) -> bool {
    matches!(
        kind,
        "cable" | "accessory" | "service" | "projector_lens" | "rigging" | "unknown"
    )
}

const DEPARTMENTS: [(&str, &str); 5] = [
    ("video", fr!("Vid\u{e9}o")),
    ("audio", fr!("Audio")),
    ("lighting", fr!("\u{c9}clairage")),
    ("electrical", fr!("\u{c9}lectricit\u{e9}")),
    ("other", fr!("Autre")),
];

fn department_of(p: &IntakeProductDto) -> &'static str {
    DEPARTMENTS
        .iter()
        .find(|d| d.0 == p.department)
        .map_or("other", |d| d.0)
}

pub fn size_text(bytes: u64) -> String {
    let b = bytes as f64;
    if bytes < 1024 {
        format!("{bytes} {}", tr("octets"))
    } else if bytes < 1_048_576 {
        decimal(format!("{:.1} {}", b / 1024.0, tr("ko")))
    } else {
        decimal(format!("{:.1} {}", b / 1_048_576.0, tr("Mo")))
    }
}

/// What the operator changed; anything absent keeps the default the core proposes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marks {
    pub products: BTreeMap<String, bool>,
    /// Product key to the suggestion picked (empty: none).
    pub models: BTreeMap<String, String>,
    pub screens: BTreeMap<String, ScreenMark>,
    pub projectors: BTreeMap<String, bool>,
    pub walls: BTreeMap<String, WallMark>,
    pub microphones: Option<bool>,
    /// Files whose reading options are open.
    pub open: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ScreenMark {
    pub tick: Option<bool>,
    pub width: Option<String>,
    pub height: Option<String>,
    pub px_w: Option<String>,
    pub px_h: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WallMark {
    pub tick: Option<bool>,
    /// `None`: the tile the core matched. Empty: no tile (the blank option).
    pub tile: Option<String>,
    pub cols: String,
    pub rows: String,
}

/// A file that cannot be applied cannot be ticked.
fn file_usable(f: &IntakeFileDto) -> bool {
    f.problem.is_empty() && f.review.is_empty()
}

/// What an `.avoffice` file would add, in one sentence.
fn adds_text(adds: &[(String, u32)]) -> String {
    if adds.is_empty() {
        return tr("Rien de nouveau dans ce fichier.").into();
    }
    let parts: Vec<String> = adds
        .iter()
        .map(|(what, n)| {
            let word = match what.as_str() {
                "gear" => tr("appareil(s)"),
                "racks" => tr("baie(s)"),
                "walls" => tr("mur(s) LED"),
                "networks" => tr("r\u{e9}seau(x)"),
                "cables" => tr("liaison(s)"),
                _ => tr("Inconnu"),
            };
            format!("{n} {word}")
        })
        .collect();
    format!("{} : {}", tr("Ajoutera"), parts.join(", "))
}

/// Why "Apply" must wait: the core would refuse a decision made on an older list.
pub fn wait_reason(uploading: bool, reading: bool) -> Option<&'static str> {
    if uploading {
        Some(tr(
            "Envoi de fichiers en cours : attendez avant d'appliquer.",
        ))
    } else if reading {
        Some(tr("Lecture en cours : attendez avant d'appliquer."))
    } else {
        None
    }
}

fn product_on(m: &Marks, p: &IntakeProductDto) -> bool {
    m.products.get(&p.key).copied().unwrap_or(p.preselected)
}

/// The tick of the product a preset comes from (on when it is not listed).
fn source_product_on(st: &IntakeStateDto, m: &Marks, key: &str) -> bool {
    st.products
        .iter()
        .find(|p| p.key == key)
        .is_none_or(|p| product_on(m, p))
}

/// A length typed (or the core's, untouched), in micrometres.
fn side(typed: Option<&String>, known: Option<i64>) -> Option<i64> {
    match typed {
        Some(t) => parse_length_text(t).ok(),
        None => known,
    }
    .filter(|v| *v > 0)
}

fn pixels(typed: Option<&String>, known: u32) -> Option<u32> {
    match typed {
        Some(t) => t.trim().parse().ok(),
        None => Some(known),
    }
    .filter(|v| *v > 0)
}

/// The screen's values when width, height and pixels are all there.
fn screen_values(s: &IntakeScreenDto, k: &ScreenMark) -> Option<IntakeScreenChoiceDto> {
    Some(IntakeScreenChoiceDto {
        id: s.id.clone(),
        width_um: side(k.width.as_ref(), s.width_um)?,
        height_um: side(k.height.as_ref(), s.height_um)?,
        px_w: pixels(k.px_w.as_ref(), s.px_w)?,
        px_h: pixels(k.px_h.as_ref(), s.px_h)?,
    })
}

/// Until touched, a screen follows its product, once it can be added.
fn screen_on(st: &IntakeStateDto, s: &IntakeScreenDto, m: &Marks) -> bool {
    let k = m.screens.get(&s.id).cloned().unwrap_or_default();
    k.tick.unwrap_or_else(|| {
        source_product_on(st, m, &s.product_key) && !s.present && screen_values(s, &k).is_some()
    })
}

/// The wall when tile, columns and rows are all chosen.
fn wall_values(l: &IntakeLedDto, m: &Marks) -> Option<IntakeWallChoiceDto> {
    let k = m.walls.get(&l.product_key)?;
    let tile = k
        .tile
        .clone()
        .or_else(|| l.tile_id.clone())
        .filter(|t| !t.is_empty())?;
    let count = |t: &str| t.trim().parse::<u32>().ok().filter(|v| *v > 0);
    Some(IntakeWallChoiceDto {
        product_key: l.product_key.clone(),
        tile_id: tile,
        cols: count(&k.cols)?,
        rows: count(&k.rows)?,
    })
}

fn wall_on(l: &IntakeLedDto, m: &Marks) -> bool {
    wall_values(l, m).is_some()
        && m.walls
            .get(&l.product_key)
            .and_then(|k| k.tick)
            .unwrap_or(!l.present)
}

fn projector_on(st: &IntakeStateDto, p: &IntakeProjectorDto, m: &Marks) -> bool {
    m.projectors
        .get(&p.id)
        .copied()
        .unwrap_or_else(|| source_product_on(st, m, &p.product_key) && !p.present)
}

/// Console names are offered only when the sheet lists a microphone. They are written
/// whether or not the microphones are placed as equipment.
fn microphones_offered(st: &IntakeStateDto) -> bool {
    !st.microphones.is_empty() && st.products.iter().any(|p| p.kind == "microphone")
}

fn microphones_on(st: &IntakeStateDto, m: &Marks) -> bool {
    st.microphones_free && microphones_offered(st) && m.microphones.unwrap_or(true)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    pub choices: IntakeChoicesDto,
    /// Ticked screens whose size or pixels are missing: nothing is applied until they are typed.
    pub blocked: Vec<String>,
}

pub fn choices(st: &IntakeStateDto, m: &Marks) -> Outcome {
    let mut out = Outcome::default();
    let c = &mut out.choices;
    c.session = st.session.clone();
    c.revision = st.revision;
    for p in st.products.iter().filter(|p| product_on(m, p)) {
        c.products.push(p.key.clone());
        if let Some(id) = m.models.get(&p.key).filter(|id| !id.is_empty()) {
            c.models.push((p.key.clone(), id.clone()));
        }
    }
    for s in st.screens.iter().filter(|s| screen_on(st, s, m)) {
        match screen_values(s, m.screens.get(&s.id).unwrap_or(&ScreenMark::default())) {
            Some(v) => c.screens.push(v),
            None => out.blocked.push(s.id.clone()),
        }
    }
    c.projectors = st
        .projectors
        .iter()
        .filter(|p| projector_on(st, p, m))
        .map(|p| p.id.clone())
        .collect();
    c.walls = st
        .led
        .iter()
        .filter(|l| wall_on(l, m))
        .filter_map(|l| wall_values(l, m))
        .collect();
    c.microphones = microphones_on(st, m);
    out
}

/// No file ticked in the core and nothing ticked here.
pub fn nothing_chosen(st: &IntakeStateDto, m: &Marks) -> bool {
    let c = choices(st, m).choices;
    !st.files.iter().any(|f| f.ticked)
        && c.products.is_empty()
        && c.screens.is_empty()
        && c.projectors.is_empty()
        && c.walls.is_empty()
        && !c.microphones
}

/// True when this report added a drawing, `before` being the files it was made from.
pub fn added_drawing(before: &IntakeStateDto, report: &IntakeReportDto) -> bool {
    report.results.iter().any(|r| {
        r.ok && r.added > 0
            && before
                .files
                .iter()
                .any(|f| f.kind == "drawing" && f.name == r.subject)
    })
}

/// What "Apply" will add.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub files: usize,
    pub items: u32,
    pub cables: u32,
    pub screens: usize,
    pub projectors: usize,
    pub walls: usize,
    pub microphones: usize,
}

pub fn summary(st: &IntakeStateDto, m: &Marks) -> Summary {
    let c = choices(st, m).choices;
    let ticked = || st.files.iter().filter(|f| f.ticked);
    Summary {
        files: ticked().count(),
        items: st
            .products
            .iter()
            .filter(|p| product_on(m, p))
            .map(|p| p.new_count)
            .sum(),
        cables: ticked()
            .filter(|f| f.kind == "cables")
            .map(|f| f.line_count)
            .sum(),
        screens: c.screens.len(),
        projectors: c.projectors.len(),
        walls: c.walls.len(),
        microphones: if c.microphones {
            st.microphones.len()
        } else {
            0
        },
    }
}

/// One file being sent to the core.
#[derive(Clone, Debug, Default, PartialEq)]
struct Upload {
    id: String,
    name: String,
    done: u64,
    total: u64,
    error: Option<String>,
}

#[derive(Clone, Default)]
struct Store {
    state: ArcRwSignal<IntakeStateDto>,
    marks: ArcRwSignal<Marks>,
    uploads: ArcRwSignal<Vec<Upload>>,
    report: ArcRwSignal<Option<IntakeReportDto>>,
    error: ArcRwSignal<Option<String>>,
    busy: ArcRwSignal<bool>,
    /// Files being read again: their lists are disabled until the answer.
    reading: ArcRwSignal<BTreeSet<String>>,
    /// Commands and uploads whose answer is still to come.
    pending: ArcRwSignal<u32>,
}

thread_local! {
    static STORE: Store = Store::default();
    /// Path of the open project, as last seen.
    static PROJECT: RefCell<String> = const { RefCell::new(String::new()) };
    /// An apply is writing, or the project is not read again yet.
    static APPLYING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The project could not be read again after an apply.
    static UNREAD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// True while the intake writes the project: another page still holds the earlier
/// documents, and saving one now would drop what is being added.
pub fn applying() -> bool {
    APPLYING.with(std::cell::Cell::get)
}

/// The project has been read again (or nothing was written).
pub fn applied() {
    APPLYING.with(|a| a.set(false));
    UNREAD.with(|u| u.set(false));
}

/// An apply is about to write.
pub fn applying_started() {
    APPLYING.with(|a| a.set(true));
}

/// The project could not be read again: the pages still hold the earlier documents, so
/// saves stay blocked until the project is opened again. Returns what to tell the operator.
pub fn refresh_failed(error: String) -> String {
    UNREAD.with(|u| u.set(true));
    format!(
        "{} ({})",
        tr(
            "Les fichiers sont ajout\u{e9}s, mais le projet n'a pas pu \u{ea}tre relu : rouvrez le projet avant de continuer."
        ),
        tr_msg(&error)
    )
}

/// Why nothing may be saved now, if anything does.
pub fn blocked_reason() -> Option<&'static str> {
    if !applying() {
        None
    } else if UNREAD.with(std::cell::Cell::get) {
        Some(tr(
            "Le projet n'a pas \u{e9}t\u{e9} relu apr\u{e8}s l'ajout : rouvrez-le. Rien n'est enregistr\u{e9}.",
        ))
    } else {
        Some(tr(
            "Ajout de fichiers en cours : rien n'est enregistr\u{e9}, recommencez dans un instant.",
        ))
    }
}

fn store() -> Store {
    STORE.with(Clone::clone)
}

/// Another staging session: nothing of the earlier one stays on the page or in the queue.
fn receive(state: IntakeStateDto) {
    let s = store();
    if s.state.with_untracked(|old| old.session != state.session) {
        s.marks.set(Default::default());
        s.uploads.set(Vec::new());
        s.report.set(None);
        s.error.set(None);
        s.busy.set(false);
        s.reading.set(Default::default());
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        send::stop();
    }
    s.state.set(state);
}

/// Called each time the app reads the project. Another path: ask the core which session
/// this is (a scratch project saved as a project keeps its session and so its review).
pub fn project_seen(path: &str) {
    if PROJECT.with(|p| p.replace(path.to_string())) != path {
        command("ws_intake_state", serde_json::json!({}));
    }
}

/// Puts a staged state on the page (tests; the app gets it from the core).
pub fn set_state(state: IntakeStateDto) {
    receive(state);
}

/// Puts an apply report on the page (tests).
pub fn set_report(report: IntakeReportDto) {
    store().report.set(Some(report));
}

/// Puts a file being sent on the page (tests).
pub fn set_upload(name: &str) {
    store().uploads.update(|u| {
        u.push(Upload {
            id: name.to_string(),
            name: name.to_string(),
            total: 1,
            ..Default::default()
        })
    });
}

/// Changes what the operator chose (tests; the page does it from its fields).
pub fn edit_marks(change: impl FnOnce(&mut Marks)) {
    store().marks.update(change);
}

/// Provided by the app: reads the project again after "Apply". `true`: a drawing was
/// added, so the drawing view starts fresh.
#[derive(Clone, Copy)]
pub struct IntakeRefresh(pub Callback<bool>);

/// True while files (not a page element) are being dragged.
fn dragging_files(e: &web_sys::DragEvent) -> bool {
    e.data_transfer().is_some_and(|d| {
        d.types()
            .iter()
            .any(|t| t.as_string().as_deref() == Some("Files"))
    })
}

/// One guard for the whole window: a file dropped outside the areas does nothing (the
/// window would otherwise open it). Only drags of files; the intake section and the page's
/// own drags (racks, palette) are left alone. The section is recognised by the target:
/// the framework's own handlers may run after this one.
pub fn install_file_drag_guard() {
    let over = window_event_listener(leptos::ev::dragover, |e| {
        if dragging_files(&e) && !e.default_prevented() && !takes_files(&e) {
            e.prevent_default();
            if let Some(d) = e.data_transfer() {
                d.set_drop_effect("none");
            }
        }
    });
    let drop = window_event_listener(leptos::ev::drop, |e| {
        if dragging_files(&e) && !takes_files(&e) {
            e.prevent_default();
        }
    });
    on_cleanup(move || {
        over.remove();
        drop.remove();
    });
}

/// Inside the intake section, or on a file field (which takes a dropped file itself).
fn takes_files(e: &web_sys::DragEvent) -> bool {
    use leptos::wasm_bindgen::JsCast;
    let Some(node) = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok()) else {
        return false;
    };
    let element = match node.dyn_into::<web_sys::Element>() {
        Ok(element) => Some(element),
        Err(text) => text.parent_element(),
    };
    element.is_some_and(|el| matches!(el.closest(".intake, input[type=file]"), Ok(Some(_))))
}

#[cfg(all(feature = "tauri", target_arch = "wasm32"))]
mod send {
    //! The IPC side: nothing here runs in native tests.
    use super::*;
    use crate::api::sf_call;
    use leptos::task::spawn_local;
    use std::cell::Cell;
    use std::collections::VecDeque;
    use wasm_bindgen_futures::JsFuture;

    /// A file waiting to be sent, with the session it was dropped in.
    struct Job {
        id: String,
        session: String,
        epoch: u32,
        file: web_sys::File,
    }

    thread_local! {
        static QUEUE: RefCell<VecDeque<Job>> = const { RefCell::new(VecDeque::new()) };
        static SENDING: Cell<bool> = const { Cell::new(false) };
        static NEXT: Cell<u32> = const { Cell::new(0) };
        /// Moves at every discard and session change: an older job is dead.
        static EPOCH: Cell<u32> = const { Cell::new(0) };
        /// A discard asked while a chunk was on its way: sent after it.
        static DISCARD: RefCell<Option<String>> = const { RefCell::new(None) };
    }

    pub fn session() -> String {
        store().state.with_untracked(|s| s.session.clone())
    }

    pub fn stop() {
        EPOCH.with(|e| e.set(e.get() + 1));
        QUEUE.with(|q| q.borrow_mut().clear());
    }

    /// A late state of a session the page has left is superseded by the newer one.
    fn stale(asked: &str, reply: &str) -> bool {
        let now = session();
        now != asked && now != reply
    }

    /// The reply of a command: the new staged state.
    pub async fn state_command(cmd: &str, args: serde_json::Value) {
        let asked = session();
        match sf_call::<IntakeStateDto>(cmd, args).await {
            Ok(st) if !stale(&asked, &st.session) => receive(st),
            Ok(_) => {}
            Err(e) => refused(e).await,
        }
    }

    /// A refusal (another session or revision among them): read the staged files again,
    /// then say why. In that order, so a new session does not clear the sentence.
    async fn refused(error: String) {
        // If this reading fails too, the first refusal is the one to show.
        if let Ok(st) = sf_call::<IntakeStateDto>("ws_intake_state", serde_json::json!({})).await {
            receive(st);
        }
        store().error.set(Some(error));
    }

    /// Runs a command that Apply must wait for.
    async fn counted(cmd: &str, args: serde_json::Value) {
        store().pending.update(|n| *n += 1);
        state_command(cmd, args).await;
        store().pending.update(|n| *n = n.saturating_sub(1));
    }

    /// An action of the operator clears the last refusal; a plain reading does not.
    pub fn command(cmd: &'static str, args: serde_json::Value) {
        if cmd == "ws_intake_state" {
            spawn_local(state_command(cmd, args));
        } else {
            store().error.set(None);
            spawn_local(counted(cmd, args));
        }
    }

    /// Reads a file again; its lists stay disabled until the answer.
    pub fn reread(file: String, args: serde_json::Value) {
        store().error.set(None);
        store().reading.update(|r| {
            r.insert(file.clone());
        });
        spawn_local(async move {
            counted("ws_intake_set", args).await;
            store().reading.update(|r| {
                r.remove(&file);
            });
        });
    }

    /// The native file window. When it fails, say why and offer the page's own file field.
    pub fn pick(fallback: impl Fn() + 'static) {
        let asked = session();
        store().error.set(None);
        spawn_local(async move {
            match sf_call::<Vec<String>>("pick_intake_files", serde_json::json!({})).await {
                Ok(paths) if paths.is_empty() => {}
                Ok(paths) => {
                    counted(
                        "ws_intake_add",
                        serde_json::json!({ "session": asked, "paths": paths }),
                    )
                    .await
                }
                Err(e) => {
                    store().error.set(Some(e));
                    fallback();
                }
            }
        });
    }

    pub fn discard() {
        stop();
        let s = store();
        s.uploads.set(Vec::new());
        s.report.set(None);
        s.error.set(None);
        s.marks.set(Default::default());
        if SENDING.with(Cell::get) {
            DISCARD.with(|d| *d.borrow_mut() = Some(session()));
        } else {
            command(
                "ws_intake_discard",
                serde_json::json!({ "session": session() }),
            );
        }
    }

    /// Failures of an earlier drop leave the list when new files arrive.
    fn clear_failed() {
        store().uploads.update(|u| u.retain(|x| x.error.is_none()));
    }

    fn next_id() -> String {
        let n = NEXT.with(|n| n.replace(n.get() + 1));
        format!("u{}-{n}", js_sys::Date::now() as u64)
    }

    fn upload(files: Vec<web_sys::File>) {
        let session = session();
        if session.is_empty() {
            // Dropped before the first answer of the core.
            spawn_local(async move {
                state_command("ws_intake_state", serde_json::json!({})).await;
                let session = self::session();
                if !session.is_empty() {
                    enqueue(files, session);
                }
            });
        } else {
            enqueue(files, session);
        }
    }

    fn enqueue(files: Vec<web_sys::File>, session: String) {
        for file in files {
            let id = next_id();
            store().uploads.update(|u| {
                u.push(Upload {
                    id: id.clone(),
                    name: file.name(),
                    done: 0,
                    total: file.size() as u64,
                    error: None,
                });
            });
            let job = Job {
                id,
                session: session.clone(),
                epoch: EPOCH.with(Cell::get),
                file,
            };
            QUEUE.with(|q| q.borrow_mut().push_back(job));
        }
        if !SENDING.with(|s| s.replace(true)) {
            spawn_local(drain());
        }
    }

    fn alive(job: &Job) -> bool {
        job.epoch == EPOCH.with(Cell::get) && job.session == session()
    }

    /// One file at a time; a failure is kept against its name and the next file goes on.
    async fn drain() {
        // Counted until the files sent are in the list.
        store().pending.update(|n| *n += 1);
        loop {
            if let Some(session) = DISCARD.with(|d| d.borrow_mut().take()) {
                state_command(
                    "ws_intake_discard",
                    serde_json::json!({ "session": session }),
                )
                .await;
                continue;
            }
            let Some(job) = QUEUE.with(|q| q.borrow_mut().pop_front()) else {
                break;
            };
            let outcome = one(&job).await;
            if !alive(&job) {
                continue;
            }
            if let Err(e) = &outcome {
                // The core may have moved to another session: say so either way.
                state_command("ws_intake_state", serde_json::json!({})).await;
                if !alive(&job) {
                    store().error.set(Some(e.clone()));
                    continue;
                }
            }
            store().uploads.update(|u| match outcome {
                Ok(()) => u.retain(|x| x.id != job.id),
                Err(e) => u
                    .iter_mut()
                    .filter(|x| x.id == job.id)
                    .for_each(|x| x.error = Some(e.clone())),
            });
        }
        SENDING.with(|s| s.set(false));
        state_command("ws_intake_state", serde_json::json!({})).await;
        store().pending.update(|n| *n = n.saturating_sub(1));
    }

    /// Sends one file in slices: it is never held whole.
    async fn one(job: &Job) -> Result<(), String> {
        let unreadable = || tr("Fichier illisible par la fen\u{ea}tre.").to_string();
        let file = &job.file;
        for (offset, len, last) in chunk_plan(file.size() as u64) {
            if !alive(job) {
                return Ok(());
            }
            let slice = file
                .slice_with_f64_and_f64(offset as f64, (offset + len) as f64)
                .map_err(|_| unreadable())?;
            let buffer = JsFuture::from(slice.array_buffer())
                .await
                .map_err(|_| unreadable())?;
            let data = base64(&js_sys::Uint8Array::new(&buffer).to_vec());
            if !alive(job) {
                return Ok(());
            }
            sf_call::<serde_json::Value>(
                "ws_intake_write",
                serde_json::json!({ "session": job.session, "upload": job.id, "name": file.name(), "offset": offset, "data": data, "last": last }),
            )
            .await?;
            store().uploads.update(|u| {
                u.iter_mut()
                    .filter(|x| x.id == job.id)
                    .for_each(|x| x.done = offset + len)
            });
        }
        Ok(())
    }

    /// The files of a drop; folders are named, not read.
    pub fn dropped(e: &web_sys::DragEvent) {
        let Some(items) = e.data_transfer().map(|d| d.items()) else {
            return;
        };
        let (mut files, mut folders) = (Vec::new(), Vec::new());
        for i in 0..items.length() {
            let Some(item) = items.get(i).filter(|i| i.kind() == "file") else {
                continue;
            };
            match item.webkit_get_as_entry() {
                Ok(Some(entry)) if entry.is_directory() => folders.push(entry.name()),
                _ => files.extend(item.get_as_file().ok().flatten()),
            }
        }
        clear_failed();
        store().error.set(None);
        for name in folders {
            let id = next_id();
            store().uploads.update(|u| {
                u.push(Upload {
                    error: Some(tr("Un dossier ne peut pas \u{ea}tre ajout\u{e9}.").to_string()),
                    id,
                    name,
                    done: 0,
                    total: 0,
                });
            });
        }
        upload(files);
    }

    /// The files of the page's own input.
    pub fn chosen(input: &web_sys::HtmlInputElement) {
        clear_failed();
        if let Some(list) = input.files() {
            upload((0..list.length()).filter_map(|i| list.get(i)).collect());
        }
        input.set_value("");
    }

    pub fn apply(refresh: Option<IntakeRefresh>) {
        let s = store();
        let before = s.state.get_untracked();
        let choices = s
            .marks
            .with_untracked(|m| super::choices(&before, m).choices);
        s.busy.set(true);
        s.report.set(None);
        s.error.set(None);
        applying_started();
        spawn_local(async move {
            let reply = sf_call::<IntakeReportDto>(
                "ws_intake_apply",
                serde_json::json!({ "choices": choices }),
            )
            .await;
            match reply {
                Ok(report) => {
                    // What was written was written, even if the page moved on.
                    let drawing = added_drawing(&before, &report);
                    s.busy.set(false);
                    if stale(&before.session, &report.left.session) {
                        s.error.set(Some(tr("L'ajout demand\u{e9} sur un autre projet est termin\u{e9} : rouvrez ce projet pour le v\u{e9}rifier.").to_string()));
                    } else {
                        receive(report.left.clone());
                    }
                    s.report.set(Some(report));
                    match refresh {
                        Some(r) => r.0.run(drawing),
                        None => applied(),
                    }
                }
                Err(e) => {
                    applied();
                    s.busy.set(false);
                    refused(e).await;
                }
            }
        });
    }
}

/// Sends a command whose reply is the new staged state.
fn command(cmd: &'static str, args: serde_json::Value) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    send::command(cmd, args);
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = (cmd, args);
}

/// The page's copy of the store's signals.
#[derive(Clone, Copy)]
struct Page {
    st: RwSignal<IntakeStateDto>,
    marks: RwSignal<Marks>,
    busy: RwSignal<bool>,
    reading: RwSignal<BTreeSet<String>>,
}

/// Arguments of `ws_intake_set`; `None` is automatic.
fn set_args(
    session: &str,
    file: &str,
    kind: Option<&str>,
    sheet: Option<&str>,
    header: Option<usize>,
    quantity: Option<usize>,
    name: Option<usize>,
) -> serde_json::Value {
    serde_json::json!({ "session": session, "file": file, "kind": kind, "sheet": sheet, "header": header, "quantity": quantity, "name": name })
}

/// Which field of the reading options changed.
#[derive(Clone, Copy)]
enum Read {
    Kind,
    Sheet,
    Header,
    Quantity,
    Name,
}

/// A change drops the choices that depend on it (they go back to automatic).
fn reread(p: Page, f: &IntakeFileDto, what: Read, value: &str) {
    let number = value.parse::<usize>().ok();
    let text = (!value.is_empty()).then_some(value);
    let kept = (f.kind != f.detected).then_some(f.kind.as_str());
    let (sheet, header, quantity, name) = (
        f.sheet.as_deref(),
        f.header_line,
        f.quantity_column,
        f.name_column,
    );
    let session = p.st.with_untracked(|s| s.session.clone());
    let set = |kind, sheet, header, quantity, name| {
        set_args(&session, &f.id, kind, sheet, header, quantity, name)
    };
    let args = match what {
        Read::Kind => set(text.filter(|k| *k != f.detected), None, None, None, None),
        Read::Sheet => set(kept, text, None, None, None),
        Read::Header => set(kept, sheet, number, None, None),
        Read::Quantity => set(kept, sheet, header, number, name),
        Read::Name => set(kept, sheet, header, quantity, number),
    };
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    send::reread(f.id.clone(), args);
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = args;
}

fn option(value: String, label: String, chosen: bool) -> impl IntoView {
    view! { <option value=value selected=chosen>{label}</option> }
}

fn reading(p: Page, f: StoredValue<IntakeFileDto>) -> impl IntoView {
    let dto = f.get_value();
    let id = StoredValue::new(dto.id.clone());
    let pending = move || p.busy.get() || p.reading.with(|r| r.contains(&id.get_value()));
    let automatic = || option(String::new(), tr("Automatique").into(), false);
    let column = |title: &'static str, what: Read, chosen: Option<usize>| {
        let options = dto
            .headers
            .iter()
            .enumerate()
            .map(|(i, h)| option(i.to_string(), format!("{} {h}", i + 1), chosen == Some(i)))
            .collect_view();
        view! {
            <label><span>{title}</span>
                <select disabled=pending on:change=move |e| reread(p, &f.get_value(), what, &event_target_value(&e))>
                    {automatic()}{options}
                </select></label>
        }
    };
    let sheets = (dto.sheets.len() > 1).then(|| {
        let options = dto
            .sheets
            .iter()
            .map(|s| option(s.clone(), s.clone(), dto.sheet.as_ref() == Some(s)))
            .collect_view();
        view! {
            <label><span>{tr("Feuille")}</span>
                <select disabled=pending on:change=move |e| reread(p, &f.get_value(), Read::Sheet, &event_target_value(&e))>{options}</select></label>
        }
    });
    let heads = dto
        .head
        .iter()
        .map(|(line, cells)| {
            let text = format!("{line} : {}", cells.join(" | "));
            option(line.to_string(), text, dto.header_line == Some(*line))
        })
        .collect_view();
    let skipped = dto
        .skipped
        .iter()
        // Row 0: a message about another worksheet, not a line of this one.
        .map(|s| view! { <li><span>{(s.row > 0).then_some(s.row)}</span><span>{s.text.clone()}</span><span class="muted">{tr_msg(&s.reason)}</span></li> })
        .collect_view();
    view! {
        <details class="intake-read" prop:open=move || p.marks.with(|m| m.open.contains(&id.get_value()))>
            <summary on:click=move |e| {
                e.prevent_default();
                p.marks.update(|m| if !m.open.remove(&id.get_value()) { m.open.insert(id.get_value()); });
            }>{format!("{} \u{b7} {} {}", tr("Lecture de la liste"), dto.skipped.len(), tr("ligne(s) ignor\u{e9}e(s)"))}</summary>
            <div class="intake-fields">
                {sheets}
                <label><span>{tr("Ligne d'en-t\u{ea}te")}</span>
                    <select disabled=pending on:change=move |e| reread(p, &f.get_value(), Read::Header, &event_target_value(&e))>
                        {automatic()}{heads}
                    </select></label>
                {column(tr("Colonne quantit\u{e9}"), Read::Quantity, dto.quantity_column)}
                {column(tr("Colonne produit"), Read::Name, dto.name_column)}
            </div>
            <ul class="intake-skipped">{skipped}</ul>
        </details>
    }
}

fn file_row(p: Page, ctl: ProjectCtl, dto: IntakeFileDto) -> impl IntoView {
    let section = use_context::<RwSignal<Section>>();
    let f = StoredValue::new(dto.clone());
    let kinds = FILE_KINDS
        .iter()
        .map(|k| option(k.to_string(), file_kind_label(k).into(), dto.kind == *k))
        .collect_view();
    let why = match dto.review.as_str() {
        "columns" => Some(tr(
            "Les colonnes de cette feuille de c\u{e2}bles sont \u{e0} choisir dans la revue des feuilles (page Rapports) ; retirez ensuite ce fichier.",
        )),
        "replaces" => Some(tr(
            "Le projet a d\u{e9}j\u{e0} des c\u{e2}bles pr\u{e9}vus : la revue des feuilles (page Rapports) compare ligne par ligne avant de remplacer ; retirez ensuite ce fichier.",
        )),
        _ => None,
    };
    let adds = (dto.kind == "avoffice" && dto.problem.is_empty()).then(|| adds_text(&dto.adds));
    let columns = why.map(|why| {
        view! {
            <p class="chip warn">{why}</p>
            <button type="button" class="btn" on:click=move |_| {
                let path = f.with_value(|f| f.path.clone());
                ctl.sheet_path.set(path.clone());
                ctl.on_sheet_preview.run(path);
                if let Some(s) = section {
                    s.set(Section::Reports);
                }
            }>{tr("Ouvrir la revue des c\u{e2}bles")}</button>
        }
    });
    view! {
        <li class="intake-file" data-testid="intake-file">
            <div class="intake-line">
                <input type="checkbox" aria-label=dto.name.clone()
                    disabled=move || p.busy.get() || !f.with_value(file_usable)
                    prop:checked=dto.ticked
                    on:change=move |e| {
                        let on = event_target_checked(&e);
                        // The box shows the core's answer, not the click.
                        event_target::<web_sys::HtmlInputElement>(&e).set_checked(!on);
                        let session = p.st.with_untracked(|s| s.session.clone());
                        command("ws_intake_tick", serde_json::json!({ "session": session, "file": f.with_value(|f| f.id.clone()), "on": on }));
                    } />
                <span class="intake-name" title=dto.name.clone()>{dto.name.clone()}</span>
                <span class="muted">{size_text(dto.size)}</span>
                <select aria-label=format!("{} : {}", tr("Nature du fichier"), dto.name)
                    disabled=move || p.busy.get() || p.reading.with(|r| f.with_value(|f| r.contains(&f.id)))
                    on:change=move |e| reread(p, &f.get_value(), Read::Kind, &event_target_value(&e))>{kinds}</select>
                <span class="muted">{matches!(dto.kind.as_str(), "equipment" | "cables").then(|| format!("{} {}", dto.line_count, tr("ligne(s) lue(s)")))}</span>
                {dto.already_known.then(|| view! { <span class="chip warn">{tr("d\u{e9}j\u{e0} au projet")}</span> })}
                <button type="button" class="btn compact" disabled=move || p.busy.get()
                    on:click=move |_| {
                        let session = p.st.with_untracked(|s| s.session.clone());
                        command("ws_intake_remove", serde_json::json!({ "session": session, "file": f.with_value(|f| f.id.clone()) }));
                    }>{tr("Retirer")}</button>
            </div>
            {(!dto.problem.is_empty()).then(|| view! { <p class="blockers" role="alert">{tr_msg(&dto.problem)}</p> })}
            {(!dto.note.is_empty()).then(|| view! { <p class="muted">{format!("{} : {}", tr("Aucun \u{e9}quipement lu"), tr_msg(&dto.note))}</p> })}
            {columns}
            {adds.map(|text| view! { <p class="muted">{text}</p> })}
            {(dto.kind == "equipment").then(|| reading(p, f))}
        </li>
    }
}

fn product_row(p: Page, dto: IntakeProductDto) -> impl IntoView {
    let d = StoredValue::new(dto.clone());
    let sources = dto
        .sources
        .iter()
        .map(|x| {
            let page = x
                .page
                .map(|n| format!(", {} {n}", tr("page")))
                .unwrap_or_default();
            let line = format!(
                "{}{page}, {} {} : {}",
                x.file,
                tr("ligne"),
                x.row,
                x.quantity
            );
            view! { <li>{line}</li> }
        })
        .collect_view();
    let suggestions = (dto.matched == "close").then(|| {
        let options = dto
            .suggestions
            .iter()
            .map(|s| {
                let picked = p.marks.with_untracked(|m| m.models.get(&dto.key) == Some(&s.id));
                option(s.id.clone(), s.name.clone(), picked)
            })
            .collect_view();
        view! {
            <select aria-label=tr("Mod\u{e8}le proche")
                on:change=move |e| { let v = event_target_value(&e); p.marks.update(|m| { m.models.insert(d.with_value(|d| d.key.clone()), v); }); }>
                <option value="">{tr("Mod\u{e8}le proche : aucun")}</option>
                {options}
            </select>
        }
    });
    let model = match &dto.model {
        Some(m) => Some(m.name.clone()),
        None => (dto.matched != "close").then(|| tr("sans mod\u{e8}le").into()),
    };
    let present = (dto.present_count > 0).then(|| {
        if dto.new_count == 0 {
            tr("d\u{e9}j\u{e0} au projet").to_string()
        } else {
            format!("{} {}", dto.present_count, tr("d\u{e9}j\u{e0} au projet"))
        }
    });
    view! {
        <li class="intake-product" data-testid="intake-product">
            <input type="checkbox" aria-label=dto.name.clone() disabled=move || p.busy.get()
                prop:checked=move || p.marks.with(|m| d.with_value(|d| product_on(m, d)))
                on:change=move |e| { let on = event_target_checked(&e); p.marks.update(|m| { m.products.insert(d.with_value(|d| d.key.clone()), on); }); } />
            <span class="intake-qty">{dto.quantity}</span>
            <span class="intake-name">{dto.name.clone()}</span>
            <span class="muted">{kind_label(&dto.kind)}</span>
            <span class="muted">{model}</span>
            {suggestions}
            {(!dto.sure).then(|| view! { <span class="chip warn">{tr("\u{e0} v\u{e9}rifier")}</span> })}
            {present.map(|t| view! { <span class="chip ok">{t}</span> })}
            {(dto.extra_count > 0).then(|| view! { <span class="chip warn">{format!("{} {}", dto.extra_count, tr("de plus au projet"))}</span> })}
            {dto.in_several_files.then(|| view! { <span class="chip warn">{tr("dans plusieurs fichiers")}</span> })}
            <details class="intake-sources">
                <summary>{format!("{} {}", dto.sources.len(), tr("source(s)"))}</summary>
                <ul>{sources}</ul>
            </details>
        </li>
    }
}

/// One collapsible group of products, ticked all together from its title.
fn group(
    p: Page,
    title: &'static str,
    open: bool,
    belongs: impl Fn(&IntakeProductDto) -> bool + Copy + Send + Sync + 'static,
) -> impl IntoView {
    let members = move || {
        p.st.with(|s| {
            s.products
                .iter()
                .filter(|x| belongs(x))
                .cloned()
                .collect::<Vec<_>>()
        })
    };
    let count = Memo::new(move |_| {
        p.st.with(|s| s.products.iter().filter(|x| belongs(x)).count())
    });
    let all_on = move || {
        p.st.with(|s| {
            p.marks.with(|m| {
                s.products
                    .iter()
                    .filter(|x| belongs(x))
                    .all(|x| product_on(m, x))
            })
        })
    };
    view! {
        <details class="avo-group" open=open class:hidden=move || count.get() == 0>
            <summary>
                <input type="checkbox" aria-label=format!("{} : {title}", tr("Tout cocher")) prop:checked=all_on
                    on:click=|e| e.stop_propagation()
                    on:change=move |e| {
                        let on = event_target_checked(&e);
                        let keys: Vec<String> = members().into_iter().map(|x| x.key).collect();
                        p.marks.update(|m| for k in keys { m.products.insert(k, on); });
                    } />
                <span>{title}</span><span class="muted">{move || count.get()}</span>
            </summary>
            <ul>
                <For each=members key=|x| format!("{x:?}") children=move |x| product_row(p, x) />
            </ul>
        </details>
    }
}

/// A text field of a screen or wall row, bound to the marks.
fn field(
    p: Page,
    label: &'static str,
    of: String,
    value: impl Fn(&Marks) -> String + Send + Sync + 'static,
    set: impl Fn(&mut Marks, String) + 'static,
    example: &'static str,
) -> impl IntoView {
    let name = format!("{label} : {of}");
    let value = StoredValue::new(value);
    let shown_value = move |m: &Marks| value.with_value(|v| v(m));
    view! {
        <label><span>{label}</span>
            <input type="text" class="intake-num" aria-label=name placeholder=example disabled=move || p.busy.get()
                prop:value=move || p.marks.with(shown_value)
                value=p.marks.with_untracked(shown_value)
                on:input=move |e| { let v = event_target_value(&e); p.marks.update(|m| set(m, v)); } /></label>
    }
}

fn screen_row(p: Page, dto: IntakeScreenDto) -> impl IntoView {
    let d = StoredValue::new(dto.clone());
    let key = StoredValue::new(dto.id.clone());
    let edit = move |m: &mut Marks, f: &dyn Fn(&mut ScreenMark)| {
        f(m.screens.entry(key.get_value()).or_default())
    };
    let shown = move |m: &Marks, pick: fn(&ScreenMark) -> &Option<String>, known: String| {
        m.screens
            .get(&key.get_value())
            .and_then(|k| pick(k).clone())
            .unwrap_or(known)
    };
    let length = |um: Option<i64>| um.map(format_feet_inches).unwrap_or_default();
    let count = |n: u32| if n == 0 { String::new() } else { n.to_string() };
    let (w, h) = (length(dto.width_um), length(dto.height_um));
    let (pw, ph) = (count(dto.px_w), count(dto.px_h));
    let problem = move || {
        p.marks.with(|m| {
            let mark = m.screens.get(&key.get_value()).cloned().unwrap_or_default();
            let (sized, ready) = d.with_value(|d| {
                let sides = side(mark.width.as_ref(), d.width_um).is_some()
                    && side(mark.height.as_ref(), d.height_um).is_some();
                (sides, screen_values(d, &mark).is_some())
            });
            (!ready).then(|| {
                let text = if sized {
                    tr("pixels \u{e0} saisir")
                } else {
                    tr("taille \u{e0} saisir")
                };
                view! { <span class="chip bad">{text}</span> }
            })
        })
    };
    view! {
        <li class="intake-preset" data-testid="intake-screen">
            <input type="checkbox" aria-label=dto.name.clone() disabled=move || p.busy.get()
                prop:checked=move || p.st.with(|s| p.marks.with(|m| d.with_value(|d| screen_on(s, d, m))))
                on:change=move |e| { let on = event_target_checked(&e); p.marks.update(|m| edit(m, &|k| k.tick = Some(on))); } />
            <span class="intake-name">{dto.name.clone()}</span>
            {field(p, tr("Largeur"), dto.name.clone(), move |m| shown(m, |k| &k.width, w.clone()), move |m, v| edit(m, &|k| k.width = Some(v.clone())), "16'")}
            {field(p, tr("Hauteur"), dto.name.clone(), move |m| shown(m, |k| &k.height, h.clone()), move |m, v| edit(m, &|k| k.height = Some(v.clone())), "9'")}
            {field(p, tr("Pixels en largeur"), dto.name.clone(), move |m| shown(m, |k| &k.px_w, pw.clone()), move |m, v| edit(m, &|k| k.px_w = Some(v.clone())), "")}
            {field(p, tr("Pixels en hauteur"), dto.name.clone(), move |m| shown(m, |k| &k.px_h, ph.clone()), move |m, v| edit(m, &|k| k.px_h = Some(v.clone())), "")}
            {dto.pixels_assumed.then(|| view! { <span class="chip warn">{tr("pixels suppos\u{e9}s")}</span> })}
            {problem}
            {dto.present.then(|| view! { <span class="chip ok">{tr("d\u{e9}j\u{e0} au projet")}</span> })}
        </li>
    }
}

fn projector_row(p: Page, dto: IntakeProjectorDto) -> impl IntoView {
    let d = StoredValue::new(dto.clone());
    let ratio = |m: u32| decimal(format!("{:.2}", f64::from(m) / 1000.0));
    let lens = (!dto.lens_name.is_empty()).then(|| {
        format!(
            "{} ({} \u{2013} {})",
            dto.lens_name,
            ratio(dto.throw_min_milli),
            ratio(dto.throw_max_milli)
        )
    });
    let width = dto
        .wanted_width_um
        .map(|w| format!("{} {}", tr("Largeur d'image"), format_feet_inches(w)));
    view! {
        <li class="intake-preset">
            <input type="checkbox" aria-label=dto.label.clone() disabled=move || p.busy.get()
                prop:checked=move || p.st.with(|s| p.marks.with(|m| d.with_value(|d| projector_on(s, d, m))))
                on:change=move |e| { let on = event_target_checked(&e); p.marks.update(|m| { m.projectors.insert(d.with_value(|d| d.id.clone()), on); }); } />
            <span class="intake-name">{dto.label.clone()}</span>
            <span class="muted">{lens}</span>
            <span class="muted">{width}</span>
            {dto.present.then(|| view! { <span class="chip ok">{tr("d\u{e9}j\u{e0} au projet")}</span> })}
        </li>
    }
}

fn wall_row(p: Page, dto: IntakeLedDto) -> impl IntoView {
    let d = StoredValue::new(dto.clone());
    let key = StoredValue::new(dto.product_key.clone());
    let edit = move |m: &mut Marks, f: &dyn Fn(&mut WallMark)| {
        f(m.walls.entry(key.get_value()).or_default())
    };
    let read = move |m: &Marks, pick: fn(&WallMark) -> &String| {
        m.walls
            .get(&key.get_value())
            .map(|k| pick(k).clone())
            .unwrap_or_default()
    };
    let chosen = p
        .marks
        .with_untracked(|m| m.walls.get(&dto.product_key).and_then(|k| k.tile.clone()))
        .or_else(|| dto.tile_id.clone());
    let tiles = p.st.with_untracked(|s| {
        s.led_tiles
            .iter()
            .map(|t| option(t.id.clone(), t.name.clone(), chosen.as_ref() == Some(&t.id)))
            .collect_view()
    });
    view! {
        <li class="intake-preset">
            <input type="checkbox" aria-label=dto.name.clone()
                disabled=move || p.busy.get() || p.marks.with(|m| d.with_value(|d| wall_values(d, m).is_none()))
                prop:checked=move || p.marks.with(|m| d.with_value(|d| wall_on(d, m)))
                on:change=move |e| { let on = event_target_checked(&e); p.marks.update(|m| edit(m, &|k| k.tick = Some(on))); } />
            <span class="intake-name">{format!("{} \u{d7} {}", dto.quantity, dto.name)}</span>
            <label><span>{tr("Tuile")}</span>
                <select aria-label=format!("{} : {}", tr("Tuile"), dto.name)
                    on:change=move |e| { let v = event_target_value(&e); p.marks.update(|m| edit(m, &|k| k.tile = Some(v.clone()))); }>
                    <option value="">{tr("Choisir")}</option>
                    {tiles}
                </select></label>
            {field(p, tr("Colonnes"), dto.name.clone(), move |m| read(m, |k| &k.cols), move |m, v| edit(m, &|k| k.cols = v.clone()), "")}
            {field(p, tr("Rang\u{e9}es"), dto.name.clone(), move |m| read(m, |k| &k.rows), move |m, v| edit(m, &|k| k.rows = v.clone()), "")}
            {dto.present.then(|| view! { <span class="chip ok">{tr("d\u{e9}j\u{e0} au projet")}</span> })}
        </li>
    }
}

fn video_preset(p: Page) -> impl IntoView {
    let empty = Memo::new(move |_| {
        p.st.with(|s| s.screens.is_empty() && s.projectors.is_empty() && s.led.is_empty())
    });
    let projectors = Memo::new(move |_| p.st.with(|s| !s.projectors.is_empty()));
    view! {
        <details class="avo-group" open=true class:hidden=move || empty.get()>
            <summary><span>{tr("Vid\u{e9}o et LED")}</span></summary>
            <ul>
                <For each=move || p.st.with(|s| s.screens.clone()) key=|x| format!("{x:?}") children=move |x| screen_row(p, x) />
                <For each=move || p.st.with(|s| s.projectors.clone()) key=|x| format!("{x:?}") children=move |x| projector_row(p, x) />
                <For each=move || p.st.with(|s| s.led.clone()) key=|x| format!("{x:?}") children=move |x| wall_row(p, x) />
            </ul>
            {move || projectors.get().then(|| view! { <p class="muted">{tr("La distance de projection se saisit sur la page Gr\u{e9}age et optique.")}</p> })}
        </details>
    }
}

fn audio_preset(p: Page) -> impl IntoView {
    move || {
        p.st.with(|s| {
            microphones_offered(s).then(|| (s.microphones.join(", "), s.microphones.len(), s.microphones_free))
        })
        .map(|(names, count, free)| {
            view! {
                <details class="avo-group" open=true>
                    <summary><span>{tr("Audio")}</span></summary>
                    <label class="intake-line">
                        <input type="checkbox" disabled=move || !free || p.busy.get()
                            prop:checked=move || p.st.with(|s| p.marks.with(|m| microphones_on(s, m)))
                            on:change=move |e| { let on = event_target_checked(&e); p.marks.update(|m| m.microphones = Some(on)); } />
                        <span>{format!("{} ({count})", tr("Nommer les premi\u{e8}res voies de la console"))}</span>
                    </label>
                    <p class="muted">{names}</p>
                    <p class="muted">{format!("{} : {count}", tr("Noms de voies \u{e9}crits m\u{ea}me sans ajouter les microphones \u{e0} l'\u{e9}quipement"))}</p>
                    {(!free).then(|| view! { <p class="chip warn">{tr("Le projet a d\u{e9}j\u{e0} des voies enregistr\u{e9}es : elles sont laiss\u{e9}es telles quelles.")}</p> })}
                </details>
            }
        })
    }
}

fn footer(p: Page) -> impl IntoView {
    let refresh = use_context::<IntakeRefresh>();
    let counts = move || {
        let s = p.st.with(|st| p.marks.with(|m| summary(st, m)));
        [
            (s.files, tr("fichier(s)")),
            (s.items as usize, tr("appareil(s)")),
            (s.cables as usize, tr("c\u{e2}ble(s) pr\u{e9}vu(s)")),
            (s.screens, tr("\u{e9}cran(s)")),
            (s.projectors, tr("projecteur(s)")),
            (s.walls, tr("mur(s) LED")),
            (s.microphones, tr("voie(s) audio")),
        ]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, w)| format!("{n} {w}"))
        .collect::<Vec<_>>()
        .join(" \u{b7} ")
    };
    let outcome = move || p.st.with(|st| p.marks.with(|m| choices(st, m)));
    let blocked = Memo::new(move |_| !outcome().blocked.is_empty());
    let nothing = Memo::new(move |_| p.st.with(|st| p.marks.with(|m| nothing_chosen(st, m))));
    let apply = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        send::apply(refresh);
        #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
        let _ = refresh;
    };
    let uploads = RwSignal::from(store().uploads);
    let pending = RwSignal::from(store().pending);
    let wait = Memo::new(move |_| {
        wait_reason(
            uploads.with(|u| u.iter().any(|x| x.error.is_none())),
            pending.get() > 0 || p.reading.with(|r| !r.is_empty()),
        )
    });
    let discard = move |_| {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        send::discard();
    };
    view! {
        <div class="intake-foot">
            <span>{counts}</span>
            {move || blocked.get().then(|| view! { <span class="chip bad">{tr("Un \u{e9}cran coch\u{e9} n'a pas sa taille ou ses pixels.")}</span> })}
            {move || wait.get().map(|why| view! { <span class="chip warn" role="status">{why}</span> })}
            <span class="spacer"></span>
            <button type="button" class="btn primary" data-testid="intake-apply"
                disabled=move || p.busy.get() || blocked.get() || nothing.get() || wait.get().is_some() on:click=apply>{tr("Appliquer")}</button>
            <button type="button" class="btn" data-testid="intake-discard" disabled=move || p.busy.get() on:click=discard>{tr("Tout retirer")}</button>
        </div>
    }
}

fn results(report: IntakeReportDto) -> impl IntoView {
    let section = use_context::<RwSignal<Section>>();
    let done = report.results.iter().any(|r| r.ok && r.added > 0);
    // The throw distance of a new setup is typed on the projection page.
    let projectors = report
        .results
        .iter()
        .any(|r| r.ok && r.added > 0 && r.subject == "projectors");
    let rows = report
        .results
        .iter()
        .map(|r| {
            let subject = match r.subject.as_str() {
                "gear" => tr("\u{c9}quipement").to_string(),
                "screens" => tr("\u{c9}crans").to_string(),
                "projectors" => tr("Projecteurs").to_string(),
                "walls" => tr("Murs LED").to_string(),
                "microphones" => tr("Voies audio").to_string(),
                "intake" => tr("Journal d'import").to_string(),
                file => file.to_string(),
            };
            if r.ok {
                view! { <li><span>{subject}</span><span class="chip ok">{format!("{} {}", r.added, tr("ajout(s)"))}</span></li> }.into_any()
            } else {
                view! { <li><span>{subject}</span><span class="chip bad">{tr_msg(&r.message)}</span></li> }.into_any()
            }
        })
        .collect_view();
    let link = move |to: Section, label: &'static str| {
        section.map(|s| view! { <button type="button" class="btn" on:click=move |_| s.set(to)>{label}</button> })
    };
    view! {
        <div class="intake-results" data-testid="intake-results" role="status">
            <ul>{rows}</ul>
            {done.then(|| view! {
                <div class="btn-row">
                    {link(Section::Gear, tr("\u{c9}quipement et patch"))}
                    {link(Section::Drawings, tr("Cable Path"))}
                    {link(Section::VideoLed, tr("Vid\u{e9}o et LED"))}
                    {projectors.then(|| link(Section::Rigging, tr("Gr\u{e9}age et optique")))}
                </div>
            })}
        </div>
    }
}

#[component]
pub fn IntakeSection(ctl: ProjectCtl) -> impl IntoView {
    let s = store();
    let p = Page {
        st: RwSignal::from(s.state.clone()),
        marks: RwSignal::from(s.marks.clone()),
        busy: RwSignal::from(s.busy.clone()),
        reading: RwSignal::from(s.reading.clone()),
    };
    let uploads = RwSignal::from(s.uploads.clone());
    let report = RwSignal::from(s.report.clone());
    let error = RwSignal::from(s.error.clone());
    command("ws_intake_state", serde_json::json!({}));
    let over: RwSignal<&'static str> = RwSignal::new("");
    let input = NodeRef::<leptos::html::Input>::new();
    let pick = move || {
        #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
        send::pick(move || {
            if let Some(i) = input.try_get_untracked().flatten() {
                i.click();
            }
        });
    };
    let area = move |id: &'static str, title: &'static str, hint: &'static str| {
        view! {
            <button type="button" class="intake-drop" data-testid=format!("intake-drop-{id}")
                class:over=move || over.get() == id
                on:click=move |_| pick()
                on:dragover=move |e| { if dragging_files(&e) { over.set(id); } }
                on:dragleave=move |_| if over.get_untracked() == id { over.set(""); }>
                <strong>{title}</strong><span class="muted">{hint}</span>
            </button>
        }
    };
    let staged = Memo::new(move |_| p.st.with(|s| !s.files.is_empty()));
    let review = move || {
        staged.get().then(|| view! {
            <ul class="intake-files">
                <For each=move || p.st.with(|s| s.files.clone()) key=|x| format!("{x:?}") children=move |x| file_row(p, ctl, x) />
            </ul>
            {DEPARTMENTS.iter().map(|(id, title)| group(p, tr(title), true, move |x| !apart(&x.kind) && department_of(x) == *id)).collect_view()}
            {group(p, tr("Non ajout\u{e9} par d\u{e9}faut"), false, |x| apart(&x.kind))}
            {video_preset(p)}
            {audio_preset(p)}
            {footer(p)}
        })
    };
    view! {
        <section class="card intake" aria-label=tr("Fichiers du projet")
            // Claims the drag, so the window's guard leaves it alone.
            on:dragover=|e| if dragging_files(&e) { e.prevent_default(); }
            on:drop=move |e| {
                if !dragging_files(&e) {
                    return;
                }
                e.prevent_default();
                over.set("");
                #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
                send::dropped(&e);
            }>
            <h3>{tr("Fichiers du projet")}</h3>
            <crate::components::Help text=tr("D\u{e9}posez les fichiers du projet : ils sont lus sur ce poste, puis list\u{e9}s ici. Rien n'est \u{e9}crit dans le projet avant \u{ab} Appliquer \u{bb}. Ce qui n'est pas lu ou pas reconnu reste signal\u{e9}, jamais devin\u{e9}. Aucune longueur de c\u{e2}ble n'est lue dans une liste.") />
            <div class="intake-drops">
                {area("pullsheet", tr("Pull sheets"), tr("PDF, Excel, CSV"))}
                {area("plan", tr("Plans"), tr("DWG, DXF"))}
                {area("other", tr("Autres documents"), tr("Tout autre fichier"))}
            </div>
            <input type="file" multiple=true class="intake-input" data-testid="intake-input" node_ref=input
                aria-label=tr("Fichiers du projet")
                on:change=move |_e| {
                    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
                    if let Some(i) = input.get_untracked() {
                        send::chosen(&i);
                    }
                } />
            <ul class="intake-uploads">
                <For each=move || uploads.get() key=|u| format!("{u:?}") children=move |u| {
                    let percent = (u.done * 100).checked_div(u.total).unwrap_or(0);
                    match u.error {
                        None => view! { <li><span>{u.name}</span><progress max="100" value=percent.to_string()></progress></li> }.into_any(),
                        Some(e) => {
                            let id = u.id;
                            let close = format!("{} : {}", tr("Retirer"), u.name);
                            view! {
                                <li role="alert" class="blockers">
                                    <span>{format!("{} : {}", u.name, tr_msg(&e))}</span>
                                    <button type="button" class="chip-x" aria-label=close
                                        on:click=move |_| uploads.update(|all| all.retain(|x| x.id != id))>"\u{d7}"</button>
                                </li>
                            }.into_any()
                        }
                    }
                } />
            </ul>
            // With files listed, the footer removes everything; before that, this does.
            {move || (!staged.get() && uploads.with(|u| u.iter().any(|x| x.error.is_none()))).then(|| view! {
                <button type="button" class="btn compact" data-testid="intake-cancel" on:click=move |_| {
                    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
                    send::discard();
                }>{tr("Annuler l'envoi")}</button>
            })}
            {move || error.get().map(|e| view! { <p role="alert" class="blockers">{tr_msg(&e)}</p> })}
            {move || report.get().map(results)}
            {review}
        </section>
    }
}
