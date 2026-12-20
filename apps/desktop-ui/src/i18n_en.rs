//! English texts, keyed by the French text used in the source. Written with
//! the same escapes as the source literals. Add an entry whenever a string is
//! wrapped in `tr(..)`; `tests/i18n.rs` fails otherwise.

pub const ENTRIES: &[(&str, &str)] = &[
    ("Langue", "Language"),
    (
        "Langue de l'interface. Enregistr\u{e9}e sur cet ordinateur ; le fran\u{e7}ais est la langue par d\u{e9}faut. Les nombres, les identifiants et les longueurs ne changent jamais.",
        "Interface language. Saved on this computer; French is the default. Numbers, identifiers and lengths never change.",
    ),
    ("Langue non enregistr\u{e9}e", "Language not saved"),
];
