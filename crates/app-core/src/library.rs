//! The project's cable library (spec §8): cable types with their standard
//! lengths, saved in the project (migration 8). A route's cable type names
//! a library type or, as before the library existed, an inventory family.
//!
//! Where the standard lengths of a type come from is explicit:
//! - `own`: the type's own list, typed by the operator (catalog revision
//!   `LIB-<type id>-r<revision>`);
//! - `inventory`: the applied inventory's family of the same name (catalog
//!   revision `INV-…/<family>`), so the crew's real stock is used.
//!
//! Nothing here measures a route. Lengths are parsed with the project's
//! measurement settings and refused when not exact (never rounded).

use crate::AppError;
use cablepath_app_dto::{CableTypeDto, CableTypeInputDto};
use cablepath_domain::measure::MeasurementSettings;
use cablepath_domain::{Length, MAX_EXACT_UM, StockCatalog};
use cablepath_inventory::Inventory;
use cablepath_project_store::{CableTypeRecord, StockSource};

/// Default display colour of a new type (the app's cyan).
pub const DEFAULT_COLOR: &str = "#22d3ee";
const MAX_NAME: usize = 60;
const MAX_TEXT: usize = 200;

fn lib_error(m: impl Into<String>) -> AppError {
    AppError::Plan(m.into())
}

/// The cable types of a project and the next `CT-nnn` number.
#[derive(Clone, Debug, Default)]
pub struct CableLibrary {
    types: Vec<CableTypeRecord>,
    next_number: u32,
}

/// Whether two cable-type names are the same name: trimmed and compared
/// ignoring case for every script (« É » = « é »), the same rule the form,
/// a library file and a route's cable type all use.
pub fn names_match(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// A colour as `#rrggbb` (lower case), or `None` when malformed.
pub fn normalize_color(c: &str) -> Option<String> {
    let c = c.trim().to_ascii_lowercase();
    let hex = c.strip_prefix('#')?;
    (hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit())).then_some(c)
}

