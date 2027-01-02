//! Application layer behind the desktop shell. Pure Rust: no Tauri, no I/O.
//! The Tauri commands delegate to a `ProjectSource`; the UI never sends
//! geometry or lengths, only a route id.

use cablepath_app_dto::{CalculationResultDto, ProjectSnapshotDto, SourceFileDto};
use cablepath_domain::*;
use serde::{Serialize, Serializer};

pub use cablepath_app_dto::RouteSummary;

pub mod audiolink;
pub mod avoffice_import;
pub mod checks;
pub mod diag;
pub mod diskcheck;
pub mod dmxout;
pub mod dmxwatch;
pub mod documentation;
pub mod equipment;
pub mod grouping;
pub mod history;
mod intake;
mod intake_bounds;
pub mod ndirecv;
pub mod ndiwatch;
pub use intake::sweep_intake_staging;
pub mod inventory;
pub mod library;
pub mod library_csv;
pub mod memory;
pub mod mvr_import;
pub mod package;
pub mod pdf_slides;
pub mod plan;
pub mod pptx_slides;
pub mod prefs;
pub mod reconcile;
pub mod remote_firewall;
pub mod rules;
pub mod scratch;
pub mod servernet;
pub mod showcontrol;
pub mod showfile;
pub mod speaker_remote;
pub mod stock;
pub mod validation;
pub mod workspace;
pub use inventory::InventoryState;
pub use library::CableLibrary;
pub use plan::PlanSession;
pub use rules::{Ceiling, SlackSettings};
pub use workspace::ProjectWorkspace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AppError {
    UnknownRoute(String),
    /// Project folders must be named `<name>.cablepath`.
    InvalidProjectPath(String),
    /// The project store refused or failed (message from the store).
    Store(String),
    /// A drawing could not be read or a path could not be traced.
    Plan(String),
    /// The stock inventory could not be read, previewed or applied.
    Inventory(String),
    /// A slack policy or another project rule was refused.
    Rules(String),
    /// An export could not be built or written.
    Export(String),
    /// An operator preference file (shortcuts) could not be read or saved.
    Prefs(String),
    /// The lighting network output refused or failed to send.
    Network(String),
}

