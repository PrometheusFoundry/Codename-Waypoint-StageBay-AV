//! English for the French error and notice sentences of the Rust core
//! (`AppError`, `ExportError`, workspace load notices). The core keeps its
//! French wording; the UI and the exports map it through `translate`.
//! Same `{}` template rules as `i18n_msg::TEMPLATES`.

pub const TEMPLATES: &[(&str, &str)] = &[
    // lib.rs: AppError and project paths.
    ("câble inconnu : {}", "unknown cable: {}"),
    (
        "chemin de projet refusé : il faut le chemin complet d'un dossier local (ex. C:\\Shows\\Alpha) ; .cablepath est ajouté s'il manque ({})",
        "project path refused: give the full path of a local folder (e.g. C:\\Shows\\Alpha); .cablepath is added if missing ({})",
    ),
    ("fichier plus gros que la limite", "file larger than the limit"),
    // ExportError Display (cablepath_export).
    ("instantané incohérent: {}", "inconsistent snapshot: {}"),
    (
        "date de génération invalide (AAAA-MM-JJThh:mm:ss): {}",
        "invalid generation date (YYYY-MM-DDThh:mm:ss): {}",
    ),
    ("écriture XLSX impossible: {}", "cannot write XLSX: {}"),
    ("dessin impossible: {}", "cannot draw: {}"),
    ("export impossible : {}", "export failed: {}"),
    // Workspace load notices and source files.
    ("inventaire non chargé : {}", "inventory not loaded: {}"),
    ("plan non chargé : {}", "drawing not loaded: {}"),
    ("plan non chargé", "drawing not loaded"),
    (
        "le fichier source {} ({}) est introuvable : {}",
        "source file {} ({}) not found: {}",
    ),
    (
        "le fichier source {} ({}) a changé depuis son enregistrement ; réimportez-le",
        "source file {} ({}) changed since it was saved; import it again",
    ),
    ("lecture impossible : {} (détail : {})", "cannot read: {} (detail: {})"),
    (
        "nouveau plan {} : {} câble(s) retracé(s) avec les mêmes points ; vérifiez les longueurs (CRITIC DT-022 #6)",
        "new drawing {}: {} cable(s) retraced with the same points; check the lengths (CRITIC DT-022 #6)",
    ),
    (
        "{} : type « {} » de la feuille absent de la bibliothèque et de l'inventaire ; choisissez le type de câble",
        "{}: sheet type “{}” is not in the library or the inventory; choose the cable type",
    ),
    ("modification NON enregistrée (annulée) : {}", "change NOT saved (cancelled): {}"),
    ("{} résultats pour {} câbles", "{} results for {} cables"),
    // Plans, cables and routes.
    ("aucun plan ouvert dans ce projet", "no drawing open in this project"),
    ("aucun plan importé dans ce projet", "no drawing imported in this project"),
    ("aucun plan importé", "no drawing imported"),
    ("aucun plan ouvert", "no drawing open"),
    ("plan inconnu : {}", "unknown drawing: {}"),
    (
        "ce plan porte {} câble(s) et {} parcours commun(s) : retirez-les d'abord",
        "this drawing carries {} cable(s) and {} shared run(s): remove them first",
    ),
    ("unité inconnue : « {} »", "unknown unit: “{}”"),
    ("étalonnage : {}", "calibration: {}"),
    ("nom de département : 1 à 40 caractères", "department name: 1 to 40 characters"),
    ("département inconnu : {}", "unknown department: {}"),
    ("champ d'étiquette inconnu : {} (champs : {})", "unknown label field: {} (fields: {})"),
    ("aucun câble tracé", "no traced cable"),
    (
        "le câble {} a un tracé enregistré non retracé : retirez-le d'abord",
        "cable {} has a saved route that was not retraced: remove it first",
    ),
    (
        "{} · {} : valeur identique à la feuille, rien à modifier",
        "{} · {}: same value as the sheet, nothing to change",
    ),
    ("aucun câble sélectionné", "no cable selected"),
    (
        "champ « {} » : seuls De et À se modifient en lot",
        "field “{}”: only From and To can be edited in bulk",
    ),
    (
        "{} non modifié : pas des lignes de la feuille de tirage ({}). Pour un parcours tracé, De et À viennent du plan",
        "{} not changed: not pull sheet lines ({}). For a traced route, From and To come from the drawing",
    ),
    ("{} · {} : aucune modification à annuler", "{} · {}: no change to undo"),
    ("{} est déjà lié à la ligne {}", "{} is already linked to line {}"),
    (
        "{} porte l'identifiant de la ligne : retirez le parcours plutôt que le lien",
        "{} carries the line's identifier: remove the route rather than the link",
    ),
    ("{} n'est pas lié à la ligne {}", "{} is not linked to line {}"),
    ("le câble {} utilise déjà un parcours commun", "cable {} already uses a shared run"),
    (
        "un parcours commun va du premier point à un point suivant du tracé",
        "a shared run goes from the first point to a later point of the route",
    ),
    ("nom trop long (80 caractères au plus)", "name too long (80 characters at most)"),
    ("parcours commun inconnu : {}", "unknown shared run: {}"),
    ("nom requis (80 caractères au plus)", "name required (80 characters at most)"),
    (
        "le câble non restauré {} utilise {} : retirez-le d'abord",
        "the unrestored cable {} uses {}: remove it first",
    ),
    ("note trop longue (500 caractères au plus)", "note too long (500 characters at most)"),
    (
        "type de câble inconnu ou archivé : {} (bibliothèque de câbles ou inventaire appliqué)",
        "unknown or archived cable type: {} (cable library or applied inventory)",
    ),
    ("le câble {} existe déjà", "cable {} already exists"),
    (
        "le parcours commun {} ne peut pas contenir un autre parcours commun",
        "shared run {} cannot contain another shared run",
    ),
    ("câble {} : {}", "cable {}: {}"),
    // Reviews and acceptances.
    ("acceptation refusée : indiquez le nom du réviseur", "acceptance refused: enter the reviewer's name"),
    ("acceptation refusée : indiquez la raison", "acceptance refused: enter the reason"),
    (
        "acceptation refusée : {} n'est plus signalé (déjà corrigé ?)",
        "acceptance refused: {} is no longer flagged (already fixed?)",
    ),
    (
        "acceptation refusée : {} est une erreur ; corrigez-la (une erreur ne s'accepte pas)",
        "acceptance refused: {} is an error; fix it (an error cannot be accepted)",
    ),
    (
        "acceptation refusée : {} est une information, rien à accepter",
        "acceptance refused: {} is information, nothing to accept",
    ),
    ("retrait refusé : indiquez le nom du réviseur", "withdrawal refused: enter the reviewer's name"),
    ("retrait refusé : aucune acceptation pour {}", "withdrawal refused: no acceptance for {}"),
    // Exports and files.
    ("rien à exporter : aucun mur dans ce projet", "nothing to export: no wall in this project"),
    ("rien à exporter : aucun mur valide dans ce projet", "nothing to export: no valid wall in this project"),
    ("rien à exporter : aucun élément dans cette liste", "nothing to export: no item in this list"),
    (
        "rien à exporter : aucun mur visible dans la composition",
        "nothing to export: no visible wall in the composition",
    ),
    ("aucun mur LED dans ce projet", "no LED wall in this project"),
    ("modèle d’étiquette inconnu : {}", "unknown label template: {}"),
    ("export LED inconnu : {}", "unknown LED export: {}"),
    ("projet mur LED refusé : {}", "LED wall project refused: {}"),
    ("projet mur LED : {}", "LED wall project: {}"),
    ("équipement refusé : {}", "equipment refused: {}"),
    ("équipement : {}", "equipment: {}"),
    ("rigging refusé : {}", "rigging refused: {}"),
    ("routes refusées : {}", "routes refused: {}"),
    ("AV OFFICE : lecture impossible ({})", "AV OFFICE: cannot read ({})"),
    ("AV OFFICE : fichier refusé ({})", "AV OFFICE: file refused ({})"),
    (
        "ce déroulé contient des cues de show control : modifiez-le dans Show Control",
        "this run sheet contains show control cues: edit it in Show Control",
    ),
    ("la bibliothèque est vide : rien à exporter", "the library is empty: nothing to export"),
    (
        "chemin refusé : un fichier .csv avec un chemin absolu est attendu ({})",
        "path refused: a .csv file with an absolute path is expected ({})",
    ),
    (
        "la restauration ne remplace jamais le projet ouvert : choisissez un nouveau dossier",
        "a restore never replaces the open project: choose a new folder",
    ),
    (
        "type non attribué : câble(s) sans parcours tracé ({}). Tracez-les d'abord ou retirez-les de la sélection",
        "type not assigned: cable(s) without a traced route ({}). Trace them first or remove them from the selection",
    ),
    (
        "la hauteur de plafond doit être comprise entre 0 et 100 m",
        "the ceiling height must be between 0 and 100 m",
    ),
    (
        "le fichier a changé entre l'aperçu et l'application ; prévisualisez-le à nouveau",
        "the file changed between the preview and the apply; preview it again",
    ),
    (
        "chemin refusé : indiquez le chemin absolu local d'un fichier .csv, .xlsx, .xls, .ods ou .pdf ({})",
        "path refused: give the absolute local path of a .csv, .xlsx, .xls, .ods or .pdf file ({})",
    ),
    ("ce n'est pas un fichier de 16 Mo au plus : {}", "not a file of 16 MB or less: {}"),
    (
        "correspondance des colonnes à confirmer avant d'appliquer ({})",
        "column mapping to confirm before applying ({})",
    ),
    ("aucun aperçu de feuille de tirage à appliquer", "no pull sheet preview to apply"),
    (
        "rien à exporter : importez un plan et tracez des câbles, ou importez une feuille de tirage",
        "nothing to export: import a drawing and trace cables, or import a pull sheet",
    ),
    ("câble(s) absent(s) de la liste : {}", "cable(s) missing from the list: {}"),
    ("planche inconnue : {}", "unknown sheet layout: {}"),
    ("zéro étiquette demandée", "zero labels requested"),
    (
        "liste de sortie vide : aucun câble résolu dans la liste",
        "empty pull list: no resolved cable in the list",
    ),
    ("liste de patch vide : aucun port patché", "empty patch list: no patched port"),
    ("liste inconnue : {}", "unknown list: {}"),
    ("liste vide : rien à exporter", "empty list: nothing to export"),
    ("rien à exporter : tracez au moins un câble", "nothing to export: trace at least one cable"),
    (
        "aucun schéma : aucun patch entre ports de la bibliothèque",
        "no diagram: no patch between library ports",
    ),
    ("aucun câble tracé à annoter sur le plan", "no traced cable to annotate on the drawing"),
    ("écriture impossible (détail : {})", "cannot write (detail: {})"),
    ("chemin refusé : {}", "path refused: {}"),
    (
        "le fichier existe déjà, il n'est jamais remplacé : {}",
        "the file already exists and is never replaced: {}",
    ),
    ("{} refusé : {}", "{} refused: {}"),
    ("{} illisible (détail : {})", "{} unreadable (detail: {})"),
    ("liste de besoins inconnue : {}", "unknown needs list: {}"),
    (
        "besoins en câbles vides : aucun câble dans ce projet",
        "empty cable needs: no cable in this project",
    ),
    (
        "rien à exporter : aucune baie, adresse IP ou liste de matériel",
        "nothing to export: no rack, IP address or gear list",
    ),
    (
        "Créez d’abord le fichier show maître (page Production).",
        "Create the master show file first (Production page).",
    ),
    (
        "rien à emballer : aucun document n'a pu être produit",
        "nothing to package: no document could be produced",
    ),
    ("trop de fichiers dans ce dossier", "too many files in this folder"),
    ("enregistrement inconnu : {}", "unknown record: {}"),
    // Stock inventory and library files.
    (
        "chemin refusé : indiquez le chemin absolu local d'un fichier .csv ({})",
        "path refused: give the absolute local path of a .csv file ({})",
    ),
    ("fichier introuvable : {} (détail : {})", "file not found: {} (detail: {})"),
    ("ce n'est pas un fichier : {}", "not a file: {}"),
    (
        "fichier trop volumineux ({} Mo, limite {} Mo) : {}",
        "file too large ({} MB, limit {} MB): {}",
    ),
    (
        "aucun aperçu à appliquer : prévisualisez d'abord un fichier",
        "no preview to apply: preview a file first",
    ),
    ("archivé « {} » : attendu oui ou non", "archived “{}”: expected yes or no"),
    (
        "« longueurs » ne correspond plus à « longueurs_um » : videz longueurs_um pour utiliser le texte, ou corrigez-la",
        "“longueurs” no longer matches “longueurs_um”: empty longueurs_um to use the text, or correct it",
    ),
    // Slack rules.
    ("le mou ne peut pas dépasser 100 % du parcours", "slack cannot exceed 100% of the route"),
    (
        "le minimum et le maximum de mou doivent être positifs",
        "the minimum and maximum slack must be positive",
    ),
    (
        "une règle de mou existe déjà pour « {} » : supprimez-la ou celle de « {} » avant de renommer",
        "a slack rule already exists for “{}”: delete it or the one for “{}” before renaming",
    ),
    // Drawings.
    (
        "chemin refusé : indiquez le chemin absolu d'un fichier .dxf ou .dwg ({})",
        "path refused: give the absolute path of a .dxf or .dwg file ({})",
    ),
    // Work without a project, preferences.
    ("dossier de travail sans projet : {}", "working folder without a project: {}"),
    (
        "le travail sans projet ne s'ouvre plus ({}) ; il est gardé dans {}",
        "the work without a project no longer opens ({}); it is kept in {}",
    ),
    ("un projet nommé est déjà ouvert", "a named project is already open"),
    ("préférences illisibles ({}) ; détail : {}", "preferences unreadable ({}); detail: {}"),
    (
        "fichier de préférences trop gros ({} octets, maximum {}) : {}",
        "preferences file too large ({} bytes, maximum {}): {}",
    ),
    ("fichier de préférences non UTF-8 : {}", "preferences file is not UTF-8: {}"),
    (
        "préférences trop longues ({} octets, maximum {})",
        "preferences too long ({} bytes, maximum {})",
    ),
    ("préférences non enregistrées ({}) ; détail : {}", "preferences not saved ({}); detail: {}"),
    // Show control, slides, servers, networks.
    (
        "cue {} : un argument OSC ne peut pas contenir de saut de ligne",
        "cue {}: an OSC argument cannot contain a line break",
    ),
    (
        "cue {} : choisissez sACN ou Art-Net pour une cue lumière",
        "cue {}: choose sACN or Art-Net for a lighting cue",
    ),
    ("présentation trop grosse (plus de 2 Go)", "presentation too large (over 2 GB)"),
    ("PowerPoint n’a exporté aucune diapo", "PowerPoint exported no slide"),
    ("PowerPoint n’est pas installé : exportez en PDF", "PowerPoint is not installed: export to PDF"),
    ("trop de diapos pour une seule présentation", "too many slides for one presentation"),
    (
        "PowerPoint n’a pas pu ouvrir ou exporter la présentation",
        "PowerPoint could not open or export the presentation",
    ),
    (
        "PowerPoint ne répond pas : regardez s’il attend une réponse",
        "PowerPoint is not responding: check whether it is waiting for an answer",
    ),
    (
        "Adresse {} refusée : le contrôle des serveurs reste sur le réseau local.",
        "Address {} refused: server control stays on the local network.",
    ),
    ("réponse trop grande", "response too large"),
    ("Resolume a répondu {}", "Resolume answered {}"),
    ("Smode a répondu {}", "Smode answered {}"),
    ("le serveur est éteint : allumez-le d’abord", "the server is off: turn it on first"),
    ("{} a répondu {} à {} {}", "{} answered {} to {} {}"),
    ("PDF trop gros (plus de 200 Mo)", "PDF too large (over 200 MB)"),
    ("ce PDF ne peut pas être dessiné", "this PDF cannot be drawn"),
    ("ce PDF n’a aucune page", "this PDF has no page"),
    ("trop de pages pour une seule présentation", "too many pages for one presentation"),
    ("page {} trop allongée", "page {} too elongated"),
    (
        "Windows a refusé ou annulé la demande d’administrateur.",
        "Windows refused or cancelled the administrator request.",
    ),
    (
        "Adresse {} refusée : la console doit être sur le réseau local.",
        "Address {} refused: the console must be on the local network.",
    ),
    ("Réglage inconnu.", "Unknown setting."),
    ("Adresse {} refusée : OSC reste sur le réseau local.", "Address {} refused: OSC stays on the local network."),
    // Show file.
    ("statut de projet inconnu : {}", "unknown project status: {}"),
    ("rôle inconnu : {}", "unknown role: {}"),
    ("effet inconnu : {}", "unknown effect: {}"),
    ("{} requis pour cette portée", "{} required for this scope"),
    ("portée inconnue : {}", "unknown scope: {}"),
    ("résultat inconnu : {}", "unknown result: {}"),
    (
        "le rapport n'existe pas en JSON (CSV, XLSX ou PDF)",
        "the report does not exist as JSON (CSV, XLSX or PDF)",
    ),
    ("trop de paquets du même instant", "too many packets from the same instant"),
    // Desktop shell (src-tauri).
    ("type de fenêtre inconnu : {}", "unknown window type: {}"),
    ("chemin illisible ; détail : {}", "unreadable path; detail: {}"),
    ("chemin illisible : {}", "unreadable path: {}"),
    ("aucun projet ouvert", "no project open"),
    (
        "dossier de travail sans projet introuvable ; détail : {}",
        "working folder without a project not found; detail: {}",
    ),
    ("télécommande verrouillée", "remote control locked"),
    ("Sortie OSC verrouillée.", "OSC output locked."),
    ("Liaison console verrouillée.", "Console link locked."),
    ("Écoute NDI verrouillée.", "NDI listener locked."),
    ("Moniteur DMX verrouillé.", "DMX monitor locked."),
    ("Console non connectée.", "Console not connected."),
    ("Contrôle des serveurs verrouillé.", "Server control locked."),
    ("horloge système invalide : export refusé", "invalid system clock: export refused"),
    (
        "dossier de préférences introuvable ; détail : {}",
        "preferences folder not found; detail: {}",
    ),
    ("langue d'export inconnue : {}", "unknown export language: {}"),
];

#[cfg(test)]
mod tests {
    use super::TEMPLATES;
    use crate::i18n_msg::translate;

    #[test]
    fn slots_match_and_no_french_is_left() {
        for (fr, en) in TEMPLATES {
            assert_eq!(fr.matches("{}").count(), en.matches("{}").count(), "{fr}");
        }
    }

    #[test]
    fn every_template_translates_to_its_english() {
        for (fr, en) in TEMPLATES {
            let fr_text = fr.replace("{}", "X1");
            let en_text = en.replace("{}", "X1");
            assert_eq!(translate(&fr_text), en_text, "{fr}");
        }
    }

    #[test]
    fn nested_values_translate() {
        assert_eq!(
            translate("inventaire non chargé : le fichier source a.csv (S1) est introuvable : /x"),
            "inventory not loaded: source file a.csv (S1) not found: /x"
        );
    }
}
