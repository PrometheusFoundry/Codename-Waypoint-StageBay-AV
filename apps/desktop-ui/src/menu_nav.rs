//! Keyboard navigation of the menu bar (WAI-ARIA menubar pattern), as a pure
//! reducer: the DOM layer in `menu_ui` reads which entries exist and which are
//! disabled, calls [`navigate`], then applies the answer. Nothing here touches
//! the page, so every rule is covered by native tests.
//!
//! Rules: Left/Right move between menus (wrapping) and keep an open menu open;
//! Down/Up open a menu on its first/last entry and then move inside it
//! (wrapping, skipping disabled entries); Home/End jump to the first/last
//! enabled entry; Enter/Space open a closed menu or close an open one from its
//! title; Escape closes the menu and puts the focus back on its title; Tab
//! closes the menu and lets the browser move on.

/// Where the keyboard focus is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pos {
    /// On the title button of menu `m`.
    Title(usize),
    /// On entry `i` of menu `m`.
    Item(usize, usize),
}

/// The keys the menu bar reacts to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Down,
    Up,
    Left,
    Right,
    Home,
    End,
    Enter,
    Space,
    Escape,
    Tab,
}

impl Key {
    /// From `KeyboardEvent.key`. Anything else is not ours.
    pub fn parse(key: &str) -> Option<Key> {
        Some(match key {
            "ArrowDown" => Key::Down,
            "ArrowUp" => Key::Up,
            "ArrowLeft" => Key::Left,
            "ArrowRight" => Key::Right,
            "Home" => Key::Home,
            "End" => Key::End,
            "Enter" => Key::Enter,
            " " => Key::Space,
            "Escape" => Key::Escape,
            "Tab" => Key::Tab,
            _ => return None,
        })
    }
}

/// What to do after a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Step {
    /// The menu that must be open afterwards (`None` = all closed).
    pub open: Option<usize>,
    /// Where to move the focus (`None` = leave it).
    pub focus: Option<Pos>,
    /// True when the key was consumed (call `preventDefault`).
    pub consumed: bool,
}

/// The enabled flags of every entry, one list per menu, in menu order.
pub type Enabled<'a> = &'a [Vec<bool>];

fn first(flags: &[bool]) -> Option<usize> {
    flags.iter().position(|e| *e)
}

fn last(flags: &[bool]) -> Option<usize> {
    flags.iter().rposition(|e| *e)
}

/// The next enabled entry after `i`, wrapping; `None` when none is enabled.
fn next(flags: &[bool], i: usize) -> Option<usize> {
    let n = flags.len();
    (1..=n).map(|d| (i + d) % n).find(|j| flags[*j])
}

/// The previous enabled entry before `i`, wrapping.
fn prev(flags: &[bool], i: usize) -> Option<usize> {
    let n = flags.len();
    (1..=n).map(|d| (i + n - d % n) % n).find(|j| flags[*j])
}

/// Focus the first (or last) enabled entry of menu `m`, else its title.
fn enter(enabled: Enabled, m: usize, from_end: bool) -> Pos {
    let flags = enabled.get(m).map(Vec::as_slice).unwrap_or(&[]);
    let i = if from_end { last(flags) } else { first(flags) };
    i.map_or(Pos::Title(m), |i| Pos::Item(m, i))
}

fn none(open: Option<usize>) -> Step {
    Step {
        open,
        focus: None,
        consumed: false,
    }
}

/// The reducer. `open` is the currently open menu, `pos` where the focus is.
pub fn navigate(key: Key, pos: Pos, open: Option<usize>, enabled: Enabled) -> Step {
    let menus = enabled.len();
    if menus == 0 {
        return none(open);
    }
    let m = match pos {
        Pos::Title(m) | Pos::Item(m, _) => m,
    };
    let flags = enabled.get(m).map(Vec::as_slice).unwrap_or(&[]);
    let go = |open: Option<usize>, focus: Pos| Step {
        open,
        focus: Some(focus),
        consumed: true,
    };
    // Sideways: to the neighbouring menu. Opens it when a menu was open or the
    // focus was inside one; from a closed bar only the focus moves.
    let side = |to: usize| {
        if open.is_some() || matches!(pos, Pos::Item(..)) {
            go(Some(to), enter(enabled, to, false))
        } else {
            go(None, Pos::Title(to))
        }
    };
    let right = (m + 1) % menus;
    let left = (m + menus - 1) % menus;
    match (key, pos) {
        (Key::Right, _) => side(right),
        (Key::Left, _) => side(left),
        (Key::Home, Pos::Title(_)) => side(0),
        (Key::End, Pos::Title(_)) => side(menus - 1),
        (Key::Down, Pos::Title(m)) => go(Some(m), enter(enabled, m, false)),
        (Key::Up, Pos::Title(m)) => go(Some(m), enter(enabled, m, true)),
        (Key::Enter | Key::Space, Pos::Title(m)) => {
            if open == Some(m) {
                go(None, Pos::Title(m))
            } else {
                go(Some(m), enter(enabled, m, false))
            }
        }
        (Key::Down, Pos::Item(m, i)) => {
            go(Some(m), next(flags, i).map_or(pos, |j| Pos::Item(m, j)))
        }
        (Key::Up, Pos::Item(m, i)) => go(Some(m), prev(flags, i).map_or(pos, |j| Pos::Item(m, j))),
        (Key::Home, Pos::Item(m, _)) => go(Some(m), enter(enabled, m, false)),
        (Key::End, Pos::Item(m, _)) => go(Some(m), enter(enabled, m, true)),
        // The entry's own click runs it (and gives the focus back).
        (Key::Enter | Key::Space, Pos::Item(..)) => none(open),
        (Key::Escape, _) => {
            if open.is_some() || matches!(pos, Pos::Item(..)) {
                go(None, Pos::Title(m))
            } else {
                none(None)
            }
        }
        (Key::Tab, _) => none(None),
    }
}
