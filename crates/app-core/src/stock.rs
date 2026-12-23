//! Stock catalogue (the whole product export) in the app layer. Same staged flow as the
//! equipment import: stage, accept or skip, apply in one transaction, nothing deleted.
//! The export is read as data only; `Owned` is display information and never enters a
//! calculation. Errors are French.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::equipment::EquipmentApplyDto;
use cablepath_app_dto::stock::*;
use cablepath_inventory::{CatalogItem, CatalogOp, diff_catalog, parse_catalog};
use cablepath_project_store::{
    EquipmentError, ImportBatch, SourcePolicy, StagedRow, StagedStatus, StockRecord,
};
use std::collections::BTreeSet;
use std::path::Path;

const MAX_CSV: u64 = 32 * 1024 * 1024;
/// Rows listed for review; the rest are decided with "Tout accepter" or "Tout ignorer".
const ROWS_SHOWN: usize = 300;

fn rules(m: impl Into<String>) -> AppError {
    AppError::Rules(m.into())
}

fn eq_err(e: EquipmentError) -> AppError {
    match e {
        EquipmentError::Store(s) => AppError::from(s),
        EquipmentError::Undecided(n) => rules(format!(
            "{n} ligne(s) attendent encore une décision : acceptez ou ignorez chacune avant d'appliquer"
        )),
        EquipmentError::Stale { type_id, .. } => rules(format!(
            "{type_id} a changé depuis la mise en attente : refaites l'import (rien n'a été écrit)"
        )),
        EquipmentError::BatchExists(_) => {
            rules("cet import existe déjà : attendez une seconde et recommencez")
        }
        EquipmentError::NotStaged(_) => rules("cet import n'attend plus de décision"),
        other => rules(other.to_string()),
    }
}

fn item(rec: &StockRecord) -> Result<CatalogItem, AppError> {
    serde_json::from_str(&rec.data_json)
        .map_err(|e| rules(format!("fiche d'inventaire illisible : {e}")))
}

fn item_dto(rec: &StockRecord) -> Result<StockItemDto, AppError> {
    let i = item(rec)?;
    Ok(StockItemDto {
        id: rec.id.clone(),
        product_id: i.product_id,
        name: i.name,
        manufacturer: i.manufacturer,
        part_no: i.part_no,
        owned: i.owned,
        weight_g: i.weight_g,
        serialized: i.serialized,
        is_package: i.is_package,
        bin: i.bin,
        flags: i.flags,
        revision: rec.revision,
    })
}

impl ProjectWorkspace {
    /// Every stock item at its current revision.
    pub fn stock_catalogue(&self) -> Result<Vec<StockItemDto>, AppError> {
        self.store_ref()
            .list_stock()
            .map_err(AppError::from)?
            .iter()
            .map(item_dto)
            .collect()
    }

