use cablepath_desktop_ui::layout_prefs::LayoutPrefs;
use cablepath_desktop_ui::typography::TextSize;

#[test]
fn the_saved_text_round_trips() {
    let p = LayoutPrefs {
        sidebar: 260.0,
        context: 410.0,
        text: TextSize::Large,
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
