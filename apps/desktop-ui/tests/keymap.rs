//! Configurable shortcuts (spec §11, stage 11b): chords, defaults, conflicts,
//! reserved keys, the saved file and dispatch rules. Pure, no browser.
use cablepath_desktop_ui::keymap::{
    Action, BindError, Chord, FILE_HEADER, Keymap, Scope, default_chords, dispatch,
};
use cablepath_desktop_ui::palette::CommandId;

fn ev(key: &str, ctrl: bool, alt: bool, shift: bool) -> Chord {
    Chord::from_event(key, ctrl, alt, shift).expect("a key")
}

#[test]
fn defaults_match_the_keys_of_stage_11a() {
    let km = Keymap::default();
    let r = |k: &str| km.resolve(&Chord::plain(k));
    assert_eq!(r("v"), Some(Action::Select));
    assert_eq!(r("H"), Some(Action::Pan));
    assert_eq!(r("r"), Some(Action::Command(CommandId::NewRoute)));
    assert_eq!(r("e"), Some(Action::Command(CommandId::Calibrate)));
    assert_eq!(r("f"), Some(Action::Command(CommandId::FitDrawing)));
    assert_eq!(r("+"), Some(Action::ZoomIn));
    assert_eq!(r("="), Some(Action::ZoomIn));
    assert_eq!(r("-"), Some(Action::ZoomOut));
    assert_eq!(r("["), Some(Action::ToggleSidebar));
    assert_eq!(km.resolve(&Chord::ctrl("k")), Some(Action::Palette));
    assert_eq!(km.labels(Action::ZoomIn), "+ / =");
    assert_eq!(
        km.label(Action::Command(CommandId::OpenTakeoff)).as_deref(),
        Some("Alt+3")
    );
    assert_eq!(km.label(Action::Command(CommandId::Measure)), None);
    // No default key is used twice.
    let mut seen = Vec::new();
    for a in Action::all() {
        for c in default_chords(a) {
            assert!(!seen.contains(&c), "{c:?} twice");
            seen.push(c);
        }
    }
}

#[test]
fn chords_normalise_case_shift_symbols_cmd_and_altgr() {
    // Letters: upper case, Shift kept.
    assert_eq!(ev("t", true, false, true), ev("T", true, false, true));
    assert_ne!(ev("t", true, false, true), ev("t", true, false, false));
    assert_eq!(ev("t", true, false, true).display(), "Ctrl+Maj+T");
    // Symbols: Shift is part of the character.
    assert_eq!(ev("+", false, false, true), Chord::plain("+"));
    assert_eq!(ev("_", false, false, true), Chord::plain("_"));
    // AltGr (Ctrl+Alt) on a symbol is the symbol itself (French `[`).
    assert_eq!(ev("[", true, true, false), Chord::plain("["));
    // Modifiers alone and dead keys are not keys.
    for k in [
        "Control",
        "Shift",
        "Alt",
        "AltGraph",
        "Meta",
        "Dead",
        "Unidentified",
        "",
    ] {
        assert!(Chord::from_event(k, false, false, false).is_none(), "{k}");
    }
    // Unknown named keys are not accepted.
    assert!(Chord::from_event("MediaPlayPause", false, false, false).is_none());
    assert_eq!(ev("F2", false, false, false).display(), "F2");
    assert_eq!(ev("Delete", true, false, false).display(), "Ctrl+Suppr");
}

#[test]
fn fixed_and_reserved_keys_are_refused_with_a_reason() {
    let mut km = Keymap::default();
    let a = Action::Command(CommandId::OpenTakeoff);
    for c in [
        Chord::plain("Escape"),
        Chord::plain("Enter"),
        Chord::plain("Tab"),
        Chord::plain("Backspace"),
        Chord::plain("ArrowUp"),
        Chord::plain(" "),
        ev("Enter", true, false, false),
        Chord::ctrl("c"),
        Chord::ctrl("v"),
        Chord::ctrl("z"),
        Chord::ctrl("y"),
        Chord::ctrl("a"),
        Chord::ctrl("x"),
        ev("F4", false, true, false),
    ] {
        match km.bind(a, c.clone()) {
            Err(BindError::Refused(why)) => assert!(!why.is_empty()),
            other => panic!("{c:?}: {other:?}"),
        }
    }
    assert_eq!(km, Keymap::default(), "nothing changed");
    // Ctrl+Shift+Z is not a text-field chord.
    assert!(km.bind(a, ev("z", true, false, true)).is_ok());
}

