use cablepath_desktop_ui::layout_prefs::LayoutPrefs;
use cablepath_desktop_ui::typography::TextSize;

#[test]
fn the_saved_text_round_trips() {
    let p = LayoutPrefs {
        sidebar: 260.0,
        context: 410.0,
        text: TextSize::Large,
        named: vec![],
    };
    assert_eq!(LayoutPrefs::from_text(&p.to_text()), p);
}

#[test]
fn garbage_unknown_keys_and_out_of_range_values_never_break_the_start() {
    assert_eq!(LayoutPrefs::from_text(""), LayoutPrefs::default());
    assert_eq!(
        LayoutPrefs::from_text("sidebar=abc\ntext=huge\nwhat\nx=1"),
        LayoutPrefs::default()
    );
    let p = LayoutPrefs::from_text("sidebar=5\ncontext=99999\ntext=compact\nsidebar2=3");
    assert_eq!(
        (p.sidebar, p.context, p.text),
        (180.0, 520.0, TextSize::Compact)
    );
    assert_eq!(LayoutPrefs::from_text("sidebar=NaN").sidebar, 232.0);
}

mod named {
    use super::*;
    use cablepath_desktop_ui::layout_prefs::{
        NAME_MAX, NameError, NamedLayout, PER_SPACE_MAX, clean_name, remove, upsert,
    };
    use cablepath_desktop_ui::workspace_state::Space;

    fn nl(space: Space, name: &str, sidebar: f64) -> NamedLayout {
        NamedLayout {
            space,
            name: name.to_string(),
            sidebar,
            context: 320.0,
            dock: 200.0,
            collapsed: false,
        }
    }

    #[test]
    fn named_layouts_round_trip_per_workspace() {
        let p = LayoutPrefs {
            named: vec![
                nl(Space::CablePath, "Tra\u{e7}age large", 200.0),
                NamedLayout {
                    collapsed: true,
                    ..nl(Space::ShowControl, "Salle = A", 300.0)
                },
            ],
            ..LayoutPrefs::default()
        };
        assert_eq!(LayoutPrefs::from_text(&p.to_text()), p);
    }

    #[test]
    fn bad_layout_lines_are_skipped_and_values_clamped() {
        let text = "layout=nowhere|A|200|300|200|0\nlayout=audio||200|300|200|0\n\
                    layout=audio|B|abc|300|200|0\nlayout=audio|C|200|300|200\n\
                    layout=audio|D|200|300|200|0|extra\nlayout=audio|E|1|99999|5|1\n";
        let p = LayoutPrefs::from_text(text);
        assert_eq!(p.named.len(), 1);
        let e = &p.named[0];
        assert_eq!(
            (e.name.as_str(), e.sidebar, e.context, e.dock, e.collapsed),
            ("E", 180.0, 520.0, 80.0, true)
        );
    }

    #[test]
    fn names_are_checked_and_same_name_replaces_in_its_workspace_only() {
        assert_eq!(clean_name("  Mon plan  ").as_deref(), Ok("Mon plan"));
        assert_eq!(clean_name("   "), Err(NameError::Empty));
        assert_eq!(clean_name("a|b"), Err(NameError::BadChar));
        assert_eq!(clean_name("a\nb"), Err(NameError::BadChar));
        assert_eq!(
            clean_name(&"x".repeat(NAME_MAX + 1)),
            Err(NameError::TooLong)
        );
        assert!(clean_name(&"x".repeat(NAME_MAX)).is_ok());

        let mut list = vec![];
        upsert(&mut list, nl(Space::Audio, "Mix", 200.0)).unwrap();
        upsert(&mut list, nl(Space::Network, "mix", 210.0)).unwrap();
        upsert(&mut list, nl(Space::Audio, "MIX", 250.0)).unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].sidebar, 250.0);
        assert!(remove(&mut list, Space::Audio, "MIX"));
        assert!(!remove(&mut list, Space::Audio, "MIX"));
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn a_workspace_holds_at_most_eight_but_replacing_still_works_when_full() {
        let mut list = vec![];
        for i in 0..PER_SPACE_MAX {
            upsert(&mut list, nl(Space::Audio, &format!("L{i}"), 200.0)).unwrap();
        }
        assert_eq!(
            upsert(&mut list, nl(Space::Audio, "extra", 200.0)),
            Err(NameError::Full)
        );
        upsert(&mut list, nl(Space::Audio, "L3", 333.0)).unwrap();
        upsert(&mut list, nl(Space::Network, "extra", 200.0)).unwrap();
        assert_eq!(list.len(), PER_SPACE_MAX + 1);
    }
}

#[test]
fn role_pixel_readouts_follow_the_text_size() {
    let all = |t: TextSize| cablepath_desktop_ui::typography::ROLES.map(|(_, px)| t.px(px));
    assert_eq!(all(TextSize::Standard), [12, 13, 12, 11]);
    assert_eq!(all(TextSize::Compact), [11, 12, 11, 10]);
    assert_eq!(all(TextSize::Large), [14, 15, 14, 13]);
}
