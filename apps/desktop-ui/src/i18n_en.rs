//! English texts, keyed by the French text used in the source. Written with
//! the same escapes as the source literals. Add an entry whenever a string is
//! wrapped in `tr(..)`; `tests/i18n.rs` fails otherwise.

pub const ENTRIES: &[(&str, &str)] = &[
    ("Langue", "Language"),
    (
        "Langue de l'interface. Enregistr\u{e9}e sur cet ordinateur ; le fran\u{e7}ais est la langue par d\u{e9}faut. Les nombres, les identifiants et les longueurs ne changent jamais.",
        "Interface language. Saved on this computer; French is the default. Numbers, identifiers and lengths never change.",
    ),
    ("Langue non enregistr\u{e9}e", "Language not saved"),
    ("Concept \u{b7} non construit", "Concept \u{b7} not built"),
    ("Tableau de bord", "Dashboard"),
    ("Projet actif", "Active project"),
    ("Nom", "Name"),
    ("Dossier", "Folder"),
    ("Dessin ouvert", "Open drawing"),
    (
        "Aucun total du moteur : aucun projet charg\u{e9}.",
        "No engine totals: no project loaded.",
    ),
    ("Projets", "Projects"),
    (
        "Nouveau, Ouvrir et Enregistrer la d\u{e9}mo : barre de commandes au-dessus de cette page.",
        "New, Open and Save the demo: command bar above this page.",
    ),
    ("Fiche projet", "Project sheet"),
    ("Client", "Client"),
    ("\u{c9}v\u{e9}nement", "Event"),
    ("Salle / site", "Room / site"),
    ("Pull sheets", "Pull sheets"),
    (
        "Importer une liste de pr\u{e9}paration, la rapprocher des c\u{e2}bles calcul\u{e9}s et traiter les conflits. Les listes historiques ne servent que de comparaison : elles ne modifient jamais une longueur.",
        "Import a prep list, reconcile it with the calculated cables and handle conflicts. Historical lists are comparison only: they never change a length.",
    ),
    ("Importer", "Import"),
    ("Importer\u{2026}", "Import\u{2026}"),
    ("Rapprocher", "Reconcile"),
    ("Conflits", "Conflicts"),
    ("Grouper par", "Group by"),
    ("Takeoff", "Takeoff"),
    (
        "Cliquez un c\u{e2}ble pour l'ouvrir sur le plan.",
        "Click a cable to open it on the drawing.",
    ),
    (
        "Feuille et parcours concordent : rien \u{e0} signaler",
        "Sheet and routes agree: nothing to report",
    ),
    (
        "Compare la feuille appliqu\u{e9}e aux parcours. Rien n'est modifi\u{e9} automatiquement.",
        "Compares the applied sheet with the routes. Nothing is changed automatically.",
    ),
    ("R\u{e9}solu", "Resolved"),
    ("Rapports", "Reports"),
    ("Colonnes de l'export", "Export columns"),
    ("Formats", "Formats"),
    ("CSV", "CSV"),
    ("XLSX", "XLSX"),
    ("PDF", "PDF"),
    (
        "Aper\u{e7}u \u{b7} lignes r\u{e9}elles du takeoff",
        "Preview \u{b7} real takeoff rows",
    ),
    ("C\u{e2}ble", "Cable"),
    ("Libell\u{e9}", "Label"),
    ("Requis", "Required"),
    ("Statut", "Status"),
    ("R\u{e9}glages", "Settings"),
    (
        "Affichage seulement : chaque mode montre le m\u{ea}me entier exact du moteur (\u{b5}m). Le pieds-pouces est arrondi au 1/16 de pouce sup\u{e9}rieur.",
        "Display only: every mode shows the same exact engine integer (\u{b5}m). Feet-inches are rounded up to the next 1/16 in.",
    ),
    ("Param\u{e8}tres du moteur", "Engine settings"),
    ("Unit\u{e9}", "Unit"),
    ("Magasin de projets", "Project store"),
    ("Salle ou site", "Room or site"),
    ("Pas encore construit", "Not built yet"),
    ("Grouper le takeoff par", "Group the takeoff by"),
    ("Filtre", "Filter"),
    (
        "Rapprochement feuille de tirage",
        "Pull sheet reconciliation",
    ),
    ("Colonnes export", "Export columns"),
    ("Pas encore construit (M5)", "Not built yet (M5)"),
    ("Aucun", "None"),
    ("Par d\u{e9}faut", "Default"),
    ("Raccourcis clavier", "Keyboard shortcuts"),
    ("Remplacer", "Replace"),
    ("Annuler", "Cancel"),
    ("Groupe", "Group"),
    ("Action", "Action"),
    ("Touches", "Keys"),
    ("Tout r\u{e9}initialiser", "Reset all"),
    ("v\u{e9}rifi\u{e9}e", "verified"),
    ("Restaurer\u{2026}", "Restore\u{2026}"),
    ("Sauvegardes du projet", "Project backups"),
    (
        "Ouvrez un projet enregistr\u{e9} pour le sauvegarder.",
        "Open a saved project to back it up.",
    ),
    ("Sauvegarder maintenant", "Back up now"),
    ("Restaurer", "Restore"),
    ("Projet restaur\u{e9} : ", "Project restored: "),
    ("Archiver le projet", "Archive the project"),
    ("Aucune sauvegarde pour l'instant.", "No backup yet."),
    ("Fichier", "File"),
    ("Taille", "Size"),
    ("Version", "Version"),
    ("V\u{e9}rification", "Check"),
    ("Restaurer une sauvegarde", "Restore a backup"),
    (
        "Chemin absolu du nouveau projet, se terminant par .cablepath",
        "Absolute path of the new project, ending in .cablepath",
    ),
    (
        "Archive .zip : vide = dossier archives/ du projet, ou chemin absolu d'un nouveau fichier .zip",
        ".zip archive: empty = the project's archives/ folder, or the absolute path of a new .zip file",
    ),
    ("Supprimer", "Delete"),
    ("Flux de signal", "Signal flow"),
    (
        "Appareils, liaisons et limite de longueur par signal. Les limites viennent de la fiche du fabricant : aucune n'est int\u{e9}gr\u{e9}e. Les d\u{e9}passements apparaissent dans Validation.",
        "Devices, links and a length limit per signal. Limits come from the manufacturer's datasheet: none is built in. Overruns appear in Validation.",
    ),
    ("Appareils", "Devices"),
    ("Ajouter", "Add"),
    ("Liaisons", "Links"),
    ("C\u{e2}ble\u{2026}", "Cable\u{2026}"),
    ("De\u{2026}", "From\u{2026}"),
    ("\u{c0}\u{2026}", "To\u{2026}"),
    ("Limites de longueur", "Length limits"),
    ("Enregistrer", "Save"),
    ("Identifiant de l'appareil", "Device identifier"),
    ("Identifiant", "Identifier"),
    ("Nom de l'appareil", "Device name"),
    ("Appareil source", "Source device"),
    ("Appareil destination", "Destination device"),
    ("Type de signal", "Signal type"),
    ("Signal", "Signal"),
    ("Limite (m)", "Limit (m)"),
    ("Planche", "Sheet"),
    ("Copies par c\u{e2}ble", "Copies per cable"),
    ("Premi\u{e8}re \u{e9}tiquette libre", "First free label"),
    ("OK", "OK"),
    ("Hors inventaire", "Not in inventory"),
    ("Catalogue", "Catalogue"),
    ("Longueur", "Length"),
    ("Raison", "Reason"),
    ("Liste de sortie \u{e9}crite", "Pull list written"),
    (
        "Les c\u{e2}bles \u{e0} sortir de l'entrep\u{f4}t pour ce takeoff, par produit de l'inventaire. Chaque morceau d'un c\u{e2}ble joint compte. \u{ab} Poss\u{e9}d\u{e9} \u{bb} vient de l'export d'inventaire ; rien n'est r\u{e9}serv\u{e9}.",
        "The cables to pull from the warehouse for this takeoff, by inventory product. Each piece of a joined cable counts. \"Owned\" comes from the inventory export; nothing is reserved.",
    ),
    (
        "Aucun c\u{e2}ble r\u{e9}solu : assignez un type de c\u{e2}ble aux parcours trac\u{e9}s.",
        "No resolved cable: assign a cable type to the traced routes.",
    ),
    ("Famille", "Family"),
    ("Poss\u{e9}d\u{e9}", "Owned"),
    ("Produits", "Products"),
    ("Exporter la liste (CSV)", "Export the list (CSV)"),
    ("Liste de sortie", "Pull list"),
    ("Accueil", "Home"),
    ("Projet", "Project"),
    ("Plans", "Drawings"),
    ("Takeoff c\u{e2}bles", "Cable takeoff"),
    ("Biblioth\u{e8}que", "Library"),
    ("Validation", "Validation"),
    ("Ouvrir la section Projets", "Open the Projects section"),
    ("Dessin", "Drawing"),
    ("Aucun dessin", "No drawing"),
    (
        "Chaque modification est enregistr\u{e9}e dans le dossier du projet",
        "Every change is saved in the project folder",
    ),
    ("Enregistr\u{e9} dans le projet", "Saved in the project"),
    (
        "Les c\u{e2}bles trac\u{e9}s restent en m\u{e9}moire : aucune sauvegarde n'est faite",
        "Traced cables stay in memory only: nothing is saved",
    ),
    (
        "Non enregistr\u{e9} \u{b7} en m\u{e9}moire",
        "Not saved \u{b7} in memory",
    ),
    (
        "Les r\u{e9}visions fig\u{e9}es arrivent avec M1.5",
        "Frozen revisions arrive with M1.5",
    ),
    ("Brouillon \u{b7} non fig\u{e9}", "Draft \u{b7} not frozen"),
    ("Moteur", "Engine"),
    ("Navigation", "Navigation"),
    ("Aide", "Help"),
    ("Aide : \u{e0} venir", "Help: coming soon"),
    ("Aucun c\u{e2}ble", "No cables"),
    ("r\u{e9}solus", "resolved"),
    ("non r\u{e9}solu(s)", "unresolved"),
    ("Aper\u{e7}u du projet", "Project overview"),
    ("Aucun plan ouvert", "No drawing open"),
    ("C\u{e2}bles r\u{e9}solus", "Cables resolved"),
    ("c\u{e2}bles r\u{e9}solus", "cables resolved"),
    ("Derni\u{e8}re sauvegarde : aucune", "Last save: none"),
    ("Importer un DXF", "Import a DXF"),
    (
        "Importer un DXF : pas de source de plans dans cette version",
        "Import a DXF: no drawing source in this version",
    ),
    ("Menu lat\u{e9}ral", "Side menu"),
    ("D\u{e9}velopper le menu", "Expand the menu"),
    ("R\u{e9}duire le menu", "Collapse the menu"),
    ("Menu ([)", "Menu ([)"),
    ("Actions rapides", "Quick actions"),
    ("Commandes (Ctrl+K)", "Commands (Ctrl+K)"),
    ("Palette de commandes (Ctrl+K)", "Command palette (Ctrl+K)"),
    ("Commandes", "Commands"),
    ("Nouveau projet", "New project"),
    (
        "Nouveau projet : concept, magasin de projets \u{e0} venir",
        "New project: concept, project store coming soon",
    ),
    ("Exporter le rapport", "Export the report"),
    (
        "Exporter le rapport : CSV, Excel ou PDF",
        "Export the report: CSV, Excel or PDF",
    ),
    (
        "Exporter le rapport : \u{e0} venir (M3)",
        "Export the report: coming with M3",
    ),
    ("Espaces de travail", "Workspaces"),
    (
        "Dur\u{e9}e invalide : saisissez 30 (minutes), 12:30 ou 1:02:03.",
        "Invalid duration: enter 30 (minutes), 12:30 or 1:02:03.",
    ),
    ("Nom du top requis.", "Cue name required."),
    (
        "Heure de d\u{e9}but invalide : saisissez HH:MM.",
        "Invalid start time: enter HH:MM.",
    ),
    ("Supprimer le top", "Delete cue"),
    ("Conduite", "Run of show"),
    (
        "Les tops dans l'ordre, avec une dur\u{e9}e estim\u{e9}e. L'heure de chaque top est calcul\u{e9}e \u{e0} partir de l'heure de d\u{e9}but.",
        "Cues in order, with an estimated duration. Each cue's time is computed from the start time.",
    ),
    ("Heure de d\u{e9}but", "Start time"),
    ("Nom du top", "Cue name"),
    ("Dur\u{e9}e estim\u{e9}e", "Estimated duration"),
    ("Dur\u{e9}e (30 ou 12:30)", "Duration (30 or 12:30)"),
    (
        "avertissement(s)",
        "warning(s)",
    ),
    (
        "avertissement(s) dont",
        "warning(s), of which",
    ),
    (
        "accept\u{e9}(s)",
        "accepted",
    ),
    (
        "Validation OK",
        "Validation OK",
    ),
    (
        "avert.",
        "warn.",
    ),
    (
        "err.",
        "err.",
    ),
    (
        "Aller au plan",
        "Go to the drawing",
    ),
    (
        "Ouvrir sur le plan",
        "Open on the drawing",
    ),
    (
        "Tracer",
        "Trace",
    ),
    (
        "Ouvrir dans Takeoff",
        "Open in Takeoff",
    ),
    (
        "Ouvrir R\u{e9}glages",
        "Open Settings",
    ),
    (
        "Ligne de feuille",
        "Sheet line",
    ),
    (
        "R\u{e8}gle",
        "Rule",
    ),
    (
        "Accept\u{e9} par",
        "Accepted by",
    ),
    (
        "le",
        "on",
    ),
    (
        "Retirer l'acceptation",
        "Withdraw acceptance",
    ),
    (
        "Accepter\u{2026}",
        "Accept\u{2026}",
    ),
    (
        "R\u{e9}viseur",
        "Reviewer",
    ),
    (
        "Retirer : l'avertissement redevient ouvert",
        "Withdraw: the warning becomes open again",
    ),
    (
        "Pourquoi cet avertissement est acceptable",
        "Why this warning is acceptable",
    ),
    (
        "Accepter l'avertissement",
        "Accept the warning",
    ),
    (
        "Accept\u{e9}",
        "Accepted",
    ),
    (
        "Retir\u{e9}",
        "Withdrawn",
    ),
    (
        " par ",
        " by ",
    ),
    (
        "Historique des acceptations",
        "Acceptance history",
    ),
    (
        "Ouvrez un projet : la validation lit ses donn\u{e9}es enregistr\u{e9}es (plan, parcours, feuille de tirage, fichiers).",
        "Open a project: validation reads its saved data (drawing, routes, pull sheet, files).",
    ),
    (
        "erreur(s)",
        "error(s)",
    ),
    (
        "info(s)",
        "info",
    ),
    (
        "Aucun probl\u{e8}me trouv\u{e9} dans le projet enregistr\u{e9}.",
        "No problem found in the saved project.",
    ),
    (
        "Aucun probl\u{e8}me de cette gravit\u{e9}.",
        "No problem of this severity.",
    ),
    (
        "Erreur",
        "Error",
    ),
    (
        "Avertissement accept\u{e9}",
        "Accepted warning",
    ),
    (
        "Avertissement",
        "Warning",
    ),
    (
        "Info",
        "Info",
    ),
    (
        "Correction : ",
        "Fix: ",
    ),
    (
        "Calcul\u{e9}e \u{e0} chaque enregistrement \u{e0} partir des donn\u{e9}es du projet : plan, parcours, r\u{e9}sultats du moteur, feuille de tirage et fichiers d'origine. Un avertissement peut \u{ea}tre accept\u{e9} par un r\u{e9}viseur, avec une raison ; une erreur se corrige.",
        "Computed at every save from the project data: drawing, routes, engine results, pull sheet and original files. A warning can be accepted by a reviewer, with a reason; an error must be fixed.",
    ),
    (
        "Gravit\u{e9}",
        "Severity",
    ),
    (
        "Tous",
        "All",
    ),
    (
        "Erreurs",
        "Errors",
    ),
    (
        "Avertissements",
        "Warnings",
    ),
    (
        "Infos",
        "Info",
    ),
    (
        "Plan",
        "Drawing",
    ),
    (
        "d\u{e9}faut",
        "default",
    ),
    (
        "non approuv\u{e9}e",
        "not approved",
    ),
    (
        "nouveau",
        "new",
    ),
    (
        "modifi\u{e9}",
        "changed",
    ),
    (
        "inchang\u{e9}",
        "unchanged",
    ),
    (
        "type(s) \u{e9}crit(s)",
        "type(s) written",
    ),
    (
        "nouveau(x)",
        "new",
    ),
    (
        "modifi\u{e9}(s)",
        "changed",
    ),
    (
        "inchang\u{e9}(s)",
        "unchanged",
    ),
    (
        "gard\u{e9}(s) tel(s) quel(s)",
        "kept as is",
    ),
    (
        "erreur(s) : rien ne peut \u{ea}tre appliqu\u{e9}",
        "error(s): nothing can be applied",
    ),
    (
        "Gard\u{e9}s tels quels (absents du fichier)",
        "Kept as is (not in the file)",
    ),
    (
        "Ligne",
        "Line",
    ),
    (
        "Changement",
        "Change",
    ),
    (
        "Champs",
        "Fields",
    ),
    (
        "Appliquer",
        "Apply",
    ),
    (
        "Fichiers de biblioth\u{e8}que",
        "Library files",
    ),
    (
        "Importer, exporter, mod\u{e8}les",
        "Import, export, templates",
    ),
    (
        "Un mod\u{e8}le d'entreprise est un fichier de biblioth\u{e8}que (.csv) gard\u{e9} hors du projet : enregistrez-le ici, chargez-le dans un autre projet. Un import est v\u{e9}rifi\u{e9} et montr\u{e9} avant d'\u{ea}tre appliqu\u{e9} ; il ajoute ou met \u{e0} jour des types (par nom), il n'en supprime jamais.",
        "A company template is a library file (.csv) kept outside the project: save it here, load it in another project. An import is checked and shown before it is applied; it adds or updates types (by name) and never deletes any.",
    ),
    (
        "Fichier de biblioth\u{e8}que",
        "Library file",
    ),
    (
        "Chemin absolu du fichier .csv",
        "Absolute path of the .csv file",
    ),
    (
        "Charger / importer",
        "Load / import",
    ),
    (
        "Enregistrer comme mod\u{e8}le",
        "Save as template",
    ),
    (
        "Exporter (dossier du projet)",
        "Export (project folder)",
    ),
    (
        "Modifier",
        "Edit",
    ),
    (
        "Nouveau type de c\u{e2}ble",
        "New cable type",
    ),
    (
        "Cat\u{e9}gorie",
        "Category",
    ),
    (
        "Connecteur",
        "Connector",
    ),
    (
        "Fabricant",
        "Manufacturer",
    ),
    (
        "R\u{e9}f\u{e9}rence",
        "Part number",
    ),
    (
        "Description",
        "Description",
    ),
    (
        "Notes",
        "Notes",
    ),
    (
        "Longueurs standard",
        "Standard lengths",
    ),
    (
        "Source des longueurs",
        "Length source",
    ),
    (
        "Propres \u{e0} ce type",
        "Specific to this type",
    ),
    (
        "Famille de l'inventaire (m\u{ea}me nom)",
        "Inventory family (same name)",
    ),
    (
        "Longueurs (s\u{e9}par\u{e9}es par ;)",
        "Lengths (separated by ;)",
    ),
    (
        "Couleur",
        "Colour",
    ),
    (
        "Quantit\u{e9} par d\u{e9}faut",
        "Default quantity",
    ),
    (
        "Les longueurs viennent de l'inventaire appliqu\u{e9} (famille de m\u{ea}me nom). ",
        "Lengths come from the applied inventory (family of the same name). ",
    ),
    (
        "Famille trouv\u{e9}e.",
        "Family found.",
    ),
    (
        "Aucune famille de ce nom pour l'instant : le c\u{e2}ble restera NON R\u{c9}SOLU.",
        "No family of this name yet: the cable will stay UNRESOLVED.",
    ),
    (
        "Biblioth\u{e8}que de c\u{e2}bles",
        "Cable library",
    ),
    (
        "Ouvrez ou cr\u{e9}ez un projet : la biblioth\u{e8}que est enregistr\u{e9}e dans le projet.",
        "Open or create a project: the library is saved in the project.",
    ),
    (
        "Aucun type de c\u{e2}ble : cr\u{e9}ez le premier.",
        "No cable type: create the first one.",
    ),
    (
        "Aucun type ne correspond au filtre.",
        "No type matches the filter.",
    ),
    (
        "aucune longueur",
        "no length",
    ),
    (
        "propres",
        "own",
    ),
    (
        "inventaire",
        "inventory",
    ),
    (
        "archiv\u{e9}",
        "archived",
    ),
    (
        "aucune longueur : c\u{e2}ble NON R\u{c9}SOLU",
        "no length: cable UNRESOLVED",
    ),
    (
        "Dupliquer",
        "Duplicate",
    ),
    (
        "Rendre ce type de nouveau disponible",
        "Make this type available again",
    ),
    (
        "Masquer pour les nouveaux c\u{e2}bles ; les c\u{e2}bles qui l'utilisent le gardent",
        "Hide for new cables; cables that use it keep it",
    ),
    (
        "Archiver",
        "Archive",
    ),
    (
        "Nouveau type",
        "New type",
    ),
    (
        "Enregistr\u{e9}e dans le projet. Le type choisi pour un c\u{e2}ble fixe ses longueurs standard ; chaque modification cr\u{e9}e une r\u{e9}vision, not\u{e9}e dans le r\u{e9}sultat du c\u{e2}ble.",
        "Saved in the project. The type chosen for a cable sets its standard lengths; every change creates a revision, noted in the cable's result.",
    ),
    (
        "Rechercher un type",
        "Search for a type",
    ),
    (
        "Rechercher (nom, cat\u{e9}gorie, connecteur, r\u{e9}f\u{e9}rence)",
        "Search (name, category, connector, part number)",
    ),
    (
        "Toutes les cat\u{e9}gories",
        "All categories",
    ),
    (
        " Afficher les archiv\u{e9}s",
        " Show archived",
    ),
    (
        "Fabricant \u{b7} r\u{e9}f.",
        "Manufacturer \u{b7} part no.",
    ),
    (
        "R\u{e8}gle de mou (R\u{e9}glages), par nom de type",
        "Slack rule (Settings), by type name",
    ),
    (
        "Mou",
        "Slack",
    ),
    (
        "C\u{e2}bles",
        "Cables",
    ),
    (
        "R\u{e9}v.",
        "Rev.",
    ),
];