#[test]
fn a_taken_key_is_a_conflict_until_replaced() {
    let mut km = Keymap::default();
    let takeoff = Action::Command(CommandId::OpenTakeoff);
    let err = km.bind(takeoff, Chord::plain("v")).unwrap_err();
    match &err {
        BindError::Conflict(c) => assert_eq!(c.other, Action::Select),
        e => panic!("{e:?}"),
    }
    assert_eq!(
        err.message(),
        "V est d\u{e9}j\u{e0} utilis\u{e9} par \u{ab} Outil S\u{e9}lection \u{bb}."
    );
    assert_eq!(km.resolve(&Chord::plain("v")), Some(Action::Select));
    km.bind_replacing(takeoff, Chord::plain("v")).unwrap();
    assert_eq!(km.resolve(&Chord::plain("v")), Some(takeoff));
    assert!(km.chords(Action::Select).is_empty());
    // Rebinding an action to its own key is not a conflict.
    km.bind(takeoff, Chord::plain("v")).unwrap();
    // Reset is refused while its default key belongs to someone else.
    assert!(matches!(
        km.reset(Action::Select),
        Err(BindError::Conflict(_))
    ));
    km.bind(takeoff, ev("t", true, false, true)).unwrap();
    km.reset(Action::Select).unwrap();
    assert!(km.is_default(Action::Select));
}

#[test]
fn the_palette_always_keeps_a_key() {
    let mut km = Keymap::default();
    assert!(km.clear(Action::Palette).is_err());
    // Ctrl+P and Ctrl+Shift+F also open it, so Ctrl+K can be given away...
    assert_eq!(km.resolve(&Chord::ctrl("p")), Some(Action::Palette));
    assert!(km.bind_replacing(Action::Select, Chord::ctrl("k")).is_ok());
    assert_eq!(km.resolve(&Chord::ctrl("k")), Some(Action::Select));
    // ...but never its last key.
    let mut km = Keymap::default();
    km.bind(Action::Palette, ev("p", true, false, true))
        .unwrap();
    assert!(
        km.bind_replacing(Action::Select, ev("p", true, false, true))
            .is_err()
    );
    let mut km = Keymap::default();
    km.bind(Action::Palette, ev("p", true, false, true))
        .unwrap();
    km.bind(Action::Select, Chord::ctrl("k")).unwrap();
    km.clear(Action::Pan).unwrap();
    assert!(km.chords(Action::Pan).is_empty());
}

#[test]
fn the_saved_file_keeps_only_changes_and_round_trips() {
    let km = Keymap::default();
    assert_eq!(km.to_text(), format!("{FILE_HEADER}\n"));
    let mut km = Keymap::default();
    km.bind(
        Action::Command(CommandId::OpenTakeoff),
        ev("t", true, false, true),
    )
    .unwrap();
    km.clear(Action::Pan).unwrap();
    km.bind(Action::ZoomIn, Chord::plain("+")).unwrap();
    km.bind_replacing(Action::ToggleSidebar, Chord::plain("v"))
        .unwrap();
    let text = km.to_text();
    assert!(text.contains("cmd.open_takeoff=Ctrl+Shift+T\n"), "{text}");
    assert!(text.contains("plan.pan=\n"), "{text}");
    assert!(text.contains("plan.zoom_in=Plus\n"), "{text}");
    assert!(text.contains("plan.select=\n"), "{text}");
    assert!(text.contains("sidebar=V\n"), "{text}");
    assert!(!text.contains("palette="), "{text}");
    let (back, warnings) = Keymap::from_text(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(back, km);
}

#[test]
fn a_moved_key_reloads_without_colliding_with_its_old_owner() {
    // `sidebar=V` before `plan.select=` in the file still works.
    let text = format!("{FILE_HEADER}\nsidebar=V\nplan.select=\n");
    let (km, warnings) = Keymap::from_text(&text);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(km.resolve(&Chord::plain("v")), Some(Action::ToggleSidebar));
}

#[test]
fn bad_lines_are_skipped_and_reported() {
    let text = format!(
        "{FILE_HEADER}\n\
         # a comment\n\
         nonsense\n\
         cmd.unknown=F2\n\
         cmd.open_takeoff=Ctrl+t\n\
         cmd.open_library=Ctrl+C\n\
         cmd.open_reports=F3\n\
         cmd.open_settings=F3\n\
         palette=\n\
         plan.pan=Escape\n"
    );
    let (km, warnings) = Keymap::from_text(&text);
    assert_eq!(warnings.len(), 7, "{warnings:#?}");
    assert_eq!(
        km.resolve(&Chord::plain("F3")),
        Some(Action::Command(CommandId::OpenReports))
    );
    assert!(
        km.chords(Action::Command(CommandId::OpenSettings))
            .is_empty()
    );
    assert!(km.is_default(Action::Command(CommandId::OpenTakeoff)));
    assert!(km.is_default(Action::Command(CommandId::OpenLibrary)));
    assert!(km.is_default(Action::Palette));
    assert!(km.is_default(Action::Pan));
    // Another format: defaults, one warning.
    let (km, warnings) = Keymap::from_text("{\"palette\": \"Ctrl+P\"}");
    assert_eq!(km, Keymap::default());
    assert_eq!(warnings.len(), 1);
    // Taking Ctrl+K away from the palette in the file gives it back.
    let (km, _) = Keymap::from_text(&format!("{FILE_HEADER}\nplan.select=Ctrl+K\n"));
    assert_eq!(km.resolve(&Chord::ctrl("k")), Some(Action::Palette));
}

#[test]
fn every_action_has_a_stable_unique_id_label_and_scope() {
    let all = Action::all();
    let mut ids: Vec<String> = all.iter().map(|a| a.id()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), all.len());
    for a in &all {
        assert_eq!(Action::from_id(&a.id()), Some(*a));
        assert!(!a.label().is_empty());
    }
    // Commands that are not built take no key.
    for c in [
        CommandId::Measure,
        CommandId::DuplicateRoute,
        CommandId::SplitRoute,
        CommandId::MergeRoutes,
    ] {
        assert!(!all.contains(&Action::Command(c)), "{c:?}");
    }
    assert_eq!(Action::Command(CommandId::NewRoute).scope(), Scope::Plan);
    assert_eq!(
        Action::Command(CommandId::OpenTakeoff).scope(),
        Scope::Global
    );
    assert_eq!(
        Action::Command(CommandId::OpenTakeoff).id(),
        "cmd.open_takeoff"
    );
}

