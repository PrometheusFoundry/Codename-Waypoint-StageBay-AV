//! Equipment library and its staged GDTF import in the app layer (ADR-0013).
//!
//! `stage_gdtf` reads a `.gdtf` file (data only, hardened reader), compares it with the library
//! and stores a staged batch; nothing reaches the library until rows are accepted and applied in
//! one transaction. Every call that changes a batch returns the whole batch. Errors are French.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::equipment::*;
use cablepath_equipment::{EquipmentType, Op, diff, duplicates, from_gdtf};
use cablepath_project_store::{
    EquipmentError, EquipmentRecord, ImportBatch, SourcePolicy, StagedRow, StagedStatus,
};
use std::collections::BTreeMap;
use std::path::Path;

/// Largest `.gdtf` file read (the reader has its own tighter archive limits).
const MAX_GDTF: u64 = 64 * 1024 * 1024;

fn rules(m: impl Into<String>) -> AppError {
    AppError::Rules(m.into())
}

fn eq_err(e: EquipmentError) -> AppError {
    match e {
        EquipmentError::Store(s) => AppError::from(s),
        EquipmentError::UnknownBatch(b) => rules(format!("import inconnu : {b}")),
        EquipmentError::BatchExists(_) => rules(
            "cet import existe déjà (même seconde, même fichier) : attendez une seconde et recommencez",
        ),
        EquipmentError::NotStaged(_) => rules("cet import n'attend plus de décision"),
        EquipmentError::UnknownRow(p) => rules(format!("ligne d'import inconnue : {p}")),
        EquipmentError::BadOp(o) => rules(format!("opération d'import inconnue : {o}")),
        EquipmentError::NothingToAccept(_) => {
            rules("cette ligne est identique à la bibliothèque : rien à accepter")
        }
        EquipmentError::Undecided(n) => rules(format!(
            "{n} ligne(s) attendent encore une décision : acceptez ou ignorez chacune avant d'appliquer"
        )),
        EquipmentError::AlreadyInLibrary(id) => rules(format!(
            "{id} est déjà dans la bibliothèque : refaites l'import"
        )),
        EquipmentError::Stale { type_id, .. } => rules(format!(
            "{type_id} a changé depuis la mise en attente : refaites l'import (rien n'a été écrit)"
        )),
    }
}

fn parse_type(json: &str) -> Result<EquipmentType, AppError> {
    serde_json::from_str(json).map_err(|e| rules(format!("fiche d'équipement illisible : {e}")))
}

fn type_dto(rec: &EquipmentRecord) -> Result<EquipmentTypeDto, AppError> {
    let t = parse_type(&rec.data_json)?;
    Ok(EquipmentTypeDto {
        id: rec.id.clone(),
        manufacturer: rec.manufacturer.clone(),
        name: rec.name.clone(),
        fixture_type_id: rec.fixture_type_id.clone(),
        revision: rec.revision,
        source_kind: rec.source_kind.clone(),
        applied_at: rec.applied_at.clone(),
        weight_g: t.weight_g,
        department: cablepath_equipment::inventory::department_of_type(&t).unwrap_or_default(),
        modes: t
            .modes
            .iter()
            .map(|m| (m.name.clone(), m.channel_count))
            .collect(),
        mode_slots: t
            .modes
            .iter()
            .map(|m| (m.name.clone(), m.slot_names.clone()))
            .collect(),
        warnings: t.warnings,
    })
}

fn op_text(op: Op) -> &'static str {
    match op {
        Op::Add => "add",
        Op::Changed => "changed",
        Op::Unchanged => "unchanged",
    }
}

fn status_text(s: StagedStatus) -> &'static str {
    match s {
        StagedStatus::Staged => "staged",
        StagedStatus::Applied => "applied",
        StagedStatus::Discarded => "discarded",
    }
}

impl ProjectWorkspace {
    /// Every equipment type at its current revision.
    pub fn equipment_library(&self) -> Result<Vec<EquipmentTypeDto>, AppError> {
        self.store_ref()
            .list_equipment()
            .map_err(AppError::from)?
            .iter()
            .map(type_dto)
            .collect()
    }

