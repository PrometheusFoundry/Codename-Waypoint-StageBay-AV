//! Command palette (spec §11): Ctrl+K opens one search box over every
//! command and every cable of the open project. Keyboard first (arrows,
//! Enter, Escape), recent commands on top, commands that need a selection
//! or a project explain why they are unavailable instead of pretending.
//!
//! The catalogue, availability rules and ranking are pure (tested without a
//! browser); the shell runs the chosen item.

use crate::i18n::{fr, tr};
use crate::icons;
use crate::keymap::{Action, Keymap};
use leptos::prelude::*;

/// Every palette command. Stable ids (`as_str`) are what the recent list
/// stores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CommandId {
    NewRoute,
    Calibrate,
    Measure,
    AssignCable,
    FrameRoute,
    DuplicateRoute,
    SplitRoute,
    MergeRoutes,
    FindCable,
    FitDrawing,
    OpenPlans,
    OpenTakeoff,
    OpenLibrary,
    OpenReports,
    OpenSettings,
    OpenProjects,
    ImportDrawing,
    ImportPullSheet,
    ExportSchedule,
    ValidateProject,
    SaveProject,
    OpenOverview,
    OpenEquipment,
    OpenSignalFlow,
    OpenVideoLed,
    OpenNetwork,
    OpenDocumentation,
    ShowShortcuts,
    UndoRoute,
}

/// A command as listed: what it does and where it belongs. Its key, if
/// any, comes from the keymap (`crate::keymap`), never from here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Command {
    pub id: CommandId,
    pub label: &'static str,
    pub description: &'static str,
    pub group: &'static str,
    /// Extra search words (English names, synonyms).
    pub keywords: &'static str,
}

const NOT_BUILT: &str = fr!("Pas encore disponible dans StageBay.");

