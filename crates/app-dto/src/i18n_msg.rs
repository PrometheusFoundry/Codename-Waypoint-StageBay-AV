//! English text for the sentences the Rust core writes in French (validation
//! issues and fixes, reconciliation findings). The core keeps one French
//! sentence per finding: reviewer acceptances are stored against that exact
//! text, so it must not change. The UI maps it here instead.
//!
//! A template is the French sentence with `{}` where a value goes (cable id,
//! length, name). `tr_msg` returns English when the language is English and a
//! template matches, and the original text otherwise. Values are never
//! translated, except when they are themselves a known sentence.

/// (French template, English template). Both have the same number of `{}`.
pub const TEMPLATES: &[(&str, &str)] = &[
    // Lighting monitor (app_core::dmxwatch).
    ("Univers sACN invalide : de 1 à 63999.", "Invalid sACN universe: 1 to 63999."),
    ("Art-Net indisponible : {}", "Art-Net unavailable: {}"),
    ("sACN indisponible : {}", "sACN unavailable: {}"),
    (
        "sACN multidiffusion indisponible sur cette carte.",
        "sACN multicast is not available on this card.",
    ),
    // NDI preview (app_core::ndirecv).
    ("Nom de source invalide.", "Invalid source name."),
    ("Adresse de source invalide.", "Invalid source address."),
    ("Bibliothèque NDI inutilisable : {}", "NDI library cannot be used: {}"),
    ("NDI ne démarre pas sur ce processeur.", "NDI does not start on this processor."),
    ("NDI refuse de créer le récepteur.", "NDI refused to create the receiver."),
    ("NDI n’est pas installé sur cet ordinateur.", "NDI is not installed on this computer."),
    ("Source à afficher manquante.", "No source to show."),
    ("Aperçu impossible : {}", "Preview impossible: {}"),
    ("L’aperçu s’est arrêté.", "The preview stopped."),
    ("NDI indisponible.", "NDI unavailable."),
    // NDI listener (app_core::ndiwatch).
    (
        "Adresse « {} » refusée : entrez l’adresse IPv4 d’une carte réseau.",
        "Address “{}” refused: enter the IPv4 address of a network card.",
    ),
    (
        "Adresse {} refusée : la carte doit être sur le réseau local.",
        "Address {} refused: the card must be on the local network.",
    ),
    ("Écoute impossible : {}", "Cannot listen: {}"),
    // Project intake (app_core::intake, cablepath_intake reasons).
    (
        "aucune liste d’équipement trouvée dans ce fichier",
        "no equipment list found in this file",
    ),
    (
        "PDF sans texte (scan ?) : saisissez les lignes ou demandez le fichier Excel",
        "PDF without text (a scan?): type the lines or ask for the Excel file",
    ),
    (
        "PDF protégé par mot de passe : demandez une version sans mot de passe",
        "password-protected PDF: ask for a version without a password",
    ),
    (
        "PDF illisible (structure non prise en charge)",
        "unreadable PDF (unsupported structure)",
    ),
    (
        "PDF illisible ({})",
        "unreadable PDF ({})",
    ),
    (
        "trop de pages ({}, limite {})",
        "too many pages ({}, limit {})",
    ),
    (
        "trop de lignes ({}, limite {})",
        "too many lines ({}, limit {})",
    ),
    (
        "PDF : {}",
        "PDF: {}",
    ),
    (
        "classeur refusé : trop de feuilles",
        "workbook refused: too many sheets",
    ),
    (
        "classeur refusé : une feuille couvre une zone de cellules trop grande",
        "workbook refused: a worksheet covers too large an area of cells",
    ),
    (
        "classeur refusé : plus de 256 Mo une fois décompressé",
        "workbook refused: over 256 MB once unpacked",
    ),
    (
        "fichier illisible : structure non prise en charge",
        "unreadable file: unsupported structure",
    ),
    (
        "liste trop longue : {} lignes, au plus {}",
        "list too long: {} lines, at most {}",
    ),
    (
        "liste trop grosse : {} équipements, au plus {}",
        "list too large: {} equipment items, at most {}",
    ),
    (
        "feuille de câbles en format non pris en charge : enregistrez-la en CSV, Excel, OpenDocument ou PDF",
        "cable sheet in an unsupported format: save it as CSV, Excel, OpenDocument or PDF",
    ),
    (
        "feuille de câbles de plus de 16 Mo : non lue",
        "cable sheet over 16 MB: not read",
    ),
    (
        "{} équipements à créer, au plus {} à la fois : décochez des fichiers",
        "{} equipment items to create, at most {} at a time: untick some files",
    ),
    (
        "la liste des fichiers a changé depuis cette revue : relisez-la puis appliquez",
        "the file list changed since this review: read it again, then apply",
    ),
    (
        "le projet a déjà des lignes de câbles : comparez la feuille {} dans la revue de la feuille",
        "the project already has cable lines: compare sheet {} in the sheet review",
    ),
    (
        "ces fichiers appartiennent à un autre projet ou à une revue fermée : rien n’a été fait",
        "these files belong to another project or to a closed review: nothing was done",
    ),
    (
        "aucun microphone dans les fichiers cochés",
        "no microphone in the ticked files",
    ),
    (
        "{} : {} unités demandées, au plus {} quand le projet les a déjà une par une",
        "{}: {} units asked for, at most {} when the project already has them one by one",
    ),
    (
        "{} : la feuille en indique {}, le lot du projet en compte {} ; il n’est pas modifié",
        "{}: the sheet lists {}, the project's lot holds {}; it is not changed",
    ),
    (
        "écran {} : nombre de pixels refusé",
        "screen {}: pixel count refused",
    ),
    (
        "écran {} : taille refusée (plus de 0 et au plus 100 m par côté)",
        "screen {}: size refused (above 0 and at most 100 m a side)",
    ),
    (
        "mur LED {} : colonnes et rangées de 1 à 500",
        "LED wall {}: columns and rows from 1 to 500",
    ),
    (
        "mur LED inconnu dans l’import : {}",
        "unknown LED wall in the import: {}",
    ),
    ("tuile LED inconnue : {}", "unknown LED tile: {}"),
    (
        "fichier inconnu dans l’import : {}",
        "unknown file in the import: {}",
    ),
    (
        "produit inconnu dans l’import : {}",
        "unknown product in the import: {}",
    ),
    (
        "modèle {} non proposé pour le produit {}",
        "model {} is not offered for product {}",
    ),
    (
        "écran inconnu dans l’import : {}",
        "unknown screen in the import: {}",
    ),
    (
        "projecteur inconnu dans l’import : {}",
        "unknown projector in the import: {}",
    ),
    ("type de fichier inconnu : {}", "unknown file type: {}"),
    (
        "copie temporaire impossible ; détail : {}",
        "temporary copy failed; detail: {}",
    ),
    ("identifiant d’envoi refusé", "upload identifier refused"),
    (
        "envoi refusé : position {} au lieu de {}",
        "upload refused: position {} instead of {}",
    ),
    (
        "envoi refusé : données illisibles",
        "upload refused: unreadable data",
    ),
    (
        "fichier refusé : plus de 512 Mo",
        "file refused: over 512 MB",
    ),
    ("fichier vide refusé : {}", "empty file refused: {}"),
    (
        "chemin refusé : indiquez le chemin absolu d’un fichier local ({})",
        "path refused: give the absolute path of a local file ({})",
    ),
    (
        "fichier introuvable ou illisible : {} (détail : {})",
        "file not found or unreadable: {} (detail: {})",
    ),
    ("nom de fichier refusé", "file name refused"),
    (
        "fichier de plus de 32 Mo : non lu",
        "file over 32 MB: not read",
    ),
    (
        "lecture impossible ; détail : {}",
        "cannot read; detail: {}",
    ),
    (
        "un plan doit être un fichier DWG ou DXF",
        "a plan must be a DWG or DXF file",
    ),
    (
        "ce fichier n’est pas un tableau (CSV, Excel ou PDF)",
        "this file is not a table (CSV, Excel or PDF)",
    ),
    (
        "liste illisible ; détail : {}",
        "unreadable list; detail: {}",
    ),
    (
        "aucune ligne avec une quantité et un produit : choisissez la ligne d’en-tête et les colonnes",
        "no line with a quantity and a product: choose the header line and the columns",
    ),
    (
        "feuille de câbles illisible ; détail : {}",
        "unreadable cable sheet; detail: {}",
    ),
    (
        "fichier AV OFFICE refusé ; détail : {}",
        "AV OFFICE file refused; detail: {}",
    ),
    ("fichier .ledwall attendu", "a .ledwall file is expected"),
    (
        "fichier .ledwall refusé ; détail : {}",
        ".ledwall file refused; detail: {}",
    ),
    (
        "choisissez les colonnes de la feuille de câbles {} dans la revue des colonnes",
        "choose the columns of cable sheet {} in the column review",
    ),
    (
        "feuille de câbles sans ligne : rien n’est remplacé",
        "cable sheet without a line: nothing is replaced",
    ),
    (
        "enregistrement impossible ; détail : {}",
        "cannot save; detail: {}",
    ),
    ("modèle introuvable", "model not found"),
    ("journal d’import illisible", "unreadable import record"),
    ("rigging illisible : {}", "unreadable rigging: {}"),
    (
        "rigging : format {} non pris en charge",
        "rigging: format {} not supported",
    ),
    ("audio illisible : {}", "unreadable audio: {}"),
    ("audio refusé : {}", "audio refused: {}"),
    ("équipement illisible : {}", "unreadable equipment: {}"),
    (
        "projet mur LED illisible : {}",
        "unreadable LED wall project: {}",
    ),
    (
        "le projet a déjà des tranches audio : elles sont laissées telles quelles",
        "the project already has audio strips: they are left as they are",
    ),
    (
        "autre feuille avec une liste, non lue",
        "another worksheet with a list, not read",
    ),
    (
        "deux colonnes de quantité, celle-ci est lue",
        "two quantity columns, this one is read",
    ),
    ("lu comme titre de section", "read as a section heading"),
    ("ligne de total ou de page", "total or page line"),
    (
        "ligne sans quantité et produit",
        "line without quantity and product",
    ),
    ("ligne sans produit", "line without a product"),
    ("quantité absente", "quantity missing"),
    ("quantité 0", "quantity 0"),
    ("quantité illisible", "unreadable quantity"),
    // Validation messages (app_core::validation).
    (
        "{} : {} dépasse la limite du signal ({}).",
        "{}: {} exceeds the signal limit ({}).",
    ),
    (
        "{} : pas de longueur mesurée, limite du signal non vérifiée.",
        "{}: no measured length, signal limit not checked.",
    ),
    (
        "{} : aucune limite saisie pour le signal {}, rien n'est vérifié.",
        "{}: no limit entered for signal {}, nothing is checked.",
    ),
    (
        "{} : l'appareil {} n'existe pas dans le flux de signal.",
        "{}: device {} does not exist in the signal flow.",
    ),
    (
        "Aucun plan importé : aucun parcours ne peut être mesuré.",
        "No plan imported: no route can be measured.",
    ),
    (
        "Plan {} non étalonné : unités inconnues, aucune longueur n'est calculée.",
        "Plan {} not calibrated: unknown units, no length is calculated.",
    ),
    (
        "Échelle de {} lue dans l'en-tête du fichier ({}), ni confirmée ni étalonnée.",
        "Scale of {} read from the file header ({}), neither confirmed nor calibrated.",
    ),
    (
        "{} : parcours enregistré mais non retracé sur le plan actuel ({})",
        "{}: saved route but not retraced on the current plan ({})",
    ),
    (
        "{} : aucun type de câble attribué, longueur requise non calculée.",
        "{}: no cable type assigned, required length not calculated.",
    ),
    (
        "{} : origine et destination sans repère d'équipement.",
        "{}: origin and destination without an equipment tag.",
    ),
    (
        "{} : origine (De) sans repère d'équipement.",
        "{}: origin (From) without an equipment tag.",
    ),
    (
        "{} : destination (À) sans repère d'équipement.",
        "{}: destination (To) without an equipment tag.",
    ),
    (
        "{} : mesure invalide ({}) : {}",
        "{}: invalid measurement ({}): {}",
    ),
    (
        "{} : aucune longueur standard n'atteint la longueur requise ({})",
        "{}: no standard length reaches the required length ({})",
    ),
    (
        "{} : type {} sans longueurs standard utilisables",
        "{}: type {} has no usable standard lengths",
    ),
    ("Règle {} : {}", "Rule {}: {}"),
    (
        "{} · {} : modifié en « {} » quand la feuille disait « {} » ; elle dit maintenant « {} ».",
        "{} · {}: changed to “{}” when the sheet said “{}”; it now says “{}”.",
    ),
    // Validation fixes.
    (
        "Raccourcissez le parcours, changez de support de signal ou corrigez la limite.",
        "Shorten the route, change the signal medium or correct the limit.",
    ),
    (
        "Tracez ce câble sur le plan.",
        "Trace this cable on the plan.",
    ),
    (
        "Saisissez la limite de ce signal (fiche du fabricant).",
        "Enter this signal's limit (manufacturer data sheet).",
    ),
    (
        "Ajoutez l'appareil ou corrigez la liaison.",
        "Add the device or correct the link.",
    ),
    (
        "Importez le plan DXF exporté d'AutoCAD LT (section Plans).",
        "Import the DXF plan exported from AutoCAD LT (Plans section).",
    ),
    (
        "Confirmez l'unité du dessin ou étalonnez avec deux points de distance connue.",
        "Confirm the drawing unit or calibrate with two points of known distance.",
    ),
    (
        "Vérifiez une cote connue du plan (outil Étalonner) ou confirmez l'unité.",
        "Check a known dimension on the plan (Calibrate tool) or confirm the unit.",
    ),
    (
        "Retracez le câble sur le plan, ou retirez le parcours enregistré (section Plans).",
        "Retrace the cable on the plan, or remove the saved route (Plans section).",
    ),
    (
        "Choisissez le type de câble (détails du parcours, ou Takeoff en lot).",
        "Choose the cable type (route details, or bulk Takeoff).",
    ),
    (
        "Terminez le parcours sur un bloc équipement (TAG) ou liez-le à sa ligne de feuille.",
        "End the route on an equipment block (TAG) or link it to its sheet line.",
    ),
    (
        "Modifiez le parcours (points, échelle) jusqu'à une mesure complète.",
        "Edit the route (points, scale) until the measurement is complete.",
    ),
    (
        "Ajoutez une longueur plus grande au type (bibliothèque ou inventaire), ou un raccord approuvé.",
        "Add a longer length to the type (library or inventory), or an approved splice.",
    ),
    (
        "Ajoutez des longueurs à ce type (Bibliothèque) ou appliquez l'inventaire (Réglages).",
        "Add lengths to this type (Library) or apply the inventory (Settings).",
    ),
    (
        "Approuvez la règle (nom et date) ou corrigez-la dans Réglages.",
        "Approve the rule (name and date) or correct it in Settings.",
    ),
    (
        "Vérifiez que le raccord de longueurs est acceptable sur place.",
        "Check that the length splice is acceptable on site.",
    ),
    (
        "Ouvrez le détail du calcul du parcours.",
        "Open the route's calculation detail.",
    ),
    (
        "Tracez ce câble sur le plan, ou liez-le à un parcours existant.",
        "Trace this cable on the plan, or link it to an existing route.",
    ),
    (
        "Liez le parcours à sa ligne de feuille (détails du parcours).",
        "Link the route to its sheet line (route details).",
    ),
    (
        "Corrigez la valeur par une modification manuelle (Takeoff, ou revue de la feuille).",
        "Correct the value with a manual edit (Takeoff, or sheet review).",
    ),
    (
        "Vérifiez s'il s'agit d'un doublon ; retirez le lien ou le parcours en trop.",
        "Check whether this is a duplicate; remove the extra link or route.",
    ),
    (
        "Comparez la feuille et le parcours, puis corrigez l'un ou l'autre.",
        "Compare the sheet and the route, then correct one or the other.",
    ),
    (
        "Gardez la modification (modifiez-la à nouveau) ou rétablissez la valeur de la feuille.",
        "Keep the edit (edit it again) or restore the sheet's value.",
    ),
    (
        "Remettez l'original dans le dossier du projet, ou réimportez-le.",
        "Put the original back in the project folder, or import it again.",
    ),
    ("Vérifiez le point signalé.", "Check the flagged point."),
    // Reconciliation findings (app_core::reconcile).
    (
        "{} : origine manquante sur la feuille (ligne {})",
        "{}: missing origin on the sheet (row {})",
    ),
    (
        "{} : destination manquante sur la feuille (ligne {})",
        "{}: missing destination on the sheet (row {})",
    ),
    (
        "{} : même origine, destination, type et description que {} (doublon possible)",
        "{}: same origin, destination, type and description as {} (possible duplicate)",
    ),
    (
        "{} : ligne de la feuille sans parcours tracé",
        "{}: sheet line without a traced route",
    ),
    (
        "{} : quantité « {} » illisible sur la feuille (nombre entier attendu)",
        "{}: quantity “{}” unreadable on the sheet (whole number expected)",
    ),
    (
        "{} : quantité {} sur la feuille, {} parcours lié(s)",
        "{}: quantity {} on the sheet, {} linked route(s)",
    ),
    (
        "{} : type « {} » sur la feuille, « {} » sur le parcours",
        "{}: type “{}” on the sheet, “{}” on the route",
    ),
    (
        "{} : parcours sans ligne dans la feuille de tirage",
        "{}: route without a line in the pull sheet",
    ),
    (
        "{} : parcours sans ligne dans la feuille de tirage (lié à {}, absent de la feuille)",
        "{}: route without a line in the pull sheet (linked to {}, missing from the sheet)",
    ),
    (
        "{} : aucun type de câble choisi",
        "{}: no cable type chosen",
    ),
    (
        "{} : type « {} » sans longueurs standard (bibliothèque ou inventaire)",
        "{}: type “{}” has no standard lengths (library or inventory)",
    ),
    (
        "mémoire libre insuffisante pour lire ce DWG : {} libres, environ {} nécessaires ; fermez d'autres programmes et recommencez",
        "not enough free memory to read this DWG: {} free, about {} needed; close other programs and try again",
    ),
    // Project store failures (app_core::store_message).
    ("{} existe déjà", "{} already exists"),
    ("aucun projet à {}", "no project at {}"),
    (
        "{} n'est pas un projet CablePath (non modifié)",
        "{} is not a CablePath project (left unchanged)",
    ),
    ("le dossier {} n'existe pas", "folder {} does not exist"),
    // Cable needs (ADR-0015): findings, then the category names inside them.
    (
        "{} → {} ({}) : {} sur le schéma, {} sur la feuille, {} tracé(s) ; {} câble(s) compté(s)",
        "{} → {} ({}): {} on the diagram, {} on the sheet, {} traced; {} cable(s) counted",
    ),
    (
        "{} → {} : types de câble différents selon la source : {} sur le schéma, {} sur la feuille, {} tracé(s) ; {} câble(s) compté(s)",
        "{} → {}: cable types differ between sources: {} on the diagram, {} on the sheet, {} traced; {} cable(s) counted",
    ),
    (
        "{} : des câbles de sources différentes n'ont aucune extrémité commune ({} schéma, {} feuille, {} tracé(s), {} mur LED) ; vérifiez qu'ils ne sont pas comptés deux fois",
        "{}: cables from different sources share no ends ({} diagram, {} sheet, {} traced, {} LED wall); check that they are not counted twice",
    ),
    (
        "Lien {} : le numéro « {} » est aussi celui de {}, entre d'autres extrémités ; compté comme le même câble",
        "Link {}: number “{}” is also that of {}, between other ends; counted as the same cable",
    ),
    (
        "Lien {} : le numéro « {} » est aussi celui de {}, entre d'autres extrémités ; compté à part",
        "Link {}: number “{}” is also that of {}, between other ends; counted apart",
    ),
    (
        "« {} » : plusieurs appareils du schéma portent ce nom ; aucune longueur n'est empruntée entre eux",
        "“{}”: several diagram devices have this name; no length is borrowed between them",
    ),
    (
        "{} : quantité 0 sur la feuille, {} câble(s) compté(s)",
        "{}: quantity 0 on the sheet, {} cable(s) counted",
    ),
    (
        "{} : parcours tracé non mesuré ; sa longueur et ses extrémités manquent, il peut être compté deux fois",
        "{}: traced route not measured; its length and its ends are missing, it may be counted twice",
    ),
    (
        "{} : {} sur le câble, {} sur le schéma",
        "{}: {} on the cable, {} on the diagram",
    ),
    (
        "{} : quantité « {} » illisible sur la feuille, 1 câble compté",
        "{}: quantity “{}” unreadable on the sheet, 1 cable counted",
    ),
    (
        "{} : longueur « {} » illisible sur la feuille",
        "{}: length “{}” unreadable on the sheet",
    ),
    ("Réseau (Cat)", "Network (Cat)"),
    ("Haut-parleur", "Speaker"),
    ("Alimentation", "Power"),
    ("Type inconnu", "Unknown type"),
    (
        "gros dessin {} ({} Mo) : la lecture prend plusieurs dizaines de secondes et beaucoup de mémoire (le DWG est converti en DXF en mémoire)",
        "large drawing {} ({} MB): reading it takes tens of seconds and a lot of memory (the DWG is converted to DXF in memory)",
    ),
    (
        "gros dessin {} ({} Mo) : la lecture prend plusieurs dizaines de secondes et beaucoup de mémoire",
        "large drawing {} ({} MB): reading it takes tens of seconds and a lot of memory",
    ),
    // Live Operations pre-show checks (cablepath_liveops).
    ("La liste de cues est vide.", "The cue list is empty."),
    (
        "Aucune cue n’est armée : GO ne fera rien.",
        "No cue is armed: GO will do nothing.",
    ),
    (
        "Le numéro {} est utilisé par {} cues.",
        "Number {} is used by {} cues.",
    ),
    ("{} n’a pas de nom.", "{} has no name."),
    (
        "{} : réglages média illisibles.",
        "{}: unreadable media settings.",
    ),
    ("{} : aucun fichier choisi.", "{}: no file chosen."),
    ("{} : aucune sortie choisie.", "{}: no output chosen."),
    ("{} : fichier introuvable.", "{}: file not found."),
];

