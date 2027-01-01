//! The right-click menu of StageBay, in place of the browser's. What it offers
//! depends on what is under the pointer: a cable, a point of the plan, a
//! drawing, a cue, a cable type, an LED wall, a console strip, a text field.
//!
//! Cables get their commands from here. For everything else the menu runs the
//! controls the page already shows (same command, same disabled state), so a
//! page gains a menu without a second copy of its functions.

use crate::i18n::tr;
use crate::keymap::Action;
use crate::project_ui::ProjectCtl;
use crate::workspace_state::{Section, Tool, Workspace};
use leptos::prelude::*;
use leptos::wasm_bindgen::{JsCast, JsValue};
use leptos::web_sys::{Element, HtmlElement, HtmlInputElement, HtmlTextAreaElement};
use std::rc::Rc;
use std::time::Duration;

/// Room kept between the menu and the window edge, in px.
const EDGE: f64 = 4.0;
/// A row with more controls than this is a container, not a row.
const ROW_MAX: usize = 8;

/// One entry of the menu.
#[derive(Clone)]
struct Item {
    label: String,
    run: Rc<dyn Fn()>,
    off: bool,
    /// On or off, for a check box.
    checked: Option<bool>,
    keys: Option<Action>,
    /// Starts a new group (hairline above).
    group: bool,
    /// Asks once more, in the menu itself, before it runs.
    ask: bool,
}

fn item(label: impl Into<String>, run: impl Fn() + 'static) -> Item {
    Item {
        label: label.into(),
        run: Rc::new(run),
        off: false,
        checked: None,
        keys: None,
        group: false,
        ask: false,
    }
}

impl Item {
    fn off_if(mut self, off: bool) -> Item {
        self.off = off;
        self
    }
    fn ask(mut self) -> Item {
        self.ask = true;
        self
    }
    fn keys(mut self, a: Action) -> Item {
        self.keys = Some(a);
        self
    }
}

/// Appends `more` as its own group.
fn group(items: &mut Vec<Item>, more: Vec<Item>) {
    let first = items.len();
    items.extend(more);
    if first > 0
        && let Some(i) = items.get_mut(first)
    {
        i.group = true;
    }
}

#[derive(Clone)]
struct Open {
    title: Option<String>,
    items: Vec<Item>,
    /// What was right-clicked: marked while the menu shows.
    on: Option<Element>,
    /// Where the focus goes back.
    focus: Option<HtmlElement>,
}

/// Top left corner of a `menu`-sized box asked at `at`, kept inside `window`:
/// it opens to the left of the pointer, or above it, when there is no room.
pub fn place(at: [f64; 2], menu: [f64; 2], window: [f64; 2]) -> [f64; 2] {
    let one = |i: usize| {
        let far = at[i] + menu[i] + EDGE;
        let v = if far <= window[i] {
            at[i]
        } else {
            at[i] - menu[i]
        };
        v.min(window[i] - menu[i] - EDGE).max(EDGE)
    };
    [one(0), one(1)]
}

/// Next entry for an arrow key among `off` flags, wrapping, skipping disabled
/// ones. `None`: every entry is disabled.
pub fn next_entry(from: Option<usize>, down: bool, off: &[bool]) -> Option<usize> {
    let n = off.len();
    (1..=n)
        .map(|k| match (from, down) {
            (Some(i), true) => (i + k) % n,
            (Some(i), false) => (i + n - k % n) % n,
            (None, true) => k - 1,
            (None, false) => n - k,
        })
        .find(|i| !off[*i])
}

fn js_call(name: &str, args: &[JsValue]) {
    use leptos::web_sys::js_sys::{Array, Function, Reflect};
    let f = Reflect::get(&window(), &JsValue::from_str(name))
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok());
    if let Some(f) = f {
        let _ = f.apply(&JsValue::NULL, &args.iter().collect::<Array>());
    }
}

/// Copies text to the system clipboard (`page-menu.js`).
pub(crate) fn copy_text(text: &str) {
    js_call("sbCopy", &[JsValue::from_str(text)]);
}

fn shown(el: &Element) -> bool {
    el.dyn_ref::<HtmlElement>()
        .is_some_and(|h| h.offset_width() > 0)
}

fn all(root: &Element, css: &str) -> Vec<HtmlElement> {
    let list = root.query_selector_all(css);
    list.map(|l| {
        (0..l.length())
            .filter_map(|i| l.item(i)?.dyn_into::<HtmlElement>().ok())
            .collect()
    })
    .unwrap_or_default()
}

/// The visible element with this test id.
fn by_tid(id: &str) -> Option<HtmlElement> {
    let root = document().document_element()?;
    all(&root, &format!("[data-testid=\"{id}\"]"))
        .into_iter()
        .find(|e| shown(e))
}

fn click_tid(id: &str) {
    if let Some(e) = by_tid(id) {
        e.click();
    }
}

/// Runs once the page has followed the click made just before.
fn after(f: impl FnOnce() + 'static) {
    set_timeout(f, Duration::from_millis(60));
}

