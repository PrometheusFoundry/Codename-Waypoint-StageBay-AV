//! French / English interface (spec: selectable language). English is the
//! default; French text is the key: `tr("texte français")` returns the English
//! text when English is chosen, and the French text itself when there is no entry (a
//! test fails for every `tr(..)` literal without an entry, so nothing is left
//! in French by accident). Numbers, ids and meanings are never translated.
//!
//! The choice is one global read by `tr`. Changing it bumps `revision()`;
//! the root of the app re-renders when it changes (see `main.rs`), so every
//! `tr` call picks the new language without each page tracking a signal.

use crate::i18n_en::ENTRIES;
use leptos::prelude::*;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    Fr,
    #[default]
    En,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Fr];

    pub fn code(self) -> &'static str {
        match self {
            Lang::Fr => "fr",
            Lang::En => "en",
        }
    }

    /// The language's own name (never translated).
    pub fn name(self) -> &'static str {
        match self {
            Lang::Fr => "Fran\u{e7}ais",
            Lang::En => "English",
        }
    }

    /// The saved text (a one-line format with a header, like shortcuts).
    pub fn to_text(self) -> String {
        format!("# StageBay langue v1\nlang={}\n", self.code())
    }

    /// `None` for anything that is not a known language: the caller keeps
    /// the default (English) rather than guessing.
    pub fn from_text(text: &str) -> Option<Lang> {
        text.lines()
            .filter_map(|l| l.trim().strip_prefix("lang="))
            .find_map(|c| Lang::ALL.into_iter().find(|l| l.code() == c.trim()))
    }
}

/// The language before any choice is loaded: English in the shipped app
/// (WebAssembly). Native builds exist only for the test suites, whose
/// assertions read French source texts, so they start in French; every test
/// of the language itself sets the language it needs.
pub const STARTUP: Lang = if cfg!(target_arch = "wasm32") {
    Lang::En
} else {
    Lang::Fr
};

thread_local! {
    static CURRENT: Cell<Lang> = const { Cell::new(STARTUP) };
    static REVISION: ArcRwSignal<u32> = ArcRwSignal::new(0);
}

pub fn current() -> Lang {
    CURRENT.with(Cell::get)
}

/// Changes the language and tells the app root to re-render.
pub fn set(lang: Lang) {
    if CURRENT.with(|c| c.replace(lang)) != lang {
        REVISION.with(|r| r.update(|n| *n += 1));
    }
}

/// Changes at every language change; the app root depends on it. Owner-free
/// (see `typography::signal`): first use inside an Effect must not dispose it.
pub fn revision() -> RwSignal<u32> {
    REVISION.with(|r| RwSignal::from(r.clone()))
}

fn catalog() -> &'static HashMap<&'static str, &'static str> {
    static MAP: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MAP.get_or_init(|| ENTRIES.iter().copied().collect())
}

/// Marks a French text stored in a `const` or `static` (where `tr(..)` cannot
/// run): it is the text itself, and the i18n test counts it as a key. Show it
/// with `tr(text)`.
macro_rules! fr {
    ($s:literal) => {
        $s
    };
}
pub(crate) use fr;

/// The text in the current language. French in, English out (or the same
/// French text when English has no entry).
pub fn tr(fr: &'static str) -> &'static str {
    match current() {
        Lang::Fr => fr,
        Lang::En => catalog().get(fr).copied().unwrap_or(fr),
    }
}

/// A number with the decimal sign of the current language: "142,5 kg" in
/// French, "142.5 kg" in English. `text` holds one number and no thousands.
pub fn decimal(text: String) -> String {
    match current() {
        Lang::Fr => text.replace('.', ","),
        Lang::En => text.replace(',', "."),
    }
}

/// Reads this computer's saved language when the app starts (desktop app
/// only) and applies it. Await it BEFORE mounting: setting the language
/// after the mount rebuilds the whole app and disposes the signals that the
/// first load tasks still use (panic, black window).
pub async fn load_saved() {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    if let Ok(Some(text)) = crate::api::load_language().await
        && let Some(lang) = Lang::from_text(&text)
    {
        set(lang);
    }
    // The backend applies the saved export language to workspaces it opens.
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        let _ = crate::api::load_export_language().await;
    }
}

/// Saves the choice on this computer (desktop app only). The language stays
/// changed for this session even if saving fails; the error is returned.
pub async fn save(lang: Lang) -> Result<(), String> {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        crate::api::save_language(&lang.to_text()).await
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    {
        let _ = lang;
        Ok(())
    }
}
