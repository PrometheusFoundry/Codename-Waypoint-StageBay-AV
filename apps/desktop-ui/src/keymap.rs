//! Configurable keyboard shortcuts (spec §11, stage 11b).
//!
//! One keymap is the single source of truth for every rebindable key: the
//! plan handler, the global handler, the palette chips, the palette's
//! shortcut list and the Réglages card all read it. It is pure (tested
//! without a browser) and saved as a small text file per computer (an
//! operator preference, not project data).
//!
//! Fixed keys never move: Escape, Enter, Tab, Backspace, the arrows and
//! Space keep their meaning everywhere (they cancel, confirm, navigate and
//! edit), and the clipboard and undo chords (Ctrl+A/C/V/X/Z/Y) stay with the
//! text fields.

use crate::i18n::tr;
use crate::palette::CommandId;

/// Where a shortcut works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    /// Anywhere in the app (not while the palette is open).
    Global,
    /// Only on the plan (Plans section).
    Plan,
}

/// Something a shortcut can do. Palette commands reuse the palette's own
/// dispatch, so a key and the palette always run the same code.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Action {
    Palette,
    ToggleSidebar,
    Select,
    Pan,
    ZoomIn,
    ZoomOut,
    /// Next / previous workspace of the bottom bar (Ctrl+Tab).
    NextSpace,
    PrevSpace,
    /// Next / previous drawing tab of the project (ADR-0011).
    NextDrawing,
    PrevDrawing,
    Command(CommandId),
}

/// Palette commands that run on the plan (tools and view).
const PLAN_COMMANDS: &[CommandId] = &[
    CommandId::UndoRoute,
    CommandId::NewRoute,
    CommandId::Calibrate,
    CommandId::FitDrawing,
];

/// Palette commands that do something today and can take a key. Commands
/// that are not built (measure, duplicate, split, merge) and Save (saving is
/// automatic) take none.
const BINDABLE_COMMANDS: &[CommandId] = &[
    CommandId::NewRoute,
    CommandId::Calibrate,
    CommandId::FitDrawing,
    CommandId::FrameRoute,
    CommandId::AssignCable,
    CommandId::FindCable,
    CommandId::OpenPlans,
    CommandId::OpenTakeoff,
    CommandId::OpenLibrary,
    CommandId::OpenReports,
    CommandId::OpenSettings,
    CommandId::OpenProjects,
    CommandId::ImportDrawing,
    CommandId::ImportPullSheet,
    CommandId::ExportSchedule,
    CommandId::ValidateProject,
    CommandId::SaveProject,
    CommandId::UndoRoute,
    CommandId::OpenOverview,
    CommandId::OpenEquipment,
    CommandId::OpenSignalFlow,
    CommandId::OpenVideoLed,
    CommandId::OpenNetwork,
    CommandId::OpenDocumentation,
    CommandId::ShowShortcuts,
];

impl Action {
    /// Every rebindable action, in the order the Réglages card lists them.
    pub fn all() -> Vec<Action> {
        let mut v = vec![
            Action::Palette,
            Action::ToggleSidebar,
            Action::Select,
            Action::Pan,
            Action::ZoomIn,
            Action::ZoomOut,
            Action::NextSpace,
            Action::PrevSpace,
            Action::NextDrawing,
            Action::PrevDrawing,
        ];
        v.extend(BINDABLE_COMMANDS.iter().map(|c| Action::Command(*c)));
        v
    }

    pub fn scope(self) -> Scope {
        match self {
            Action::Palette
            | Action::ToggleSidebar
            | Action::NextSpace
            | Action::PrevSpace
            | Action::NextDrawing
            | Action::PrevDrawing => Scope::Global,
            Action::Select | Action::Pan | Action::ZoomIn | Action::ZoomOut => Scope::Plan,
            Action::Command(c) if PLAN_COMMANDS.contains(&c) => Scope::Plan,
            Action::Command(_) => Scope::Global,
        }
    }