/// A control's name: its label for screen readers, its tooltip, or its text.
fn name_of(e: &HtmlElement) -> Option<String> {
    let given = |a: &str| e.get_attribute(a).filter(|s| !s.trim().is_empty());
    given("aria-label")
        .or_else(|| given("title"))
        .or_else(|| {
            e.closest("label")
                .ok()
                .flatten()
                .and_then(|l| l.text_content())
        })
        .or_else(|| e.text_content())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// The switches of a console strip: mute, solo, +48 V, phase, gate, EQ, compressor.
const STRIP_SWITCHES: &str = ".au-mute, .au-solo, .au-flag";

/// The entry that presses an existing button or check box.
fn press(e: HtmlElement) -> Option<Item> {
    // A list row's own button holds the whole row text: it just selects.
    let label = if e.class_list().contains("nav-row") {
        tr("S\u{e9}lectionner").to_string()
    } else {
        name_of(&e)?
    };
    let off = e.has_attribute("disabled");
    let checked = e
        .dyn_ref::<HtmlInputElement>()
        .map(HtmlInputElement::checked)
        .or_else(|| {
            e.get_attribute("aria-pressed")
                .map(|v| v == "true")
                .filter(|_| e.matches(STRIP_SWITCHES).unwrap_or(false))
        });
    let ask = destructive(&label, e.get_attribute("data-testid").as_deref());
    let mut it = item(label, move || e.click()).off_if(off);
    it.checked = checked;
    it.ask = ask;
    Some(it)
}

/// One shortcut for the menu: an action with several chords (`Ctrl+K / Ctrl+P`)
/// would wrap the entry onto two lines and squeeze its name.
pub fn first_chord(labels: &str) -> String {
    labels.split(" / ").next().unwrap_or_default().to_string()
}

/// The confirmation row: French puts a space before `:` and `?`, English none.
pub fn ask_text(confirm: &str, label: &str, english: bool) -> String {
    if english {
        format!("{confirm}: {label}?")
    } else {
        format!("{confirm} : {label} ?")
    }
}

/// Whether a page control removes or resets something: the menu asks once
/// more before it runs. Judged by the control's label and its test id.
pub fn destructive(label: &str, tid: Option<&str>) -> bool {
    const WORDS: [&str; 7] = [
        "Supprimer",
        "Retirer",
        "Effacer",
        "R\u{e9}initialiser",
        "Remove",
        "Delete",
        "Reset",
    ];
    const TIDS: [&str; 5] = ["-del", "remove", "discard", "reset", "-clear-all"];
    WORDS.iter().any(|w| label.starts_with(w))
        || tid.is_some_and(|t| TIDS.iter().any(|k| t.contains(k)))
}

fn press_tids(ids: &[&str]) -> Vec<Item> {
    ids.iter()
        .filter_map(|id| by_tid(id))
        .filter_map(press)
        .collect()
}

/// Like `press_tids`, for plain buttons and check boxes only: a field or a
/// list with the same test id never becomes an entry.
fn press_btns(ids: &[&str]) -> Vec<Item> {
    ids.iter()
        .filter_map(|id| by_tid(id))
        .filter(|e| {
            e.tag_name() == "BUTTON"
                || e.dyn_ref::<HtmlInputElement>()
                    .is_some_and(|i| i.type_() == "checkbox")
        })
        .filter_map(press)
        .collect()
}

/// The entry that puts the cursor in the field where a new thing is typed.
fn type_in(label: &str, id: &'static str) -> Option<Item> {
    by_tid(id)?;
    Some(item(label, move || {
        if let Some(e) = by_tid(id) {
            let _ = e.focus();
        }
    }))
}

/// What the menu needs from the screen.
#[derive(Clone, Copy)]
struct Deps {
    ws: Workspace,
    section: RwSignal<Section>,
    ctl: Option<ProjectCtl>,
    focus: Callback<String>,
    cables: StoredValue<Vec<crate::components::RouteEntry>>,
}

fn attr_above(el: &Element, name: &str) -> Option<String> {
    el.closest(&format!("[{name}]"))
        .ok()
        .flatten()?
        .get_attribute(name)
}

/// The cable under the pointer: a table row, a track, a line of the explorer
/// or the path drawn on the plan (its wide invisible twin takes the click).
fn cable_at(el: &Element) -> Option<String> {
    attr_above(el, "data-route-row")
        .or_else(|| attr_above(el, "data-track"))
        .or_else(|| attr_above(el, "data-cable"))
        .or_else(|| {
            el.closest("g.route")
                .ok()
                .flatten()?
                .query_selector("[data-route]")
                .ok()
                .flatten()?
                .get_attribute("data-route")
        })
}

fn cable_items(d: Deps, id: &str) -> Vec<Item> {
    let Some(e) = d
        .cables
        .with_value(|v| v.iter().find(|e| e.route_id == id).cloned())
    else {
        return Vec::new();
    };
    let i = id.to_string();
    let mut out = vec![item(tr("Cadrer sur le plan"), move || {
        d.focus.run(i.clone())
    })];
    let i = id.to_string();
    let mut copy = item(tr("Copier l\u{2019}identifiant"), move || copy_text(&i));
    copy.group = true;
    if let Some(ctl) = d.ctl.filter(|c| c.open.get_untracked()) {
        let busy = ctl.busy.get_untracked();
        if e.traced {
            let i = id.to_string();
            out.push(
                item(tr("Modifier le trac\u{e9}"), move || {
                    d.focus.run(i.clone());
                    ctl.on_edit_route.run(i.clone());
                })
                .off_if(
                    busy || !ctl.export_ready.get_untracked()
                        || e.drawing.as_ref().is_some_and(|x| !x.open),
                ),
            );
        } else if crate::components::untraced_state(&e) == Some("non trac\u{e9}") {
            let i = id.to_string();
            out.push(
                item(tr("Tracer ce c\u{e2}ble"), move || {
                    d.section.set(Section::Drawings);
                    ctl.on_trace_planned.run(i.clone());
                })
                .off_if(busy),
            );
        }
        out.push(copy);
        if e.traced {
            let i = id.to_string();
            let mut del = item(tr("Supprimer le c\u{e2}ble"), move || {
                ctl.on_remove_route.run(i.clone())
            })
            .off_if(busy)
            .ask();
            del.group = true;
            out.push(del);
        }
    } else {
        out.push(copy);
    }
    out
}

/// The select button of a projector, camera or hung-group row of the Rigging
/// page: its Delete button acts on the selected row.
fn rigging_row(row: &Element) -> Option<HtmlElement> {
    row.closest("ul[data-testid^=\"rigging-\"]")
        .ok()
        .flatten()?;
    row.query_selector("button.nav-row")
        .ok()
        .flatten()?
        .dyn_into()
        .ok()
}

/// Ticks the right-clicked takeoff row the way a file list does: a row that
/// is not ticked becomes the only ticked one; a ticked row keeps the whole
/// selection. Returns how many rows are ticked afterwards.
fn takeoff_select(row: &Element) -> usize {
    let Some(root) = document().document_element() else {
        return 0;
    };
    let boxes = all(&root, "[data-testid=\"tk-row-check\"]");
    let mine = all(row, "[data-testid=\"tk-row-check\"]")
        .into_iter()
        .next();
    let Some(mine) = mine.and_then(|m| m.dyn_into::<HtmlInputElement>().ok()) else {
        return 0;
    };
    if mine.disabled() {
        return 0;
    }
    let on = |b: &HtmlElement| {
        b.dyn_ref::<HtmlInputElement>()
            .is_some_and(HtmlInputElement::checked)
    };
    if !mine.checked() {
        for b in boxes.iter().filter(|b| on(b)) {
            b.click();
        }
        mine.click();
    }
    all(&root, "[data-testid=\"tk-row-check\"]")
        .iter()
        .filter(|b| on(b))
        .count()
}

/// The bulk bar of the takeoff, as entries (several cables ticked).
fn takeoff_bulk_items() -> Vec<Item> {
    let ids: Vec<String> = all(
        &document().document_element().expect("document element"),
        "[data-testid=\"tk-row-check\"]",
    )
    .iter()
    .filter(|b| {
        b.dyn_ref::<HtmlInputElement>()
            .is_some_and(HtmlInputElement::checked)
    })
    .filter_map(|b| attr_above(b, "data-route-row"))
    .collect();
    // The two buttons are both just "Attribuer" on the page, next to their
    // lists; in a menu each needs its own name.
    let mut out: Vec<Item> = Vec::new();
    for (tid, label) in [
        ("tk-bulk-assign", tr("Attribuer le type de c\u{e2}ble")),
        (
            "tk-bulk-department-assign",
            tr("Attribuer le d\u{e9}partement"),
        ),
    ] {
        if let Some(mut it) = press_btns(&[tid]).pop() {
            it.label = label.to_string();
            out.push(it);
        }
    }
    out.extend(press_btns(&[
        "tk-validate",
        "tk-export-sel-csv",
        "tk-export-sel-xlsx",
        "tk-export-sel-pdf",
    ]));
    let joined = ids.join("\n");
    out.push({
        let mut c = item(tr("Copier les identifiants"), move || copy_text(&joined));
        c.group = true;
        c
    });
    if let Some(clear) = press_btns(&["tk-clear"]).pop() {
        out.push(clear);
    }
    out
}

/// A point of the plan: equipment, its name, or a vertex.
fn point_at(el: &Element) -> Option<String> {
    ["data-snap", "data-equip", "data-tag"]
        .into_iter()
        .find_map(|a| attr_above(el, a))
}

fn click_snap(id: &str) {
    let Some(root) = document().document_element() else {
        return;
    };
    let hit = root.query_selector_all("[data-snap]").ok().and_then(|l| {
        (0..l.length())
            .filter_map(|i| l.item(i)?.dyn_into::<Element>().ok())
            .find(|e| e.get_attribute("data-snap").as_deref() == Some(id))
    });
    if let (Some(e), Ok(ev)) = (
        hit,
        leptos::web_sys::Event::new_with_event_init_dict("click", &{
            let i = leptos::web_sys::EventInit::new();
            i.set_bubbles(true);
            i
        }),
    ) {
        let _ = e.dispatch_event(&ev);
    }
}

fn point_items(d: Deps, el: &Element, id: &str) -> (String, Vec<Item>) {
    let name = el
        .closest("[data-snap], [data-equip], [data-tag]")
        .ok()
        .flatten()
        .and_then(|e| e.text_content())
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| id.to_string());
    let mut out = Vec::new();
    if d.ws.tool.get_untracked() == Tool::Route {
        let i = id.to_string();
        out.push(item(tr("Ajouter ce point au trac\u{e9}"), move || {
            click_snap(&i)
        }));
    } else if let Some(start) = by_tid("start-trace") {
        let i = id.to_string();
        out.push(
            item(tr("Tracer un c\u{e2}ble depuis ce point"), move || {
                click_tid("start-trace");
                let i = i.clone();
                after(move || click_snap(&i));
            })
            .off_if(start.has_attribute("disabled")),
        );
    }
    let n = name.clone();
    out.push(item(tr("Copier le nom"), move || copy_text(&n)));
    (name, out)
}

