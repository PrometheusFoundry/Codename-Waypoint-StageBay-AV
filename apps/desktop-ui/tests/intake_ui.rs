//! Project intake review (ADR-0016): pure helpers and the SSR render, on SYNTHETIC data.
#![recursion_limit = "512"]
use cablepath_app_dto::intake::*;
use cablepath_desktop_ui::i18n::{self, Lang};
use cablepath_desktop_ui::intake_ui::{self as ui, Marks, ScreenMark, WallMark};
use cablepath_desktop_ui::project_ui::ProjectCtl;
use cablepath_desktop_ui::workspace_state::Section;
use leptos::prelude::*;

fn source(file: &str, quantity: u32) -> IntakeSourceDto {
    IntakeSourceDto {
        file: file.into(),
        row: 3,
        page: None,
        quantity,
    }
}

fn product(key: &str, kind: &str, file: &str, quantity: u32) -> IntakeProductDto {
    IntakeProductDto {
        key: key.into(),
        name: format!("Produit {key}"),
        quantity,
        kind: kind.into(),
        department: "video".into(),
        sure: true,
        matched: "none".into(),
        sources: vec![source(file, quantity)],
        new_count: quantity,
        preselected: true,
        ..Default::default()
    }
}

fn state() -> IntakeStateDto {
    let file = |id: &str, kind: &str, ticked: bool| IntakeFileDto {
        id: id.into(),
        name: format!("{id}.csv"),
        size: 2048,
        kind: kind.into(),
        detected: kind.into(),
        ticked,
        line_count: 4,
        // Row 0: a note about another worksheet, not a line.
        skipped: vec![IntakeSkippedDto {
            row: 0,
            text: "Feuil2".into(),
            reason: "Autre feuille".into(),
        }],
        ..Default::default()
    };
    let mut bad = file("f3", "document", false);
    bad.problem = "Fichier illisible".into();
    let mut cam = product("cam", "camera", "f1.csv", 2);
    cam.matched = "close".into();
    cam.suggestions = vec![IntakeModelDto {
        id: "m1".into(),
        name: "Camera Alpha".into(),
    }];
    let mut proj = product("proj", "projector", "f1.csv", 1);
    proj.present_count = 1;
    proj.new_count = 0;
    proj.preselected = false;
    let mut cable = product("hdmi", "cable", "f2.csv", 5);
    cable.preselected = false;
    IntakeStateDto {
        session: "s-1".into(),
        revision: 7,
        files: vec![
            file("f1", "equipment", true),
            file("f2", "equipment", true),
            bad,
        ],
        products: vec![cam, proj, cable],
        screens: vec![
            IntakeScreenDto {
                id: "s1".into(),
                product_key: "cam".into(),
                name: "Toile A".into(),
                px_w: 1920,
                px_h: 1080,
                pixels_assumed: true,
                ..Default::default()
            },
            IntakeScreenDto {
                id: "s2".into(),
                product_key: "proj".into(),
                name: "Toile B".into(),
                // 16 ft wide x 9 ft high in micrometres.
                width_um: Some(4_876_800),
                height_um: Some(2_743_200),
                px_w: 3840,
                px_h: 2160,
                ..Default::default()
            },
        ],
        projectors: vec![IntakeProjectorDto {
            id: "p1".into(),
            product_key: "proj".into(),
            label: "Projo 1".into(),
            ..Default::default()
        }],
        led: vec![IntakeLedDto {
            product_key: "cam".into(),
            name: "Tuile".into(),
            quantity: 24,
            ..Default::default()
        }],
        led_tiles: vec![IntakeModelDto {
            id: "t1".into(),
            name: "Tile 500".into(),
        }],
        microphones: vec!["Voix 1".into()],
        microphones_free: false,
        ..Default::default()
    }
}

/// The free console of a project with a microphone on its sheet.
fn with_microphone() -> IntakeStateDto {
    let mut st = state();
    st.products.push(product("mic", "microphone", "f1.csv", 1));
    st.microphones_free = true;
    st
}