/// Messages are French: they are shown as-is in the desktop UI. Operating
/// system and SQLite details stay in their original wording after "détail".
impl std::fmt::Display for AppError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AppError::UnknownRoute(id) => write!(f, "câble inconnu : {id}"),
            AppError::InvalidProjectPath(p) => write!(
                f,
                "chemin de projet refusé : il faut le chemin complet d'un dossier local (ex. C:\\Shows\\Alpha) ; .cablepath est ajouté s'il manque ({p})"
            ),
            AppError::Store(m)
            | AppError::Plan(m)
            | AppError::Inventory(m)
            | AppError::Rules(m)
            | AppError::Export(m)
            | AppError::Prefs(m)
            | AppError::Network(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AppError {}

/// Crosses the Tauri boundary as a plain message string.
impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub trait ProjectSource {
    /// Routes in a stable, deterministic order.
    fn list_routes(&self) -> Vec<RouteSummary>;
    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError>;
    /// Every route's core result, in `list_routes` order (positional, so
    /// duplicate route ids cannot be confused).
    fn calculate_all(&self) -> Vec<CalculationResult>;
}

/// One synthetic route with the rules and catalog it is calculated with.
pub struct SyntheticRoute {
    pub label: &'static str,
    pub route: Route,
    pub rules: Vec<RoutingRule>,
    pub catalog: StockCatalog,
}

/// In-memory project built from SYNTHETIC inputs only (the same inputs that
/// generate `apps/desktop-ui/fixtures/`). It is a stand-in until the SQLite
/// project store exists; none of it is real client data.
pub struct SyntheticProject {
    routes: Vec<SyntheticRoute>,
}

const M: i64 = 1_000_000;

fn measured(id: &str, um: i64) -> RouteSegment {
    RouteSegment {
        id: id.into(),
        source: SourceRef(format!("synthetic.dxf#{id}")),
        status: SegmentStatus::Measured(Length::from_um(um)),
    }
}

fn rule(id: &str, name: &str, kind: RuleKind, um: i64, approved: bool) -> RoutingRule {
    RoutingRule {
        id: id.into(),
        name: name.into(),
        kind,
        length: Length::from_um(um),
        approval: if approved {
            Approval::Approved {
                by: "TD".into(),
                date: "2026-10-24".into(),
            }
        } else {
            Approval::Pending
        },
        revision: 1,
    }
}

fn standard_catalog() -> StockCatalog {
    StockCatalog {
        revision: "CAT-2026-01".into(),
        lengths: [10, 15, 20, 25, 30, 50]
            .iter()
            .map(|m| Length::from_um(m * M))
            .collect(),
    }
}

impl SyntheticProject {
    pub fn new() -> Self {
        let r1 = SyntheticRoute {
            label: "SYNTHETIC: resolved route",
            route: Route {
                id: "R-001".into(),
                segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
            },
            rules: vec![
                rule(
                    "V1",
                    "Vertical rise",
                    RuleKind::VerticalTransition,
                    6 * M,
                    true,
                ),
                rule("SL1", "Slack", RuleKind::Slack, 1_500_000, true),
            ],
            catalog: standard_catalog(),
        };
        let r2 = SyntheticRoute {
            label: "SYNTHETIC: unmeasured segment",
            route: Route {
                id: "R-002".into(),
                segments: vec![
                    measured("S1", 12_400_000),
                    RouteSegment {
                        id: "S2".into(),
                        source: SourceRef("synthetic.dxf#S2".into()),
                        status: SegmentStatus::Unresolved {
                            reason: "spline not supported".into(),
                        },
                    },
                ],
            },
            rules: vec![
                rule(
                    "V1",
                    "Vertical rise",
                    RuleKind::VerticalTransition,
                    6 * M,
                    true,
                ),
                rule("AL1", "Pending allowance", RuleKind::Allowance, M, false),
            ],
            catalog: standard_catalog(),
        };
        let r3 = SyntheticRoute {
            label: "SYNTHETIC: invalid stock catalog",
            route: Route {
                id: "R-003".into(),
                segments: vec![measured("S1", 12_400_000), measured("S2", 6_000_000)],
            },
            rules: Vec::new(),
            catalog: StockCatalog {
                revision: "CAT-BAD".into(),
                lengths: vec![Length::from_um(0), Length::from_um(30 * M)],
            },
        };
        SyntheticProject {
            routes: vec![r1, r2, r3],
        }
    }

    /// The synthetic inputs, in stable order (used by the project-store tests).
    pub fn routes(&self) -> &[SyntheticRoute] {
        &self.routes
    }
}

impl Default for SyntheticProject {
    fn default() -> Self {
        Self::new()
    }
}

impl ProjectSource for SyntheticProject {
    fn list_routes(&self) -> Vec<RouteSummary> {
        self.routes
            .iter()
            .map(|r| RouteSummary {
                route_id: r.route.id.clone(),
                label: r.label.to_string(),
                synthetic: true,
                from: None,
                to: None,
                cable_type: None,
                connector: None,
                notes: String::new(),
                traced: true,
                sheet_length: None,
                drawing: None,
                department: None,
                route_type: None,
                section: None,
            })
            .collect()
    }

    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError> {
        let r = self
            .routes
            .iter()
            .find(|r| r.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))?;
        Ok(calculate_dto(&r.route, &r.rules, Some(&r.catalog)))
    }

    fn calculate_all(&self) -> Vec<CalculationResult> {
        self.routes
            .iter()
            .map(|r| calculate_domain(&r.route, &r.rules, Some(&r.catalog)))
            .collect()
    }
}

// --- Saved projects (SQLite project store) ---

use cablepath_project_store::{ProjectStore, SourceFile, SourcePolicy, StoreError, StoredRoute};
use std::path::Path;

fn calculate_domain(
    route: &Route,
    rules: &[RoutingRule],
    catalog: Option<&StockCatalog>,
) -> CalculationResult {
    calculate(&CalculationInput {
        route,
        rules,
        slack: None,
        catalog,
        policy: SelectionPolicy::SmallestAtLeastRequired,
    })
}

/// A traced route on a drawing: percentage slack for its cable type, and
/// "join the fewest cables" when it is longer than the longest stock length
/// (Mubeen's choice, ADR-0003).
fn calculate_traced(
    route: &Route,
    rise: Option<&RoutingRule>,
    slack: Option<&SlackPolicy>,
    catalog: Option<&StockCatalog>,
) -> CalculationResult {
    calculate(&CalculationInput {
        route,
        rules: rise.map_or(&[], std::slice::from_ref),
        slack,
        catalog,
        policy: SelectionPolicy::JoinFewest,
    })
}

fn calculate_dto(
    route: &Route,
    rules: &[RoutingRule],
    catalog: Option<&StockCatalog>,
) -> CalculationResultDto {
    CalculationResultDto::from(&calculate_domain(route, rules, catalog))
}