fn text_items(el: &HtmlElement) -> Vec<Item> {
    let range = |a: Option<u32>, b: Option<u32>| a.zip(b).is_some_and(|(a, b)| b > a);
    let (picked, empty, locked, secret) = if let Some(i) = el.dyn_ref::<HtmlInputElement>() {
        (
            range(
                i.selection_start().ok().flatten(),
                i.selection_end().ok().flatten(),
            ),
            i.value().is_empty(),
            i.read_only() || i.disabled(),
            i.type_() == "password",
        )
    } else if let Some(t) = el.dyn_ref::<HtmlTextAreaElement>() {
        (
            range(
                t.selection_start().ok().flatten(),
                t.selection_end().ok().flatten(),
            ),
            t.value().is_empty(),
            t.read_only() || t.disabled(),
            false,
        )
    } else {
        return Vec::new();
    };
    let edit = |label: &'static str, what: &'static str| {
        let el = el.clone();
        item(label, move || {
            js_call("sbEdit", &[el.clone().into(), JsValue::from_str(what)])
        })
    };
    vec![
        edit(tr("Couper"), "cut").off_if(!picked || locked || secret),
        edit(tr("Copier"), "copy").off_if(!picked || secret),
        edit(tr("Coller"), "paste").off_if(locked),
        edit(tr("Tout s\u{e9}lectionner"), "all").off_if(empty),
    ]
}

