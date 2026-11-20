//! A project's working state, saved after every change: the registered
//! drawing, the routes traced on it (as picks, re-traced on open), each
//! cable line's type and notes, the applied stock inventory and the slack
//! policies. This is the "real" flow behind the desktop app:
//! open/create project -> import drawing -> trace -> inventory and slack ->
//! review -> export.
//!
//! Originals are registered with the project store (SHA-256, read-only copy
//! by default) and always read back from the registered copy, so a later
//! edit of the user's file cannot change a saved takeoff silently.

use crate::{AppError, InventoryState, PlanSession, ProjectSource, SlackSettings, snapshot};
use cablepath_app_dto::{
    ExportFormatDto, ExportResultDto, InventoryPreviewDto, SlackPolicyDto, SlackPolicyInputDto,
    UnrestoredRouteDto, WorkspaceStateDto,
};
use cablepath_export::ExportMeta;
use cablepath_project_store::{
    ProjectStore, SlackRecord, SourceCheck, SourcePolicy, TracedRecord, WorkspaceRecord,
};
use std::path::{Path, PathBuf};

pub struct ProjectWorkspace {
    dir: PathBuf,
    store: ProjectStore,
    drawing_source_id: Option<String>,
    drawing_name: Option<String>,
    inventory_source_id: Option<String>,
    /// Path of the inventory file last previewed (registered on apply).
    pending_inventory_path: Option<PathBuf>,
    inventory: InventoryState,
    slack: SlackSettings,
    plan: Option<PlanSession>,
    unrestored: Vec<(TracedRecord, String)>,
    notices: Vec<String>,
}

fn store_err(e: cablepath_project_store::StoreError) -> AppError {
    AppError::from(e)
}

/// Read a registered source after checking it still matches its SHA-256.
fn read_registered(store: &ProjectStore, id: &str) -> Result<(String, Vec<u8>), AppError> {
    let (source, path) = store.source_with_path(id).map_err(store_err)?;
    match store.verify_source(id).map_err(store_err)? {
        SourceCheck::Matches => {}
        SourceCheck::Missing => {
            return Err(AppError::Store(format!(
                "le fichier source {} ({}) est introuvable : {}",
                source.original_name,
                id,
                path.display()
            )));
        }
        SourceCheck::Changed { .. } => {
            return Err(AppError::Store(format!(
                "le fichier source {} ({}) a changé depuis son enregistrement ; réimportez-le",
                source.original_name, id
            )));
        }
    }
    let bytes = std::fs::read(&path).map_err(|e| {
        AppError::Store(format!(
            "lecture impossible : {} (détail : {e})",
            path.display()
        ))
    })?;
    Ok((source.original_name, bytes))
}

impl ProjectWorkspace {
    /// Create an empty `<name>.cablepath` project.
    pub fn create(path: &Path) -> Result<Self, AppError> {
        crate::check_project_path(path)?;
        let store = ProjectStore::create(path)?;
        Ok(Self::empty(path, store))
    }

    fn empty(path: &Path, store: ProjectStore) -> Self {
        ProjectWorkspace {
            dir: path.to_path_buf(),
            store,
            drawing_source_id: None,
            drawing_name: None,
            inventory_source_id: None,
            pending_inventory_path: None,
            inventory: InventoryState::new(),
            slack: SlackSettings::new(),
            plan: None,
            unrestored: Vec::new(),
            notices: Vec::new(),
        }
    }