/// French message for each store failure (F9: stable wording in the UI).
fn store_message(e: &StoreError) -> String {
    match e {
        StoreError::NotFound(p) => format!("aucun projet à {}", p.display()),
        StoreError::AlreadyExists(p) => format!("{} existe déjà", p.display()),
        StoreError::NotAProject(p) => {
            format!(
                "{} n'est pas un projet CablePath (non modifié)",
                p.display()
            )
        }
        StoreError::ParentMissing(p) => format!("le dossier {} n'existe pas", p.display()),
        StoreError::SchemaTooNew { found, supported } => format!(
            "projet en version de schéma {found}, plus récente que celle prise en charge ({supported})"
        ),
        StoreError::Corrupt(m) => format!("données de projet corrompues (détail : {m})"),
        StoreError::Io(e) => format!("erreur de fichier (détail : {e})"),
        StoreError::Sqlite(e) => format!("erreur de base de données (détail : {e})"),
        StoreError::SourceNotAbsolute(p) => {
            format!(
                "fichier source refusé : chemin non absolu ({})",
                p.display()
            )
        }
        StoreError::SourceNotAFile(p) => {
            format!("fichier source introuvable ou non valide : {}", p.display())
        }
        StoreError::SourceInsideProject(p) => format!(
            "fichier source refusé : il se trouve dans le dossier du projet ({})",
            p.display()
        ),
        StoreError::UnknownSource(id) => format!("source inconnue : {id}"),
        StoreError::ShowFile(e) => showfile::write_error_fr(e),
    }
}

impl From<StoreError> for AppError {
    fn from(e: StoreError) -> Self {
        AppError::Store(store_message(&e))
    }
}

/// True for a network path (`\\server\share`, `//server/share`, or the
/// verbatim `\\?\UNC\` form) or a device path. A local drive path is not
/// remote, including the verbatim `\\?\C:\` form that `canonicalize()`
/// returns on Windows.
pub(crate) fn is_remote_path(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    match path.components().next() {
        // Prefixes only exist on Windows.
        Some(Component::Prefix(p)) => {
            !matches!(p.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_))
        }
        _ => {
            let text = path.to_string_lossy();
            text.starts_with(r"\\") || text.starts_with("//")
        }
    }
}

/// Project folders are always `<name>.cablepath`; anything else is refused
/// before the file system is touched.
/// Reads at most `max` bytes of `path`; a file that grew past `max` after
/// the size check (or a special file) is refused, never read whole.
pub(crate) fn read_capped(path: &Path, max: u64) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(max.saturating_add(1))
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "fichier plus gros que la limite",
        ));
    }
    Ok(bytes)
}

/// The path a new project is created at. The system's save window returns
/// the name as typed: on Windows an operator who types `Spectacle` gets no
/// extension. A project folder always ends in `.cablepath`, so the extension is
/// added when it is missing (`Spectacle` and `Show.v2` become `Spectacle.cablepath`
/// and `Show.v2.cablepath`). A name that already ends in it, in any letter
/// case, stays as typed. Pure text: nothing is read or created.
pub fn complete_new_project_path(path: &Path) -> std::path::PathBuf {
    let has_ext = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cablepath"));
    match path.file_name() {
        Some(name) if !has_ext => {
            let mut full = name.to_os_string();
            full.push(".cablepath");
            path.with_file_name(full)
        }
        _ => path.to_path_buf(),
    }
}

pub(crate) fn check_project_path(path: &Path) -> Result<(), AppError> {
    use std::path::Component;
    let text = path.to_string_lossy();
    let is_cablepath = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cablepath"));
    // Local and explicit only: no network shares (offline app), no verbatim
    // prefixes, no relative paths, no `..` hops.
    let remote_or_verbatim = text.starts_with(r"\\") || text.starts_with("//");
    let hops = path.components().any(|c| c == Component::ParentDir);
    if is_cablepath && path.is_absolute() && !remote_or_verbatim && !hops {
        Ok(())
    } else {
        Err(AppError::InvalidProjectPath(text.into_owned()))
    }
}

/// A project read from a saved `.cablepath` folder. Each route carries the
/// synthetic flag it was saved with (schema v2).
#[derive(Debug)]
pub struct StoreProject {
    routes: Vec<StoredRoute>,
}

impl ProjectSource for StoreProject {
    fn list_routes(&self) -> Vec<RouteSummary> {
        self.routes
            .iter()
            .map(|r| RouteSummary {
                route_id: r.route.id.clone(),
                label: r.label.clone(),
                synthetic: r.synthetic,
                from: None,
                to: None,
                cable_type: None,
                connector: None,
                notes: String::new(),
                traced: true,
                sheet_length: None,
                drawing: None,
                department: None,
                route_type: None,
                section: None,
            })
            .collect()
    }

    fn calculate_route(&self, route_id: &str) -> Result<CalculationResultDto, AppError> {
        let r = self
            .routes
            .iter()
            .find(|r| r.route.id == route_id)
            .ok_or_else(|| AppError::UnknownRoute(route_id.to_string()))?;
        Ok(calculate_dto(&r.route, &r.rules, r.catalog.as_ref()))
    }

    fn calculate_all(&self) -> Vec<CalculationResult> {
        self.routes
            .iter()
            .map(|r| calculate_domain(&r.route, &r.rules, r.catalog.as_ref()))
            .collect()
    }
}