    /// Stable id, used in the saved file. Never rename one.
    pub fn id(self) -> String {
        match self {
            Action::Palette => "palette".into(),
            Action::ToggleSidebar => "sidebar".into(),
            Action::Select => "plan.select".into(),
            Action::Pan => "plan.pan".into(),
            Action::ZoomIn => "plan.zoom_in".into(),
            Action::ZoomOut => "plan.zoom_out".into(),
            Action::NextSpace => "space.next".into(),
            Action::PrevSpace => "space.prev".into(),
            Action::NextDrawing => "drawing.next".into(),
            Action::PrevDrawing => "drawing.prev".into(),
            Action::Command(c) => format!("cmd.{}", c.as_str()),
        }
    }

    pub fn from_id(id: &str) -> Option<Action> {
        Action::all().into_iter().find(|a| a.id() == id)
    }

    pub fn label(self) -> &'static str {
        match self {
            Action::Palette => tr("Palette de commandes"),
            Action::ToggleSidebar => tr("Replier la barre lat\u{e9}rale"),
            Action::Select => tr("Outil S\u{e9}lection"),
            Action::Pan => tr("Outil Panoramique"),
            Action::ZoomIn => tr("Zoom avant"),
            Action::ZoomOut => tr("Zoom arri\u{e8}re"),
            Action::NextSpace => tr("Espace de travail suivant"),
            Action::PrevSpace => tr("Espace de travail pr\u{e9}c\u{e9}dent"),
            Action::NextDrawing => tr("Plan suivant"),
            Action::PrevDrawing => tr("Plan pr\u{e9}c\u{e9}dent"),
            Action::Command(c) => tr(c.command().label),
        }
    }

    pub fn group(self) -> &'static str {
        match self {
            Action::Palette | Action::ToggleSidebar => tr("G\u{e9}n\u{e9}ral"),
            Action::NextSpace | Action::PrevSpace | Action::NextDrawing | Action::PrevDrawing => {
                tr("Aller \u{e0}")
            }
            _ if self.scope() == Scope::Plan => tr("Plan"),
            Action::Command(c) => tr(c.command().group),
            _ => tr("G\u{e9}n\u{e9}ral"),
        }
    }
}

/// One key with its modifiers. Ctrl and Cmd are the same modifier. For a
/// symbol key (`[`, `+`) Shift is part of the character, so it is not
/// recorded; a letter is stored upper case with Shift as its own flag.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Chord {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    /// `KeyboardEvent.key`, normalised: one upper-case character, or a
    /// named key such as `F2`, `Delete`, `Home`.
    pub key: String,
}

/// Named keys accepted besides one printable character.
const NAMED_KEYS: &[&str] = &[
    "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12", "Delete", "Insert",
    "Home", "End", "PageUp", "PageDown",
];

/// Keys that keep a fixed meaning and are never bound.
const FIXED_KEYS: &[&str] = &[
    "Escape",
    "Enter",
    "Tab",
    "Backspace",
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    " ",
];

/// Modifier keys alone, or keys that are not a key yet (dead keys, IME).
const NOT_A_KEY: &[&str] = &[
    "Control",
    "Shift",
    "Alt",
    "AltGraph",
    "Meta",
    "OS",
    "CapsLock",
    "Dead",
    "Unidentified",
    "Process",
];

fn is_symbol(key: &str) -> bool {
    let mut it = key.chars();
    matches!((it.next(), it.next()), (Some(c), None) if !c.is_alphanumeric())
}