/// Standard lengths typed as text, separated by `;` or line breaks (a
/// comma can be a decimal separator). Each is parsed with the project's
/// settings and must be exact and positive. Sorted, duplicates removed.
pub fn parse_lengths(text: &str, settings: &MeasurementSettings) -> Result<Vec<i64>, AppError> {
    let mut out = Vec::new();
    for part in text
        .split([';', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let p = settings
            .parse(part)
            .map_err(|e| lib_error(format!("longueur « {part} » : {e}")))?;
        if !p.exact {
            return Err(lib_error(format!(
                "longueur « {part} » : pas un nombre entier de micromètres, précisez-la"
            )));
        }
        let um = p.length.um();
        if um <= 0 || um > MAX_EXACT_UM {
            return Err(lib_error(format!("longueur « {part} » hors limites")));
        }
        out.push(um);
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

/// Lengths given exactly in micrometres (a library file's `longueurs_um`
/// column): positive, within the exact range, sorted, duplicates removed.
pub fn checked_lengths(um: &[i64]) -> Result<Vec<i64>, AppError> {
    if let Some(bad) = um.iter().find(|&&u| u <= 0 || u > MAX_EXACT_UM) {
        return Err(lib_error(format!("longueur {bad} µm hors limites")));
    }
    let mut out = um.to_vec();
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

fn check_text(label: &str, v: &str, max: usize) -> Result<String, AppError> {
    let v = v.trim();
    if v.chars().count() > max {
        return Err(lib_error(format!(
            "{label} trop long ({max} caractères au plus)"
        )));
    }
    Ok(v.to_string())
}

impl CableLibrary {
    pub fn new() -> Self {
        CableLibrary {
            types: Vec::new(),
            next_number: 1,
        }
    }

    /// The saved library (opening a project).
    pub fn restore(types: Vec<CableTypeRecord>, next_number: u32) -> Self {
        CableLibrary {
            types,
            next_number: next_number.max(1),
        }
    }

    pub fn types(&self) -> &[CableTypeRecord] {
        &self.types
    }

    pub fn next_number(&self) -> u32 {
        self.next_number
    }

    /// The type named `name`, ignoring case.
    pub fn find(&self, name: &str) -> Option<&CableTypeRecord> {
        find(&self.types, name)
    }

    fn by_id(&self, type_id: &str) -> Result<usize, AppError> {
        self.types
            .iter()
            .position(|t| t.type_id == type_id)
            .ok_or_else(|| lib_error(format!("type de câble inconnu : {type_id}")))
    }

    /// Check an input and build the record fields (id and revision aside).
    fn build(
        &self,
        input: &CableTypeInputDto,
        settings: &MeasurementSettings,
        except: Option<&str>,
        exact_lengths: Option<&[i64]>,
    ) -> Result<CableTypeRecord, AppError> {
        let name = check_text("nom", &input.name, MAX_NAME)?;
        if name.is_empty() {
            return Err(lib_error("nom requis"));
        }
        if self
            .types
            .iter()
            .any(|t| names_match(&t.name, &name) && Some(t.type_id.as_str()) != except)
        {
            return Err(lib_error(format!(
                "un type de câble « {name} » existe déjà"
            )));
        }
        let stock = StockSource::from_code(&input.stock)
            .ok_or_else(|| lib_error(format!("source des longueurs inconnue : {}", input.stock)))?;
        let lengths_um = match stock {
            StockSource::Own => {
                let l = match exact_lengths {
                    Some(um) => checked_lengths(um)?,
                    None => parse_lengths(&input.lengths, settings)?,
                };
                if l.is_empty() {
                    return Err(lib_error(
                        "indiquez au moins une longueur standard (séparées par ;)",
                    ));
                }
                l
            }
            StockSource::Inventory => Vec::new(),
        };
        let color = if input.color.trim().is_empty() {
            DEFAULT_COLOR.to_string()
        } else {
            normalize_color(&input.color).ok_or_else(|| {
                lib_error(format!("couleur « {} » : attendu #rrggbb", input.color))
            })?
        };
        if !(1..=999).contains(&input.default_quantity) {
            return Err(lib_error("quantité par défaut : de 1 à 999"));
        }
        Ok(CableTypeRecord {
            type_id: String::new(),
            name,
            category: check_text("catégorie", &input.category, MAX_NAME)?,
            manufacturer: check_text("fabricant", &input.manufacturer, MAX_NAME)?,
            part_number: check_text("référence", &input.part_number, MAX_NAME)?,
            description: check_text("description", &input.description, MAX_TEXT)?,
            connector: check_text("connecteur", &input.connector, MAX_NAME)?,
            color,
            default_quantity: input.default_quantity,
            notes: check_text("notes", &input.notes, MAX_TEXT)?,
            stock,
            lengths_um,
            archived: false,
            revision: 1,
        })
    }

    /// Add a type (`CT-nnn`, ids never reused). Returns its id.
    pub fn create(
        &mut self,
        input: &CableTypeInputDto,
        settings: &MeasurementSettings,
    ) -> Result<String, AppError> {
        let mut t = self.build(input, settings, None, None)?;
        t.type_id = format!("CT-{:03}", self.next_number);
        let id = t.type_id.clone();
        self.types.push(t);
        self.next_number += 1;
        Ok(id)
    }

    /// Edit a type; its revision goes up. Returns the old name (routes
    /// using it follow a rename).
    pub fn update(
        &mut self,
        type_id: &str,
        input: &CableTypeInputDto,
        settings: &MeasurementSettings,
    ) -> Result<String, AppError> {
        let i = self.by_id(type_id)?;
        let mut t = self.build(input, settings, Some(type_id), None)?;
        let old = &self.types[i];
        t.type_id = old.type_id.clone();
        t.archived = old.archived;
        t.revision = old.revision + 1;
        let old_name = old.name.clone();
        self.types[i] = t;
        Ok(old_name)
    }

    /// Copy a type under a free name `<name> (copie)`, `(copie 2)`, ...
    pub fn duplicate(&mut self, type_id: &str) -> Result<String, AppError> {
        let i = self.by_id(type_id)?;
        let mut t = self.types[i].clone();
        let base = format!("{} (copie)", t.name);
        let mut name = base.clone();
        let mut n = 2;
        while self.find(&name).is_some() {
            name = format!("{} (copie {n})", t.name);
            n += 1;
        }
        t.name = name;
        t.type_id = format!("CT-{:03}", self.next_number);
        t.archived = false;
        t.revision = 1;
        let id = t.type_id.clone();
        self.types.push(t);
        self.next_number += 1;
        Ok(id)
    }

    /// Archive (hide from new assignments) or restore a type. Routes that
    /// already use it keep it and are still calculated.
    pub fn set_archived(&mut self, type_id: &str, archived: bool) -> Result<(), AppError> {
        let i = self.by_id(type_id)?;
        let t = &mut self.types[i];
        if t.archived != archived {
            t.archived = archived;
            t.revision += 1;
        }
        Ok(())
    }

    /// Merge rows of a library file, matched to existing types by name
    /// (ignoring case). A new name adds a type; a known name whose fields
    /// differ is updated (revision + 1); an identical one is left alone.
    /// Types absent from the file are kept: an import never deletes.
    /// All or nothing: any row error returns every error (`ligne N : ...`)
    /// and leaves the library unchanged.
    pub fn import(
        &mut self,
        rows: &[ImportRow],
        settings: &MeasurementSettings,
    ) -> Result<Vec<ImportOutcome>, Vec<String>> {
        let mut next = self.clone();
        let mut errors = Vec::new();
        let mut outcomes = Vec::new();
        let mut seen: Vec<(String, u32)> = Vec::new();
        for row in rows {
            let key = row.input.name.trim().to_lowercase(); // as `names_match`
            if let Some((_, first)) = seen.iter().find(|(k, _)| *k == key) {
                errors.push(format!(
                    "ligne {} : « {} » figure déjà à la ligne {first}",
                    row.line,
                    row.input.name.trim()
                ));
                continue;
            }
            seen.push((key, row.line));
            match next.import_row(row, settings) {
                Ok(o) => outcomes.push(o),
                Err(e) => errors.push(format!("ligne {} : {}", row.line, e)),
            }
        }
        if !errors.is_empty() {
            return Err(errors);
        }
        *self = next;
        Ok(outcomes)
    }

    fn import_row(
        &mut self,
        row: &ImportRow,
        settings: &MeasurementSettings,
    ) -> Result<ImportOutcome, AppError> {
        let existing = self.find(&row.input.name).map(|t| t.type_id.clone());
        let mut t = self.build(
            &row.input,
            settings,
            existing.as_deref(),
            row.lengths_um.as_deref(),
        )?;
        match existing {
            None => {
                t.type_id = format!("CT-{:03}", self.next_number);
                t.archived = row.archived.unwrap_or(false);
                self.next_number += 1;
                let o = ImportOutcome {
                    line: row.line,
                    type_id: t.type_id.clone(),
                    name: t.name.clone(),
                    change: ImportChange::Added,
                    fields: Vec::new(),
                };
                self.types.push(t);
                Ok(o)
            }
            Some(id) => {
                let i = self.by_id(&id)?;
                let old = &self.types[i];
                t.type_id = old.type_id.clone();
                t.archived = row.archived.unwrap_or(old.archived);
                t.revision = old.revision;
                let fields = changed_fields(old, &t);
                let change = if fields.is_empty() {
                    ImportChange::Unchanged
                } else {
                    t.revision += 1;
                    self.types[i] = t.clone();
                    ImportChange::Changed
                };
                Ok(ImportOutcome {
                    line: row.line,
                    type_id: id,
                    name: t.name,
                    change,
                    fields,
                })
            }
        }
    }

    /// The library types for the UI, with the lengths each one uses now.
    pub fn dtos(
        &self,
        inventory: Option<&Inventory>,
        used: &[Option<String>],
    ) -> Vec<CableTypeDto> {
        self.types
            .iter()
            .map(|t| {
                let cat = catalog(&self.types, inventory, &t.name);
                CableTypeDto {
                    type_id: t.type_id.clone(),
                    name: t.name.clone(),
                    category: t.category.clone(),
                    manufacturer: t.manufacturer.clone(),
                    part_number: t.part_number.clone(),
                    description: t.description.clone(),
                    connector: t.connector.clone(),
                    color: t.color.clone(),
                    default_quantity: t.default_quantity,
                    notes: t.notes.clone(),
                    stock: t.stock.code().to_string(),
                    lengths_um: cat
                        .as_ref()
                        .map(|c| c.lengths.iter().map(|l| l.um()).collect())
                        .unwrap_or_default(),
                    catalog_revision: cat.map(|c| c.revision),
                    archived: t.archived,
                    revision: t.revision,
                    routes: used
                        .iter()
                        .filter(|u| u.as_deref().is_some_and(|n| names_match(n, &t.name)))
                        .count() as u32,
                }
            })
            .collect()
    }
}

/// One row of a library file, ready to merge.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportRow {
    /// Line of the file the row starts on (for messages).
    pub line: u32,
    pub input: CableTypeInputDto,
    /// Exact lengths (`longueurs_um`); `None` parses `input.lengths`.
    pub lengths_um: Option<Vec<i64>>,
    /// `None` keeps an existing type's state (new types are active).
    pub archived: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportChange {
    Added,
    Changed,
    Unchanged,
}

impl ImportChange {
    pub fn code(self) -> &'static str {
        match self {
            ImportChange::Added => "added",
            ImportChange::Changed => "changed",
            ImportChange::Unchanged => "unchanged",
        }
    }
}

/// What an import does to one row.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportOutcome {
    pub line: u32,
    pub type_id: String,
    pub name: String,
    pub change: ImportChange,
    /// Labels of the fields that change (`Changed` only).
    pub fields: Vec<String>,
}

/// Labels of the fields that differ between two versions of a type.
fn changed_fields(a: &CableTypeRecord, b: &CableTypeRecord) -> Vec<String> {
    let mut out = Vec::new();
    let mut check = |label: &str, same: bool| {
        if !same {
            out.push(label.to_string());
        }
    };
    check("nom", a.name == b.name);
    check("catégorie", a.category == b.category);
    check("fabricant", a.manufacturer == b.manufacturer);
    check("référence", a.part_number == b.part_number);
    check("description", a.description == b.description);
    check("connecteur", a.connector == b.connector);
    check("couleur", a.color == b.color);
    check(
        "quantité par défaut",
        a.default_quantity == b.default_quantity,
    );
    check("notes", a.notes == b.notes);
    check("source des longueurs", a.stock == b.stock);
    check("longueurs", a.lengths_um == b.lengths_um);
    check("archivé", a.archived == b.archived);
    out
}

fn find<'a>(types: &'a [CableTypeRecord], name: &str) -> Option<&'a CableTypeRecord> {
    types.iter().find(|t| names_match(&t.name, name))
}

