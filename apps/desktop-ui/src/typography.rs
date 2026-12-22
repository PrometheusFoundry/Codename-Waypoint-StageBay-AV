//! Type system for the shell: one set of size roles (CSS tokens `--fs-*` in
//! `style.css`) and a per-session text-size choice (Compact, Standard, Large)
//! that scales every role together. The choice is saved with the layout
//! (`layout_prefs`) in the desktop app.

use crate::i18n::tr;
use leptos::prelude::*;
use std::cell::Cell;

/// Text size choice. Menus are 13 px in Standard and 12 px in Compact: Source Sans
/// draws small for its size.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextSize {
    Compact,
    Standard,
    Large,
}

impl TextSize {
    pub const ALL: [TextSize; 3] = [TextSize::Compact, TextSize::Standard, TextSize::Large];

    /// Value of the `data-text` attribute on the app root.
    pub fn code(self) -> &'static str {
        match self {
            TextSize::Compact => "compact",
            TextSize::Standard => "standard",
            TextSize::Large => "large",
        }
    }

    pub fn from_code(code: &str) -> Option<TextSize> {
        TextSize::ALL.into_iter().find(|t| t.code() == code)
    }

    /// Pixel size of a role whose Standard size is `base` px, rounded to the
    /// nearest whole pixel. Mirrors the `--type-scale` steps in `style.css`
    /// (compact 11/12, large 7/6).
    pub fn px(self, base: u8) -> u32 {
        let base = u32::from(base);
        match self {
            TextSize::Compact => (base * 11 + 6) / 12,
            TextSize::Standard => base,
            TextSize::Large => (base * 7 + 3) / 6,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            TextSize::Compact => tr("Compact"),
            TextSize::Standard => tr("Standard"),
            TextSize::Large => tr("Grand"),
        }
    }
}

/// The size roles shown on the Réglages card: (role, px at Standard).
pub const ROLES: [(u8, u8); 4] = [(0, 13), (1, 14), (2, 13), (3, 12)];

fn role_label(role: u8) -> &'static str {
    match role {
        0 => tr("Menus"),
        1 => tr("Titres de panneau"),
        2 => tr("Tableaux"),
        _ => tr("Texte secondaire"),
    }
}

thread_local! {
    static CURRENT: Cell<TextSize> = const { Cell::new(TextSize::Standard) };
    static SIGNAL: ArcRwSignal<TextSize> = ArcRwSignal::new(TextSize::Standard);
}

/// Reactive text size; the app root reads it. The value lives in an
/// owner-free `ArcRwSignal`: a plain `RwSignal` made on first use would be
/// owned by whoever called first (an Effect, a component) and disposed with
/// it, and the next read would panic.
pub fn signal() -> RwSignal<TextSize> {
    SIGNAL.with(|s| RwSignal::from(s.clone()))
}

pub fn current() -> TextSize {
    CURRENT.with(Cell::get)
}

pub fn set(size: TextSize) {
    CURRENT.with(|c| c.set(size));
    SIGNAL.with(|s| s.set(size));
}

/// Réglages card "Typographie".
#[component]
pub fn TypographyCard() -> impl IntoView {
    let size = signal();
    let button = move |t: TextSize| {
        view! {
            <button type="button" data-testid=format!("text-{}", t.code())
                aria-pressed=move || if size.get() == t { "true" } else { "false" }
                on:click=move |_| set(t)>
                {t.label()}
            </button>
        }
    };
    let samples = ROLES.map(|(role, px)| {
        view! {
            <div class="type-row">
                <span class=format!("type-sample role-{px}")>{role_label(role)}</span>
                <span class="muted small mono" data-testid="type-px">{move || format!("{} px", size.get().px(px))}</span>
            </div>
        }
    });
    view! {
        <section class="card" aria-label=tr("Typographie") data-testid="typography-card">
            <h3>{tr("Typographie")}</h3>
            <p class="muted small">{tr("Taille du texte de l'interface. Les quatre r\u{f4}les changent ensemble ; le choix est enregistr\u{e9} sur cet ordinateur (application de bureau).")}</p>
            <div class="seg-control" role="group" aria-label=tr("Typographie")>
                {TextSize::ALL.map(button).collect_view()}
            </div>
            <div class="type-scale" data-testid="type-scale">{samples.collect_view()}</div>
        </section>
    }
}