const CATALOG: &[Command] = &[
    Command {
        id: CommandId::NewRoute,
        label: fr!("Nouveau parcours"),
        description: fr!(
            "Outil Tracer sur le plan : cliquez l'\u{e9}quipement de d\u{e9}part puis l'arriv\u{e9}e."
        ),
        group: fr!("Plan"),
        keywords: "new route tracer trace dessiner",
    },
    Command {
        id: CommandId::Calibrate,
        label: fr!("\u{c9}talonner le dessin"),
        description: fr!("Deux points et une distance connue fixent l'\u{e9}chelle du plan."),
        group: fr!("Plan"),
        keywords: "calibrate echelle scale",
    },
    Command {
        id: CommandId::Measure,
        label: fr!("Mesurer une distance"),
        description: fr!("Mesure libre sur le plan, hors parcours."),
        group: fr!("Plan"),
        keywords: "measure distance mesure",
    },
    Command {
        id: CommandId::FitDrawing,
        label: fr!("Ajuster au dessin"),
        description: fr!("Recadre la vue sur tout le plan."),
        group: fr!("Plan"),
        keywords: "fit zoom vue reset",
    },
    Command {
        id: CommandId::FrameRoute,
        label: fr!("Cadrer le parcours s\u{e9}lectionn\u{e9}"),
        description: fr!("Ouvre le plan sur le parcours et affiche ses d\u{e9}tails."),
        group: fr!("Parcours"),
        keywords: "zoom route selection focus",
    },
    Command {
        id: CommandId::AssignCable,
        label: fr!("Attribuer un c\u{e2}ble"),
        description: fr!(
            "Type de c\u{e2}ble du parcours s\u{e9}lectionn\u{e9} (d\u{e9}tails), ou des c\u{e2}bles coch\u{e9}s (Takeoff, en lot)."
        ),
        group: fr!("Parcours"),
        keywords: "assign cable type attribuer",
    },
    Command {
        id: CommandId::DuplicateRoute,
        label: fr!("Dupliquer le parcours"),
        description: fr!("Copie du parcours s\u{e9}lectionn\u{e9}."),
        group: fr!("Parcours"),
        keywords: "duplicate copy copier",
    },
    Command {
        id: CommandId::SplitRoute,
        label: fr!("Scinder le parcours"),
        description: fr!("Coupe un parcours en deux."),
        group: fr!("Parcours"),
        keywords: "split couper diviser",
    },
    Command {
        id: CommandId::MergeRoutes,
        label: fr!("Fusionner des parcours"),
        description: fr!("Joint deux parcours bout \u{e0} bout."),
        group: fr!("Parcours"),
        keywords: "merge joindre fusion",
    },
    Command {
        id: CommandId::FindCable,
        label: fr!("Rechercher dans la liste des c\u{e2}bles"),
        description: fr!(
            "Ouvre la liste sous le plan avec sa recherche. Tapez aussi un n\u{b0} de c\u{e2}ble ici."
        ),
        group: fr!("Rechercher"),
        keywords: "find route cable chercher trouver search",
    },
    Command {
        id: CommandId::OpenPlans,
        label: fr!("Ouvrir Plans"),
        description: fr!("L'espace de travail du dessin."),
        group: fr!("Aller \u{e0}"),
        keywords: "drawing plan dessin workspace",
    },
    Command {
        id: CommandId::OpenTakeoff,
        label: fr!("Ouvrir Takeoff"),
        description: fr!("La liste de c\u{e2}bles compl\u{e8}te : tri, groupes, actions en lot."),
        group: fr!("Aller \u{e0}"),
        keywords: "takeoff liste cables schedule",
    },
    Command {
        id: CommandId::OpenLibrary,
        label: fr!("Ouvrir la biblioth\u{e8}que de c\u{e2}bles"),
        description: fr!("Types de c\u{e2}bles, longueurs standard, mod\u{e8}les."),
        group: fr!("Aller \u{e0}"),
        keywords: "library bibliotheque types",
    },
    Command {
        id: CommandId::OpenReports,
        label: fr!("Ouvrir Rapports"),
        description: fr!("Exports et r\u{e9}sum\u{e9} du projet."),
        group: fr!("Aller \u{e0}"),
        keywords: "reports rapports",
    },
    Command {
        id: CommandId::OpenSettings,
        label: fr!("Ouvrir R\u{e9}glages"),
        description: fr!("Unit\u{e9}s, inventaire, r\u{e8}gles de mou, feuille de tirage."),
        group: fr!("Aller \u{e0}"),
        keywords: "settings reglages preferences",
    },
    Command {
        id: CommandId::OpenProjects,
        label: fr!("Ouvrir Projets"),
        description: fr!("Cr\u{e9}er, ouvrir ou fermer un projet."),
        group: fr!("Aller \u{e0}"),
        keywords: "projects projet open ouvrir",
    },
    Command {
        id: CommandId::ImportDrawing,
        label: fr!("Importer un dessin"),
        description: fr!("DXF export\u{e9} d'AutoCAD LT ; l'original est conserv\u{e9}."),
        group: fr!("Fichiers"),
        keywords: "import drawing dxf dessin",
    },
    Command {
        id: CommandId::ImportPullSheet,
        label: fr!("Importer une feuille de tirage"),
        description: fr!("CSV, Excel ou PDF, avec revue avant application (R\u{e9}glages)."),
        group: fr!("Fichiers"),
        keywords: "import pull sheet feuille tirage csv xlsx",
    },
    Command {
        id: CommandId::ExportSchedule,
        label: fr!("Exporter la liste de c\u{e2}bles"),
        description: fr!(
            "CSV, Excel ou PDF apr\u{e8}s le r\u{e9}sum\u{e9} de validation (Rapports)."
        ),
        group: fr!("Fichiers"),
        keywords: "export schedule cable csv excel pdf",
    },
    Command {
        id: CommandId::ValidateProject,
        label: fr!("Valider le projet"),
        description: fr!(
            "Erreurs, avertissements et infos du projet enregistr\u{e9}, avec leurs corrections."
        ),
        group: fr!("Projet"),
        keywords: "validate verify verifier validation",
    },
    Command {
        id: CommandId::SaveProject,
        label: fr!("Enregistrer le projet"),
        description: fr!("Le projet s'enregistre \u{e0} chaque modification."),
        group: fr!("Projet"),
        keywords: "save enregistrer sauvegarder",
    },
    Command {
        id: CommandId::OpenOverview,
        label: fr!("Ouvrir Projet (vue d'ensemble)"),
        description: fr!("Projets, validation, tableau de bord de production."),
        group: fr!("Aller \u{e0}"),
        keywords: "overview apercu projet project",
    },
    Command {
        id: CommandId::OpenEquipment,
        label: fr!("Ouvrir \u{c9}quipement"),
        description: fr!("Biblioth\u{e8}que d'\u{e9}quipement et import GDTF."),
        group: fr!("Aller \u{e0}"),
        keywords: "equipment equipement gdtf",
    },
    Command {
        id: CommandId::OpenSignalFlow,
        label: fr!("Ouvrir Conception (flux de signal)"),
        description: fr!("\u{c9}diteur de flux de signal."),
        group: fr!("Aller \u{e0}"),
        keywords: "signal flow system design conception",
    },
    Command {
        id: CommandId::OpenVideoLed,
        label: fr!("Ouvrir Vid\u{e9}o et LED"),
        description: fr!("Murs LED, projection et accroches."),
        group: fr!("Aller \u{e0}"),
        keywords: "video led wall rigging mur",
    },
    Command {
        id: CommandId::OpenNetwork,
        label: fr!("Ouvrir R\u{e9}seau"),
        description: fr!("Liste IP par r\u{e9}seau."),
        group: fr!("Aller \u{e0}"),
        keywords: "network reseau ip",
    },
    Command {
        id: CommandId::OpenDocumentation,
        label: fr!("Ouvrir Documentation"),
        description: fr!("Baies et liste de mat\u{e9}riel."),
        group: fr!("Aller \u{e0}"),
        keywords: "documentation racks baies gear list",
    },
    Command {
        id: CommandId::UndoRoute,
        label: fr!("Retirer le dernier c\u{e2}ble trac\u{e9}"),
        description: fr!("Annule le dernier trac\u{e9} du plan (comme Edition, Retirer)."),
        group: fr!("Parcours"),
        keywords: "undo annuler defaire retirer",
    },
    Command {
        id: CommandId::ShowShortcuts,
        label: fr!("Afficher les raccourcis clavier"),
        description: fr!("Liste des raccourcis, avec recherche."),
        group: fr!("Aide"),
        keywords: "shortcuts keyboard help aide raccourcis clavier touches",
    },
];

