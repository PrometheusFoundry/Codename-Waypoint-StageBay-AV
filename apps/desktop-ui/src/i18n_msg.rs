//! English text for the core's French sentences: the templates live in
//! `cablepath_app_dto::i18n_msg` (shared with the exports); this maps them to
//! the app's current language.

use crate::i18n::{Lang, current};
pub use cablepath_app_dto::i18n_msg::TEMPLATES;

/// The text in the current language (French: unchanged).
pub fn tr_msg(text: &str) -> String {
    match current() {
        Lang::Fr => text.to_string(),
        Lang::En => cablepath_app_dto::i18n_msg::translate(text),
    }
}

/// English for `text` whatever the current language (for tests).
pub fn to_english(text: &str) -> String {
    cablepath_app_dto::i18n_msg::translate(text)
}