#[test]
fn dispatch_respects_typing_plan_scope_and_the_open_palette() {
    let mut km = Keymap::default();
    let takeoff = Action::Command(CommandId::OpenTakeoff);
    km.bind(takeoff, ev("t", true, false, true)).unwrap();
    km.bind(Action::Command(CommandId::OpenLibrary), Chord::plain("F2"))
        .unwrap();
    let v = Chord::plain("v");
    let ct = ev("t", true, false, true);
    assert_eq!(dispatch(&km, &v, false, true, false), Some(Action::Select));
    // Plan keys only on the plan.
    assert_eq!(dispatch(&km, &v, false, false, false), None);
    // Plain keys never fire while typing; chords with Ctrl do.
    assert_eq!(dispatch(&km, &v, true, true, false), None);
    assert_eq!(dispatch(&km, &Chord::plain("F2"), true, false, false), None);
    assert_eq!(dispatch(&km, &ct, true, false, false), Some(takeoff));
    // Open palette: only its own toggle.
    assert_eq!(dispatch(&km, &ct, false, false, true), None);
    assert_eq!(
        dispatch(&km, &Chord::ctrl("k"), true, false, true),
        Some(Action::Palette)
    );
    assert_eq!(dispatch(&km, &Chord::plain("q"), false, true, false), None);
}

mod rendered {
    use super::ev;
    use cablepath_desktop_ui::keymap::{Action, Chord, Keymap};
    use cablepath_desktop_ui::palette::{
        CableHit, CommandId, CommandPalette, PaletteContext, shortcut_list,
    };
    use cablepath_desktop_ui::shortcuts_ui::ShortcutsCard;
    use cablepath_desktop_ui::workspace_state::Workspace;
    use leptos::prelude::*;

    #[test]
    fn the_settings_card_lists_every_action_with_its_keys() {
        let ws = Workspace::new();
        let html = view! { <ShortcutsCard ws=ws /> }.to_html();
        assert_eq!(
            html.matches("data-testid=\"sc-row\"").count(),
            Action::all().len()
        );
        assert!(html.contains("data-action=\"cmd.open_takeoff\""));
        assert!(html.contains("Ctrl+K"));
        assert!(html.contains("+ / ="));
        assert!(html.contains("Raccourcis par d\u{e9}faut"));
        // Changed keys show and are counted.
        let ws = Workspace::new();
        ws.keymap.update(|km| {
            km.bind(
                Action::Command(CommandId::OpenTakeoff),
                ev("t", true, false, true),
            )
            .unwrap();
            km.clear(Action::Pan).unwrap();
        });
        ws.keymap_notes
            .set(vec!["Ligne 3 : action inconnue".to_string()]);
        let html = view! { <ShortcutsCard ws=ws /> }.to_html();
        assert!(html.contains("Ctrl+Maj+T"), "{html}");
        assert!(html.contains("2 raccourcis modifi\u{e9}s"));
        assert!(html.contains("data-testid=\"sc-notes\""));
        assert!(html.contains("Ligne 3 : action inconnue"));
    }