#[test]
fn chunks_are_multiples_of_three_and_the_last_one_is_marked() {
    // 5 000 000 = 2 x 2 097 150 + 805 700.
    assert_eq!(
        ui::chunk_plan(5_000_000),
        vec![
            (0, 2_097_150, false),
            (2_097_150, 2_097_150, false),
            (4_194_300, 805_700, true)
        ]
    );
    assert_eq!(ui::chunk_plan(0), vec![(0, 0, true)]);
    assert_eq!(ui::chunk_plan(2_097_150), vec![(0, 2_097_150, true)]);
    assert_eq!(2_097_150 % 3, 0);
}

#[test]
fn base64_matches_the_rfc_vectors() {
    for (text, b64) in [
        ("", ""),
        ("f", "Zg=="),
        ("fo", "Zm8="),
        ("foo", "Zm9v"),
        ("foobar", "Zm9vYmFy"),
    ] {
        assert_eq!(ui::base64(text.as_bytes()), b64);
    }
    assert_eq!(ui::base64(&[0xfb, 0xff, 0xfe]), "+//+");
}

#[test]
fn defaults_follow_preselection_and_never_tick_an_unsized_screen() {
    let st = state();
    let c = ui::choices(&st, &Marks::default()).choices;
    assert_eq!((c.session.as_str(), c.revision), ("s-1", 7));
    assert_eq!(c.products, ["cam"]);
    assert!(
        c.models.is_empty(),
        "a suggestion is never picked for the operator"
    );
    // s1 has no size; s2 belongs to the unticked projector product.
    assert!(c.screens.is_empty() && c.projectors.is_empty() && c.walls.is_empty());
    assert!(!c.microphones, "saved strips are left alone");
}

#[test]
fn screens_and_projectors_follow_their_product_until_touched() {
    let st = state();
    let mut m = Marks::default();
    m.products.insert("proj".into(), true);
    let c = ui::choices(&st, &m).choices;
    assert_eq!(c.projectors, ["p1"]);
    // The sized screen, with its exact micrometres.
    assert_eq!(
        (
            c.screens[0].id.as_str(),
            c.screens[0].width_um,
            c.screens[0].height_um
        ),
        ("s2", 4_876_800, 2_743_200)
    );
    // Touched: the operator's tick wins over the product.
    m.projectors.insert("p1".into(), false);
    assert!(ui::choices(&st, &m).choices.projectors.is_empty());
    m.products.insert("proj".into(), false);
    m.projectors.insert("p1".into(), true);
    assert_eq!(ui::choices(&st, &m).choices.projectors, ["p1"]);
}

#[test]
fn typing_a_size_ticks_the_screen_and_a_bad_size_blocks() {
    let st = state();
    let mut m = Marks::default();
    m.screens.insert(
        "s1".into(),
        ScreenMark {
            width: Some("16'".into()),
            height: Some("9'".into()),
            ..Default::default()
        },
    );
    let out = ui::choices(&st, &m);
    assert!(out.blocked.is_empty());
    assert_eq!(
        (
            out.choices.screens[0].width_um,
            out.choices.screens[0].height_um
        ),
        (4_876_800, 2_743_200)
    );
    // Ticked by hand without a size: refused, never filled in.
    m.screens.insert(
        "s1".into(),
        ScreenMark {
            tick: Some(true),
            width: Some("16".into()),
            ..Default::default()
        },
    );
    let out = ui::choices(&st, &m);
    assert_eq!(out.blocked, ["s1"]);
    assert!(out.choices.screens.iter().all(|s| s.id != "s1"));
}