/// Create an empty project folder.
pub fn create_project(path: &Path) -> Result<StoreProject, AppError> {
    check_project_path(path)?;
    ProjectStore::create(path)?;
    Ok(StoreProject { routes: Vec::new() })
}

/// Open an existing project folder and load its routes.
pub fn open_project(path: &Path) -> Result<StoreProject, AppError> {
    check_project_path(path)?;
    let routes = ProjectStore::open(path)?.load()?;
    Ok(StoreProject { routes })
}

/// Create a new project holding the SYNTHETIC demo routes.
pub fn save_synthetic_demo(path: &Path) -> Result<StoreProject, AppError> {
    check_project_path(path)?;
    let routes: Vec<StoredRoute> = SyntheticProject::new()
        .routes()
        .iter()
        .map(|r| StoredRoute {
            label: r.label.to_string(),
            route: r.route.clone(),
            rules: r.rules.clone(),
            catalog: Some(r.catalog.clone()),
            synthetic: true,
        })
        .collect();
    // `create` made this folder (it refuses existing paths), so a failure
    // after it removes only what this call created.
    let mut store = ProjectStore::create(path)?;
    let saved = store.save(&routes).and_then(|()| store.load());
    match saved {
        Ok(routes) => Ok(StoreProject { routes }),
        Err(e) => {
            drop(store);
            let _ = std::fs::remove_dir_all(path);
            Err(e.into())
        }
    }
}

/// Every route of `source` with its result, computed in one pass. The Tauri
/// commands return this so the UI never pairs one project's routes with
/// another project's results.
pub fn snapshot(source: &dyn ProjectSource) -> Result<ProjectSnapshotDto, AppError> {
    let routes = source.list_routes();
    let core = source.calculate_all();
    if core.len() != routes.len() {
        return Err(AppError::Store(format!(
            "{} résultats pour {} câbles",
            core.len(),
            routes.len()
        )));
    }
    let results = core.iter().map(CalculationResultDto::from).collect();
    let summary = (&summarize(&core)).into();
    Ok(ProjectSnapshotDto {
        routes,
        results,
        summary,
    })
}

// --- Source registration (M1.3) ---

fn source_dto(s: SourceFile, newly_registered: bool) -> SourceFileDto {
    SourceFileDto {
        id: s.id,
        sha256: s.sha256,
        original_name: s.original_name,
        original_path: s.original_path.to_string_lossy().into_owned(),
        policy: match s.policy {
            SourcePolicy::Copy => "copy",
            SourcePolicy::Link => "link",
        }
        .to_string(),
        stored_path: s.stored_path.map(|p| {
            p.components()
                .map(|c| c.as_os_str().to_string_lossy())
                .collect::<Vec<_>>()
                .join("/")
        }),
        media_type: s.media_type,
        size_bytes: s.size_bytes,
        registered_at: s.registered_at,
        newly_registered,
    }
}

/// Register an original with a project: SHA-256 recorded, the original
/// opened read-only and never modified. `copy` keeps a read-only copy in the
/// project folder; otherwise the file is linked in place.
pub fn register_source(project: &Path, file: &Path, copy: bool) -> Result<SourceFileDto, AppError> {
    check_project_path(project)?;
    let policy = if copy {
        SourcePolicy::Copy
    } else {
        SourcePolicy::Link
    };
    let reg = ProjectStore::open(project)?.register_source(file, policy)?;
    Ok(source_dto(reg.source, reg.newly_registered))
}

/// The project's registered sources, in registration order.
pub fn list_sources(project: &Path) -> Result<Vec<SourceFileDto>, AppError> {
    check_project_path(project)?;
    Ok(ProjectStore::open(project)?
        .sources()?
        .into_iter()
        .map(|s| source_dto(s, false))
        .collect())
}

#[cfg(test)]
mod remote_path_tests {
    use super::is_remote_path;
    use std::path::Path;

    #[test]
    fn network_paths_are_remote_and_local_paths_are_not() {
        assert!(is_remote_path(Path::new(r"\\server\share\inv.csv")));
        assert!(is_remote_path(Path::new("//server/share/inv.csv")));
        assert!(!is_remote_path(Path::new("/home/td/inv.csv")));
    }

    /// `canonicalize()` on Windows returns `\\?\C:\…`: still a local file.
    #[cfg(windows)]
    #[test]
    fn windows_verbatim_disk_is_local_and_verbatim_unc_is_remote() {
        assert!(!is_remote_path(Path::new(r"C:\Users\td\inv.csv")));
        assert!(!is_remote_path(Path::new(r"\\?\C:\Users\td\inv.csv")));
        assert!(is_remote_path(Path::new(r"\\?\UNC\server\share\inv.csv")));
        assert!(is_remote_path(Path::new(r"\\.\COM1")));
    }
}