impl Chord {
    /// A chord as the operator would press it (`key` as `KeyboardEvent.key`
    /// gives it). `None` for a modifier alone or a dead key.
    pub fn from_event(key: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Chord> {
        if NOT_A_KEY.contains(&key) || key.is_empty() {
            return None;
        }
        let mut chars = key.chars();
        let single = matches!((chars.next(), chars.next()), (Some(_), None));
        let norm = if single {
            key.to_uppercase()
        } else if NAMED_KEYS.contains(&key) || FIXED_KEYS.contains(&key) {
            key.to_string()
        } else {
            return None;
        };
        let symbol = is_symbol(&norm);
        // AltGr arrives as Ctrl+Alt: on a French keyboard `[` is AltGr+[.
        let (ctrl, alt) = if symbol && ctrl && alt {
            (false, false)
        } else {
            (ctrl, alt)
        };
        Some(Chord {
            ctrl,
            alt,
            shift: shift && !symbol,
            key: norm,
        })
    }

    /// As `from_event`, with the physical key for Alt+digit: Option+1 types
    /// another character on a Mac and a French keyboard needs Shift for
    /// digits, so `code` (`Digit1`) says which digit was meant.
    pub fn from_key_event(
        key: &str,
        code: &str,
        ctrl: bool,
        alt: bool,
        shift: bool,
    ) -> Option<Chord> {
        if alt
            && !ctrl
            && let Some(d) = code.strip_prefix("Digit").filter(|d| d.len() == 1)
        {
            return Chord::from_event(d, false, true, false);
        }
        Chord::from_event(key, ctrl, alt, shift)
    }

    pub fn plain(key: &str) -> Chord {
        Chord::from_event(key, false, false, false).expect("a valid key")
    }

    pub fn ctrl(key: &str) -> Chord {
        Chord::from_event(key, true, false, false).expect("a valid key")
    }

    fn has_modifier(&self) -> bool {
        self.ctrl || self.alt
    }

    /// Why this chord cannot be bound, if it cannot.
    pub fn refusal(&self) -> Option<String> {
        self.refusal_for(false)
    }

    /// As `refusal`, naming the chord for a Mac (`\u{2318}K`) or not.
    pub fn refusal_for(&self, mac: bool) -> Option<String> {
        let shown = if mac {
            self.display_mac()
        } else {
            self.display()
        };
        if FIXED_KEYS.contains(&self.key.as_str()) && !self.has_modifier() && !self.shift {
            return Some(format!(
                "{} garde son r\u{f4}le fixe (annuler, valider, naviguer).",
                shown.clone()
            ));
        }
        if FIXED_KEYS.contains(&self.key.as_str()) && !(self.key == "Tab" && self.ctrl) {
            return Some(format!(
                "{} n'est pas un raccourci possible : choisissez une lettre, un chiffre ou une touche F.",
                shown.clone()
            ));
        }
        if self.ctrl
            && !self.alt
            && !self.shift
            && ["A", "C", "V", "X", "Z", "Y"].contains(&self.key.as_str())
        {
            return Some(format!(
                "{} reste r\u{e9}serv\u{e9} aux champs de texte (copier, coller, annuler).",
                shown.clone()
            ));
        }
        if self.alt && !self.ctrl && self.key == "F4" {
            return Some(tr("Alt+F4 ferme la fen\u{ea}tre.").into());
        }
        // Quit, close, hide, minimise: the system (Cmd on Mac, Ctrl on
        // Windows) keeps them, so the same file works on both.
        if self.ctrl
            && !self.alt
            && !self.shift
            && ["Q", "W", "H", "M"].contains(&self.key.as_str())
        {
            return Some(format!(
                "{} est r\u{e9}serv\u{e9} au syst\u{e8}me (quitter, fermer, masquer, r\u{e9}duire).",
                shown.clone()
            ));
        }
        None
    }

    /// Mac label: `\u{2318}K`, `\u{2318}\u{21e7}T`, `\u{2325}F2` (Ctrl here is Cmd on a Mac).
    pub fn display_mac(&self) -> String {
        let mut s = String::new();
        if self.alt {
            s.push('\u{2325}');
        }
        if self.shift {
            s.push('\u{21e7}');
        }
        if self.ctrl {
            s.push('\u{2318}');
        }
        s.push_str(&match self.key.as_str() {
            "Delete" => "\u{2326}".to_string(),
            "-" => "\u{2212}".to_string(),
            k => self.display_key(k),
        });
        s
    }

    fn display_key(&self, k: &str) -> String {
        // Same names as `display`, without the modifiers.
        Chord {
            ctrl: false,
            alt: false,
            shift: false,
            key: k.to_string(),
        }
        .display()
    }

    /// Saved form: English tokens, stable across languages
    /// (`Ctrl+Shift+T`, `Plus`, `F2`).
    pub fn to_text(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str("Shift+");
        }
        s.push_str(match self.key.as_str() {
            "+" => "Plus",
            k => k,
        });
        s
    }