    #[test]
    fn palette_chips_and_reference_follow_the_keymap() {
        let mut km = Keymap::default();
        km.bind(Action::Command(CommandId::OpenTakeoff), Chord::plain("F2"))
            .unwrap();
        km.bind(Action::Command(CommandId::NewRoute), Chord::plain("t"))
            .unwrap();
        let list = shortcut_list(&km);
        assert!(list.contains(&("F2".into(), "Ouvrir Takeoff".into())));
        assert!(list.contains(&("T".into(), "Nouveau parcours".into())));
        assert!(
            list.iter().any(|(k, _)| k == "\u{c9}chap"),
            "fixed keys listed"
        );
        let html = view! {
            <CommandPalette open=RwSignal::new(true)
                ctx=Signal::stored(PaletteContext { project_open: true, drawing_open: true, ..Default::default() })
                cables=Signal::stored(Vec::<CableHit>::new())
                recent=RwSignal::new(Vec::new()) on_run=Callback::new(|_| {})
                keymap=Signal::stored(km) />
        }
        .to_html();
        assert!(html.contains("<kbd class=\"pal-key\">F2</kbd>"), "{html}");
        assert!(html.contains("<kbd class=\"pal-key\">T</kbd>"));
        assert!(
            !html.contains("<kbd class=\"pal-key\">R</kbd>"),
            "old key gone"
        );
    }
}

mod platform {
    use super::ev;
    use cablepath_desktop_ui::keymap::{Action, BindError, Chord, Keymap, detect_mac};
    use cablepath_desktop_ui::palette::CommandId;

    #[test]
    fn a_mac_shows_command_symbols_and_windows_shows_ctrl() {
        let win = Keymap::default();
        let mac = Keymap::default_for(true);
        assert!(mac.is_mac() && !win.is_mac());
        assert_eq!(win.label(Action::Palette).as_deref(), Some("Ctrl+K"));
        assert_eq!(mac.label(Action::Palette).as_deref(), Some("\u{2318}K"));
        assert_eq!(mac.labels(Action::ZoomIn), "+ / =");
        let c = ev("t", true, true, true);
        assert_eq!(c.display(), "Ctrl+Alt+Maj+T");
        assert_eq!(c.display_mac(), "\u{2325}\u{21e7}\u{2318}T");
        assert_eq!(
            ev("Delete", true, false, false).display_mac(),
            "\u{2318}\u{2326}"
        );
        // The saved text is the same on both: files move between computers.
        let mut a = Keymap::default_for(true);
        a.bind(
            Action::Command(CommandId::OpenTakeoff),
            ev("t", true, false, true),
        )
        .unwrap();
        let (b, w) = Keymap::from_text_for(&a.to_text(), false);
        assert!(w.is_empty());
        assert_eq!(
            b.chords(Action::Command(CommandId::OpenTakeoff)),
            a.chords(Action::Command(CommandId::OpenTakeoff))
        );
        assert_eq!(
            b.label(Action::Command(CommandId::OpenTakeoff)).as_deref(),
            Some("Ctrl+Maj+T")
        );
        assert_eq!(
            a.label(Action::Command(CommandId::OpenTakeoff)).as_deref(),
            Some("\u{21e7}\u{2318}T")
        );
        // Not a browser: never a Mac.
        assert!(!detect_mac());
    }

    #[test]
    fn messages_name_keys_the_way_the_platform_does() {
        let mut mac = Keymap::default_for(true);
        let takeoff = Action::Command(CommandId::OpenTakeoff);
        let err = mac.bind(takeoff, Chord::ctrl("k")).unwrap_err();
        assert_eq!(
            err.message(),
            "\u{2318}K est d\u{e9}j\u{e0} utilis\u{e9} par \u{ab} Palette de commandes \u{bb}."
        );
        let BindError::Refused(why) = mac.bind(takeoff, Chord::ctrl("c")).unwrap_err() else {
            panic!()
        };
        assert!(why.starts_with("\u{2318}C"), "{why}");
        let mut win = Keymap::default();
        let err = win.bind(takeoff, Chord::ctrl("k")).unwrap_err();
        assert!(err.message().starts_with("Ctrl+K"));
    }

