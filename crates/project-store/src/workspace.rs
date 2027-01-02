//! The drawing workspace of a project (migration 5): which registered
//! drawing and inventory it uses, the traced routes as the operator's picks,
//! each route's cable type and notes, and the slack policies. Saved whole in
//! one transaction; slack policy revisions are also appended to an
//! append-only history.

use crate::{ProjectStore, StoreError};
use cablepath_domain::{Approval, Length, SlackPolicy};
use rusqlite::{Transaction, params};

/// One traced route: the snap ids picked, in order. Geometry and lengths
/// are never stored; they are re-derived from the drawing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TracedRecord {
    pub route_id: String,
    pub picks: Vec<String>,
    pub cable_type: Option<String>,
    pub notes: String,
    /// The drawing this route is traced on (ADR-0011). `None` only for a
    /// record not yet saved with a drawing open.
    pub drawing_source_id: Option<String>,
    /// The department whose cable path this is (`cable_departments.key`),
    /// `None` while unassigned (ADR-0012).
    pub department: Option<String>,
    /// How the cable travels (`tray`, `conduit`, `rack_to_rack`,
    /// `room_to_room` or `other:<text>`); `None` = not set (ADR-0022).
    pub route_type: Option<String>,
    /// The section of the department this cable path is in (migration 54).
    pub section: Option<String>,
}

/// A shared run (migration 7): a stretch of route saved once, used by
/// cables through a `s:<run_id>` pick. Picks only, never geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedRunRecord {
    pub run_id: String,
    pub name: String,
    pub picks: Vec<String>,
    /// The drawing this run belongs to (ADR-0011).
    pub drawing_source_id: Option<String>,
}

/// Where a cable type's standard lengths come from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StockSource {
    /// The type's own list (`lengths_um`).
    #[default]
    Own,
    /// The applied inventory's family of the same name.
    Inventory,
}

impl StockSource {
    pub fn code(self) -> &'static str {
        match self {
            StockSource::Own => "own",
            StockSource::Inventory => "inventory",
        }
    }
    pub fn from_code(s: &str) -> Option<Self> {
        match s {
            "own" => Some(StockSource::Own),
            "inventory" => Some(StockSource::Inventory),
            _ => None,
        }
    }
}

/// A cable type of the project's cable library (migration 8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CableTypeRecord {
    pub type_id: String,
    /// The name routes use as their cable type (unique, ignoring case).
    pub name: String,
    pub category: String,
    pub manufacturer: String,
    pub part_number: String,
    pub description: String,
    pub connector: String,
    /// `#rrggbb`.
    pub color: String,
    pub default_quantity: u32,
    pub notes: String,
    pub stock: StockSource,
    /// Own standard lengths, shortest first (empty for `Inventory`).
    pub lengths_um: Vec<i64>,
    pub archived: bool,
    /// Bumped on every saved change; part of the catalog revision.
    pub revision: u32,
}

/// A slack policy and the family it is for (`None` = default).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlackRecord {
    pub family: Option<String>,
    pub policy: SlackPolicy,
}

/// A cable line from the imported pull sheet (text as on the sheet; the
/// length cell is evidence only).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlannedRecord {
    pub cable_id: String,
    pub from: String,
    pub to: String,
    pub cable_type: String,
    pub length_raw: String,
    pub notes: String,
    pub sheet_row: i64,
    /// Optional sheet columns, verbatim (migration 9).
    pub description: String,
    pub quantity_raw: String,
    pub event: String,
    pub room: String,
    pub system: String,
}

/// A pull sheet line linked to a route (migration 10). One line may have
/// several routes and one route may serve several lines.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetLinkRecord {
    pub cable_id: String,
    pub route_id: String,
}

/// How the applied pull sheet was read (migration 11). Columns are 0-based;
/// `columns` follows the pull sheet's field order: cable id, from, to (all
/// three set), then cable type, length, notes, description, quantity,
/// event, room, system.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SheetReadingRecord {
    pub worksheet: Option<String>,
    /// 1-based line (worksheet row) of the header.
    pub header_line: u32,
    /// The header names as read, to recognise the same template.
    pub headers: Vec<String>,
    /// Columns chosen by the operator (else found from the names).
    pub manual: bool,
    pub columns: [Option<u32>; 11],
}