    /// Every revision of one type, oldest first.
    pub fn equipment_history(&self, type_id: &str) -> Result<Vec<EquipmentTypeDto>, AppError> {
        self.store_ref()
            .equipment_history(type_id)
            .map_err(AppError::from)?
            .iter()
            .map(type_dto)
            .collect()
    }

    /// Read a `.gdtf` file and stage it against the library. The original is copied into the
    /// project; the library is not touched. Returns the batch to review.
    pub fn stage_gdtf(
        &mut self,
        path: &Path,
        at: &str,
    ) -> Result<StagedEquipmentImportDto, AppError> {
        let is_csv = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        if !is_csv
            && path
                .extension()
                .is_none_or(|e| !e.eq_ignore_ascii_case("gdtf"))
        {
            return Err(rules("fichier .gdtf ou inventaire .csv attendu"));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            rules(format!(
                "fichier introuvable : {} (détail : {e})",
                path.display()
            ))
        })?;
        if !meta.is_file() || meta.len() > MAX_GDTF {
            return Err(rules(
                "fichier .gdtf illisible ou trop gros (64 Mo au plus)",
            ));
        }
        let bytes = crate::read_capped(path, MAX_GDTF)
            .map_err(|e| rules(format!("lecture impossible (détail : {e})")))?;
        let (incoming, mut file_notes) = if is_csv {
            cablepath_equipment::inventory::from_inventory_csv(&bytes)
                .map_err(|e| rules(format!("inventaire .csv refusé : {e}")))?
        } else {
            let ft = cablepath_gdtf::read_gdtf(&bytes)
                .map_err(|e| rules(format!("fichier .gdtf refusé : {e}")))?;
            (vec![from_gdtf(&ft)], Vec::new())
        };
        if incoming.is_empty() {
            return Err(rules("aucun équipement dans ce fichier"));
        }
        let dups = duplicates(&incoming);

        let current = self.store_ref().list_equipment().map_err(AppError::from)?;
        let stored: Vec<EquipmentType> = current
            .iter()
            .map(|r| parse_type(&r.data_json))
            .collect::<Result<_, _>>()?;
        let revs: BTreeMap<String, i64> =
            current.iter().map(|r| (r.id.clone(), r.revision)).collect();