impl CommandId {
    pub fn as_str(self) -> &'static str {
        match self {
            CommandId::NewRoute => "new_route",
            CommandId::Calibrate => "calibrate",
            CommandId::Measure => "measure",
            CommandId::AssignCable => "assign_cable",
            CommandId::FrameRoute => "frame_route",
            CommandId::DuplicateRoute => "duplicate_route",
            CommandId::SplitRoute => "split_route",
            CommandId::MergeRoutes => "merge_routes",
            CommandId::FindCable => "find_cable",
            CommandId::FitDrawing => "fit_drawing",
            CommandId::OpenPlans => "open_plans",
            CommandId::OpenTakeoff => "open_takeoff",
            CommandId::OpenLibrary => "open_library",
            CommandId::OpenReports => "open_reports",
            CommandId::OpenSettings => "open_settings",
            CommandId::OpenProjects => "open_projects",
            CommandId::ImportDrawing => "import_drawing",
            CommandId::ImportPullSheet => "import_pull_sheet",
            CommandId::ExportSchedule => "export_schedule",
            CommandId::ValidateProject => "validate_project",
            CommandId::SaveProject => "save_project",
            CommandId::OpenOverview => "open_overview",
            CommandId::OpenEquipment => "open_equipment",
            CommandId::OpenSignalFlow => "open_signal_flow",
            CommandId::OpenVideoLed => "open_video_led",
            CommandId::OpenNetwork => "open_network",
            CommandId::OpenDocumentation => "open_documentation",
            CommandId::ShowShortcuts => "show_shortcuts",
            CommandId::UndoRoute => "undo_route",
        }
    }

    pub fn parse(s: &str) -> Option<CommandId> {
        CATALOG.iter().map(|c| c.id).find(|id| id.as_str() == s)
    }

    pub fn command(self) -> &'static Command {
        CATALOG
            .iter()
            .find(|c| c.id == self)
            .expect("every id is in the catalogue")
    }
}

/// All commands, in catalogue order.
pub fn catalog() -> &'static [Command] {
    CATALOG
}