/// A manual edit of one sheet value (migration 12). The sheet's own value
/// stays in [`PlannedRecord`]; `original` is the sheet value when the edit
/// was made. Fields: description, quantity, from, to, cable_type, event,
/// room, system, notes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetEditRecord {
    pub cable_id: String,
    pub field: String,
    pub value: String,
    pub original: String,
}

/// One entry of the append-only edit history: `value: None` is an edit
/// removed (back to the sheet's value).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetEditHistoryRecord {
    pub cable_id: String,
    pub field: String,
    pub value: Option<String>,
    pub original: String,
    pub recorded_at: String,
}

/// Separator of the stored header names (a control character that cleaned
/// cells never contain).
const HEADER_SEP: char = '\u{1f}';

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceRecord {
    pub drawing_source_id: Option<String>,
    /// The project's drawings, in tab order (ADR-0011). Today the core opens
    /// one: this holds that drawing, or nothing.
    pub drawings: Vec<String>,
    pub inventory_source_id: Option<String>,
    pub pullsheet_source_id: Option<String>,
    /// Next `C-nnn` number; never goes down.
    pub next_route_number: u32,
    pub routes: Vec<TracedRecord>,
    pub planned: Vec<PlannedRecord>,
    /// Sheet line ↔ route links, in the order they were made.
    pub links: Vec<SheetLinkRecord>,
    pub slack: Vec<SlackRecord>,
    pub runs: Vec<SharedRunRecord>,
    /// Next `PC-nn` number; never goes down.
    pub next_run_number: u32,
    pub cable_types: Vec<CableTypeRecord>,
    /// Next `CT-nnn` number; never goes down.
    pub next_type_number: u32,
    /// How the applied sheet was read (`None` before any sheet).
    pub sheet_reading: Option<SheetReadingRecord>,
    /// Manual edits of sheet values, in the order they were made.
    pub sheet_edits: Vec<SheetEditRecord>,
}

impl Default for WorkspaceRecord {
    fn default() -> Self {
        WorkspaceRecord {
            drawing_source_id: None,
            drawings: Vec::new(),
            inventory_source_id: None,
            pullsheet_source_id: None,
            next_route_number: 1,
            routes: Vec::new(),
            planned: Vec::new(),
            links: Vec::new(),
            slack: Vec::new(),
            runs: Vec::new(),
            next_run_number: 1,
            cable_types: Vec::new(),
            next_type_number: 1,
            sheet_reading: None,
            sheet_edits: Vec::new(),
        }
    }
}

/// Family key in the table: the default policy is stored as "".
fn family_key(f: &Option<String>) -> &str {
    f.as_deref().unwrap_or("")
}

fn approval_parts(a: &Approval) -> (Option<&str>, Option<&str>) {
    match a {
        Approval::Approved { by, date } => (Some(by), Some(date)),
        Approval::Pending => (None, None),
    }
}

fn record_history(tx: &Transaction<'_>, r: &SlackRecord, removed: bool) -> Result<(), StoreError> {
    let p = &r.policy;
    let (by, date) = approval_parts(&p.approval);
    tx.execute(
        "INSERT OR IGNORE INTO slack_policy_history
            (family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision, removed)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            family_key(&r.family),
            p.id,
            p.name,
            p.percent_bp,
            p.min.um(),
            p.max.um(),
            by,
            date,
            p.revision,
            removed
        ],
    )?;
    Ok(())
}