    /// Read a product export CSV and stage it against the catalogue. The original is copied into
    /// the project; the catalogue is not touched.
    pub fn stage_stock_csv(
        &mut self,
        path: &Path,
        at: &str,
    ) -> Result<StagedStockImportDto, AppError> {
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("csv"))
        {
            return Err(rules("fichier .csv attendu"));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            rules(format!(
                "fichier introuvable : {} (détail : {e})",
                path.display()
            ))
        })?;
        if !meta.is_file() || meta.len() > MAX_CSV {
            return Err(rules("fichier illisible ou trop gros (32 Mo au plus)"));
        }
        let bytes = crate::read_capped(path, MAX_CSV)
            .map_err(|e| rules(format!("lecture impossible (détail : {e})")))?;
        let cat = parse_catalog(&bytes).map_err(|e| rules(format!("fichier refusé : {e}")))?;

        let current = self.store_ref().list_stock().map_err(AppError::from)?;
        let stored: Vec<CatalogItem> = current.iter().map(item).collect::<Result<_, _>>()?;
        let revs: std::collections::BTreeMap<String, i64> =
            current.iter().map(|r| (r.id.clone(), r.revision)).collect();
        let (changes, _absent) = diff_catalog(&stored, &cat.items);

        let rows: Vec<StagedRow> = changes
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let id = format!("inv-{}", c.incoming.product_id);
                Ok(StagedRow {
                    position: i as i64,
                    op: match c.op {
                        CatalogOp::Add => "add",
                        CatalogOp::Changed => "changed",
                        CatalogOp::Unchanged => "unchanged",
                    }
                    .into(),
                    base_revision: revs.get(&id).copied(),
                    type_id: id,
                    manufacturer: c.incoming.manufacturer.clone().unwrap_or_default(),
                    name: c.incoming.name.clone(),
                    fixture_type_id: c.incoming.product_id.clone(),
                    source_sha256: cat.revision.clone(),
                    payload_json: serde_json::to_string(&c.incoming)
                        .map_err(|e| rules(e.to_string()))?,
                    diff_json: serde_json::to_string(&c.fields)
                        .map_err(|e| rules(e.to_string()))?,
                    decision: "pending".into(),
                })
            })
            .collect::<Result<_, AppError>>()?;

        self.store_mut()
            .register_source(path, SourcePolicy::Copy)
            .map_err(AppError::from)?;
        let digits: String = at.chars().filter(char::is_ascii_digit).collect();
        let batch = ImportBatch {
            id: format!(
                "stk-{digits}-{}",
                &cat.revision[4..cat.revision.len().min(12)]
            ),
            kind: "inventory-csv".into(),
            source_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            source_sha256: cat.revision.clone(),
            created_at: at.to_string(),
        };
        self.store_mut()
            .stage_stock_import(&batch, &rows)
            .map_err(eq_err)?;
        let mut dto = self.stock_staged_dto(&batch.id)?;
        if !cat.duplicate_ids.is_empty() {
            dto.notes.push(format!(
                "{} identifiant(s) en double dans le fichier : seule la première ligne est gardée",
                cat.duplicate_ids.len()
            ));
        }
        Ok(dto)
    }

    pub fn pending_stock_import(&self) -> Result<Option<StagedStockImportDto>, AppError> {
        match self
            .store_ref()
            .pending_stock_batch()
            .map_err(AppError::from)?
        {
            Some(id) => self.stock_staged_dto(&id).map(Some),
            None => Ok(None),
        }
    }

    pub fn decide_stock_row(
        &mut self,
        batch: &str,
        position: i64,
        accept: bool,
    ) -> Result<StagedStockImportDto, AppError> {
        self.store_mut()
            .decide_staged_equipment_row(batch, position, accept)
            .map_err(eq_err)?;
        self.stock_staged_dto(batch)
    }

    /// Accept or skip every row that has something to accept.
    pub fn decide_stock_all(
        &mut self,
        batch: &str,
        accept: bool,
    ) -> Result<StagedStockImportDto, AppError> {
        let (_, status, rows) = self
            .store_ref()
            .staged_equipment_import(batch)
            .map_err(eq_err)?;
        if status != StagedStatus::Staged {
            return Err(rules("cet import n'attend plus de décision"));
        }
        for r in rows.iter().filter(|r| r.op != "unchanged") {
            self.store_mut()
                .decide_staged_equipment_row(batch, r.position, accept)
                .map_err(eq_err)?;
        }
        self.stock_staged_dto(batch)
    }

    pub fn apply_stock_import(
        &mut self,
        batch: &str,
        at: &str,
    ) -> Result<EquipmentApplyDto, AppError> {
        let s = self
            .store_mut()
            .apply_staged_stock_import(batch, at)
            .map_err(eq_err)?;
        Ok(EquipmentApplyDto {
            added: s.added,
            revised: s.revised,
            skipped: s.skipped,
        })
    }

    pub fn discard_stock_import(&mut self, batch: &str, at: &str) -> Result<(), AppError> {
        self.store_mut()
            .discard_staged_equipment_import(batch, at)
            .map_err(eq_err)
    }

    fn stock_staged_dto(&self, batch_id: &str) -> Result<StagedStockImportDto, AppError> {
        let (batch, status, rows) = self
            .store_ref()
            .staged_equipment_import(batch_id)
            .map_err(eq_err)?;
        let in_file: BTreeSet<&str> = rows.iter().map(|r| r.type_id.as_str()).collect();
        let absent = self
            .store_ref()
            .list_stock()
            .map_err(AppError::from)?
            .iter()
            .filter(|r| !in_file.contains(r.id.as_str()))
            .count();
        let mut dto = StagedStockImportDto {
            batch_id: batch.id,
            source_name: batch.source_name,
            source_sha256: batch.source_sha256,
            status: match status {
                StagedStatus::Staged => "staged",
                StagedStatus::Applied => "applied",
                StagedStatus::Discarded => "discarded",
            }
            .into(),
            absent,
            ..Default::default()
        };
        let mut shown = Vec::new();
        for r in &rows {
            let it: CatalogItem = serde_json::from_str(&r.payload_json)
                .map_err(|e| rules(format!("fiche d'import illisible : {e}")))?;
            if it.owned < 0 {
                dto.negative += 1;
            }
            match r.op.as_str() {
                "add" => dto.added += 1,
                "changed" => dto.changed += 1,
                _ => dto.unchanged += 1,
            }
            if r.decision == "pending" {
                dto.pending += 1;
            }
            if r.op != "unchanged" && shown.len() < ROWS_SHOWN {
                shown.push(StagedStockRowDto {
                    position: r.position,
                    op: r.op.clone(),
                    product_id: it.product_id,
                    name: it.name,
                    owned: it.owned,
                    decision: r.decision.clone(),
                    changed_fields: serde_json::from_str(&r.diff_json).unwrap_or_default(),
                });
            }
        }
        dto.rows_shown = shown.len();
        dto.rows = shown;
        if dto.negative > 0 {
            dto.notes.push(format!(
                "{} produit(s) avec une quantité négative : gardés tels quels, jamais corrigés",
                dto.negative
            ));
        }
        if dto.absent > 0 {
            dto.notes.push(format!(
                "{} produit(s) du catalogue absents de ce fichier : conservés, rien n'est supprimé",
                dto.absent
            ));
        }
        Ok(dto)
    }
}