#[test]
fn a_wall_needs_tile_columns_and_rows_and_a_model_needs_its_tick() {
    let mut st = state();
    let mut m = Marks::default();
    m.walls.insert(
        "cam".into(),
        WallMark {
            tile: Some("t1".into()),
            cols: "6".into(),
            ..Default::default()
        },
    );
    assert!(ui::choices(&st, &m).choices.walls.is_empty());
    m.walls.get_mut("cam").unwrap().rows = "4".into();
    let w = ui::choices(&st, &m).choices.walls;
    assert_eq!((w[0].tile_id.as_str(), w[0].cols, w[0].rows), ("t1", 6, 4));
    // A wall already there is off until the operator asks.
    st.led[0].present = true;
    assert!(ui::choices(&st, &m).choices.walls.is_empty());
    st.led[0].present = false;
    // Untouched: the matched tile. The blank option: no tile at all.
    st.led[0].tile_id = Some("t1".into());
    m.walls.get_mut("cam").unwrap().tile = None;
    assert_eq!(ui::choices(&st, &m).choices.walls[0].tile_id, "t1");
    m.walls.get_mut("cam").unwrap().tile = Some(String::new());
    assert!(ui::choices(&st, &m).choices.walls.is_empty());
    m.models.insert("cam".into(), "m1".into());
    assert_eq!(
        ui::choices(&st, &m).choices.models,
        [("cam".to_string(), "m1".to_string())]
    );
    m.products.insert("cam".into(), false);
    assert!(ui::choices(&st, &m).choices.models.is_empty());
}

#[test]
fn microphones_need_a_listed_microphone_and_not_its_tick() {
    let mut st = state();
    st.microphones_free = true;
    assert!(
        !ui::choices(&st, &Marks::default()).choices.microphones,
        "no microphone product listed"
    );
    let st = with_microphone();
    let mut m = Marks::default();
    m.products.insert("mic".into(), false);
    assert!(ui::choices(&st, &m).choices.microphones);
    assert_eq!(ui::summary(&st, &m).microphones, 1);
}

#[test]
fn nothing_chosen_means_nothing_to_apply() {
    let mut st = state();
    let m = Marks::default();
    assert!(!ui::nothing_chosen(&st, &m));
    st.files.iter_mut().for_each(|f| f.ticked = false);
    st.products.clear();
    st.screens.clear();
    st.projectors.clear();
    assert!(ui::nothing_chosen(&st, &m));
    // A ticked document alone is something.
    st.files[0].ticked = true;
    assert!(!ui::nothing_chosen(&st, &m));
}

#[test]
fn the_summary_counts_what_will_be_added() {
    let st = state();
    let s = ui::summary(&st, &Marks::default());
    assert_eq!(
        (
            s.files,
            s.items,
            s.screens,
            s.projectors,
            s.walls,
            s.microphones
        ),
        (2, 2, 0, 0, 0, 0)
    );
}

#[test]
fn only_an_added_drawing_asks_for_a_fresh_canvas() {
    let mut st = state();
    st.files[0].kind = "drawing".into();
    let report = |subject: &str, ok: bool, added: u32| IntakeReportDto {
        results: vec![IntakeResultDto {
            ok,
            subject: subject.into(),
            added,
            message: String::new(),
        }],
        ..Default::default()
    };
    assert!(ui::added_drawing(&st, &report("f1.csv", true, 1)));
    assert!(!ui::added_drawing(&st, &report("f1.csv", false, 0)));
    assert!(!ui::added_drawing(&st, &report("f1.csv", true, 0)));
    assert!(!ui::added_drawing(&st, &report("f2.csv", true, 1)));
}

#[test]
fn kinds_and_sizes_are_named() {
    i18n::set(Lang::Fr);
    assert_eq!(
        ui::kind_label("projection_screen"),
        "\u{c9}cran de projection"
    );
    assert_eq!(ui::kind_label("nouveau"), "Inconnu");
    assert_eq!(ui::file_kind_label("cables"), "Pull sheet de c\u{e2}bles");
    assert_eq!(ui::size_text(2048), "2,0 ko");
    assert_eq!(ui::size_text(3 * 1_048_576 / 2), "1,5 Mo");
}

fn render(lang: Lang) -> String {
    let _ = any_spawner::Executor::init_futures_executor();
    i18n::set(lang);
    ui::set_state(state());
    let html = view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html();
    i18n::set(Lang::Fr);
    html
}