/// A text field (not a slider, check box or list).
fn text_field(el: &Element) -> Option<HtmlElement> {
    let f = el.closest("input, textarea").ok().flatten()?;
    if let Some(i) = f.dyn_ref::<HtmlInputElement>()
        && !matches!(
            i.type_().as_str(),
            "text" | "search" | "password" | "url" | "email" | "tel" | "number"
        )
    {
        return None;
    }
    f.dyn_into().ok()
}

/// Sets a slider as if the operator had moved it.
fn set_slider(e: &HtmlElement, value: u32) {
    if let Some(i) = e.dyn_ref::<HtmlInputElement>() {
        i.set_value(&value.to_string());
        let init = leptos::web_sys::EventInit::new();
        init.set_bubbles(true);
        if let Ok(ev) = leptos::web_sys::Event::new_with_event_init_dict("input", &init) {
            let _ = i.dispatch_event(&ev);
        }
    }
}

/// Presses a key on a control, as the operator would.
fn press_key(e: &HtmlElement, key: &str) {
    let init = leptos::web_sys::KeyboardEventInit::new();
    init.set_bubbles(true);
    init.set_key(key);
    if let Ok(ev) =
        leptos::web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &init)
    {
        let _ = e.dispatch_event(&ev);
    }
}

fn strip_items(strip: &Element) -> Vec<Item> {
    let Ok(strip) = strip.clone().dyn_into::<HtmlElement>() else {
        return Vec::new();
    };
    let mut out: Vec<Item> = all(&strip, STRIP_SWITCHES)
        .into_iter()
        .filter_map(|e| {
            // A flag shows one letter; its title says what it is.
            let full = e.get_attribute("title").filter(|t| !t.is_empty());
            let mut it = press(e)?;
            if let Some(t) = full {
                it.label = t;
            }
            Some(it)
        })
        .collect();
    // The fader is not an input: it answers to Home (0 dB) and End (minimum).
    if let Some(f) = all(&strip, ".au-throw").into_iter().next() {
        for (key, label, group) in [
            ("Home", tr("Fader \u{e0} 0 dB"), true),
            ("End", tr("Fader au minimum"), false),
        ] {
            let f = f.clone();
            let mut it = item(label, move || press_key(&f, key));
            it.group = group;
            out.push(it);
        }
    }
    if let Some(e) = all(&strip, ".au-pan").into_iter().next() {
        out.push(item(tr("Pan au centre"), move || set_slider(&e, 500)));
    }
    // The right click already chose the strip; its name is in the Processing view.
    let mut rename = item(tr("Renommer"), move || {
        if let Some(b) = by_tid("audio-view-processing") {
            b.click();
        }
        after(|| {
            if let Some(e) = by_tid("audio-name") {
                let _ = e.focus();
                js_call("sbEdit", &[e.into(), JsValue::from_str("all")]);
            }
        });
    });
    rename.group = true;
    out.push(rename);
    out
}

/// The buttons and check boxes of a row, as entries.
fn row_items(row: &Element) -> Vec<Item> {
    let found = all(row, "button, input[type=\"checkbox\"]");
    if found.len() > ROW_MAX {
        return Vec::new();
    }
    let mut items: Vec<Item> = found.into_iter().filter_map(press).collect();
    // A cable type: its other commands sit in the form the row opens.
    if row.has_attribute("data-type")
        && let Ok(r) = row.clone().dyn_into::<HtmlElement>()
    {
        for (label, tid) in [
            (tr("Dupliquer"), "lib-duplicate"),
            (
                if r.class_list().contains("archived") {
                    tr("Restaurer")
                } else {
                    tr("Archiver")
                },
                "lib-archive",
            ),
        ] {
            let r = r.clone();
            items.push(item(label, move || {
                r.click();
                after(move || click_tid(tid));
            }));
        }
    }
    items
}