    #[test]
    fn system_keys_and_mac_option_letters_are_refused() {
        for mac in [false, true] {
            let mut km = Keymap::default_for(mac);
            let a = Action::Command(CommandId::OpenTakeoff);
            for k in ["q", "w", "h", "m"] {
                match km.bind(a, Chord::ctrl(k)) {
                    Err(BindError::Refused(why)) => assert!(why.contains("syst\u{e8}me"), "{why}"),
                    other => panic!("{k}: {other:?}"),
                }
            }
            // With Shift they are free (Cmd+Shift+W is not a system key we guard).
            assert!(km.bind(a, ev("w", true, false, true)).is_ok());
        }
        let mut mac = Keymap::default_for(true);
        let a = Action::Command(CommandId::OpenLibrary);
        match mac.bind(a, ev("l", false, true, false)) {
            Err(BindError::Refused(why)) => assert!(why.contains("Option"), "{why}"),
            other => panic!("{other:?}"),
        }
        assert!(
            mac.bind(a, ev("F3", false, true, false)).is_ok(),
            "Option+F-key is fine"
        );
        // Windows: Alt+letter stays allowed.
        let mut win = Keymap::default();
        assert!(win.bind(a, ev("l", false, true, false)).is_ok());
    }
}

fn alt_digit(code: &str, key: &str) -> Chord {
    Chord::from_key_event(key, code, false, true, false).expect("a key")
}

#[test]
fn workspace_keys_use_the_physical_digit_on_any_keyboard() {
    let km = Keymap::default();
    // QWERTY, Option+digit on a Mac (types another character), AZERTY.
    for (code, key) in [
        ("Digit2", "2"),
        ("Digit2", "\u{2122}"),
        ("Digit2", "\u{e9}"),
    ] {
        assert_eq!(
            km.resolve(&alt_digit(code, key)),
            Some(Action::Command(CommandId::OpenPlans)),
            "{key}"
        );
    }
    // The eight workspaces, Alt+1 to Alt+8, and nothing on Alt+9 or Alt+0.
    let want = [
        CommandId::OpenOverview,
        CommandId::OpenPlans,
        CommandId::OpenTakeoff,
        CommandId::OpenEquipment,
        CommandId::OpenSignalFlow,
        CommandId::OpenVideoLed,
        CommandId::OpenNetwork,
        CommandId::OpenDocumentation,
    ];
    for (i, id) in want.iter().enumerate() {
        let d = (i + 1).to_string();
        assert_eq!(
            km.resolve(&alt_digit(&format!("Digit{d}"), &d)),
            Some(Action::Command(*id))
        );
    }
    assert_eq!(km.resolve(&alt_digit("Digit9", "9")), None);
    assert_eq!(km.resolve(&alt_digit("Digit0", "0")), None);
    // Ctrl+Alt (AltGr) is not Alt+digit.
    let altgr = Chord::from_key_event("2", "Digit2", true, true, false).unwrap();
    assert_eq!(km.resolve(&altgr), None);
}