#[test]
fn the_review_renders_in_french_and_english() {
    let owner = Owner::new();
    owner.set();
    let fr = render(Lang::Fr);
    for id in [
        "intake-drop-pullsheet",
        "intake-drop-plan",
        "intake-drop-other",
        "intake-input",
        "intake-file",
        "intake-product",
        "intake-screen",
        "intake-apply",
        "intake-discard",
    ] {
        assert!(
            fr.contains(&format!("data-testid=\"{id}\"")),
            "{id} missing in {fr}"
        );
    }
    for text in [
        "Fichiers du projet",
        "Fichier illisible",
        "Camera Alpha",
        "d\u{e9}j\u{e0} au projet",
        "taille \u{e0} saisir",
        "Non ajout\u{e9} par d\u{e9}faut",
    ] {
        assert!(fr.contains(text), "{text} missing");
    }
    assert!(!fr.contains("style=\""), "no inline styles");
    assert!(
        fr.contains("<li><span><!></span><span>Feuil2</span>"),
        "no line number for row 0: {fr}"
    );
    let en = render(Lang::En);
    for text in [
        "Project files",
        "already in project",
        "size to type",
        "Not added by default",
    ] {
        assert!(en.contains(text), "{text} missing in {en}");
    }
}

#[test]
fn another_session_starts_clean_and_the_same_one_keeps_the_typed_values() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    let page = || view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html();
    ui::set_state(state());
    ui::edit_marks(|m| {
        m.screens.insert(
            "s1".into(),
            ScreenMark {
                width: Some("23' 7\"".into()),
                ..Default::default()
            },
        );
    });
    // Scratch saved as a project, or read again: same session.
    ui::set_state(state());
    assert!(page().contains("23' 7"));
    let mut next = state();
    next.session = "s-2".into();
    ui::set_state(next);
    assert!(!page().contains("23' 7"));
}

/// The opening tag holding `attribute`.
fn tag<'a>(html: &'a str, attribute: &str) -> &'a str {
    let at = html
        .find(attribute)
        .unwrap_or_else(|| panic!("{attribute} missing in {html}"));
    let start = html[..at].rfind('<').unwrap();
    let end = at + html[at..].find('>').unwrap();
    &html[start..end]
}

#[test]
fn rows_name_what_they_are_about() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    ui::set_state(with_microphone());
    let html = view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html();
    // Width 16', height 9'.
    assert!(tag(&html, "aria-label=\"Largeur : Toile A\"").contains("placeholder=\"16'\""));
    assert!(tag(&html, "aria-label=\"Hauteur : Toile A\"").contains("placeholder=\"9'\""));
    for text in [
        "aria-label=\"Tout cocher : Vid\u{e9}o\"",
        // The sources are on the page, not in a tooltip only.
        "f1.csv, ligne 3 : 2</li>",
        "Noms de voies \u{e9}crits m\u{ea}me sans ajouter les microphones",
    ] {
        assert!(html.contains(text), "{text} missing in {html}");
    }
}

#[test]
fn a_sheet_that_needs_its_own_review_says_why_and_cannot_be_ticked() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    let mut st = state();
    st.session = "s-review".into();
    st.files[0].kind = "cables".into();
    st.files[0].review = "replaces".into();
    st.files[0].ticked = false;
    st.files[1].kind = "cables".into();
    st.files[1].review = "columns".into();
    st.files[1].ticked = false;
    st.files[2] = IntakeFileDto {
        id: "f9".into(),
        name: "show.avoffice".into(),
        kind: "avoffice".into(),
        detected: "avoffice".into(),
        ticked: true,
        adds: vec![
            ("gear".into(), 3),
            ("cables".into(), 5),
            ("racks".into(), 1),
            ("walls".into(), 2),
            ("networks".into(), 4),
        ],
        ..Default::default()
    };
    ui::set_state(st);
    let html = view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html();
    for text in [
        "a d\u{e9}j\u{e0} des c\u{e2}bles pr\u{e9}vus",
        "Les colonnes de cette feuille",
        "Ajoutera : 3 appareil(s), 5 liaison(s), 1 baie(s), 2 mur(s) LED, 4 r\u{e9}seau(x)",
    ] {
        assert!(html.contains(text), "{text} missing in {html}");
    }
    assert!(tag(&html, "aria-label=\"f1.csv\"").contains("disabled"));
}