/// First words of a row, to name what the menu is about.
fn row_title(row: &Element) -> Option<String> {
    let text = row.dyn_ref::<HtmlElement>()?.inner_text();
    let words: Vec<&str> = text
        .split(['\t', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .take(2)
        .collect();
    let t: String = words.join("  ").chars().take(48).collect();
    (!t.is_empty()).then_some(t)
}

fn replace_drawing(ws: Workspace) -> Option<Item> {
    let m = ws.file_menu.get_untracked()?;
    let run = m.replace_drawing.get_untracked()?;
    Some(item(tr("Remplacer le plan ouvert"), move || run.run(())).off_if(m.busy.get_untracked()))
}

/// What the page itself offers, whatever is under the pointer. Every entry
/// presses a control the page already shows (same command, same disabled
/// state) or puts the cursor where the new thing is typed; a control that the
/// page does not show is simply absent.
fn page_items(ws: Workspace, s: Section) -> Vec<Item> {
    let mut v: Vec<Item> = Vec::new();
    let fields = |v: &mut Vec<Item>, list: Vec<Option<Item>>| v.extend(list.into_iter().flatten());
    match s {
        Section::Drawings => {
            v = press_tids(&["start-trace", "tool-calibrate", "zoom-fit", "drawing-add"]);
            v.extend(replace_drawing(ws));
        }
        Section::Takeoff => v = press_btns(&["takeoff-export", "takeoff-collapse", "tk-check-all"]),
        Section::Library => {
            v = press_btns(&["lib-new", "lib-export", "lib-show-archived"]);
            fields(
                &mut v,
                vec![type_in(
                    tr("Rechercher dans la biblioth\u{e8}que"),
                    "lib-search",
                )],
            );
        }
        Section::Equipment => {
            v = press_btns(&[
                "equip-pick",
                "equip-accept-all",
                "equip-apply",
                "equip-discard",
            ])
        }
        Section::Stock => {
            v = press_btns(&[
                "stock-pick",
                "stock-accept-all",
                "stock-apply",
                "stock-discard",
            ]);
            fields(
                &mut v,
                vec![type_in(tr("Rechercher dans le stock"), "stock-search")],
            );
        }
        Section::Reports => {
            v = press_btns(&[
                "export-dxf",
                "export-labels",
                "pull-export-csv",
                "takeoff-export",
            ])
        }
        Section::Cues => fields(
            &mut v,
            vec![
                type_in(tr("Nouvelle cue"), "cue-name"),
                type_in(tr("Nouveau projecteur"), "fx-name"),
            ],
        ),
        Section::Lighting => {
            v = press_btns(&[
                "lt-tab-universes",
                "lt-tab-plot",
                "lt-mvr-pick",
                "lt-unplace",
            ])
        }
        Section::Live => {
            fields(&mut v, vec![type_in(tr("Nouvelle cue"), "live-name")]);
            v.extend(press_btns(&["live-rewind"]));
        }
        Section::SystemDesign => fields(
            &mut v,
            vec![
                type_in(tr("Nouvel appareil"), "sf-dev-id"),
                type_in(tr("Nouvelle liaison"), "sf-link-cable"),
                type_in(tr("Nouvelle limite"), "sf-lim-signal"),
            ],
        ),
        Section::Gear => {
            fields(
                &mut v,
                vec![
                    type_in(tr("Nouvel \u{e9}l\u{e9}ment"), "gear-ni-name"),
                    type_in(tr("Nouveau module"), "gear-nm-name"),
                ],
            );
            v.extend(press_btns(&["gear-export", "gear-export-diagrams"]));
        }
        Section::Racks => {
            v = press_btns(&["rack-new"]);
            fields(&mut v, vec![type_in(tr("Nouvelle baie"), "rack-nr-name")]);
        }
        Section::IpList => fields(
            &mut v,
            vec![
                type_in(tr("Nouveau r\u{e9}seau"), "ip-nn-name"),
                type_in(tr("Nouvelle entr\u{e9}e"), "ip-ne-label"),
            ],
        ),
        Section::GearList => {
            fields(
                &mut v,
                vec![
                    type_in(tr("Nouvelle caisse"), "case-nc-name"),
                    type_in(tr("Nouveau lot"), "bundle-name"),
                ],
            );
            v.extend(press_btns(&["docs-export", "docs-publish"]));
        }
        Section::VideoLed => {
            v = press_tids(&["led-create"]);
            v.extend(type_in(tr("Nouveau mur"), "led-nw-name"));
            if by_tid("led-import-browse").is_some() {
                v.push(item(tr("Importer un fichier .ledwall"), || {
                    click_tid("led-import-browse")
                }));
            }
            v.extend(press_tids(&["led-export-pixelmap", "led-export-drawings"]));
        }
        Section::Audio => {
            v = press_btns(&[
                "audio-view-mixer",
                "audio-view-processing",
                "audio-link-toggle",
            ])
        }
        Section::Checks => {
            v = press_btns(&["checks-reload"]);
        }
        Section::Production => {
            v = press_btns(&["prod-refresh"]);
            fields(&mut v, vec![type_in(tr("Nouveau spectacle"), "prod-name")]);
        }
        Section::Projects => {
            v = press_tids(&[
                "pick-drawing",
                "replace-drawing",
                "save-scratch",
                "close-project",
            ]);
            v.extend(press_btns(&["backup-create", "archive-create"]));
            fields(
                &mut v,
                vec![type_in(tr("Nouveau d\u{e9}partement"), "dept-new-name")],
            );
        }
        Section::Settings => v = press_btns(&["sc-reset-all", "backup-create", "archive-create"]),
        Section::Rigging => {
            fields(
                &mut v,
                vec![
                    type_in(tr("Nouveau projecteur"), "rig-add-projector-name"),
                    type_in(tr("Nouvelle cam\u{e9}ra"), "rig-add-camera-name"),
                    type_in(tr("Nouveau groupe suspendu"), "rig-add-group-name"),
                    type_in(tr("Nouveau palan"), "rig-hs-label"),
                    type_in(tr("Nouvelle charge"), "rig-it-label"),
                ],
            );
            v.extend(press_btns(&["rig-remove"]));
        }
        // Validation lists its issues as rows (each has its own commands); the
        // Media Server page is the player's own window, with its own menus.
        Section::Validation | Section::MediaServer | Section::LiveOps | Section::Sources | Section::DmxMonitor => {}
    }
    v
}

/// Title and entries for the element under the pointer, and what to mark.
fn build(d: Deps, el: &Element) -> (Option<String>, Vec<Item>, Option<Element>) {
    let mut title = None;
    let mut items = Vec::new();
    let mut mark = None;
    let near = |css: &str| el.closest(css).ok().flatten();
    if let Some(f) = text_field(el) {
        items = text_items(&f);
    } else if let Some(id) = cable_at(el) {
        let ticked = near("[data-route-row]").map_or(0, |r| takeoff_select(&r));
        if ticked > 1 {
            // Several cables ticked: what the bulk bar offers, for all of them.
            items = takeoff_bulk_items();
            title = Some(format!(
                "{ticked} {}",
                tr("c\u{e2}bles s\u{e9}lectionn\u{e9}s")
            ));
        } else {
            items = cable_items(d, &id);
            title = Some(id);
        }
        mark = near("[data-route-row], [data-track], [data-cable]");
    } else if let Some(id) = point_at(el) {
        let (t, list) = point_items(d, el, &id);
        title = Some(t);
        items = list;
    } else if let Some(s) = near(".au-strip") {
        title = s
            .query_selector(".au-name")
            .ok()
            .flatten()
            .and_then(|n| n.text_content());
        items = strip_items(&s);
        mark = Some(s);
    } else if let Some(r) = near("tbody tr, tfoot tr, li, .dtab, .led-map, .server") {
        let wall = r
            .query_selector("[data-testid^=\"led-wall-\"]")
            .ok()
            .flatten()
            .and_then(|b| b.dyn_into::<HtmlElement>().ok());
        if let Some(b) = wall {
            // The delete button of the page acts on the selected wall.
            title = row_title(&r);
            items.push(item(tr("S\u{e9}lectionner"), {
                let b = b.clone();
                move || b.click()
            }));
            items.push(
                item(tr("Supprimer le mur"), move || {
                    b.click();
                    after(|| click_tid("led-del-wall"));
                })
                .ask(),
            );
        } else if let Some(b) = rigging_row(&r) {
            // The delete button of the page acts on the selected row.
            title = r
                .query_selector(".nav-row span")
                .ok()
                .flatten()
                .and_then(|n| n.text_content());
            items.push(item(tr("S\u{e9}lectionner"), {
                let b = b.clone();
                move || b.click()
            }));
            items.push(
                item(tr("Supprimer"), move || {
                    b.click();
                    after(|| click_tid("rig-remove"));
                })
                .ask(),
            );
        } else if r.class_list().contains("dtab") {
            title = row_title(&r);
            if let Some(b) = all(&r, ".dtab-name").into_iter().next() {
                if r.class_list().contains("on") {
                    items.extend(replace_drawing(d.ws));
                } else {
                    items.push(item(tr("Ouvrir ce plan"), move || b.click()));
                }
            }
            items.extend(all(&r, ".dtab-x").into_iter().filter_map(press));
            items.extend(press_tids(&["drawing-add"]));
        } else {
            items = row_items(&r);
            if let Some(t) = row_title(&r) {
                // Every row can be copied, so no row gives a bare menu.
                let text = r
                    .dyn_ref::<HtmlElement>()
                    .map(|h| h.inner_text().trim().to_string())
                    .unwrap_or_default();
                group(
                    &mut items,
                    vec![item(tr("Copier la ligne"), move || copy_text(&text))],
                );
                title = Some(t);
            }
        }
        if !items.is_empty() {
            mark = Some(r);
        }
    }
    let picked = window()
        .get_selection()
        .ok()
        .flatten()
        .map(|s| String::from(s.to_string()))
        .filter(|s| !s.trim().is_empty());
    if let Some(text) = picked.filter(|_| text_field(el).is_none()) {
        group(
            &mut items,
            vec![item(
                tr("Copier le texte s\u{e9}lectionn\u{e9}"),
                move || copy_text(&text),
            )],
        );
    }
    if text_field(el).is_some() {
        return (title, items, mark);
    }
    let section = d.section.get_untracked();
    // A trace under way: its commands come with whatever is clicked.
    if section == Section::Drawings && d.ws.tool.get_untracked() == Tool::Route {
        group(&mut items, press_tids(&["finish-trace", "remove-pick"]));
    }
    let mut general = Vec::new();
    // On something: only what concerns it. On empty space: the page.
    if mark.is_none() && title.is_none() {
        group(&mut items, page_items(d.ws, section));
        if section == Section::Drawings
            && let Some((undo, can)) = d.ws.edit_undo.get_untracked()
        {
            general.push(
                item(tr("Retirer le dernier c\u{e2}ble trac\u{e9}"), move || {
                    undo.run(())
                })
                .off_if(!can.get_untracked()),
            );
        }
        general.push(item(tr("R\u{e9}glages"), move || {
            d.section.set(Section::Settings)
        }));
    }
    general.push(
        item(tr("Palette de commandes"), move || {
            d.ws.palette_open.set(true)
        })
        .keys(Action::Palette),
    );
    group(&mut items, general);
    (title, items, mark)
}

/// The window-wide right-click menu. One per screen.
#[component]
pub fn ContextMenu(
    ws: Workspace,
    section: RwSignal<Section>,
    #[prop(default = None)] ctl: Option<ProjectCtl>,
    /// Shows a cable framed on the plan.
    focus: Callback<String>,
    cables: StoredValue<Vec<crate::components::RouteEntry>>,
) -> impl IntoView {
    let deps = Deps {
        ws,
        section,
        ctl,
        focus,
        cables,
    };
    let open: RwSignal<Option<Open>, LocalStorage> = RwSignal::new_local(None);
    let at = RwSignal::new([0.0_f64; 2]);
    let asking: RwSignal<Option<usize>> = RwSignal::new(None);
    let menu = NodeRef::<leptos::html::Div>::new();
    let close = move || {
        if let Some(o) = open.try_update_untracked(Option::take).flatten() {
            if let Some(e) = o.on {
                let _ = e.class_list().remove_1("ctx-on");
            }
            if let Some(f) = o.focus {
                let _ = f.focus();
            }
            asking.set(None);
            open.notify();
        }
    };
    let show = move |x: f64, y: f64, el: Element| {
        let focus = document()
            .active_element()
            .and_then(|e| e.dyn_into::<HtmlElement>().ok());
        let (title, items, on) = build(deps, &el);
        if items.is_empty() {
            return;
        }
        if let Some(e) = &on {
            let _ = e.class_list().add_1("ctx-on");
        }
        at.set([x, y]);
        open.set(Some(Open {
            title,
            items,
            on,
            focus,
        }));
    };
    // Measured once drawn, then moved inside the window.
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if open.with(Option::is_none) {
            return;
        }
        let pos = at.get_untracked();
        request_animation_frame(move || {
            let Some(m) = menu.get_untracked() else {
                return;
            };
            let r = m.get_bounding_client_rect();
            let side = |v: Result<JsValue, JsValue>| v.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
            let w = [side(window().inner_width()), side(window().inner_height())];
            at.set(place(pos, [r.width(), r.height()], w));
            let _ = m.focus();
        });
    });
    #[cfg(target_arch = "wasm32")]
    {
        let menu_key = window_event_listener(leptos::ev::contextmenu, move |ev| {
            ev.prevent_default();
            let (mut x, mut y) = (f64::from(ev.client_x()), f64::from(ev.client_y()));
            let Some(mut el) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if el.closest(".ctx-menu").ok().flatten().is_some() {
                return;
            }
            if el.class_list().contains("ctx-backdrop") {
                // Right-click elsewhere while the menu shows: move it there.
                let _ = el.class_list().add_1("hidden");
                let under = document().element_from_point(x as f32, y as f32);
                close();
                match under {
                    Some(u) => el = u,
                    None => return,
                }
            } else if x == 0.0 && y == 0.0 {
                // The menu key: under the focused control.
                let r = el.get_bounding_client_rect();
                (x, y) = (r.left() + 8.0, r.bottom());
            }
            show(x, y, el);
        });
        let resized = window_event_listener(leptos::ev::resize, move |_| close());
        on_cleanup(move || {
            menu_key.remove();
            resized.remove();
        });
    }
    #[cfg(not(target_arch = "wasm32"))]
    let _ = show;
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        // The keys belong to the menu while it shows (Escape, arrows).
        ev.stop_propagation();
        let key = ev.key();
        match key.as_str() {
            "Escape" | "Tab" => {
                ev.prevent_default();
                close();
            }
            "ArrowDown" | "ArrowUp" | "Home" | "End" => {
                ev.prevent_default();
                let Some(m) = menu.get_untracked() else {
                    return;
                };
                let list = all(&m, ".menu-item");
                let active = document().active_element();
                let from = list
                    .iter()
                    .position(|e| e.is_same_node(active.as_ref().map(|a| a.as_ref())));
                let off: Vec<bool> = list.iter().map(|e| e.has_attribute("disabled")).collect();
                let (from, down) = match key.as_str() {
                    "Home" => (None, true),
                    "End" => (None, false),
                    k => (from, k == "ArrowDown"),
                };
                if let Some(i) = next_entry(from, down, &off) {
                    let _ = list[i].focus();
                }
            }
            _ => {}
        }
    };
    move || {
        open.get().map(|o| {
            let rows = o
                .items
                .into_iter()
                .enumerate()
                .map(|(i, it)| {
                    let (label, run, keys, checked) = (it.label, it.run, it.keys, it.checked);
                    let ask = it.ask;
                    let role = if checked.is_some() { "menuitemcheckbox" } else { "menuitem" };
                    let text = move || {
                        if asking.get() == Some(i) {
                            ask_text(tr("Confirmer"), &label, crate::i18n::current() == crate::i18n::Lang::En)
                        } else {
                            label.clone()
                        }
                    };
                    view! {
                        <button type="button" role=role class="menu-item" class:sep=it.group data-testid="ctx-item"
                            class:ask=move || asking.get() == Some(i)
                            aria-checked=checked.map(|c| c.to_string())
                            disabled=it.off
                            on:click=move |_| {
                                if ask && asking.get_untracked() != Some(i) {
                                    asking.set(Some(i));
                                    return;
                                }
                                let run = run.clone();
                                close();
                                run();
                            }>
                            <span class="ctx-label">{(checked == Some(true)).then(|| view! { <span class="ctx-check">{crate::icons::check()}</span> })}<span>{text}</span></span>
                            {keys.map(|a| view! { <kbd class="menu-key">{move || ws.keymap.with(|km| first_chord(&km.labels(a)))}</kbd> })}
                        </button>
                    }
                })
                .collect_view();
            let title = o.title;
            let name = title.clone().unwrap_or_else(|| tr("Actions").to_string());
            view! {
                <div class="ctx-backdrop" on:click=move |_| close()></div>
                <div class="menu-drop ctx-menu" role="menu" tabindex="-1" node_ref=menu data-testid="ctx-menu"
                    aria-label=name
                    style:left=move || format!("{}px", at.get()[0]) style:top=move || format!("{}px", at.get()[1])
                    on:keydown=on_key>
                    {title.map(|t| view! { <p class="ctx-title" data-testid="ctx-title">{t}</p> })}
                    {rows}
                </div>
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_stays_inside_the_window() {
        let w = [1000.0, 800.0];
        assert_eq!(place([10.0, 10.0], [200.0, 300.0], w), [10.0, 10.0]);
        // No room at the right or below: it opens the other way.
        assert_eq!(place([950.0, 700.0], [200.0, 300.0], w), [750.0, 400.0]);
        // Taller than the space on either side: held at the edge.
        assert_eq!(place([10.0, 300.0], [200.0, 700.0], w)[1], EDGE);
    }

    #[test]
    fn removing_and_resetting_controls_ask_first() {
        assert!(destructive("Supprimer le c\u{e2}ble", None));
        assert!(destructive("Retirer", None));
        assert!(destructive("\u{d7}", Some("rack-remove")));
        assert!(destructive("x", Some("equip-discard")));
        assert!(destructive("Tout", Some("sc-reset-all")));
        assert!(!destructive("Dupliquer", Some("lib-duplicate")));
        assert!(!destructive("Exporter", Some("takeoff-export")));
    }

    /// Every control the page menu presses or focuses is still on a page: a
    /// renamed test id would otherwise silently drop its entry.
    #[test]
    fn page_menu_test_ids_exist_in_the_sources() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut text = String::new();
        for f in std::fs::read_dir(dir).unwrap().flatten() {
            if f.path().extension().is_some_and(|e| e == "rs") && f.file_name() != "ctx_menu.rs" {
                text += &std::fs::read_to_string(f.path()).unwrap();
            }
        }
        let me = include_str!("ctx_menu.rs");
        let body = &me[me.find("fn page_items").unwrap()..me.find("fn build(").unwrap()];
        let mut checked = 0;
        for part in body.split('"').skip(1).step_by(2) {
            let id_like = part.len() > 3
                && part.contains('-')
                && part.chars().all(|c| c.is_ascii_lowercase() || c == '-');
            if id_like {
                // Written on the element, or handed to the helper that draws it.
                assert!(
                    text.contains(&format!("\"{part}\"")),
                    "test id {part} is not on any page"
                );
                checked += 1;
            }
        }
        assert!(checked > 40, "only {checked} ids found");
    }

    #[test]
    fn the_menu_shows_one_shortcut_per_entry() {
        assert_eq!(first_chord("Ctrl+K / Ctrl+P / Ctrl+Shift+F"), "Ctrl+K");
        assert_eq!(first_chord("Ctrl+K"), "Ctrl+K");
        assert_eq!(first_chord(""), "");
    }

    #[test]
    fn the_confirmation_row_follows_the_language() {
        assert_eq!(
            ask_text("Confirmer", "Supprimer", false),
            "Confirmer : Supprimer ?"
        );
        assert_eq!(ask_text("Confirm", "Delete", true), "Confirm: Delete?");
    }

    #[test]
    fn arrows_skip_disabled_entries_and_wrap() {
        let off = [true, false, true, false];
        assert_eq!(next_entry(None, true, &off), Some(1));
        assert_eq!(next_entry(None, false, &off), Some(3));
        assert_eq!(next_entry(Some(1), true, &off), Some(3));
        assert_eq!(next_entry(Some(3), true, &off), Some(1));
        assert_eq!(next_entry(Some(1), false, &off), Some(3));
        assert_eq!(next_entry(Some(0), true, &[true, true]), None);
    }
}