/// What the palette knows about the screen when it opens.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteContext {
    pub project_open: bool,
    /// A drawing is open in the plan (tracing, calibrating, exporting).
    pub drawing_open: bool,
    /// The route selected on the plan or in the lists.
    pub selected_route: Option<String>,
    /// Cables ticked in the takeoff.
    pub ticked: usize,
    /// "Importer un dessin" has a handler (desktop build with a project).
    pub can_import: bool,
    /// A traced cable can be taken back (Edition menu, Ctrl+Z on the plan).
    pub can_undo: bool,
}

/// `Ok` when the command can run now; otherwise why not, in words.
pub fn availability(id: CommandId, ctx: &PaletteContext) -> Result<(), String> {
    let need_project = || {
        if ctx.project_open {
            Ok(())
        } else {
            Err(tr("Ouvrez ou cr\u{e9}ez un projet d'abord (Projets).").to_string())
        }
    };
    let need_drawing = || {
        need_project()?;
        if ctx.drawing_open {
            Ok(())
        } else {
            Err(tr("Importez un dessin dans le projet d'abord.").to_string())
        }
    };
    match id {
        CommandId::Measure
        | CommandId::DuplicateRoute
        | CommandId::SplitRoute
        | CommandId::MergeRoutes => Err(tr(NOT_BUILT).to_string()),
        CommandId::NewRoute | CommandId::Calibrate | CommandId::ExportSchedule => need_drawing(),
        CommandId::FitDrawing => {
            if ctx.drawing_open {
                Ok(())
            } else {
                Err(tr("Aucun dessin ouvert.").to_string())
            }
        }
        CommandId::FrameRoute => match &ctx.selected_route {
            Some(_) => Ok(()),
            None => {
                Err(tr("S\u{e9}lectionnez un parcours sur le plan ou dans la liste.").to_string())
            }
        },
        CommandId::AssignCable => {
            if ctx.selected_route.is_some() || ctx.ticked > 0 {
                Ok(())
            } else {
                Err(
                    tr("S\u{e9}lectionnez un parcours, ou cochez des c\u{e2}bles dans Takeoff.")
                        .to_string(),
                )
            }
        }
        CommandId::ImportDrawing => {
            need_project()?;
            if ctx.can_import {
                Ok(())
            } else {
                Err(tr("Import indisponible dans cette version.").to_string())
            }
        }
        CommandId::ImportPullSheet | CommandId::ValidateProject => need_project(),
        CommandId::SaveProject => {
            need_project()?;
            Err(tr(
                "Inutile : chaque modification est d\u{e9}j\u{e0} enregistr\u{e9}e dans le projet.",
            )
            .to_string())
        }
        CommandId::FindCable
        | CommandId::OpenPlans
        | CommandId::OpenTakeoff
        | CommandId::OpenLibrary
        | CommandId::OpenReports
        | CommandId::OpenSettings
        | CommandId::OpenProjects
        | CommandId::OpenOverview
        | CommandId::OpenEquipment
        | CommandId::OpenSignalFlow
        | CommandId::OpenVideoLed
        | CommandId::OpenNetwork
        | CommandId::OpenDocumentation
        | CommandId::ShowShortcuts => Ok(()),
        CommandId::UndoRoute => {
            if ctx.can_undo {
                Ok(())
            } else {
                Err(tr("Aucun c\u{e2}ble trac\u{e9} \u{e0} retirer.").to_string())
            }
        }
    }
}

/// A cable the palette can jump to (from the cable list).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CableHit {
    pub route_id: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub cable_type: Option<String>,
    /// False for a sheet line not traced yet (opens in Takeoff, not the plan).
    pub traced: bool,
}

/// One line of the palette.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteItem {
    Command {
        id: CommandId,
        /// `Err(reason)`: shown greyed with the reason, never run.
        available: Result<(), String>,
        recent: bool,
    },
    Cable(CableHit),
}

impl PaletteItem {
    pub fn runnable(&self) -> bool {
        match self {
            PaletteItem::Command { available, .. } => available.is_ok(),
            PaletteItem::Cable(_) => true,
        }
    }
}