/// Matches `text` against a template with `{}` slots and returns the values.
fn capture<'a>(template: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let parts: Vec<&str> = template.split("{}").collect();
    let (first, rest) = parts.split_first()?;
    let mut pos = text.strip_prefix(first)?.as_ptr() as usize - text.as_ptr() as usize;
    let mut values = Vec::new();
    for (i, part) in rest.iter().enumerate() {
        let tail = &text[pos..];
        let last = i + 1 == rest.len();
        let at = if last {
            if !tail.ends_with(part) {
                return None;
            }
            tail.len() - part.len()
        } else {
            tail.find(part)?
        };
        values.push(&tail[..at]);
        pos += at + part.len();
    }
    (pos == text.len()).then_some(values)
}

fn fill(template: &str, values: &[&str]) -> String {
    let mut out = String::new();
    let mut it = values.iter();
    for (i, piece) in template.split("{}").enumerate() {
        if i > 0 {
            out.push_str(&translate(it.next().copied().unwrap_or("")));
        }
        out.push_str(piece);
    }
    out
}

/// English for a known French core sentence; the text itself otherwise.
pub fn translate(text: &str) -> String {
    // The most specific template wins: the one with the most fixed text, so a
    // broad `{} existe déjà` never hides `le câble {} existe déjà`.
    let mut best: Option<(usize, &str, Vec<&str>)> = None;
    for (fr, en) in TEMPLATES
        .iter()
        .chain(crate::i18n_core_errors::TEMPLATES.iter())
    {
        if let Some(values) = capture(fr, text)
            && values.len() == fr.matches("{}").count()
        {
            let fixed = fr.len() - 2 * values.len();
            if best.as_ref().is_none_or(|(n, _, _)| fixed > *n) {
                best = Some((fixed, en, values));
            }
        }
    }
    match best {
        Some((_, en, values)) => fill(en, &values),
        None => text.to_string(),
    }
}

