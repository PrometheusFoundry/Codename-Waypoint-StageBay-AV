//! The stock inventory in the app session: a staged import (preview, then
//! apply or cancel). The applied inventory lives in memory only ("en
//! mémoire"); saving it in the project store is a later migration. This file
//! only reads bytes and forwards them to `cablepath-inventory`; it adds no
//! calculation.

use crate::AppError;
use cablepath_app_dto::{InventoryPreviewDto, InventoryStatusDto};
use cablepath_inventory::{Inventory, parse};
use std::path::Path;

/// Largest inventory file read into memory.
pub const MAX_INVENTORY_BYTES: u64 = 16 * 1024 * 1024;

fn inv_error(e: impl std::fmt::Display) -> AppError {
    AppError::Inventory(e.to_string())
}

/// Applied and pending inventory. Nothing changes until `apply`.
#[derive(Debug, Default)]
pub struct InventoryState {
    applied: Option<Inventory>,
    pending: Option<Inventory>,
}

impl InventoryState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn applied(&self) -> Option<&Inventory> {
        self.applied.as_ref()
    }

    pub fn status(&self) -> Option<InventoryStatusDto> {
        self.applied
            .as_ref()
            .map(InventoryStatusDto::from_inventory)
    }

    /// Parse `bytes` and keep the result as the pending import. On error the
    /// previous pending import is dropped too (never a stale preview).
    pub fn preview_bytes(&mut self, bytes: &[u8]) -> Result<InventoryPreviewDto, AppError> {
        self.pending = None;
        let parsed = parse(bytes).map_err(inv_error)?;
        let dto = InventoryPreviewDto::build(self.applied.as_ref(), &parsed);
        self.pending = Some(parsed);
        Ok(dto)
    }

    /// Read an inventory CSV (read only, never copied or changed) and
    /// preview it. Needs an absolute local path to a `.csv` file of at most
    /// 16 MB.
    pub fn preview_path(&mut self, path: &Path) -> Result<InventoryPreviewDto, AppError> {
        self.pending = None;
        let shown = path.display().to_string();
        let text = path.to_string_lossy();
        let is_csv = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("csv"));
        let remote = text.starts_with(r"\\") || text.starts_with("//");
        if !path.is_absolute() || !is_csv || remote {
            return Err(AppError::Inventory(format!(
                "chemin refusé : indiquez le chemin absolu local d'un fichier .csv ({shown})"
            )));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            AppError::Inventory(format!("fichier introuvable : {shown} (détail : {e})"))
        })?;
        if !meta.is_file() {
            return Err(AppError::Inventory(format!(
                "ce n'est pas un fichier : {shown}"
            )));
        }
        if meta.len() > MAX_INVENTORY_BYTES {
            return Err(AppError::Inventory(format!(
                "fichier trop volumineux ({} Mo, limite {} Mo) : {shown}",
                meta.len() / (1024 * 1024),
                MAX_INVENTORY_BYTES / (1024 * 1024)
            )));
        }
        let bytes = std::fs::read(path).map_err(|e| {
            AppError::Inventory(format!("lecture impossible : {shown} (détail : {e})"))
        })?;
        self.preview_bytes(&bytes)
    }

    /// Make the pending import the applied inventory (all or nothing).
    /// Applying the same file again changes nothing.
    pub fn apply(&mut self) -> Result<InventoryStatusDto, AppError> {
        let next = self.pending.take().ok_or_else(|| {
            AppError::Inventory(
                "aucun aperçu à appliquer : prévisualisez d'abord un fichier".into(),
            )
        })?;
        let status = InventoryStatusDto::from_inventory(&next);
        self.applied = Some(next);
        Ok(status)
    }

    /// Revision of the staged (not yet applied) import, if any.
    pub fn pending_revision(&self) -> Option<String> {
        self.pending
            .as_ref()
            .map(|p| InventoryStatusDto::from_inventory(p).revision)
    }

    /// Drop the pending import.
    pub fn cancel(&mut self) {
        self.pending = None;
    }
}
