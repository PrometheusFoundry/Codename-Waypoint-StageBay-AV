//! Regression: the text-size and language signals are global. Created on first
//! use inside an Effect or component (an owner), a plain `RwSignal` was
//! disposed with that owner and the next read panicked ("unreachable" in the
//! wasm, the desktop app stuck on "Chargement des câbles…").

use cablepath_desktop_ui::{i18n, typography};
use leptos::prelude::*;

#[test]
fn text_size_signal_survives_the_owner_that_first_used_it() {
    let owner = Owner::new();
    owner.with(|| {
        let _ = typography::signal().get_untracked();
    });
    owner.cleanup();
    typography::set(typography::TextSize::Large);
    assert_eq!(
        typography::signal().get_untracked(),
        typography::TextSize::Large
    );
}

#[test]
fn language_revision_survives_the_owner_that_first_used_it() {
    let owner = Owner::new();
    owner.with(|| {
        let _ = i18n::revision().get_untracked();
    });
    owner.cleanup();
    i18n::set(i18n::Lang::En);
    assert_eq!(i18n::revision().get_untracked(), 1);
}