    pub fn parse(text: &str) -> Option<Chord> {
        let text = text.trim();
        let (mut ctrl, mut alt, mut shift) = (false, false, false);
        let mut rest = text;
        loop {
            if let Some(r) = rest.strip_prefix("Ctrl+") {
                ctrl = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Alt+") {
                alt = true;
                rest = r;
            } else if let Some(r) = rest.strip_prefix("Shift+") {
                shift = true;
                rest = r;
            } else {
                break;
            }
        }
        let key = if rest == "Plus" { "+" } else { rest };
        if FIXED_KEYS.contains(&key) && !(key == "Tab" && ctrl) {
            return None;
        }
        let c = Chord::from_event(key, ctrl, alt, shift)?;
        // The saved text must be canonical (`Ctrl+t` or `Ctrl+Alt+[` are
        // rejected rather than guessed).
        (c.to_text() == text).then_some(c)
    }

    /// French label shown to the operator (`Ctrl+Maj+T`, `+`, `Suppr`).
    pub fn display(&self) -> String {
        let mut s = String::new();
        if self.ctrl {
            s.push_str("Ctrl+");
        }
        if self.alt {
            s.push_str("Alt+");
        }
        if self.shift {
            s.push_str(tr("Maj+"));
        }
        s.push_str(match self.key.as_str() {
            " " => tr("Espace"),
            "-" => "\u{2212}",
            "Delete" => tr("Suppr"),
            "Insert" => tr("Inser"),
            "Home" => tr("D\u{e9}but"),
            "End" => tr("Fin"),
            "PageUp" => tr("Pg pr\u{e9}c."),
            "PageDown" => tr("Pg suiv."),
            "Escape" => tr("\u{c9}chap"),
            "Enter" => tr("Entr\u{e9}e"),
            "Tab" => "Tab",
            "Backspace" => tr("Retour arri\u{e8}re"),
            k => k,
        });
        s
    }
}

/// Every binding: each action has zero or more chords, and a chord belongs
/// to at most one action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keymap {
    bindings: Vec<(Action, Vec<Chord>)>,
    /// Running on a Mac: Ctrl/Cmd chords are shown with \u{2318}, and
    /// Option+letter is refused (it types a different character).
    mac: bool,
}

/// A chord already taken by another action.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub chord: Chord,
    pub other: Action,
    /// The chord as shown on this platform.
    pub shown: String,
}

impl Conflict {
    pub fn message(&self) -> String {
        format!(
            "{} est d\u{e9}j\u{e0} utilis\u{e9} par \u{ab} {} \u{bb}.",
            self.shown,
            self.other.label()
        )
    }
}

/// Why a chord was not bound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BindError {
    Refused(String),
    Conflict(Conflict),
}

impl BindError {
    pub fn message(&self) -> String {
        match self {
            BindError::Refused(why) => why.clone(),
            BindError::Conflict(c) => c.message(),
        }
    }
}