        let rows: Vec<StagedRow> = diff(&stored, &incoming)
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let json = |v: &serde_json::Value| {
                    serde_json::to_string(v).map_err(|e| rules(e.to_string()))
                };
                Ok(StagedRow {
                    position: i as i64,
                    op: op_text(c.op).into(),
                    type_id: c.incoming.id.clone(),
                    manufacturer: c.incoming.manufacturer.clone(),
                    name: c.incoming.name.clone(),
                    fixture_type_id: c.incoming.fixture_type_id.clone(),
                    source_sha256: c.incoming.source_sha256.clone(),
                    base_revision: revs.get(&c.incoming.id).copied(),
                    payload_json: json(
                        &serde_json::to_value(&c.incoming).map_err(|e| rules(e.to_string()))?,
                    )?,
                    diff_json: json(&serde_json::json!(c.fields))?,
                    decision: "pending".into(),
                })
            })
            .collect::<Result<_, AppError>>()?;

        // Keep the original with the project before staging anything.
        self.store_mut()
            .register_source(path, SourcePolicy::Copy)
            .map_err(AppError::from)?;
        let digits: String = at.chars().filter(char::is_ascii_digit).collect();
        let sha = incoming[0].source_sha256.clone();
        let batch = ImportBatch {
            id: format!("imp-{digits}-{}", &sha[..sha.len().min(8)]),
            kind: if is_csv { "inventory" } else { "gdtf" }.into(),
            source_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            source_sha256: sha,
            created_at: at.to_string(),
        };
        self.store_mut()
            .stage_equipment_import(&batch, &rows)
            .map_err(eq_err)?;
        let mut dto = self.staged_dto(&batch.id)?;
        dto.notes.append(&mut file_notes);
        dto.notes.extend(
            dups.into_iter()
                .map(|d| format!("doublon dans le fichier : {d}")),
        );
        Ok(dto)
    }

    /// The batch still waiting for a decision, if any (a review resumes after a restart).
    pub fn pending_equipment_import(&self) -> Result<Option<StagedEquipmentImportDto>, AppError> {
        match self
            .store_ref()
            .pending_equipment_batch()
            .map_err(AppError::from)?
        {
            Some(id) => self.staged_dto(&id).map(Some),
            None => Ok(None),
        }
    }

    /// Accept or skip one row.
    pub fn decide_equipment_row(
        &mut self,
        batch_id: &str,
        position: i64,
        accept: bool,
    ) -> Result<StagedEquipmentImportDto, AppError> {
        self.store_mut()
            .decide_staged_equipment_row(batch_id, position, accept)
            .map_err(eq_err)?;
        self.staged_dto(batch_id)
    }

    /// Accept (or skip) every row that has something to accept.
    pub fn decide_equipment_all(
        &mut self,
        batch_id: &str,
        accept: bool,
    ) -> Result<StagedEquipmentImportDto, AppError> {
        let (_, status, rows) = self
            .store_ref()
            .staged_equipment_import(batch_id)
            .map_err(eq_err)?;
        if status != StagedStatus::Staged {
            return Err(rules("cet import n'attend plus de décision"));
        }
        for r in rows.iter().filter(|r| r.op != "unchanged") {
            self.store_mut()
                .decide_staged_equipment_row(batch_id, r.position, accept)
                .map_err(eq_err)?;
        }
        self.staged_dto(batch_id)
    }

    /// Write the accepted rows in one transaction.
    pub fn apply_equipment_import(
        &mut self,
        batch_id: &str,
        at: &str,
    ) -> Result<EquipmentApplyDto, AppError> {
        let s = self
            .store_mut()
            .apply_staged_equipment_import(batch_id, at)
            .map_err(eq_err)?;
        Ok(EquipmentApplyDto {
            added: s.added,
            revised: s.revised,
            skipped: s.skipped,
        })
    }

    /// Close a batch without writing anything to the library.
    pub fn discard_equipment_import(&mut self, batch_id: &str, at: &str) -> Result<(), AppError> {
        self.store_mut()
            .discard_staged_equipment_import(batch_id, at)
            .map_err(eq_err)
    }

    fn staged_dto(&self, batch_id: &str) -> Result<StagedEquipmentImportDto, AppError> {
        let (batch, status, rows) = self
            .store_ref()
            .staged_equipment_import(batch_id)
            .map_err(eq_err)?;
        let library: BTreeMap<String, EquipmentType> = self
            .store_ref()
            .list_equipment()
            .map_err(AppError::from)?
            .iter()
            .map(|r| parse_type(&r.data_json).map(|t| (r.id.clone(), t)))
            .collect::<Result<_, _>>()?;
        let mut notes = Vec::new();
        let mut out = Vec::new();
        for r in rows {
            let incoming = parse_type(&r.payload_json)?;
            let fields: Vec<String> = serde_json::from_str(&r.diff_json)
                .map_err(|e| rules(format!("différences illisibles : {e}")))?;
            let before_after = match library.get(&r.type_id) {
                Some(old) if r.op == "changed" => {
                    let (a, b) = (
                        serde_json::to_value(old).unwrap_or_default(),
                        serde_json::to_value(&incoming).unwrap_or_default(),
                    );
                    fields
                        .iter()
                        .map(|f| {
                            let show = |v: &serde_json::Value| {
                                v.get(f.as_str()).map(|x| x.to_string()).unwrap_or_default()
                            };
                            (f.clone(), show(&a), show(&b))
                        })
                        .collect()
                }
                _ => Vec::new(),
            };
            notes.extend(
                incoming
                    .warnings
                    .iter()
                    .map(|w| format!("{} : {w}", r.name)),
            );
            out.push(StagedEquipmentRowDto {
                position: r.position,
                op: r.op,
                type_id: r.type_id,
                manufacturer: r.manufacturer,
                name: r.name,
                decision: r.decision,
                base_revision: r.base_revision,
                changed_fields: fields,
                before_after,
                weight_g: incoming.weight_g,
                modes: incoming
                    .modes
                    .iter()
                    .map(|m| (m.name.clone(), m.channel_count))
                    .collect(),
                warnings: incoming.warnings,
            });
        }
        Ok(StagedEquipmentImportDto {
            batch_id: batch.id,
            source_name: batch.source_name,
            source_sha256: batch.source_sha256,
            status: status_text(status).into(),
            rows: out,
            notes,
        })
    }
}