#[test]
fn the_requested_shortcuts_are_bound_and_global_ones_are_not_plan_only() {
    let km = Keymap::default();
    let c = |key: &str, ctrl: bool, shift: bool| ev(key, ctrl, false, shift);
    let cmd = |id| Some(Action::Command(id));
    assert_eq!(km.resolve(&c("k", true, false)), Some(Action::Palette));
    assert_eq!(km.resolve(&c("p", true, false)), Some(Action::Palette));
    assert_eq!(km.resolve(&c("f", true, true)), Some(Action::Palette));
    assert_eq!(
        km.resolve(&c("s", true, false)),
        cmd(CommandId::SaveProject)
    );
    assert_eq!(
        km.resolve(&c("o", true, false)),
        cmd(CommandId::OpenProjects)
    );
    assert_eq!(
        km.resolve(&c("n", true, false)),
        cmd(CommandId::OpenProjects)
    );
    assert_eq!(
        km.resolve(&c(",", true, false)),
        cmd(CommandId::OpenSettings)
    );
    assert_eq!(km.resolve(&c("f", true, false)), cmd(CommandId::FindCable));
    assert_eq!(
        km.resolve(&c("e", true, true)),
        cmd(CommandId::ExportSchedule)
    );
    assert_eq!(
        km.resolve(&c("i", true, true)),
        cmd(CommandId::ImportDrawing)
    );
    assert_eq!(
        km.resolve(&c("?", false, true)),
        cmd(CommandId::ShowShortcuts)
    );
    assert_eq!(
        km.resolve(&Chord::plain("F1")),
        cmd(CommandId::ShowShortcuts)
    );
    assert_eq!(km.resolve(&c("Tab", true, false)), Some(Action::NextSpace));
    assert_eq!(km.resolve(&c("Tab", true, true)), Some(Action::PrevSpace));
    assert_eq!(km.resolve(&c("z", true, false)), cmd(CommandId::UndoRoute));
    assert_eq!(km.resolve(&Chord::plain("l")), cmd(CommandId::NewRoute));
    assert_eq!(km.resolve(&Chord::plain("r")), cmd(CommandId::NewRoute));
    assert_eq!(km.resolve(&c("0", true, false)), cmd(CommandId::FitDrawing));
    for a in [
        Action::NextSpace,
        Action::Command(CommandId::SaveProject),
        Action::Command(CommandId::OpenPlans),
        Action::Command(CommandId::ShowShortcuts),
    ] {
        assert_eq!(a.scope(), Scope::Global, "{a:?}");
    }
    assert_eq!(Action::Command(CommandId::UndoRoute).scope(), Scope::Plan);
    // Ctrl+Tab survives the saved file (Tab alone never does).
    let mut km2 = Keymap::default();
    km2.bind(Action::NextSpace, c("Tab", true, false)).unwrap();
    assert!(Keymap::from_text(&km2.to_text()).0 == km2);
    assert!(Chord::parse("Tab").is_none());
    assert_eq!(Chord::parse("Ctrl+Tab"), Some(c("Tab", true, false)));
}

#[test]
fn text_fields_keep_clipboard_and_undo_but_not_other_chords() {
    let km = Keymap::default();
    let undo = ev("z", true, false, false);
    // On the plan, not typing: Ctrl+Z takes the last trace back.
    assert_eq!(
        dispatch(&km, &undo, false, true, false),
        Some(Action::Command(CommandId::UndoRoute))
    );
    // Typing: the field keeps it.
    assert_eq!(dispatch(&km, &undo, true, true, false), None);
    // Other Ctrl chords still work from a field (Ctrl+K, Ctrl+,).
    assert_eq!(
        dispatch(&km, &Chord::ctrl("k"), true, true, false),
        Some(Action::Palette)
    );
    assert!(dispatch(&km, &Chord::ctrl(","), true, false, false).is_some());
    // Plain keys never fire from a field: L, ?, F1 are typed or ignored.
    for k in ["l", "?", "F1", "f"] {
        assert_eq!(
            dispatch(&km, &Chord::plain(k), true, true, false),
            None,
            "{k}"
        );
    }
    // Plan keys do nothing off the plan; global ones still work.
    assert_eq!(dispatch(&km, &Chord::plain("l"), false, false, false), None);
    assert!(dispatch(&km, &Chord::plain("?"), false, false, false).is_some());
    // An open palette takes every key.
    assert_eq!(dispatch(&km, &Chord::ctrl(","), false, true, true), None);
}

#[test]
fn mac_shows_command_and_option_for_the_new_keys() {
    let km = Keymap::default_for(true);
    assert_eq!(
        km.label(Action::Command(CommandId::ExportSchedule))
            .as_deref(),
        Some("\u{21e7}\u{2318}E")
    );
    assert_eq!(
        km.label(Action::Command(CommandId::OpenPlans)).as_deref(),
        Some("\u{2325}2")
    );
    assert_eq!(km.label(Action::NextSpace).as_deref(), Some("\u{2318}Tab"));
    let pc = Keymap::default();
    assert_eq!(
        pc.label(Action::Command(CommandId::ExportSchedule))
            .as_deref(),
        Some("Ctrl+Maj+E")
    );
}

#[test]
fn drawing_switch_keys_are_bound_globally() {
    let km = Keymap::default();
    let next = Chord::from_event("PageDown", true, true, false).unwrap();
    let prev = Chord::from_event("PageUp", true, true, false).unwrap();
    assert_eq!(km.resolve(&next), Some(Action::NextDrawing));
    assert_eq!(km.resolve(&prev), Some(Action::PrevDrawing));
    assert_eq!(Action::NextDrawing.scope(), Scope::Global);
    assert_eq!(Action::from_id("drawing.prev"), Some(Action::PrevDrawing));
}