/// The chords an action has out of the box (the keys of stage 11a).
pub fn default_chords(a: Action) -> Vec<Chord> {
    match a {
        // Ctrl+P (quick navigation) and Ctrl+Shift+F (project search) open
        // the same box: it searches commands, pages and every cable.
        Action::Palette => vec![
            Chord::ctrl("k"),
            Chord::ctrl("p"),
            Chord::from_event("f", true, false, true).expect("a valid key"),
        ],
        Action::NextSpace => vec![Chord::ctrl("Tab"), Chord::ctrl("PageDown")],
        Action::PrevSpace => vec![
            Chord::from_event("Tab", true, false, true).expect("a valid key"),
            Chord::ctrl("PageUp"),
        ],
        Action::NextDrawing => {
            vec![Chord::from_event("PageDown", true, true, false).expect("a valid key")]
        }
        Action::PrevDrawing => {
            vec![Chord::from_event("PageUp", true, true, false).expect("a valid key")]
        }
        Action::ToggleSidebar => vec![Chord::plain("[")],
        Action::Select => vec![Chord::plain("v")],
        Action::Pan => vec![Chord::plain("h")],
        Action::ZoomIn => vec![Chord::plain("+"), Chord::plain("=")],
        Action::ZoomOut => vec![Chord::plain("-"), Chord::plain("_")],
        // R stays for existing operators; L is the standard "line" key.
        Action::Command(CommandId::NewRoute) => vec![Chord::plain("l"), Chord::plain("r")],
        Action::Command(CommandId::Calibrate) => vec![Chord::plain("e")],
        Action::Command(CommandId::FitDrawing) => vec![Chord::plain("f"), Chord::ctrl("0")],
        Action::Command(CommandId::UndoRoute) => vec![Chord::ctrl("z")],
        Action::Command(CommandId::SaveProject) => vec![Chord::ctrl("s")],
        Action::Command(CommandId::OpenSettings) => vec![Chord::ctrl(",")],
        Action::Command(CommandId::OpenProjects) => vec![Chord::ctrl("o"), Chord::ctrl("n")],
        Action::Command(CommandId::FindCable) => vec![Chord::ctrl("f")],
        Action::Command(CommandId::ExportSchedule) => {
            vec![Chord::from_event("e", true, false, true).expect("a valid key")]
        }
        Action::Command(CommandId::ImportDrawing) => {
            vec![Chord::from_event("i", true, false, true).expect("a valid key")]
        }
        Action::Command(CommandId::ShowShortcuts) => vec![Chord::plain("?"), Chord::plain("F1")],
        Action::Command(CommandId::OpenOverview) => {
            vec![Chord::from_event("1", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenPlans) => {
            vec![Chord::from_event("2", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenTakeoff) => {
            vec![Chord::from_event("3", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenEquipment) => {
            vec![Chord::from_event("4", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenSignalFlow) => {
            vec![Chord::from_event("5", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenVideoLed) => {
            vec![Chord::from_event("6", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenNetwork) => {
            vec![Chord::from_event("7", false, true, false).unwrap()]
        }
        Action::Command(CommandId::OpenDocumentation) => {
            vec![Chord::from_event("8", false, true, false).unwrap()]
        }
        Action::Command(_) => vec![],
    }
}

/// Header line of the saved file.
pub const FILE_HEADER: &str = "# CablePath AV raccourcis v1";

impl Default for Keymap {
    fn default() -> Self {
        Keymap {
            bindings: Action::all()
                .into_iter()
                .map(|a| (a, default_chords(a)))
                .collect(),
            mac: false,
        }
    }
}

/// Whether the page runs on a Mac (desktop app only; `false` elsewhere).
pub fn detect_mac() -> bool {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let nav = leptos::web_sys::window()
            .and_then(|w| js_sys::Reflect::get(&w, &"navigator".into()).ok());
        let text = |key: &str| {
            nav.as_ref()
                .and_then(|n| js_sys::Reflect::get(n, &key.into()).ok())
                .and_then(|v| v.as_string())
                .unwrap_or_default()
        };
        let id = format!("{} {}", text("platform"), text("userAgent")).to_lowercase();
        id.contains("mac") && !id.contains("iphone") && !id.contains("ipad")
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    false
}

impl Keymap {
    /// The default keys, labelled for a Mac or not.
    pub fn default_for(mac: bool) -> Keymap {
        Keymap {
            mac,
            ..Keymap::default()
        }
    }

    pub fn is_mac(&self) -> bool {
        self.mac
    }

    /// Same bindings, labelled for a Mac or not.
    pub fn with_mac(mut self, mac: bool) -> Keymap {
        self.mac = mac;
        self
    }

    /// One chord as shown on this platform.
    pub fn show(&self, c: &Chord) -> String {
        if self.mac {
            c.display_mac()
        } else {
            c.display()
        }
    }

    fn refusal_here(&self, c: &Chord) -> Option<String> {
        c.refusal_for(self.mac).or_else(|| {
            (self.mac && c.alt && !c.ctrl && c.key.chars().count() == 1
                && c.key.chars().all(char::is_alphanumeric))
            .then(|| {
                format!(
                    "{} : Option + lettre tape un autre caract\u{e8}re sur Mac ; utilisez \u{2318} ou une touche F.",
                    self.show(c)
                )
            })
        })
    }

    pub fn chords(&self, a: Action) -> &[Chord] {
        self.bindings
            .iter()
            .find(|(x, _)| *x == a)
            .map(|(_, c)| c.as_slice())
            .unwrap_or(&[])
    }

    /// The action a pressed chord runs, if any.
    pub fn resolve(&self, chord: &Chord) -> Option<Action> {
        self.bindings
            .iter()
            .find(|(_, cs)| cs.contains(chord))
            .map(|(a, _)| *a)
    }

    /// The first chord of `a`, as shown on palette chips.
    pub fn label(&self, a: Action) -> Option<String> {
        self.chords(a).first().map(|c| self.show(c))
    }

    /// Every chord of `a`, joined for display (`+ / =`).
    pub fn labels(&self, a: Action) -> String {
        self.chords(a)
            .iter()
            .map(|c| self.show(c))
            .collect::<Vec<_>>()
            .join(" / ")
    }

    fn slot(&mut self, a: Action) -> &mut Vec<Chord> {
        let i = self
            .bindings
            .iter()
            .position(|(x, _)| *x == a)
            .expect("every action has a slot");
        &mut self.bindings[i].1
    }

    /// Gives `a` exactly this chord. Refused keys and chords used by another
    /// action are errors; nothing changes then.
    pub fn bind(&mut self, a: Action, chord: Chord) -> Result<(), BindError> {
        if let Some(why) = self.refusal_here(&chord) {
            return Err(BindError::Refused(why));
        }
        if let Some(other) = self.resolve(&chord).filter(|o| *o != a) {
            let shown = self.show(&chord);
            return Err(BindError::Conflict(Conflict {
                chord,
                other,
                shown,
            }));
        }
        *self.slot(a) = vec![chord];
        Ok(())
    }

    /// Gives `a` this chord and takes it away from whoever had it.
    pub fn bind_replacing(&mut self, a: Action, chord: Chord) -> Result<(), BindError> {
        if let Some(why) = self.refusal_here(&chord) {
            return Err(BindError::Refused(why));
        }
        if let Some(other) = self.resolve(&chord).filter(|o| *o != a) {
            if other == Action::Palette && self.chords(other).len() == 1 {
                return Err(BindError::Refused(
                    tr("La palette de commandes doit garder un raccourci : donnez-lui d'abord une autre touche.").into(),
                ));
            }
            self.slot(other).retain(|c| *c != chord);
        }
        *self.slot(a) = vec![chord];
        Ok(())
    }

    /// Leaves `a` without a key. The palette always keeps one.
    pub fn clear(&mut self, a: Action) -> Result<(), BindError> {
        if a == Action::Palette {
            return Err(BindError::Refused(
                tr("La palette de commandes doit garder un raccourci.").into(),
            ));
        }
        self.slot(a).clear();
        Ok(())
    }

    /// Back to the default keys for `a`. Fails if another action now uses
    /// one of them.
    pub fn reset(&mut self, a: Action) -> Result<(), BindError> {
        let defaults = default_chords(a);
        for c in &defaults {
            if let Some(other) = self.resolve(c).filter(|o| *o != a) {
                return Err(BindError::Conflict(Conflict {
                    chord: c.clone(),
                    other,
                    shown: self.show(c),
                }));
            }
        }
        *self.slot(a) = defaults;
        Ok(())
    }

    pub fn is_default(&self, a: Action) -> bool {
        self.chords(a) == default_chords(a).as_slice()
    }

    /// Saved text: only the actions that differ from the defaults, so a
    /// later default reaches operators who never changed that action.
    /// An empty right side means "no key".
    pub fn to_text(&self) -> String {
        let mut s = String::from(FILE_HEADER);
        s.push('\n');
        for (a, cs) in &self.bindings {
            if self.is_default(*a) {
                continue;
            }
            let keys = cs.iter().map(Chord::to_text).collect::<Vec<_>>().join(" ");
            s.push_str(&format!("{}={keys}\n", a.id()));
        }
        s
    }

    /// Reads a saved file over the defaults. Lines that cannot be used
    /// (unknown action, bad key, refused key, a key already taken) are
    /// skipped and reported; the rest still applies.
    pub fn from_text(text: &str) -> (Keymap, Vec<String>) {
        Keymap::from_text_for(text, false)
    }

    /// As `from_text`, for a Mac or not.
    pub fn from_text_for(text: &str, mac: bool) -> (Keymap, Vec<String>) {
        let mut km = Keymap::default_for(mac);
        let mut warnings = Vec::new();
        let mut lines = text.lines().enumerate().peekable();
        match lines.peek() {
            Some((_, l)) if l.trim() == FILE_HEADER => {
                lines.next();
            }
            _ => {
                warnings.push(
                    tr("Fichier de raccourcis d'un autre format : raccourcis par d\u{e9}faut.")
                        .into(),
                );
                return (km, warnings);
            }
        }
        // Pass 1: every overridden action loses its defaults, so a key moved
        // from one action to another does not collide with its old owner.
        let mut parsed: Vec<(usize, Action, Vec<Chord>)> = Vec::new();
        for (n, line) in lines {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((id, keys)) = line.split_once('=') else {
                warnings.push(format!("Ligne {} ignor\u{e9}e : {line}", n + 1));
                continue;
            };
            let Some(action) = Action::from_id(id.trim()) else {
                warnings.push(format!(
                    "Ligne {} : action inconnue \u{ab} {} \u{bb}, ignor\u{e9}e.",
                    n + 1,
                    id.trim()
                ));
                continue;
            };
            let mut chords = Vec::new();
            let mut ok = true;
            for k in keys.split_whitespace() {
                match Chord::parse(k).filter(|c| c.refusal().is_none()) {
                    Some(c) if !chords.contains(&c) => chords.push(c),
                    Some(_) => {}
                    None => {
                        warnings.push(format!(
                            "Ligne {} : touche \u{ab} {k} \u{bb} non valide, {} garde son raccourci par d\u{e9}faut.",
                            n + 1,
                            action.label()
                        ));
                        ok = false;
                    }
                }
            }
            if ok {
                if action == Action::Palette && chords.is_empty() {
                    warnings.push(format!(
                        "Ligne {} : la palette doit garder un raccourci, Ctrl+K conserv\u{e9}.",
                        n + 1
                    ));
                    continue;
                }
                parsed.retain(|(_, a, _)| *a != action);
                parsed.push((n, action, chords));
            }
        }
        for (_, a, _) in &parsed {
            km.slot(*a).clear();
        }
        // Pass 2: bind in file order; a key already taken loses.
        for (n, a, chords) in parsed {
            for c in chords {
                match km.resolve(&c) {
                    Some(other) if other != a => warnings.push(format!(
                        "Ligne {} : {} d\u{e9}j\u{e0} utilis\u{e9} par \u{ab} {} \u{bb}, ignor\u{e9}.",
                        n + 1,
                        km.show(&c),
                        other.label()
                    )),
                    _ => km.slot(a).push(c),
                }
            }
        }
        // The palette never ends up without a key.
        if km.chords(Action::Palette).is_empty() {
            let _ = km.bind_replacing(Action::Palette, Chord::ctrl("k"));
        }
        (km, warnings)
    }
}

/// What a key press does, given where the operator is. `typing`: focus is
/// in a text field; `plan`: the Plans section is shown; `palette_open`.
/// Plain keys never fire while typing; chords with Ctrl or Alt do (the
/// clipboard chords are reserved, so a field keeps them).
pub fn dispatch(
    km: &Keymap,
    chord: &Chord,
    typing: bool,
    plan: bool,
    palette_open: bool,
) -> Option<Action> {
    let a = km.resolve(chord)?;
    if palette_open && a != Action::Palette {
        return None;
    }
    // Clipboard and undo chords belong to a text field while it has focus.
    if typing && chord.ctrl && chord.refusal().is_some() {
        return None;
    }
    if typing && !(chord.ctrl || chord.alt) {
        return None;
    }
    if a.scope() == Scope::Plan && !plan {
        return None;
    }
    Some(a)
}