/// The stock catalog for cable type `name`: a library type's own lengths
/// or its inventory family; otherwise (no library type) the inventory
/// family of that name, as before the library. `None` when there is none:
/// the route then stays unresolved (`STOCK_CATALOG_MISSING`).
pub fn catalog(
    types: &[CableTypeRecord],
    inventory: Option<&Inventory>,
    name: &str,
) -> Option<StockCatalog> {
    match find(types, name) {
        Some(t) if t.stock == StockSource::Own => Some(StockCatalog {
            revision: format!("LIB-{}-r{}", t.type_id, t.revision),
            lengths: t.lengths_um.iter().map(|&u| Length::from_um(u)).collect(),
        }),
        Some(t) => inventory.and_then(|inv| inv.catalog(&t.name)),
        None => inventory.and_then(|inv| inv.catalog(name)),
    }
}

/// The canonical name a route stores for `name`: the library type's name
/// (if active), else the inventory family's. `None` when unknown or the
/// type is archived (archived types are not assigned to more routes).
pub fn assignable(
    types: &[CableTypeRecord],
    inventory: Option<&Inventory>,
    name: &str,
) -> Option<String> {
    match find(types, name) {
        Some(t) if !t.archived => Some(t.name.clone()),
        Some(_) => None,
        None => inventory
            .and_then(|inv| {
                inv.families
                    .iter()
                    .find(|f| f.name.eq_ignore_ascii_case(name.trim()))
            })
            .map(|f| f.name.to_string()),
    }
}

/// Connector shown for a route's cable type.
pub fn connector(
    types: &[CableTypeRecord],
    inventory: Option<&Inventory>,
    name: &str,
) -> Option<String> {
    match find(types, name) {
        Some(t) if !t.connector.is_empty() => Some(t.connector.clone()),
        _ => inventory
            .and_then(|inv| inv.family(name))
            .map(|f| f.connector.to_string()),
    }
}