#[test]
fn every_failed_result_is_shown() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    ui::set_state(state());
    let failed = |subject: &str, message: &str| IntakeResultDto {
        ok: false,
        subject: subject.into(),
        added: 0,
        message: message.into(),
    };
    ui::set_report(IntakeReportDto {
        results: vec![
            failed("gear", "premier refus"),
            failed("gear", "second refus"),
            failed("intake", "journal refus\u{e9}"),
        ],
        ..Default::default()
    });
    let html = view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html();
    for text in [
        "premier refus",
        "second refus",
        "journal refus\u{e9}",
        "Journal d'import",
    ] {
        assert!(html.contains(text), "{text} missing in {html}");
    }
}

#[test]
fn apply_waits_for_what_is_still_on_its_way() {
    i18n::set(Lang::Fr);
    assert!(ui::wait_reason(false, false).is_none());
    assert!(ui::wait_reason(true, false).unwrap().contains("Envoi"));
    assert!(ui::wait_reason(false, true).unwrap().contains("Lecture"));
}

fn page() -> String {
    view! { <ui::IntakeSection ctl=ProjectCtl::inert(true, false) /> }.to_html()
}

#[test]
fn a_document_that_gave_no_equipment_says_why() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    let mut st = state();
    st.session = "s-note".into();
    st.files[0].note =
        "PDF sans texte (scan ?) : saisissez les lignes ou demandez le fichier Excel".into();
    ui::set_state(st);
    let html = page();
    assert!(
        html.contains("Aucun \u{e9}quipement lu") && html.contains("PDF sans texte"),
        "{html}"
    );
}

#[test]
fn an_upload_can_be_cancelled_before_anything_is_staged() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    ui::set_state(IntakeStateDto {
        session: "s-cancel".into(),
        ..Default::default()
    });
    assert!(!page().contains("intake-cancel"));
    ui::set_upload("gros.pdf");
    let html = page();
    assert!(!tag(&html, "data-testid=\"intake-cancel\"").contains("disabled"));
    // Once files are listed, the footer has the one control that removes everything.
    let mut st = state();
    st.session = "s-cancel".into();
    ui::set_state(st);
    let html = page();
    assert!(!html.contains("intake-cancel") && html.contains("intake-discard"));
}

#[test]
fn saves_stay_blocked_when_the_project_is_not_read_again_after_an_apply() {
    i18n::set(Lang::Fr);
    assert!(ui::blocked_reason().is_none());
    ui::applying_started();
    assert!(ui::blocked_reason().unwrap().contains("en cours"));
    let shown = ui::refresh_failed("lecture impossible".into());
    assert!(
        shown.contains("rouvrez") && shown.contains("lecture impossible"),
        "{shown}"
    );
    assert!(ui::applying(), "nothing may be saved over what was added");
    assert!(ui::blocked_reason().unwrap().contains("rouvrez"));
    // The project is opened again: it is read whole.
    ui::applied();
    assert!(!ui::applying() && ui::blocked_reason().is_none());
}

#[test]
fn a_closed_group_shows_that_it_opens() {
    // A flex summary loses the browser's marker: the page draws one, with no text of its own.
    let css = include_str!("../intake.css");
    assert!(css.contains(".intake .avo-group > summary::before { content: \"\";"));
    assert!(css.contains(".intake .avo-group[open] > summary::before"));
}

#[test]
fn added_projector_setups_link_to_the_projection_page() {
    let owner = Owner::new();
    owner.set();
    let _ = any_spawner::Executor::init_futures_executor();
    provide_context(RwSignal::new(Section::Projects));
    ui::set_state(state());
    let report = |subject: &str, added: u32| IntakeReportDto {
        results: vec![IntakeResultDto {
            ok: true,
            subject: subject.into(),
            added,
            message: String::new(),
        }],
        ..Default::default()
    };
    let link = "Gr\u{e9}age et optique</button>";
    ui::set_report(report("projectors", 2));
    let html = page();
    assert!(html.contains(link), "{html}");
    for other in [report("projectors", 0), report("gear", 3)] {
        ui::set_report(other);
        assert!(!page().contains(link));
    }
}