    /// Open a project and rebuild its workspace. Problems with an original
    /// (missing, changed) or a route that no longer traces are reported in
    /// `notices` / `unrestored`; nothing is guessed or dropped.
    pub fn open(path: &Path) -> Result<Self, AppError> {
        crate::check_project_path(path)?;
        let store = ProjectStore::open(path)?;
        let saved = store.load_workspace()?;
        let mut ws = Self::empty(path, store);
        for r in &saved.slack {
            ws.slack.restore(r.family.clone(), r.policy.clone());
        }
        ws.inventory_source_id = saved.inventory_source_id.clone();
        if let Some(id) = &saved.inventory_source_id {
            match read_registered(&ws.store, id).and_then(|(_, bytes)| {
                ws.inventory.preview_bytes(&bytes)?;
                ws.inventory.apply()
            }) {
                Ok(_) => {}
                Err(e) => ws.notices.push(format!("inventaire non chargé : {e}")),
            }
        }
        ws.drawing_source_id = saved.drawing_source_id.clone();
        match &saved.drawing_source_id {
            Some(id) => match read_registered(&ws.store, id).and_then(|(name, bytes)| {
                let plan = cablepath_cad::parse_dxf(&bytes, &name)
                    .map_err(|e| AppError::Plan(e.to_string()))?;
                Ok((name, plan))
            }) {
                Ok((name, plan)) => {
                    ws.drawing_name = Some(name);
                    let mut session = PlanSession::from_plan(plan, false);
                    session.set_inventory(ws.inventory.applied().cloned());
                    session.set_slack_settings(ws.slack.clone());
                    ws.unrestored = session.restore(&saved.routes);
                    ws.plan = Some(session);
                }
                Err(e) => {
                    ws.notices.push(format!("plan non chargé : {e}"));
                    ws.unrestored = saved
                        .routes
                        .iter()
                        .map(|r| (r.clone(), "plan non chargé".to_string()))
                        .collect();
                }
            },
            None => {
                ws.unrestored = saved
                    .routes
                    .iter()
                    .map(|r| (r.clone(), "aucun plan importé".to_string()))
                    .collect();
            }
        }
        Ok(ws)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder name without `.cablepath`.
    pub fn name(&self) -> String {
        self.dir
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default()
    }

    pub fn plan(&self) -> Option<&PlanSession> {
        self.plan.as_ref()
    }

    fn plan_mut(&mut self) -> Result<&mut PlanSession, AppError> {
        self.plan
            .as_mut()
            .ok_or_else(|| AppError::Plan("aucun plan importé dans ce projet".to_string()))
    }

    fn record(&self) -> WorkspaceRecord {
        let mut routes = self
            .plan
            .as_ref()
            .map(PlanSession::records)
            .unwrap_or_default();
        routes.extend(self.unrestored.iter().map(|(r, _)| r.clone()));
        WorkspaceRecord {
            drawing_source_id: self.drawing_source_id.clone(),
            inventory_source_id: self.inventory_source_id.clone(),
            routes,
            slack: self
                .slack
                .iter()
                .map(|(family, policy)| SlackRecord {
                    family: family.clone(),
                    policy: policy.clone(),
                })
                .collect(),
        }
    }

    fn save(&mut self) -> Result<(), AppError> {
        let record = self.record();
        self.store.save_workspace(&record).map_err(|e| {
            AppError::Store(format!(
                "modification NON enregistrée : {}",
                AppError::from(e)
            ))
        })
    }

    /// Everything the project screen shows.
    pub fn state(&self) -> Result<WorkspaceStateDto, AppError> {
        Ok(WorkspaceStateDto {
            project_name: self.name(),
            project_path: self.dir.to_string_lossy().into_owned(),
            drawing_source_id: self.drawing_source_id.clone(),
            drawing_name: self.drawing_name.clone(),
            plan: self.plan.as_ref().map(PlanSession::state).transpose()?,
            inventory: self.inventory.status(),
            inventory_source_id: self.inventory_source_id.clone(),
            slack: self.slack.list(),
            unrestored: self
                .unrestored
                .iter()
                .map(|(r, reason)| UnrestoredRouteDto {
                    route_id: r.route_id.clone(),
                    picks: r.picks.clone(),
                    cable_type: r.cable_type.clone(),
                    reason: reason.clone(),
                })
                .collect(),
            notices: self.notices.clone(),
        })
    }

    /// Import (or replace) the project's drawing: the DXF is registered
    /// (read-only copy when `copy`), parsed from the registered file, and
    /// every existing route is traced again on it. Routes that no longer
    /// trace are kept as unrestored. On a parse error nothing changes.
    pub fn import_drawing(
        &mut self,
        path: &Path,
        copy: bool,
    ) -> Result<WorkspaceStateDto, AppError> {
        // Check the file the same way as opening a drawing (path, size, DXF).
        PlanSession::open_dxf(path)?;
        let policy = if copy {
            SourcePolicy::Copy
        } else {
            SourcePolicy::Link
        };
        let reg = self.store.register_source(path, policy)?;
        let (name, bytes) = read_registered(&self.store, &reg.source.id)?;
        let plan =
            cablepath_cad::parse_dxf(&bytes, &name).map_err(|e| AppError::Plan(e.to_string()))?;
        let mut records = self
            .plan
            .as_ref()
            .map(PlanSession::records)
            .unwrap_or_default();
        records.extend(self.unrestored.drain(..).map(|(r, _)| r));
        let mut session = PlanSession::from_plan(plan, false);
        session.set_inventory(self.inventory.applied().cloned());
        session.set_slack_settings(self.slack.clone());
        self.unrestored = session.restore(&records);
        self.plan = Some(session);
        self.drawing_source_id = Some(reg.source.id);
        self.drawing_name = Some(name);
        self.notices.clear();
        self.save()?;
        self.state()
    }

    /// Trace the next cable through the picked snap ids.
    pub fn trace(&mut self, picks: &[String]) -> Result<WorkspaceStateDto, AppError> {
        let reserved: Vec<String> = self
            .unrestored
            .iter()
            .map(|(r, _)| r.route_id.clone())
            .collect();
        let plan = self.plan_mut()?;
        let id = plan.next_route_id(&reserved);
        plan.trace_as(&id, picks)?;
        self.save()?;
        self.state()
    }

    pub fn undo_last(&mut self) -> Result<WorkspaceStateDto, AppError> {
        self.plan_mut()?.undo_last();
        self.save()?;
        self.state()
    }

    /// Remove one cable line (traced or unrestored).
    pub fn remove_route(&mut self, route_id: &str) -> Result<WorkspaceStateDto, AppError> {
        if let Some(i) = self
            .unrestored
            .iter()
            .position(|(r, _)| r.route_id == route_id)
        {
            self.unrestored.remove(i);
        } else {
            self.plan_mut()?.remove_route(route_id)?;
        }
        self.save()?;
        self.state()
    }

    pub fn set_route_cable_type(
        &mut self,
        route_id: &str,
        family: Option<&str>,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.plan_mut()?.set_route_cable_type(route_id, family)?;
        self.save()?;
        self.state()
    }

    pub fn set_route_notes(
        &mut self,
        route_id: &str,
        notes: &str,
    ) -> Result<WorkspaceStateDto, AppError> {
        self.plan_mut()?.set_route_notes(route_id, notes)?;
        self.save()?;
        self.state()
    }

    pub fn set_slack(&mut self, input: &SlackPolicyInputDto) -> Result<SlackPolicyDto, AppError> {
        let dto = self.slack.set(input)?;
        if let Some(plan) = self.plan.as_mut() {
            plan.set_slack_settings(self.slack.clone());
        }
        self.save()?;
        Ok(dto)
    }

    pub fn remove_slack(&mut self, family: Option<&str>) -> Result<WorkspaceStateDto, AppError> {
        self.slack.remove(family);
        if let Some(plan) = self.plan.as_mut() {
            plan.set_slack_settings(self.slack.clone());
        }
        self.save()?;
        self.state()
    }

    /// Stage an inventory CSV (nothing applied yet).
    pub fn preview_inventory(&mut self, path: &Path) -> Result<InventoryPreviewDto, AppError> {
        self.pending_inventory_path = None;
        let preview = self.inventory.preview_path(path)?;
        self.pending_inventory_path = Some(path.to_path_buf());
        Ok(preview)
    }

    /// Apply the staged inventory: the CSV is registered (read-only copy)
    /// so the project can be reopened with exactly the same stock.
    pub fn apply_inventory(&mut self) -> Result<WorkspaceStateDto, AppError> {
        let path = self.pending_inventory_path.clone().ok_or_else(|| {
            AppError::Inventory(
                "aucun aperçu à appliquer : prévisualisez d'abord un fichier".into(),
            )
        })?;
        let reg = self.store.register_source(&path, SourcePolicy::Copy)?;
        // The registered copy must be the file that was previewed.
        let (_, bytes) = read_registered(&self.store, &reg.source.id)?;
        let mut check = InventoryState::new();
        check.preview_bytes(&bytes)?;
        let registered = check.apply()?.revision;
        if self.inventory.pending_revision() != Some(registered) {
            self.cancel_inventory();
            return Err(AppError::Inventory(
                "le fichier a changé entre l'aperçu et l'application ; prévisualisez-le à nouveau"
                    .into(),
            ));
        }
        self.inventory.apply()?;
        self.pending_inventory_path = None;
        self.inventory_source_id = Some(reg.source.id);
        if let Some(plan) = self.plan.as_mut() {
            plan.set_inventory(self.inventory.applied().cloned());
        }
        self.save()?;
        self.state()
    }

    pub fn cancel_inventory(&mut self) {
        self.pending_inventory_path = None;
        self.inventory.cancel();
    }

    /// Write the takeoff to `<project>/exports/`. `generated_at` is the
    /// caller's clock (ISO `YYYY-MM-DDThh:mm:ss...`); the crate reads none.
    /// Unresolved cables are exported with empty lengths, never filled.
    pub fn export(
        &self,
        format: ExportFormatDto,
        generated_at: &str,
    ) -> Result<ExportResultDto, AppError> {
        let plan = self.plan.as_ref().ok_or_else(|| {
            AppError::Export("rien à exporter : importez un plan et tracez des câbles".into())
        })?;
        let snap = snapshot(plan as &dyn ProjectSource)?;
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: false,
            approved: false,
        };
        let (bytes, ext) = match format {
            ExportFormatDto::Csv => (cablepath_export::to_csv(&snap, &meta), "csv"),
            ExportFormatDto::Xlsx => (cablepath_export::to_xlsx(&snap, &meta), "xlsx"),
            ExportFormatDto::Pdf => (cablepath_export::to_pdf(&snap, &meta), "pdf"),
        };
        let bytes = bytes.map_err(|e| AppError::Export(format!("export impossible : {e:?}")))?;
        let stamp: String = generated_at
            .chars()
            .take(19)
            .filter(char::is_ascii_digit)
            .collect();
        let safe_name: String = self
            .name()
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let out_dir = self.dir.join("exports");
        let io =
            |e: std::io::Error| AppError::Export(format!("écriture impossible (détail : {e})"));
        std::fs::create_dir_all(&out_dir).map_err(io)?;
        let mut path = out_dir.join(format!("{safe_name}-takeoff-{stamp}.{ext}"));
        let mut n = 1;
        while path.exists() {
            path = out_dir.join(format!("{safe_name}-takeoff-{stamp}-{n}.{ext}"));
            n += 1;
        }
        // Write then rename, so a crash never leaves a half-written export.
        let tmp = path.with_extension(format!("{ext}.part"));
        std::fs::write(&tmp, &bytes).map_err(io)?;
        std::fs::rename(&tmp, &path).map_err(io)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: snap.summary.route_count,
            unresolved_count: snap.summary.unresolved_route_ids.len() as u32,
        })
    }
}