impl ProjectStore {
    /// Replace the whole workspace in one transaction (all or nothing).
    pub fn save_workspace(&mut self, w: &WorkspaceRecord) -> Result<(), StoreError> {
        let before = self.load_slack()?;
        let edits_before = self.load_sheet_edits()?;
        let tx = self.conn.transaction()?;
        tx.execute(
            "UPDATE workspace SET drawing_source_id = ?1, inventory_source_id = ?2,
                 pullsheet_source_id = ?3,
                 next_route_number = MAX(next_route_number, ?4),
                 next_run_number = MAX(next_run_number, ?5),
                 next_type_number = MAX(next_type_number, ?6)
             WHERE id = 1",
            params![
                w.drawing_source_id,
                w.inventory_source_id,
                w.pullsheet_source_id,
                w.next_route_number.max(1),
                w.next_run_number.max(1),
                w.next_type_number.max(1)
            ],
        )?;
        tx.execute("DELETE FROM cable_types", [])?;
        for (pos, t) in w.cable_types.iter().enumerate() {
            tx.execute(
                "INSERT INTO cable_types (position, type_id, name, category, manufacturer,
                    part_number, description, connector, color, default_quantity, notes, stock,
                    archived, revision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    pos as i64,
                    t.type_id,
                    t.name,
                    t.category,
                    t.manufacturer,
                    t.part_number,
                    t.description,
                    t.connector,
                    t.color,
                    t.default_quantity,
                    t.notes,
                    t.stock.code(),
                    t.archived,
                    t.revision
                ],
            )?;
            for (i, l) in t.lengths_um.iter().enumerate() {
                tx.execute(
                    "INSERT INTO cable_type_lengths (type_position, position, length_um)
                     VALUES (?1, ?2, ?3)",
                    params![pos as i64, i as i64, l],
                )?;
            }
            let lengths = t
                .lengths_um
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            tx.execute(
                "INSERT OR IGNORE INTO cable_type_history
                    (type_id, revision, name, stock, lengths_um, archived)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    t.type_id,
                    t.revision,
                    t.name,
                    t.stock.code(),
                    lengths,
                    t.archived
                ],
            )?;
        }
        tx.execute("DELETE FROM shared_runs", [])?;
        for (pos, r) in w.runs.iter().enumerate() {
            tx.execute(
                "INSERT INTO shared_runs (position, run_id, name, drawing_source_id)
                 VALUES (?1, ?2, ?3, ?4)",
                params![pos as i64, r.run_id, r.name, r.drawing_source_id],
            )?;
            for (i, pick) in r.picks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO shared_run_picks (run_position, position, snap_id)
                     VALUES (?1, ?2, ?3)",
                    params![pos as i64, i as i64, pick],
                )?;
            }
        }
        tx.execute("DELETE FROM planned_cables", [])?;
        for (pos, p) in w.planned.iter().enumerate() {
            tx.execute(
                "INSERT INTO planned_cables
                    (position, cable_id, from_tag, to_tag, cable_type, length_raw, notes, sheet_row,
                     description, quantity_raw, event, room, system)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    pos as i64,
                    p.cable_id,
                    p.from,
                    p.to,
                    p.cable_type,
                    p.length_raw,
                    p.notes,
                    p.sheet_row,
                    p.description,
                    p.quantity_raw,
                    p.event,
                    p.room,
                    p.system
                ],
            )?;
        }
        // Edit history: each edit made, changed or removed since the last
        // save, appended (the history table refuses updates and deletes).
        let key = |e: &SheetEditRecord| (e.cable_id.clone(), e.field.clone());
        for e in &w.sheet_edits {
            if !edits_before
                .iter()
                .any(|b| key(b) == key(e) && b.value == e.value && b.original == e.original)
            {
                tx.execute(
                    "INSERT INTO sheet_edit_history (cable_id, field, value, original)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![e.cable_id, e.field, e.value, e.original],
                )?;
            }
        }
        for b in &edits_before {
            if !w.sheet_edits.iter().any(|e| key(e) == key(b)) {
                tx.execute(
                    "INSERT INTO sheet_edit_history (cable_id, field, value, original)
                     VALUES (?1, ?2, NULL, ?3)",
                    params![b.cable_id, b.field, b.original],
                )?;
            }
        }
        tx.execute("DELETE FROM sheet_edits", [])?;
        for (pos, e) in w.sheet_edits.iter().enumerate() {
            tx.execute(
                "INSERT INTO sheet_edits (position, cable_id, field, value, original)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![pos as i64, e.cable_id, e.field, e.value, e.original],
            )?;
        }
        tx.execute("DELETE FROM sheet_reading", [])?;
        if let Some(r) = &w.sheet_reading {
            let c = &r.columns;
            let (Some(cable_id), Some(from), Some(to)) = (c[0], c[1], c[2]) else {
                return Err(StoreError::Corrupt(
                    "lecture de feuille sans colonnes n° de câble, origine et destination".into(),
                ));
            };
            let headers: String = r
                .headers
                .iter()
                .map(|h| h.replace(HEADER_SEP, " "))
                .collect::<Vec<_>>()
                .join(&HEADER_SEP.to_string());
            tx.execute(
                "INSERT INTO sheet_reading (id, worksheet, header_line, headers, manual,
                    cable_id, from_col, to_col, cable_type, length, notes, description,
                    quantity, event, room, system)
                 VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
                params![
                    r.worksheet,
                    r.header_line.max(1),
                    headers,
                    r.manual as i64,
                    cable_id,
                    from,
                    to,
                    c[3],
                    c[4],
                    c[5],
                    c[6],
                    c[7],
                    c[8],
                    c[9],
                    c[10]
                ],
            )?;
        }
        tx.execute("DELETE FROM sheet_links", [])?;
        for (pos, l) in w.links.iter().enumerate() {
            tx.execute(
                "INSERT INTO sheet_links (position, cable_id, route_id) VALUES (?1, ?2, ?3)",
                params![pos as i64, l.cable_id, l.route_id],
            )?;
        }
        tx.execute("DELETE FROM workspace_drawings", [])?;
        for (pos, id) in w.drawings.iter().enumerate() {
            tx.execute(
                "INSERT INTO workspace_drawings (position, source_id) VALUES (?1, ?2)",
                params![pos as i64, id],
            )?;
        }
        tx.execute("DELETE FROM traced_routes", [])?;
        for (pos, r) in w.routes.iter().enumerate() {
            tx.execute(
                "INSERT INTO traced_routes (position, route_id, cable_type, notes, drawing_source_id, department, route_type, section)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    pos as i64,
                    r.route_id,
                    r.cable_type,
                    r.notes,
                    r.drawing_source_id,
                    r.department,
                    r.route_type,
                    r.section
                ],
            )?;
            for (i, pick) in r.picks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO traced_picks (route_position, position, snap_id)
                     VALUES (?1, ?2, ?3)",
                    params![pos as i64, i as i64, pick],
                )?;
            }
        }
        tx.execute("DELETE FROM slack_policies", [])?;
        for r in &w.slack {
            let p = &r.policy;
            let (by, date) = approval_parts(&p.approval);
            tx.execute(
                "INSERT INTO slack_policies
                    (family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    family_key(&r.family),
                    p.id,
                    p.name,
                    p.percent_bp,
                    p.min.um(),
                    p.max.um(),
                    by,
                    date,
                    p.revision
                ],
            )?;
            record_history(&tx, r, false)?;
        }
        for old in before
            .iter()
            .filter(|o| !w.slack.iter().any(|n| n.family == o.family))
        {
            record_history(&tx, old, true)?;
        }
        tx.commit()?;
        Ok(())
    }

    fn load_slack(&self) -> Result<Vec<SlackRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT family, id, name, percent_bp, min_um, max_um, approved_by, approved_date, revision
             FROM slack_policies ORDER BY family",
        )?;
        let rows = stmt.query_map([], |row| {
            let family: String = row.get(0)?;
            let by: Option<String> = row.get(6)?;
            let date: Option<String> = row.get(7)?;
            Ok(SlackRecord {
                family: (!family.is_empty()).then_some(family),
                policy: SlackPolicy {
                    id: row.get(1)?,
                    name: row.get(2)?,
                    percent_bp: row.get(3)?,
                    min: Length::from_um(row.get(4)?),
                    max: Length::from_um(row.get(5)?),
                    approval: match (by, date) {
                        (Some(by), Some(date)) => Approval::Approved { by, date },
                        _ => Approval::Pending,
                    },
                    revision: row.get(8)?,
                },
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// The saved workspace (empty for a new project).
    pub fn load_workspace(&self) -> Result<WorkspaceRecord, StoreError> {
        let (
            drawing_source_id,
            inventory_source_id,
            pullsheet_source_id,
            next_route_number,
            next_run_number,
            next_type_number,
        ) = self.conn.query_row(
            "SELECT drawing_source_id, inventory_source_id, pullsheet_source_id,
                    next_route_number, next_run_number, next_type_number
             FROM workspace WHERE id = 1",
            [],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )?;
        let cable_types = self.load_cable_types()?;
        let mut runs = {
            let mut stmt = self
                .conn
                .prepare("SELECT position, run_id, name, drawing_source_id FROM shared_runs ORDER BY position")?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    SharedRunRecord {
                        run_id: row.get(1)?,
                        name: row.get(2)?,
                        picks: Vec::new(),
                        drawing_source_id: row.get(3)?,
                    },
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        {
            let mut stmt = self.conn.prepare(
                "SELECT snap_id FROM shared_run_picks WHERE run_position = ?1 ORDER BY position",
            )?;
            for (pos, r) in &mut runs {
                r.picks = stmt
                    .query_map([*pos], |row| row.get(0))?
                    .collect::<Result<_, _>>()?;
            }
        }
        let planned = {
            let mut stmt = self.conn.prepare(
                "SELECT cable_id, from_tag, to_tag, cable_type, length_raw, notes, sheet_row,
                        description, quantity_raw, event, room, system
                 FROM planned_cables ORDER BY position",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok(PlannedRecord {
                    cable_id: row.get(0)?,
                    from: row.get(1)?,
                    to: row.get(2)?,
                    cable_type: row.get(3)?,
                    length_raw: row.get(4)?,
                    notes: row.get(5)?,
                    sheet_row: row.get(6)?,
                    description: row.get(7)?,
                    quantity_raw: row.get(8)?,
                    event: row.get(9)?,
                    room: row.get(10)?,
                    system: row.get(11)?,
                })
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut routes = {
            let mut stmt = self.conn.prepare(
                "SELECT position, route_id, cable_type, notes, drawing_source_id, department, route_type, section
                 FROM traced_routes ORDER BY position",
            )?;
            let rows = stmt.query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    TracedRecord {
                        route_id: row.get(1)?,
                        picks: Vec::new(),
                        cable_type: row.get(2)?,
                        notes: row.get(3)?,
                        drawing_source_id: row.get(4)?,
                        department: row.get(5)?,
                        route_type: row.get(6)?,
                        section: row.get(7)?,
                    },
                ))
            })?;
            rows.collect::<Result<Vec<_>, _>>()?
        };
        let mut picks = self.conn.prepare(
            "SELECT snap_id FROM traced_picks WHERE route_position = ?1 ORDER BY position",
        )?;
        for (pos, r) in &mut routes {
            r.picks = picks
                .query_map([*pos], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
        }
        let drawings = {
            let mut stmt = self
                .conn
                .prepare("SELECT source_id FROM workspace_drawings ORDER BY position")?;
            stmt.query_map([], |row| row.get::<_, String>(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        Ok(WorkspaceRecord {
            drawing_source_id,
            drawings,
            inventory_source_id,
            pullsheet_source_id,
            next_route_number,
            routes: routes.into_iter().map(|(_, r)| r).collect(),
            planned,
            links: self.load_links()?,
            slack: self.load_slack()?,
            runs: runs.into_iter().map(|(_, r)| r).collect(),
            next_run_number,
            cable_types,
            next_type_number,
            sheet_reading: self.load_sheet_reading()?,
            sheet_edits: self.load_sheet_edits()?,
        })
    }

    fn load_sheet_edits(&self) -> Result<Vec<SheetEditRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT cable_id, field, value, original FROM sheet_edits ORDER BY position",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SheetEditRecord {
                cable_id: row.get(0)?,
                field: row.get(1)?,
                value: row.get(2)?,
                original: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn load_sheet_reading(&self) -> Result<Option<SheetReadingRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT worksheet, header_line, headers, manual, cable_id, from_col, to_col,
                    cable_type, length, notes, description, quantity, event, room, system
             FROM sheet_reading WHERE id = 1",
        )?;
        let mut rows = stmt.query_map([], |row| {
            let headers: String = row.get(2)?;
            let mut columns = [None; 11];
            for (k, c) in columns.iter_mut().enumerate() {
                *c = row.get::<_, Option<u32>>(4 + k)?;
            }
            Ok(SheetReadingRecord {
                worksheet: row.get(0)?,
                header_line: row.get(1)?,
                headers: if headers.is_empty() {
                    Vec::new()
                } else {
                    headers.split(HEADER_SEP).map(str::to_string).collect()
                },
                manual: row.get::<_, i64>(3)? != 0,
                columns,
            })
        })?;
        Ok(rows.next().transpose()?)
    }

    fn load_links(&self) -> Result<Vec<SheetLinkRecord>, StoreError> {
        let mut stmt = self
            .conn
            .prepare("SELECT cable_id, route_id FROM sheet_links ORDER BY position")?;
        let rows = stmt.query_map([], |row| {
            Ok(SheetLinkRecord {
                cable_id: row.get(0)?,
                route_id: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<Result<Vec<_>, _>>()?)
    }

    fn load_cable_types(&self) -> Result<Vec<CableTypeRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT position, type_id, name, category, manufacturer, part_number, description,
                    connector, color, default_quantity, notes, stock, archived, revision
             FROM cable_types ORDER BY position",
        )?;
        let rows = stmt.query_map([], |row| {
            let stock: String = row.get(11)?;
            Ok((
                row.get::<_, i64>(0)?,
                stock,
                CableTypeRecord {
                    type_id: row.get(1)?,
                    name: row.get(2)?,
                    category: row.get(3)?,
                    manufacturer: row.get(4)?,
                    part_number: row.get(5)?,
                    description: row.get(6)?,
                    connector: row.get(7)?,
                    color: row.get(8)?,
                    default_quantity: row.get(9)?,
                    notes: row.get(10)?,
                    stock: StockSource::Own,
                    lengths_um: Vec::new(),
                    archived: row.get(12)?,
                    revision: row.get(13)?,
                },
            ))
        })?;
        let mut types = rows.collect::<Result<Vec<_>, _>>()?;
        let mut lengths = self.conn.prepare(
            "SELECT length_um FROM cable_type_lengths WHERE type_position = ?1 ORDER BY position",
        )?;
        let mut out = Vec::with_capacity(types.len());
        for (pos, stock, mut t) in types.drain(..) {
            t.stock = StockSource::from_code(&stock)
                .ok_or_else(|| StoreError::Corrupt(format!("stock inconnu : {stock}")))?;
            t.lengths_um = lengths
                .query_map([pos], |row| row.get(0))?
                .collect::<Result<_, _>>()?;
            out.push(t);
        }
        Ok(out)
    }

    /// Number of cable type history rows (audit; for tests and display).
    /// Every manual edit of a sheet value, oldest first (append-only).
    pub fn sheet_edit_history(&self) -> Result<Vec<SheetEditHistoryRecord>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT cable_id, field, value, original, recorded_at
             FROM sheet_edit_history ORDER BY seq",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(SheetEditHistoryRecord {
                cable_id: row.get(0)?,
                field: row.get(1)?,
                value: row.get(2)?,
                original: row.get(3)?,
                recorded_at: row.get(4)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn cable_type_history_len(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM cable_type_history", [], |r| r.get(0))?)
    }

    /// Highest slack revision ever recorded per family (removed ones too),
    /// so a re-added policy never reuses a revision number.
    pub fn slack_revision_marks(&self) -> Result<Vec<(Option<String>, u32)>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT family, MAX(revision) FROM slack_policy_history GROUP BY family ORDER BY family",
        )?;
        let rows = stmt.query_map([], |row| {
            let family: String = row.get(0)?;
            Ok(((!family.is_empty()).then_some(family), row.get(1)?))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// Number of slack policy history rows (audit; for tests and display).
    pub fn slack_history_len(&self) -> Result<i64, StoreError> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM slack_policy_history", [], |r| {
                r.get(0)
            })?)
    }
}