/// Language of exported files and of core sentences shown to the operator.
/// English is the default; the operator can pick French for exports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ExportLang {
    Fr,
    #[default]
    En,
}

impl ExportLang {
    pub fn code(self) -> &'static str {
        match self {
            ExportLang::Fr => "fr",
            ExportLang::En => "en",
        }
    }

    pub fn from_code(code: &str) -> Option<ExportLang> {
        match code.trim() {
            "fr" => Some(ExportLang::Fr),
            "en" => Some(ExportLang::En),
            _ => None,
        }
    }

    /// The core sentence in this language (French: unchanged).
    pub fn msg(self, text: &str) -> String {
        match self {
            ExportLang::Fr => text.to_string(),
            ExportLang::En => translate(text),
        }
    }
}

#[cfg(test)]
mod needs_tests {
    use super::translate;

    /// Cable needs findings (ADR-0015), category names included.
    #[test]
    fn cable_needs_findings_have_english() {
        for (fr, en) in [
            (
                "A → B (Réseau (Cat)) : 4 sur le schéma, 3 sur la feuille, 1 tracé(s) ; 4 câble(s) compté(s)",
                "A → B (Network (Cat)): 4 on the diagram, 3 on the sheet, 1 traced; 4 cable(s) counted",
            ),
            (
                "Alimentation : des câbles de sources différentes n'ont aucune extrémité commune (2 schéma, 1 feuille, 0 tracé(s), 3 mur LED) ; vérifiez qu'ils ne sont pas comptés deux fois",
                "Power: cables from different sources share no ends (2 diagram, 1 sheet, 0 traced, 3 LED wall); check that they are not counted twice",
            ),
            (
                "A → B : types de câble différents selon la source : 1 sur le schéma, 0 sur la feuille, 1 tracé(s) ; 2 câble(s) compté(s)",
                "A → B: cable types differ between sources: 1 on the diagram, 0 on the sheet, 1 traced; 2 cable(s) counted",
            ),
            (
                "Lien P2 : le numéro « 1 » est aussi celui de 1, entre d'autres extrémités ; compté à part",
                "Link P2: number “1” is also that of 1, between other ends; counted apart",
            ),
            (
                "Lien P2 : le numéro « 1 » est aussi celui de 1, entre d'autres extrémités ; compté comme le même câble",
                "Link P2: number “1” is also that of 1, between other ends; counted as the same cable",
            ),
            (
                "« Projector » : plusieurs appareils du schéma portent ce nom ; aucune longueur n'est empruntée entre eux",
                "“Projector”: several diagram devices have this name; no length is borrowed between them",
            ),
            (
                "V-1 : quantité 0 sur la feuille, 1 câble(s) compté(s)",
                "V-1: quantity 0 on the sheet, 1 cable(s) counted",
            ),
            (
                "C-001 : parcours tracé non mesuré ; sa longueur et ses extrémités manquent, il peut être compté deux fois",
                "C-001: traced route not measured; its length and its ends are missing, it may be counted twice",
            ),
            (
                "C-001 : Haut-parleur sur le câble, Audio XLR sur le schéma",
                "C-001: Speaker on the cable, Audio XLR on the diagram",
            ),
            (
                "V-1 : quantité « x » illisible sur la feuille, 1 câble compté",
                "V-1: quantity “x” unreadable on the sheet, 1 cable counted",
            ),
            (
                "V-1 : longueur « à voir » illisible sur la feuille",
                "V-1: length “à voir” unreadable on the sheet",
            ),
        ] {
            assert_eq!(translate(fr), en);
        }
    }
}
