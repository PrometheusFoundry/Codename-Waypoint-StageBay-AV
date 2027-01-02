//! Core sentences in English: every template is well formed and real sentences
//! translate.

use cablepath_desktop_ui::i18n_msg::{TEMPLATES, to_english};

#[test]
fn templates_have_matching_slots_and_no_duplicates() {
    let mut seen = std::collections::HashSet::new();
    for (fr, en) in TEMPLATES {
        assert_eq!(fr.matches("{}").count(), en.matches("{}").count(), "{fr}");
        assert!(!en.trim().is_empty(), "{fr}");
        assert!(seen.insert(*fr), "duplicate template {fr}");
    }
}

#[test]
fn core_sentences_translate_and_keep_their_values() {
    assert_eq!(
        to_english("PC-01 : 31 m dépasse la limite du signal (15 m)."),
        "PC-01: 31 m exceeds the signal limit (15 m)."
    );
    assert_eq!(
        to_english("PC-02 : origine (De) sans repère d'équipement."),
        "PC-02: origin (From) without an equipment tag."
    );
    assert_eq!(
        to_english("PC-03 : mesure invalide (arc) : point manquant"),
        "PC-03: invalid measurement (arc): point manquant"
    );
    assert_eq!(
        to_english(
            "PC-04 : parcours sans ligne dans la feuille de tirage (lié à L9, absent de la feuille)"
        ),
        "PC-04: route without a line in the pull sheet (linked to L9, missing from the sheet)"
    );
    assert_eq!(
        to_english("Tracez ce câble sur le plan."),
        "Trace this cable on the plan."
    );
    // Unknown text is returned unchanged.
    assert_eq!(to_english("texte inconnu"), "texte inconnu");
}

#[test]
fn the_large_drawing_warning_is_translated() {
    assert_eq!(
        to_english(
            "gros dessin plan.dwg (84 Mo) : la lecture prend plusieurs dizaines de secondes et beaucoup de mémoire (le DWG est converti en DXF en mémoire)"
        ),
        "large drawing plan.dwg (84 MB): reading it takes tens of seconds and a lot of memory (the DWG is converted to DXF in memory)"
    );
    assert_eq!(
        to_english(
            "gros dessin plan.dxf (40 Mo) : la lecture prend plusieurs dizaines de secondes et beaucoup de mémoire"
        ),
        "large drawing plan.dxf (40 MB): reading it takes tens of seconds and a lot of memory"
    );
}

#[test]
fn create_project_store_refusals_are_english() {
    assert_eq!(
        to_english("C:\\Shows\\Alpha.cablepath existe déjà"),
        "C:\\Shows\\Alpha.cablepath already exists"
    );
    assert_eq!(
        to_english("aucun projet à /tmp/x.cablepath"),
        "no project at /tmp/x.cablepath"
    );
    assert_eq!(
        to_english("/tmp/x n'est pas un projet CablePath (non modifié)"),
        "/tmp/x is not a CablePath project (left unchanged)"
    );
}

#[test]
fn core_errors_from_the_new_project_flow_are_english() {
    let en = to_english(
        "chemin de projet refusé : il faut le chemin complet d'un dossier local (ex. C:\\Shows\\Alpha) ; .cablepath est ajouté s'il manque (Test)",
    );
    assert!(en.starts_with("project path refused:"), "{en}");
    assert!(en.ends_with("(Test)"), "{en}");
    assert!(!en.contains("refusé"), "{en}");
    assert_eq!(to_english("câble inconnu : C-9"), "unknown cable: C-9");
    assert_eq!(
        to_english("inventaire non chargé : le fichier source a.csv (S1) est introuvable : /x"),
        "inventory not loaded: source file a.csv (S1) not found: /x"
    );
}