/// Lowercase without French accents, for matching.
fn fold(s: &str) -> String {
    s.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'ç' => 'c',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

/// Match score of `query` in `text` (higher is better), `None` if absent.
/// Every query word must match: as a substring (best at a word start), or
/// as an in-order subsequence (weakest).
pub fn score(query: &str, text: &str) -> Option<u32> {
    let text = fold(text);
    let mut total = 0;
    for word in fold(query).split_whitespace() {
        total += if text.starts_with(word) {
            100
        } else if text.contains(&format!(" {word}")) || text.contains(&format!("-{word}")) {
            80
        } else if text.contains(word) {
            60
        } else {
            let mut rest = text.chars();
            word.chars().all(|c| rest.any(|t| t == c)).then_some(20)?
        };
    }
    Some(total)
}

/// Most cable hits shown for a query.
pub const MAX_CABLES: usize = 8;

/// The palette's lines for a query.
///
/// Empty query: recent commands (runnable ones) first, then the commands
/// for the current selection, then every other runnable command, then the
/// unavailable ones with their reason. With a query: matching commands and
/// cables by score; an exact cable id comes first.
pub fn results(
    query: &str,
    ctx: &PaletteContext,
    cables: &[CableHit],
    recent: &[CommandId],
) -> Vec<PaletteItem> {
    let item = |id: CommandId| PaletteItem::Command {
        id,
        available: availability(id, ctx),
        recent: recent.contains(&id),
    };
    let q = query.trim();
    if q.is_empty() {
        let mut out: Vec<PaletteItem> = recent
            .iter()
            .filter(|id| availability(**id, ctx).is_ok())
            .map(|id| item(*id))
            .collect();
        let listed = |out: &Vec<PaletteItem>, id: CommandId| {
            out.iter()
                .any(|i| matches!(i, PaletteItem::Command { id: x, .. } if *x == id))
        };
        if ctx.selected_route.is_some() {
            for id in [CommandId::FrameRoute, CommandId::AssignCable] {
                if !listed(&out, id) {
                    out.push(item(id));
                }
            }
        }
        for c in CATALOG.iter().filter(|c| availability(c.id, ctx).is_ok()) {
            if !listed(&out, c.id) {
                out.push(item(c.id));
            }
        }
        for c in CATALOG.iter().filter(|c| availability(c.id, ctx).is_err()) {
            out.push(item(c.id));
        }
        return out;
    }
    let mut scored: Vec<(u32, usize, PaletteItem)> = Vec::new();
    for (i, c) in CATALOG.iter().enumerate() {
        let hay = format!(
            "{} {} {} {} {} {}",
            c.label,
            tr(c.label),
            tr(c.group),
            c.keywords,
            c.description,
            tr(c.description)
        );
        let label_score = score(q, c.label).max(score(q, tr(c.label)));
        if let Some(s) = label_score.or_else(|| score(q, &hay).map(|s| s / 2)) {
            let it = item(c.id);
            let bonus =
                if it.runnable() { 10 } else { 0 } + if recent.contains(&c.id) { 5 } else { 0 };
            scored.push((s + bonus, i, it));
        }
    }
    let mut hits: Vec<(u32, usize, PaletteItem)> = cables
        .iter()
        .enumerate()
        .filter_map(|(i, h)| {
            let exact = fold(&h.route_id) == fold(q);
            let s = score(q, &h.route_id).map(|s| s + 20).or_else(|| {
                let hay = format!(
                    "{} {} {}",
                    h.from.as_deref().unwrap_or(""),
                    h.to.as_deref().unwrap_or(""),
                    h.cable_type.as_deref().unwrap_or("")
                );
                score(q, &hay)
            })?;
            Some((
                if exact { 1000 } else { s },
                1000 + i,
                PaletteItem::Cable(h.clone()),
            ))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.truncate(MAX_CABLES);
    scored.extend(hits);
    scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    scored.into_iter().map(|(_, _, it)| it).collect()
}

/// Most recent commands kept.
pub const MAX_RECENT: usize = 5;

/// The recent list after running `id` (most recent first, no duplicates).
pub fn push_recent(recent: &[CommandId], id: CommandId) -> Vec<CommandId> {
    let mut out = vec![id];
    out.extend(recent.iter().copied().filter(|r| *r != id));
    out.truncate(MAX_RECENT);
    out
}

/// Keys with a fixed meaning, listed after the keymap's in the palette's
/// reference list.
pub const FIXED_SHORTCUTS: &[(&str, &str)] = &[
    (fr!("Entr\u{e9}e"), fr!("Terminer le parcours")),
    (fr!("Retour arri\u{e8}re"), fr!("Retirer le dernier point")),
    (
        fr!("\u{c9}chap"),
        fr!("Annuler l'outil, d\u{e9}s\u{e9}lectionner"),
    ),
];

/// The palette's "Raccourcis clavier" list: every bound action (current
/// keys), then the fixed keys.
pub fn shortcut_list(km: &Keymap) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = Action::all()
        .into_iter()
        .filter(|a| !km.chords(*a).is_empty())
        .map(|a| (km.labels(a), a.label().to_string()))
        .collect();
    v.extend(
        FIXED_SHORTCUTS
            .iter()
            .map(|(k, w)| (tr(k).to_string(), tr(w).to_string())),
    );
    v
}

fn item_view(
    it: &PaletteItem,
    idx: usize,
    active: RwSignal<usize>,
    run: Callback<usize>,
    km: &Keymap,
) -> AnyView {
    let is_active = move || active.get() == idx;
    match it {
        PaletteItem::Command {
            id,
            available,
            recent,
        } => {
            let c = id.command();
            let (detail, disabled) = match available {
                Ok(()) => (tr(c.description).to_string(), false),
                Err(why) => (why.clone(), true),
            };
            let shortcut = km
                .label(Action::Command(*id))
                .map(|k| view! { <kbd class="pal-key">{k}</kbd> });
            let tag = recent.then(|| view! { <span class="pal-tag">{tr("r\u{e9}cent")}</span> });
            view! {
                <li role="option" id=format!("pal-opt-{idx}") class="pal-item" class:active=is_active
                    class:disabled=disabled aria-selected=move || is_active().to_string()
                    aria-disabled=disabled.to_string() data-testid="palette-item" data-command=id.as_str()
                    on:mousemove=move |_| active.set(idx)
                    on:mousedown=move |ev| { ev.prevent_default(); run.run(idx) }>
                    <span class="pal-group">{tr(c.group)}</span>
                    <span class="pal-main">
                        <span class="pal-label">{tr(c.label)}</span>
                        <span class="pal-desc">{detail}</span>
                    </span>
                    {tag}
                    {shortcut}
                </li>
            }
            .into_any()
        }
        PaletteItem::Cable(h) => {
            let ends = format!(
                "{} \u{2192} {}",
                h.from.as_deref().unwrap_or("?"),
                h.to.as_deref().unwrap_or("?")
            );
            let detail = match (&h.cable_type, h.traced) {
                (Some(t), true) => format!("{ends} \u{b7} {t} \u{b7} {}", tr("ouvrir sur le plan")),
                (None, true) => format!(
                    "{ends} \u{b7} {} \u{b7} {}",
                    tr("sans type"),
                    tr("ouvrir sur le plan")
                ),
                (_, false) => format!(
                    "{ends} \u{b7} {} \u{b7} {}",
                    tr("non trac\u{e9}"),
                    tr("ouvrir dans Takeoff")
                ),
            };
            view! {
                <li role="option" id=format!("pal-opt-{idx}") class="pal-item" class:active=is_active
                    aria-selected=move || is_active().to_string() data-testid="palette-item"
                    data-cable=h.route_id.clone()
                    on:mousemove=move |_| active.set(idx)
                    on:mousedown=move |ev| { ev.prevent_default(); run.run(idx) }>
                    <span class="pal-group">{tr("C\u{e2}ble")}</span>
                    <span class="pal-main">
                        <span class="pal-label mono">{h.route_id.clone()}</span>
                        <span class="pal-desc">{detail}</span>
                    </span>
                </li>
            }
            .into_any()
        }
    }
}

/// The palette overlay. `open`: shown; `ctx`: read when it opens and as it
/// changes; `cables`: the cable list; `recent`: recent command ids;
/// `on_run`: runs a runnable item (the palette closes first).
#[component]
pub fn CommandPalette(
    open: RwSignal<bool>,
    ctx: Signal<PaletteContext>,
    cables: Signal<Vec<CableHit>>,
    recent: RwSignal<Vec<CommandId>>,
    on_run: Callback<PaletteItem>,
    /// Text typed so far (kept while open; cleared on close).
    #[prop(optional)]
    query: Option<RwSignal<String>>,
    /// Current shortcuts (chips and the reference list). Defaults to the
    /// built-in keys.
    #[prop(optional)]
    keymap: Option<Signal<Keymap>>,
) -> impl IntoView {
    let keymap = keymap.unwrap_or_else(|| Signal::stored(Keymap::default()));
    let query = query.unwrap_or_else(|| RwSignal::new(String::new()));
    let active = RwSignal::new(0usize);
    let input_ref = NodeRef::<leptos::html::Input>::new();
    let items = Memo::new(move |_| {
        ctx.with(|c| cables.with(|h| recent.with(|r| results(&query.get(), c, h, r))))
    });
    let close = move || {
        open.set(false);
        query.set(String::new());
        active.set(0);
    };
    let run = Callback::new(move |idx: usize| {
        let Some(it) = items.with_untracked(|v| v.get(idx).cloned()) else {
            return;
        };
        if !it.runnable() {
            return;
        }
        if let PaletteItem::Command { id, .. } = &it {
            recent.update(|r| *r = push_recent(r, *id));
        }
        close();
        on_run.run(it);
    });
    let step = move |delta: isize| {
        let n = items.with_untracked(Vec::len);
        if n == 0 {
            return;
        }
        let i = (active.get_untracked() as isize + delta).rem_euclid(n as isize);
        active.set(i as usize);
        #[cfg(target_arch = "wasm32")]
        if let Some(el) = leptos::web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.get_element_by_id(&format!("pal-opt-{i}")))
        {
            el.scroll_into_view_with_bool(false);
        }
    };
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        match ev.key().as_str() {
            "ArrowDown" => step(1),
            "ArrowUp" => step(-1),
            "Enter" => run.run(active.get_untracked()),
            "Escape" => close(),
            _ => return,
        }
        ev.prevent_default();
        ev.stop_propagation();
    };
    // Focus the search box each time the palette opens.
    #[cfg(target_arch = "wasm32")]
    Effect::new(move |_| {
        if open.get() {
            set_timeout(
                move || {
                    if let Some(i) = input_ref.get_untracked() {
                        let _ = i.focus();
                    }
                },
                std::time::Duration::ZERO,
            );
        }
    });
    let list = move || {
        let v = items.get();
        if v.is_empty() {
            return view! { <li class="pal-empty" data-testid="palette-empty">{tr("Aucune commande ni aucun c\u{e2}ble ne correspond.")}</li> }.into_any();
        }
        v.iter()
            .enumerate()
            .map(|(i, it)| keymap.with(|km| item_view(it, i, active, run, km)))
            .collect_view()
            .into_any()
    };
    let keys = move || {
        keymap.with(|km| {
            shortcut_list(km)
                .into_iter()
                .map(|(k, what)| view! { <li><kbd class="pal-key">{k}</kbd>" "{what}</li> })
                .collect_view()
        })
    };
    view! {
        <div class="pal-backdrop" class:hidden=move || !open.get() data-testid="palette"
            on:mousedown=move |_| close()>
            <div class="pal" role="dialog" aria-modal="true" aria-label=tr("Palette de commandes")
                on:mousedown=|ev| ev.stop_propagation()>
                <div class="pal-search">
                    {icons::search()}
                    <input type="text" node_ref=input_ref data-testid="palette-input"
                        role="combobox" aria-expanded="true" aria-controls="pal-list"
                        aria-activedescendant=move || format!("pal-opt-{}", active.get())
                        placeholder=tr("Commande, n\u{b0} de c\u{e2}ble, \u{e9}quipement\u{2026}")
                        autocomplete="off" spellcheck="false"
                        prop:value=move || query.get()
                        on:input=move |ev| {
                            // Each new query starts on its best match.
                            query.set(event_target_value(&ev));
                            active.set(0);
                        }
                        on:keydown=on_key />
                    <kbd class="pal-key">{tr("\u{c9}chap")}</kbd>
                </div>
                <ul class="pal-list" id="pal-list" role="listbox" data-testid="palette-list">{list}</ul>
                <details class="pal-keys" data-testid="palette-shortcuts">
                    <summary>{tr("Raccourcis clavier")}</summary>
                    <ul>{keys}</ul>
                </details>
                <p class="pal-foot muted small">{tr("\u{2191}\u{2193} choisir \u{b7} Entr\u{e9}e ex\u{e9}cuter \u{b7} \u{c9}chap fermer")}</p>
            </div>
        </div>
    }
}
