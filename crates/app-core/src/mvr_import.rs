//! Read an `.mvr` scene into rows for the lighting patch (ADR-0013).
//!
//! Reading writes nothing to the patch: the original is copied into the project and the rows go
//! back to the screen, which plans them against the live patch and applies the accepted ones
//! (`cablepath_app_dto::mvr`). Fixture channels come from the GDTF file inside the archive, when
//! it is there and names the mode; otherwise the row stays without channels and is refused at
//! review, never guessed. Positions and matrices are not read here (ADR-0013 point 6).

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::mvr::{MvrPreviewDto, MvrRowDto};
use cablepath_gdtf::{read_gdtf, read_zip_entry_raw, slot_names};
use cablepath_mvr::{Kind, read_mvr};
use cablepath_project_store::SourcePolicy;
use std::collections::BTreeMap;
use std::path::Path;

/// Largest `.mvr` file read (the readers have their own tighter archive limits).
const MAX_MVR: u64 = 64 * 1024 * 1024;
/// Largest GDTF file read from inside an MVR.
const MAX_INNER_GDTF: u64 = 16 * 1024 * 1024;

fn rules(m: impl Into<String>) -> AppError {
    AppError::Rules(m.into())
}

/// Rows of an `.mvr` held in memory. `source_name` is only shown.
pub fn preview_from_bytes(bytes: &[u8], source_name: &str) -> Result<MvrPreviewDto, AppError> {
    let rig = read_mvr(bytes).map_err(|e| rules(format!("fichier .mvr refusé : {e}")))?;
    // One read per GDTF file, whatever the number of fixtures that use it.
    let mut gdtf: BTreeMap<String, Result<cablepath_gdtf::FixtureType, String>> = BTreeMap::new();
    let mut rows = Vec::new();
    let mut other_items = 0;
    for it in &rig.items {
        if it.kind != Kind::Fixture {
            other_items += 1;
            continue;
        }
        let mut notes = Vec::new();
        let valid: Vec<_> = it
            .addresses
            .iter()
            .filter(|a| a.universe.is_some() && a.slot.is_some())
            .collect();
        let (universe, slot) = valid.first().map_or((None, None), |a| (a.universe, a.slot));
        if valid.len() > 1 {
            notes.push(format!(
                "{} adresses : seule la première est importée",
                valid.len()
            ));
        }
        if valid.is_empty() {
            notes.push(if it.addresses.is_empty() {
                "aucune adresse dans le fichier".to_string()
            } else {
                "adresse illisible dans le fichier".to_string()
            });
        }
        let mut names = Vec::new();
        if it.gdtf_spec.is_empty() {
            notes.push("aucun fichier GDTF nommé".into());
        } else if it.gdtf_in_archive != Some(true) {
            notes.push(format!("{} n'est pas dans l'archive", it.gdtf_spec));
        } else {
            let ft = gdtf.entry(it.gdtf_spec.clone()).or_insert_with(|| {
                read_zip_entry_raw(bytes, &it.gdtf_spec, MAX_INNER_GDTF)
                    .map_err(|e| e.to_string())
                    .and_then(|z| read_gdtf(&z.data).map_err(|e| e.to_string()))
            });
            match ft {
                Err(e) => notes.push(format!("{} illisible : {e}", it.gdtf_spec)),
                Ok(ft) => match ft.modes.iter().find(|m| m.name == it.gdtf_mode) {
                    Some(m) => {
                        names = slot_names(m);
                        if names.is_empty() {
                            notes.push(format!("le mode {} n'a aucun canal", it.gdtf_mode));
                        }
                    }
                    None => notes.push(format!(
                        "le mode « {} » n'existe pas dans {}",
                        it.gdtf_mode, it.gdtf_spec
                    )),
                },
            }
        }
        rows.push(MvrRowDto {
            uuid: it.uuid.clone(),
            name: it.name.clone(),
            layer: it.layer.clone(),
            gdtf_spec: it.gdtf_spec.clone(),
            gdtf_mode: it.gdtf_mode.clone(),
            universe,
            slot,
            slot_names: names,
            notes,
        });
    }
    Ok(MvrPreviewDto {
        source_name: source_name.to_string(),
        source_sha256: rig.source_sha256,
        provider: rig.provider,
        rows,
        other_items,
        warnings: rig.warnings,
    })
}

impl ProjectWorkspace {
    /// Read an `.mvr` file. The original is copied into the project; the patch is not touched.
    pub fn read_mvr_scene(&mut self, path: &Path) -> Result<MvrPreviewDto, AppError> {
        if path
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("mvr"))
        {
            return Err(rules("fichier .mvr attendu"));
        }
        let meta = std::fs::metadata(path).map_err(|e| {
            rules(format!(
                "fichier introuvable : {} (détail : {e})",
                path.display()
            ))
        })?;
        if !meta.is_file() || meta.len() > MAX_MVR {
            return Err(rules("fichier .mvr illisible ou trop gros (64 Mo au plus)"));
        }
        let bytes = crate::read_capped(path, MAX_MVR)
            .map_err(|e| rules(format!("lecture impossible (détail : {e})")))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let preview = preview_from_bytes(&bytes, &name)?;
        self.store_mut()
            .register_source(path, SourcePolicy::Copy)
            .map_err(AppError::from)?;
        Ok(preview)
    }
}
