//! Local project store: a `project.cablepath/` folder holding
//! `data/project.sqlite`. Offline only (SQLite is compiled in via the
//! `bundled` feature). Lengths are stored as integer micrometres; no floats.
//!
//! The store is lossless: it keeps whatever the domain can represent
//! (duplicate ids, negative lengths, a missing catalog) so the calculation
//! engine can flag it. Only structural rules are enforced in the schema.
//!
//! The schema is versioned by an ordered `schema_migrations` table and the
//! file is marked with `PRAGMA application_id`. A foreign SQLite file or a
//! database written by a newer app is refused before anything is written.
//! Pending migrations run under `BEGIN IMMEDIATE`, after a backup copy.
//! Every save replaces the stored routes inside one transaction.

use cablepath_domain::*;
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, params};
use std::path::{Path, PathBuf};

/// Marks a CablePath project database ("CPAV").
pub const APPLICATION_ID: i32 = 0x4350_4156;

const SCHEMA_MIGRATIONS_TABLE: &str = "CREATE TABLE schema_migrations (
    version    INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP
) STRICT;";

/// Ordered migrations. Append only; never edit a released entry.
const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "routes, segments, rules, stock catalogs",
        "
    CREATE TABLE routes (
        id               TEXT PRIMARY KEY,
        position         INTEGER NOT NULL UNIQUE,
        label            TEXT NOT NULL,
        catalog_revision TEXT NOT NULL
    ) STRICT;
    CREATE TABLE segments (
        route_id          TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position          INTEGER NOT NULL,
        id                TEXT NOT NULL,
        source_ref        TEXT NOT NULL,
        measured_um       INTEGER CHECK (measured_um >= 0),
        unresolved_reason TEXT,
        CHECK ((measured_um IS NULL) <> (unresolved_reason IS NULL)),
        PRIMARY KEY (route_id, id),
        UNIQUE (route_id, position)
    ) STRICT;
    CREATE TABLE rules (
        route_id      TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position      INTEGER NOT NULL,
        id            TEXT NOT NULL,
        name          TEXT NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN
                        ('vertical_transition', 'slack', 'service_loop', 'allowance')),
        length_um     INTEGER NOT NULL CHECK (length_um >= 0),
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL CHECK (revision >= 0),
        CHECK ((approved_by IS NULL) = (approved_date IS NULL)),
        PRIMARY KEY (route_id, id),
        UNIQUE (route_id, position)
    ) STRICT;
    CREATE TABLE catalog_lengths (
        route_id  TEXT NOT NULL REFERENCES routes(id) ON DELETE CASCADE,
        position  INTEGER NOT NULL,
        length_um INTEGER NOT NULL CHECK (length_um >= 0),
        PRIMARY KEY (route_id, position)
    ) STRICT;
    ",
    ),
    (
        2,
        "route provenance: synthetic flag",
        // Routes saved before v2 have unknown provenance and are not claimed
        // as synthetic.
        "ALTER TABLE routes ADD COLUMN synthetic INTEGER NOT NULL DEFAULT 0
             CHECK (synthetic IN (0, 1));",
    ),
    (
        3,
        "lossless store: surrogate keys, no value CHECKs, optional catalog",
        // Ids become plain indexed columns (duplicates are the domain's to
        // flag), length CHECKs go (negatives are flagged, not refused) and a
        // NULL catalog_revision means "no catalog". Structural CHECKs stay.
        "
    CREATE TABLE routes_v3 (
        pk               INTEGER PRIMARY KEY,
        id               TEXT NOT NULL,
        position         INTEGER NOT NULL UNIQUE,
        label            TEXT NOT NULL,
        catalog_revision TEXT,
        synthetic        INTEGER NOT NULL DEFAULT 0 CHECK (synthetic IN (0, 1))
    ) STRICT;
    CREATE TABLE segments_v3 (
        route_pk          INTEGER NOT NULL REFERENCES routes_v3(pk) ON DELETE CASCADE,
        position          INTEGER NOT NULL,
        id                TEXT NOT NULL,
        source_ref        TEXT NOT NULL,
        measured_um       INTEGER,
        unresolved_reason TEXT,
        CHECK ((measured_um IS NULL) <> (unresolved_reason IS NULL)),
        PRIMARY KEY (route_pk, position)
    ) STRICT;
    CREATE TABLE rules_v3 (
        route_pk      INTEGER NOT NULL REFERENCES routes_v3(pk) ON DELETE CASCADE,
        position      INTEGER NOT NULL,
        id            TEXT NOT NULL,
        name          TEXT NOT NULL,
        kind          TEXT NOT NULL CHECK (kind IN
                        ('vertical_transition', 'slack', 'service_loop', 'allowance')),
        length_um     INTEGER NOT NULL,
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 4294967295),
        CHECK ((approved_by IS NULL) = (approved_date IS NULL)),
        PRIMARY KEY (route_pk, position)
    ) STRICT;
    CREATE TABLE catalog_lengths_v3 (
        route_pk  INTEGER NOT NULL REFERENCES routes_v3(pk) ON DELETE CASCADE,
        position  INTEGER NOT NULL,
        length_um INTEGER NOT NULL,
        PRIMARY KEY (route_pk, position)
    ) STRICT;

    INSERT INTO routes_v3 (id, position, label, catalog_revision, synthetic)
        SELECT id, position, label, catalog_revision, synthetic FROM routes ORDER BY position;
    INSERT INTO segments_v3
        SELECT r.pk, s.position, s.id, s.source_ref, s.measured_um, s.unresolved_reason
        FROM segments s JOIN routes_v3 r ON r.id = s.route_id;
    INSERT INTO rules_v3
        SELECT r.pk, x.position, x.id, x.name, x.kind, x.length_um,
               x.approved_by, x.approved_date, x.revision
        FROM rules x JOIN routes_v3 r ON r.id = x.route_id;
    INSERT INTO catalog_lengths_v3
        SELECT r.pk, c.position, c.length_um
        FROM catalog_lengths c JOIN routes_v3 r ON r.id = c.route_id;

    DROP TABLE segments;
    DROP TABLE rules;
    DROP TABLE catalog_lengths;
    DROP TABLE routes;
    ALTER TABLE routes_v3 RENAME TO routes;
    ALTER TABLE segments_v3 RENAME TO segments;
    ALTER TABLE rules_v3 RENAME TO rules;
    ALTER TABLE catalog_lengths_v3 RENAME TO catalog_lengths;
    CREATE INDEX routes_id ON routes(id);
    CREATE INDEX segments_id ON segments(route_pk, id);
    CREATE INDEX rules_id ON rules(route_pk, id);
    ",
    ),
    (
        4,
        "source registration: append-only source_files with SHA-256",
        // One row per distinct original (by SHA-256). Rows are never updated
        // or deleted: a changed original is a new source, not an edit.
        "
    CREATE TABLE source_files (
        pk            INTEGER PRIMARY KEY,
        id            TEXT NOT NULL UNIQUE,
        sha256        TEXT NOT NULL UNIQUE CHECK (length(sha256) = 64),
        original_name TEXT NOT NULL,
        original_path TEXT NOT NULL,
        policy        TEXT NOT NULL CHECK (policy IN ('copy', 'link')),
        stored_path   TEXT,
        media_type    TEXT NOT NULL,
        size_bytes    INTEGER NOT NULL CHECK (size_bytes >= 0),
        registered_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        CHECK ((policy = 'copy') = (stored_path IS NOT NULL))
    ) STRICT;
    CREATE TRIGGER source_files_no_update BEFORE UPDATE ON source_files
        BEGIN SELECT RAISE(ABORT, 'source_files is append-only'); END;
    CREATE TRIGGER source_files_no_delete BEFORE DELETE ON source_files
        BEGIN SELECT RAISE(ABORT, 'source_files is append-only'); END;
    ",
    ),
    (
        5,
        "drawing workspace: traced routes, cable types, notes, slack policies, pull sheet",
        // Traced routes keep the operator's picks (snap ids), not geometry:
        // they are re-traced from the registered drawing on open, so a
        // changed drawing can never feed stale lengths. Slack policy changes
        // are also appended to a history table that cannot be edited.
        "
    CREATE TABLE workspace (
        id                  INTEGER PRIMARY KEY CHECK (id = 1),
        drawing_source_id   TEXT REFERENCES source_files(id),
        inventory_source_id TEXT REFERENCES source_files(id),
        pullsheet_source_id TEXT REFERENCES source_files(id),
        -- High-water mark for C-nnn ids: a deleted id is never reused.
        next_route_number   INTEGER NOT NULL DEFAULT 1 CHECK (next_route_number >= 1)
    ) STRICT;
    CREATE TABLE planned_cables (
        position   INTEGER PRIMARY KEY,
        cable_id   TEXT NOT NULL UNIQUE,
        from_tag   TEXT NOT NULL,
        to_tag     TEXT NOT NULL,
        cable_type TEXT NOT NULL,
        length_raw TEXT NOT NULL,
        notes      TEXT NOT NULL,
        sheet_row  INTEGER NOT NULL
    ) STRICT;
    INSERT INTO workspace (id) VALUES (1);
    CREATE TABLE traced_routes (
        position   INTEGER PRIMARY KEY,
        route_id   TEXT NOT NULL,
        cable_type TEXT,
        notes      TEXT NOT NULL DEFAULT ''
    ) STRICT;
    CREATE TABLE traced_picks (
        route_position INTEGER NOT NULL REFERENCES traced_routes(position) ON DELETE CASCADE,
        position       INTEGER NOT NULL,
        snap_id        TEXT NOT NULL,
        PRIMARY KEY (route_position, position)
    ) STRICT;
    CREATE TABLE slack_policies (
        family        TEXT NOT NULL PRIMARY KEY CHECK (family <> '' OR id = 'SLK-DEFAUT'),
        id            TEXT NOT NULL,
        name          TEXT NOT NULL,
        percent_bp    INTEGER NOT NULL,
        min_um        INTEGER NOT NULL,
        max_um        INTEGER NOT NULL,
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL CHECK (revision BETWEEN 0 AND 4294967295),
        CHECK ((approved_by IS NULL) = (approved_date IS NULL))
    ) STRICT;
    CREATE TABLE slack_policy_history (
        family        TEXT NOT NULL,
        id            TEXT NOT NULL,
        name          TEXT NOT NULL,
        percent_bp    INTEGER NOT NULL,
        min_um        INTEGER NOT NULL,
        max_um        INTEGER NOT NULL,
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL,
        removed       INTEGER NOT NULL DEFAULT 0 CHECK (removed IN (0, 1)),
        recorded_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        PRIMARY KEY (family, revision, removed)
    ) STRICT;
    CREATE TRIGGER slack_policy_history_no_update BEFORE UPDATE ON slack_policy_history
        BEGIN SELECT RAISE(ABORT, 'slack_policy_history is append-only'); END;
    CREATE TRIGGER slack_policy_history_no_delete BEFORE DELETE ON slack_policy_history
        BEGIN SELECT RAISE(ABORT, 'slack_policy_history is append-only'); END;
    ",
    ),
    (
        6,
        "measurement settings and per-drawing scale (ADR-0004)",
        "
    -- One row. Existing projects get the imperial defaults they already
    -- displayed (feet-inches to 1/16 in, rounded up). Display only: no
    -- stored length depends on it.
    CREATE TABLE measurement_settings (
        id                 INTEGER PRIMARY KEY CHECK (id = 1),
        system             TEXT NOT NULL CHECK (system IN ('metric', 'imperial')),
        input_unit         TEXT NOT NULL,
        cable_length_unit  TEXT NOT NULL,
        drawing_unit_hint  TEXT NOT NULL,
        metric_style       TEXT NOT NULL,
        metric_decimals    INTEGER NOT NULL CHECK (metric_decimals BETWEEN 0 AND 6),
        metric_fraction    INTEGER NOT NULL CHECK (metric_fraction IN (2, 4, 8, 16, 32, 64)),
        metric_rounding    TEXT NOT NULL CHECK (metric_rounding IN ('up', 'nearest', 'down')),
        metric_notation    TEXT NOT NULL CHECK (metric_notation IN ('primes', 'words')),
        imperial_style     TEXT NOT NULL,
        imperial_decimals  INTEGER NOT NULL CHECK (imperial_decimals BETWEEN 0 AND 6),
        imperial_fraction  INTEGER NOT NULL CHECK (imperial_fraction IN (2, 4, 8, 16, 32, 64)),
        imperial_rounding  TEXT NOT NULL CHECK (imperial_rounding IN ('up', 'nearest', 'down')),
        imperial_notation  TEXT NOT NULL CHECK (imperial_notation IN ('primes', 'words'))
    ) STRICT;
    INSERT INTO measurement_settings VALUES
        (1, 'imperial', 'ft', 'ft', 'in',
         'm', 3, 16, 'up', 'primes',
         'ft_in_fraction', 2, 16, 'up', 'primes');
    -- A scale a person set for a registered drawing: a confirmed unit or a
    -- two-point calibration. No row = the file header (or unknown).
    CREATE TABLE drawing_scales (
        source_id        TEXT PRIMARY KEY REFERENCES source_files(id),
        kind             TEXT NOT NULL CHECK (kind IN ('units', 'calibrated')),
        unit             TEXT,
        drawing_distance REAL,
        known_um         INTEGER CHECK (known_um > 0),
        entered          TEXT,
        ax REAL, ay REAL, bx REAL, by REAL,
        CHECK ((kind = 'units') = (unit IS NOT NULL)),
        CHECK ((kind = 'calibrated') = (drawing_distance IS NOT NULL AND known_um IS NOT NULL
               AND entered IS NOT NULL AND ax IS NOT NULL AND ay IS NOT NULL
               AND bx IS NOT NULL AND by IS NOT NULL))
    ) STRICT;
    CREATE TABLE drawing_scale_history (
        seq              INTEGER PRIMARY KEY AUTOINCREMENT,
        source_id        TEXT NOT NULL,
        kind             TEXT NOT NULL CHECK (kind IN ('units', 'calibrated', 'cleared')),
        unit             TEXT,
        drawing_distance REAL,
        known_um         INTEGER,
        entered          TEXT,
        ax REAL, ay REAL, bx REAL, by REAL,
        recorded_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    ) STRICT;
    CREATE TRIGGER drawing_scale_history_no_update BEFORE UPDATE ON drawing_scale_history
        BEGIN SELECT RAISE(ABORT, 'drawing_scale_history is append-only'); END;
    CREATE TRIGGER drawing_scale_history_no_delete BEFORE DELETE ON drawing_scale_history
        BEGIN SELECT RAISE(ABORT, 'drawing_scale_history is append-only'); END;
    ",
    ),
    (
        7,
        "shared runs: a stretch of route saved once and used by several cables",
        // A cable uses a run through a pick `s:<run id>` (or `s:<id>:r`) in
        // traced_picks; the run's own picks never hold a run. Like routes,
        // runs keep picks, not geometry, and are re-traced on open.
        "
    CREATE TABLE shared_runs (
        position INTEGER PRIMARY KEY,
        run_id   TEXT NOT NULL UNIQUE CHECK (run_id <> '' AND instr(run_id, ':') = 0),
        name     TEXT NOT NULL
    ) STRICT;
    CREATE TABLE shared_run_picks (
        run_position INTEGER NOT NULL REFERENCES shared_runs(position) ON DELETE CASCADE,
        position     INTEGER NOT NULL,
        snap_id      TEXT NOT NULL CHECK (substr(snap_id, 1, 2) <> 's:'),
        PRIMARY KEY (run_position, position)
    ) STRICT;
    -- High-water mark for PC-nn ids: a deleted run id is never reused.
    ALTER TABLE workspace ADD COLUMN next_run_number INTEGER NOT NULL DEFAULT 1
        CHECK (next_run_number >= 1);
    ",
    ),
    (
        8,
        "cable library: cable types with their own or inventory stock lengths",
        // A route's cable_type names a library type (case-insensitive) or,
        // as before, an inventory family. Every saved revision of a type is
        // appended to an append-only history (audit of length changes).
        "
    CREATE TABLE cable_types (
        position         INTEGER PRIMARY KEY,
        type_id          TEXT NOT NULL UNIQUE CHECK (type_id <> ''),
        name             TEXT NOT NULL UNIQUE COLLATE NOCASE CHECK (trim(name) <> ''),
        category         TEXT NOT NULL,
        manufacturer     TEXT NOT NULL,
        part_number      TEXT NOT NULL,
        description      TEXT NOT NULL,
        connector        TEXT NOT NULL,
        color            TEXT NOT NULL CHECK (color GLOB '#[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'),
        default_quantity INTEGER NOT NULL CHECK (default_quantity BETWEEN 1 AND 999),
        notes            TEXT NOT NULL,
        stock            TEXT NOT NULL CHECK (stock IN ('own', 'inventory')),
        archived         INTEGER NOT NULL CHECK (archived IN (0, 1)),
        revision         INTEGER NOT NULL CHECK (revision >= 1)
    ) STRICT;
    CREATE TABLE cable_type_lengths (
        type_position INTEGER NOT NULL REFERENCES cable_types(position) ON DELETE CASCADE,
        position      INTEGER NOT NULL,
        length_um     INTEGER NOT NULL CHECK (length_um > 0 AND length_um <= 9007199254740992),
        PRIMARY KEY (type_position, position)
    ) STRICT;
    CREATE TABLE cable_type_history (
        type_id     TEXT NOT NULL,
        revision    INTEGER NOT NULL,
        name        TEXT NOT NULL,
        stock       TEXT NOT NULL,
        lengths_um  TEXT NOT NULL,
        archived    INTEGER NOT NULL,
        recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
        PRIMARY KEY (type_id, revision)
    ) STRICT;
    CREATE TRIGGER cable_type_history_no_update BEFORE UPDATE ON cable_type_history
        BEGIN SELECT RAISE(ABORT, 'cable_type_history is append-only'); END;
    CREATE TRIGGER cable_type_history_no_delete BEFORE DELETE ON cable_type_history
        BEGIN SELECT RAISE(ABORT, 'cable_type_history is append-only'); END;
    ALTER TABLE workspace ADD COLUMN next_type_number INTEGER NOT NULL DEFAULT 1
        CHECK (next_type_number >= 1);
    ",
    ),
    (
        9,
        "pull sheet: description, quantity, event, room and system columns",
        // Kept verbatim from the sheet (spec §9). Lines saved before keep
        // empty values: nothing is filled in.
        "
    ALTER TABLE planned_cables ADD COLUMN description  TEXT NOT NULL DEFAULT '';
    ALTER TABLE planned_cables ADD COLUMN quantity_raw TEXT NOT NULL DEFAULT '';
    ALTER TABLE planned_cables ADD COLUMN event        TEXT NOT NULL DEFAULT '';
    ALTER TABLE planned_cables ADD COLUMN room         TEXT NOT NULL DEFAULT '';
    ALTER TABLE planned_cables ADD COLUMN system       TEXT NOT NULL DEFAULT '';
    ",
    ),
    (
        10,
        "pull sheet: explicit links between sheet lines and routes",
        // Until now a route was linked to the sheet line carrying the same
        // id. Those pairs become explicit links, so nothing changes for an
        // existing project; afterwards links are only what the operator set.
        "
    CREATE TABLE sheet_links (
        position INTEGER PRIMARY KEY,
        cable_id TEXT NOT NULL,
        route_id TEXT NOT NULL,
        UNIQUE (cable_id, route_id)
    ) STRICT;
    INSERT INTO sheet_links (cable_id, route_id)
        SELECT p.cable_id, r.route_id
        FROM planned_cables p JOIN traced_routes r ON r.route_id = p.cable_id
        ORDER BY p.position;
    ",
    ),
    (
        11,
        "pull sheet: how the applied sheet was read (worksheet, header line, columns)",
        // One row once a sheet is applied. The header names are kept so the
        // same reading is offered again only for a sheet with the same
        // header (an update of the same template), never applied blindly.
        "
    CREATE TABLE sheet_reading (
        id          INTEGER PRIMARY KEY CHECK (id = 1),
        worksheet   TEXT,
        header_line INTEGER NOT NULL CHECK (header_line >= 1),
        headers     TEXT NOT NULL,
        manual      INTEGER NOT NULL CHECK (manual IN (0, 1)),
        cable_id    INTEGER NOT NULL CHECK (cable_id >= 0),
        from_col    INTEGER NOT NULL CHECK (from_col >= 0),
        to_col      INTEGER NOT NULL CHECK (to_col >= 0),
        cable_type  INTEGER CHECK (cable_type >= 0),
        length      INTEGER CHECK (length >= 0),
        notes       INTEGER CHECK (notes >= 0),
        description INTEGER CHECK (description >= 0),
        quantity    INTEGER CHECK (quantity >= 0),
        event       INTEGER CHECK (event >= 0),
        room        INTEGER CHECK (room >= 0),
        system      INTEGER CHECK (system >= 0)
    ) STRICT;
    ",
    ),
    (
        12,
        "pull sheet: manual edits kept beside the sheet's original values",
        // The sheet's values stay in planned_cables as written; an edit is
        // stored apart (by line id and field), so a sheet update never
        // overwrites it. Every change is appended to a history that cannot
        // be edited (reviewer override history).
        "
    CREATE TABLE sheet_edits (
        position INTEGER PRIMARY KEY,
        cable_id TEXT NOT NULL CHECK (cable_id <> ''),
        field    TEXT NOT NULL CHECK (field IN ('description', 'quantity', 'from', 'to',
                     'cable_type', 'event', 'room', 'system', 'notes')),
        value    TEXT NOT NULL,
        original TEXT NOT NULL,
        UNIQUE (cable_id, field)
    ) STRICT;
    CREATE TABLE sheet_edit_history (
        seq         INTEGER PRIMARY KEY,
        cable_id    TEXT NOT NULL,
        field       TEXT NOT NULL,
        value       TEXT,
        original    TEXT NOT NULL,
        recorded_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
    ) STRICT;
    CREATE TRIGGER sheet_edit_history_no_update BEFORE UPDATE ON sheet_edit_history
        BEGIN SELECT RAISE(ABORT, 'sheet_edit_history is append-only'); END;
    CREATE TRIGGER sheet_edit_history_no_delete BEFORE DELETE ON sheet_edit_history
        BEGIN SELECT RAISE(ABORT, 'sheet_edit_history is append-only'); END;
    ",
    ),
    (
        13,
        "validation: reviewer acceptance of warnings, with an append-only history",
        // One acceptance per validation issue id (stable per code and
        // object). `message` is the warning as it read when accepted: a
        // changed warning is open again. Every acceptance and withdrawal is
        // appended to a history that cannot be edited (implementation plan
        // §7: warnings need a disposition with reviewer and reason).
        "
    CREATE TABLE validation_dispositions (
        issue_id    TEXT PRIMARY KEY CHECK (issue_id <> ''),
        code        TEXT NOT NULL,
        message     TEXT NOT NULL,
        reviewer    TEXT NOT NULL CHECK (trim(reviewer) <> ''),
        reason      TEXT NOT NULL CHECK (trim(reason) <> ''),
        accepted_at TEXT NOT NULL
    ) STRICT;
    CREATE TABLE validation_disposition_history (
        seq         INTEGER PRIMARY KEY,
        issue_id    TEXT NOT NULL,
        code        TEXT NOT NULL,
        message     TEXT NOT NULL,
        action      TEXT NOT NULL CHECK (action IN ('accepted', 'withdrawn')),
        reviewer    TEXT NOT NULL CHECK (trim(reviewer) <> ''),
        reason      TEXT NOT NULL,
        recorded_at TEXT NOT NULL
    ) STRICT;
    CREATE TRIGGER validation_disposition_history_no_update
        BEFORE UPDATE ON validation_disposition_history
        BEGIN SELECT RAISE(ABORT, 'validation_disposition_history is append-only'); END;
    CREATE TRIGGER validation_disposition_history_no_delete
        BEFORE DELETE ON validation_disposition_history
        BEGIN SELECT RAISE(ABORT, 'validation_disposition_history is append-only'); END;
    ",
    ),
    (
        14,
        "signal flow: devices, links, per-signal length limits",
        "
    CREATE TABLE signal_devices (
        id       TEXT PRIMARY KEY,
        position INTEGER NOT NULL UNIQUE,
        name     TEXT NOT NULL
    ) STRICT;
    CREATE TABLE signal_links (
        cable_id TEXT PRIMARY KEY,
        position INTEGER NOT NULL UNIQUE,
        from_id  TEXT NOT NULL,
        to_id    TEXT NOT NULL,
        signal   TEXT NOT NULL
    ) STRICT;
    CREATE TABLE signal_limits (
        signal TEXT PRIMARY KEY,
        max_um INTEGER NOT NULL CHECK (max_um > 0)
    ) STRICT;
    ",
    ),    (
        15,
        "run of show: ordered cues with estimated lengths",
        "
    CREATE TABLE show_cues (
        position    INTEGER PRIMARY KEY,
        name        TEXT NOT NULL CHECK (length(trim(name)) > 0),
        duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0)
    ) STRICT;
    ",
    ),
    (
        16,
        "LED wall project: one JSON document (versioned by its own format)",
        "
    CREATE TABLE led_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        17,
        "show control: cue list and lighting patch (ADR-0009)",
        "
    CREATE TABLE cues (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT ''
    ) STRICT;
    CREATE TABLE light_fixtures (
        id       TEXT PRIMARY KEY,
        position INTEGER NOT NULL UNIQUE,
        name     TEXT NOT NULL,
        protocol TEXT NOT NULL CHECK (protocol IN ('sacn','artnet')),
        universe INTEGER NOT NULL CHECK (universe BETWEEN 0 AND 63999),
        host     TEXT NOT NULL DEFAULT '',
        address  INTEGER NOT NULL,
        attrs    TEXT NOT NULL DEFAULT ''
    ) STRICT;
    ",
    ),
    (
        18,
        "show file: master show info, departments, records with append-only revisions (ADR-0010)",
        "
    CREATE TABLE sf_department (
        id         TEXT PRIMARY KEY,
        key        TEXT NOT NULL COLLATE NOCASE UNIQUE CHECK (length(trim(key)) > 0),
        name_fr    TEXT NOT NULL CHECK (length(trim(name_fr)) > 0),
        name_en    TEXT NOT NULL CHECK (length(trim(name_en)) > 0),
        lead       TEXT NOT NULL DEFAULT '',
        status     TEXT NOT NULL DEFAULT 'active',
        archived   INTEGER NOT NULL DEFAULT 0 CHECK (archived IN (0, 1)),
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE TRIGGER sf_department_no_delete BEFORE DELETE ON sf_department
        BEGIN SELECT RAISE(ABORT, 'departments are archived, never deleted'); END;
    CREATE TABLE sf_record (
        id         TEXT PRIMARY KEY,
        kind       TEXT NOT NULL,
        owner_dept TEXT REFERENCES sf_department(id),
        source_ref TEXT,
        revision   INTEGER NOT NULL CHECK (revision >= 1),
        payload    TEXT NOT NULL CHECK (CASE WHEN json_valid(payload) THEN json_type(payload) = 'object' ELSE 0 END),
        deleted    INTEGER NOT NULL DEFAULT 0 CHECK (deleted IN (0, 1)),
        created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE INDEX sf_record_kind ON sf_record(kind);
    CREATE INDEX sf_record_owner ON sf_record(owner_dept);
    CREATE INDEX sf_record_source ON sf_record(source_ref);
    CREATE TRIGGER sf_record_no_delete BEFORE DELETE ON sf_record
        BEGIN SELECT RAISE(ABORT, 'records are tombstoned, never deleted'); END;
    CREATE TABLE sf_record_revision (
        record_id     TEXT NOT NULL REFERENCES sf_record(id),
        revision      INTEGER NOT NULL CHECK (revision >= 1),
        kind          TEXT NOT NULL,
        owner_dept    TEXT,
        source_ref    TEXT,
        payload       TEXT NOT NULL,
        deleted       INTEGER NOT NULL CHECK (deleted IN (0, 1)),
        actor         TEXT NOT NULL CHECK (length(trim(actor)) > 0),
        note          TEXT NOT NULL DEFAULT '',
        base_revision INTEGER,
        at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        PRIMARY KEY (record_id, revision)
    ) STRICT;
    CREATE TRIGGER sf_record_revision_no_update BEFORE UPDATE ON sf_record_revision
        BEGIN SELECT RAISE(ABORT, 'sf_record_revision is append-only'); END;
    CREATE TRIGGER sf_record_revision_no_delete BEFORE DELETE ON sf_record_revision
        BEGIN SELECT RAISE(ABORT, 'sf_record_revision is append-only'); END;
    ",
    ),
    (
        19,
        "show file departments: revision, modules and an append-only history (ADR-0010 phase 2)",
        "
    ALTER TABLE sf_department ADD COLUMN revision INTEGER NOT NULL DEFAULT 1;
    ALTER TABLE sf_department ADD COLUMN modules TEXT NOT NULL DEFAULT '[]'
        CHECK (CASE WHEN json_valid(modules) THEN json_type(modules) = 'array' ELSE 0 END);
    CREATE TABLE sf_department_history (
        dept_id  TEXT NOT NULL REFERENCES sf_department(id),
        revision INTEGER NOT NULL CHECK (revision >= 1),
        key      TEXT NOT NULL,
        name_fr  TEXT NOT NULL,
        name_en  TEXT NOT NULL,
        lead     TEXT NOT NULL,
        status   TEXT NOT NULL,
        archived INTEGER NOT NULL,
        modules  TEXT NOT NULL,
        actor    TEXT NOT NULL CHECK (length(trim(actor)) > 0),
        note     TEXT NOT NULL DEFAULT '',
        at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        PRIMARY KEY (dept_id, revision)
    ) STRICT;
    CREATE TRIGGER sf_department_history_no_update BEFORE UPDATE ON sf_department_history
        BEGIN SELECT RAISE(ABORT, 'sf_department_history is append-only'); END;
    CREATE TRIGGER sf_department_history_no_delete BEFORE DELETE ON sf_department_history
        BEGIN SELECT RAISE(ABORT, 'sf_department_history is append-only'); END;
    INSERT INTO sf_department_history
        (dept_id, revision, key, name_fr, name_en, lead, status, archived, modules, actor, note)
        SELECT id, 1, key, name_fr, name_en, lead, status, archived, modules,
               'migration', 'existing department at migration 18'
        FROM sf_department;
    ",
    ),
    (
        20,
        "show file sync: package baselines, conflicts and an append-only import log (ADR-0010 phase 3)",
        "
    CREATE TABLE sf_package_base (
        record_id TEXT PRIMARY KEY REFERENCES sf_record(id),
        revision  INTEGER NOT NULL CHECK (revision >= 1)
    ) STRICT;
    CREATE TABLE sf_conflict (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        record_id      TEXT NOT NULL,
        dept_id        TEXT NOT NULL,
        reason         TEXT NOT NULL,
        local_revision INTEGER,
        theirs         TEXT NOT NULL CHECK (json_valid(theirs)),
        package_sha    TEXT NOT NULL,
        status         TEXT NOT NULL DEFAULT 'open'
            CHECK (status IN ('open', 'kept_local', 'took_theirs')),
        resolved_by    TEXT,
        resolved_at    TEXT,
        created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE INDEX sf_conflict_record ON sf_conflict(record_id);
    CREATE TRIGGER sf_conflict_no_delete BEFORE DELETE ON sf_conflict
        BEGIN SELECT RAISE(ABORT, 'conflicts are resolved, never deleted'); END;
    CREATE TABLE sf_sync_log (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        kind           TEXT NOT NULL,
        dept_id        TEXT NOT NULL,
        package_sha    TEXT NOT NULL,
        created        INTEGER NOT NULL,
        fast_forwarded INTEGER NOT NULL,
        noop           INTEGER NOT NULL,
        conflicts      INTEGER NOT NULL,
        actor          TEXT NOT NULL,
        at             TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE TRIGGER sf_sync_log_no_update BEFORE UPDATE ON sf_sync_log
        BEGIN SELECT RAISE(ABORT, 'sf_sync_log is append-only'); END;
    CREATE TRIGGER sf_sync_log_no_delete BEFORE DELETE ON sf_sync_log
        BEGIN SELECT RAISE(ABORT, 'sf_sync_log is append-only'); END;
    ",
    ),
    (
        21,
        "show file dependencies: record references, dependency rules with history (ADR-0010 phase 4)",
        "
    CREATE TABLE sf_ref (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        from_record TEXT NOT NULL REFERENCES sf_record(id),
        to_record   TEXT NOT NULL REFERENCES sf_record(id),
        role        TEXT NOT NULL,
        created_by  TEXT NOT NULL CHECK (length(trim(created_by)) > 0),
        created_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        removed_by  TEXT,
        removed_at  TEXT,
        CHECK (from_record <> to_record)
    ) STRICT;
    CREATE UNIQUE INDEX sf_ref_active ON sf_ref(from_record, to_record, role)
        WHERE removed_at IS NULL;
    CREATE INDEX sf_ref_to ON sf_ref(to_record);
    CREATE TRIGGER sf_ref_no_delete BEFORE DELETE ON sf_ref
        BEGIN SELECT RAISE(ABORT, 'references are removed (kept), never deleted'); END;
    CREATE TABLE sf_dependency_rule (
        id        TEXT PRIMARY KEY,
        from_dept TEXT NOT NULL REFERENCES sf_department(id),
        from_kind TEXT NOT NULL,
        field     TEXT,
        to_dept   TEXT NOT NULL REFERENCES sf_department(id),
        note      TEXT NOT NULL DEFAULT '',
        active    INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
        revision  INTEGER NOT NULL DEFAULT 1,
        CHECK (from_dept <> to_dept)
    ) STRICT;
    CREATE TRIGGER sf_dependency_rule_no_delete BEFORE DELETE ON sf_dependency_rule
        BEGIN SELECT RAISE(ABORT, 'rules are switched off, never deleted'); END;
    CREATE TABLE sf_dependency_rule_history (
        rule_id  TEXT NOT NULL REFERENCES sf_dependency_rule(id),
        revision INTEGER NOT NULL,
        active   INTEGER NOT NULL,
        note     TEXT NOT NULL,
        actor    TEXT NOT NULL CHECK (length(trim(actor)) > 0),
        at       TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        PRIMARY KEY (rule_id, revision)
    ) STRICT;
    CREATE TRIGGER sf_dependency_rule_history_no_update BEFORE UPDATE ON sf_dependency_rule_history
        BEGIN SELECT RAISE(ABORT, 'sf_dependency_rule_history is append-only'); END;
    CREATE TRIGGER sf_dependency_rule_history_no_delete BEFORE DELETE ON sf_dependency_rule_history
        BEGIN SELECT RAISE(ABORT, 'sf_dependency_rule_history is append-only'); END;
    ",
    ),
    (
        22,
        "several drawings per project: ordered drawing list, route and run ownership (ADR-0011 stage A)",
        // Additive. Existing routes and runs belong to the project's one
        // drawing; the list starts with that drawing. Nothing else changes.
        // The two ownership columns are plain TEXT (no foreign key) so this
        // step stays reversible by the migration tests; the core only writes
        // ids of registered drawings.
        "
    CREATE TABLE workspace_drawings (
        position  INTEGER PRIMARY KEY,
        source_id TEXT NOT NULL UNIQUE REFERENCES source_files(id)
    ) STRICT;
    INSERT INTO workspace_drawings (position, source_id)
        SELECT 0, drawing_source_id FROM workspace WHERE drawing_source_id IS NOT NULL;
    ALTER TABLE traced_routes ADD COLUMN drawing_source_id TEXT;
    ALTER TABLE shared_runs ADD COLUMN drawing_source_id TEXT;
    UPDATE traced_routes SET drawing_source_id = (SELECT drawing_source_id FROM workspace);
    UPDATE shared_runs SET drawing_source_id = (SELECT drawing_source_id FROM workspace);
    ",
    ),
    (
        23,
        "show file drawings: append-only layer checks against the master plan's source (ADR-0010 phase 5)",
        "
    CREATE TABLE sf_layer_check (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        layer_id  TEXT NOT NULL REFERENCES sf_record(id),
        source_id TEXT NOT NULL,
        actor     TEXT NOT NULL CHECK (length(trim(actor)) > 0),
        at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE INDEX sf_layer_check_layer ON sf_layer_check(layer_id, id);
    CREATE TRIGGER sf_layer_check_no_update BEFORE UPDATE ON sf_layer_check
        BEGIN SELECT RAISE(ABORT, 'sf_layer_check is append-only'); END;
    CREATE TRIGGER sf_layer_check_no_delete BEFORE DELETE ON sf_layer_check
        BEGIN SELECT RAISE(ABORT, 'sf_layer_check is append-only'); END;
    ",
    ),
    (
        24,
        "show file change management: changes, per-department notifications, acknowledgements (ADR-0010 phase 6)",
        "
    CREATE TABLE sf_change (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        record_id      TEXT NOT NULL REFERENCES sf_record(id),
        revision       INTEGER NOT NULL,
        kind           TEXT NOT NULL,
        owner_dept     TEXT,
        whole_record   INTEGER NOT NULL CHECK (whole_record IN (0, 1)),
        changed_fields TEXT NOT NULL CHECK (json_valid(changed_fields)),
        changed_by     TEXT NOT NULL,
        raised_by      TEXT NOT NULL CHECK (length(trim(raised_by)) > 0),
        created_at     TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        UNIQUE (record_id, revision)
    ) STRICT;
    CREATE TRIGGER sf_change_no_update BEFORE UPDATE ON sf_change
        BEGIN SELECT RAISE(ABORT, 'sf_change is append-only'); END;
    CREATE TRIGGER sf_change_no_delete BEFORE DELETE ON sf_change
        BEGIN SELECT RAISE(ABORT, 'sf_change is append-only'); END;
    CREATE TABLE sf_notification (
        id       INTEGER PRIMARY KEY AUTOINCREMENT,
        change_id INTEGER NOT NULL REFERENCES sf_change(id),
        dept_id  TEXT NOT NULL REFERENCES sf_department(id),
        via      TEXT NOT NULL,
        status   TEXT NOT NULL DEFAULT 'open'
            CHECK (status IN ('open', 'acknowledged', 'no_impact')),
        ack_by   TEXT,
        ack_note TEXT NOT NULL DEFAULT '',
        ack_at   TEXT,
        UNIQUE (change_id, dept_id)
    ) STRICT;
    CREATE INDEX sf_notification_dept ON sf_notification(dept_id, status);
    CREATE TRIGGER sf_notification_close_once BEFORE UPDATE ON sf_notification
        WHEN OLD.status <> 'open' OR NEW.change_id <> OLD.change_id OR NEW.dept_id <> OLD.dept_id
             OR NEW.via <> OLD.via OR NEW.status = 'open'
        BEGIN SELECT RAISE(ABORT, 'a notification is closed once, and nothing else changes'); END;
    CREATE TRIGGER sf_notification_no_delete BEFORE DELETE ON sf_notification
        BEGIN SELECT RAISE(ABORT, 'notifications are kept'); END;
    CREATE TABLE sf_change_cursor (
        id         INTEGER PRIMARY KEY CHECK (id = 1),
        last_rowid INTEGER NOT NULL
    ) STRICT;
    INSERT INTO sf_change_cursor (id, last_rowid)
        VALUES (1, (SELECT COALESCE(MAX(rowid), 0) FROM sf_record_revision));
    ",
    ),
    (
        25,
        "show file permissions: scoped role grants, revoked once, never deleted (ADR-0010 phase 8)",
        "
    CREATE TABLE sf_grant (
        id           INTEGER PRIMARY KEY AUTOINCREMENT,
        person       TEXT NOT NULL CHECK (length(trim(person)) > 0),
        role         TEXT NOT NULL CHECK (role IN ('technical_director','department_head','department_member','production_manager','viewer')),
        effect       TEXT NOT NULL CHECK (effect IN ('allow','deny')),
        scope        TEXT NOT NULL CHECK (scope IN ('show','department','module','record')),
        scope_dept   TEXT,
        scope_kind   TEXT,
        scope_record TEXT,
        created_by   TEXT NOT NULL CHECK (length(trim(created_by)) > 0),
        created_at   TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
        revoked_by   TEXT,
        revoked_at   TEXT,
        CHECK (
            (scope = 'show'       AND scope_dept IS NULL     AND scope_kind IS NULL     AND scope_record IS NULL) OR
            (scope = 'department' AND scope_dept IS NOT NULL AND scope_kind IS NULL     AND scope_record IS NULL) OR
            (scope = 'module'     AND scope_dept IS NOT NULL AND scope_kind IS NOT NULL AND scope_record IS NULL) OR
            (scope = 'record'     AND scope_dept IS NULL     AND scope_kind IS NULL     AND scope_record IS NOT NULL)
        ),
        CHECK ((revoked_at IS NULL) = (revoked_by IS NULL))
    ) STRICT;
    CREATE INDEX sf_grant_person ON sf_grant(person);
    CREATE TRIGGER sf_grant_revoke_once BEFORE UPDATE ON sf_grant
        WHEN OLD.revoked_at IS NOT NULL OR NEW.revoked_at IS NULL
             OR NEW.person <> OLD.person OR NEW.role <> OLD.role OR NEW.effect <> OLD.effect
             OR NEW.scope <> OLD.scope OR NEW.created_by <> OLD.created_by
             OR NEW.created_at <> OLD.created_at
             OR IFNULL(NEW.scope_dept,'') <> IFNULL(OLD.scope_dept,'')
             OR IFNULL(NEW.scope_kind,'') <> IFNULL(OLD.scope_kind,'')
             OR IFNULL(NEW.scope_record,'') <> IFNULL(OLD.scope_record,'')
        BEGIN SELECT RAISE(ABORT, 'a grant is revoked once, and nothing else changes'); END;
    CREATE TRIGGER sf_grant_no_delete BEFORE DELETE ON sf_grant
        BEGIN SELECT RAISE(ABORT, 'grants are kept'); END;
    ",
    ),
    (
        26,
        "cable path departments: colour and visibility per department, department on each traced route (ADR-0012)",
        "
    ALTER TABLE traced_routes ADD COLUMN department TEXT;
    CREATE TABLE cable_departments (
        key      TEXT PRIMARY KEY CHECK (length(key) BETWEEN 1 AND 32
                     AND key NOT GLOB '*[^a-z0-9_]*' AND key GLOB '[a-z]*'),
        position INTEGER NOT NULL UNIQUE,
        name_fr  TEXT NOT NULL CHECK (length(trim(name_fr)) > 0),
        name_en  TEXT NOT NULL CHECK (length(trim(name_en)) > 0),
        color    TEXT NOT NULL CHECK (color GLOB '#[0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f][0-9a-f]'),
        visible  INTEGER NOT NULL DEFAULT 1 CHECK (visible IN (0, 1))
    ) STRICT;
    INSERT INTO cable_departments (key, position, name_fr, name_en, color) VALUES
        ('electrical', 0, 'Électricité', 'Electrical', '#f2a900'),
        ('audio',      1, 'Audio',       'Audio',      '#ff5c5c'),
        ('video',      2, 'Vidéo',       'Video',      '#4da3ff'),
        ('lighting',   3, 'Éclairage',   'Lighting',   '#b180ff');
    ",
    ),
    (
        27,
        "equipment library and staged imports: append-only type revisions, import batches with per-row decisions (ADR-0013)",
        "
    CREATE TABLE equipment_types (
        id              TEXT PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 64),
        manufacturer    TEXT NOT NULL,
        name            TEXT NOT NULL,
        fixture_type_id TEXT NOT NULL
    ) STRICT;
    CREATE TABLE equipment_type_revisions (
        type_id       TEXT NOT NULL REFERENCES equipment_types (id),
        revision      INTEGER NOT NULL CHECK (revision >= 1),
        source_kind   TEXT NOT NULL,
        source_sha256 TEXT NOT NULL,
        batch_id      TEXT NOT NULL,
        applied_at    TEXT NOT NULL,
        data_json     TEXT NOT NULL CHECK (json_valid(data_json)),
        PRIMARY KEY (type_id, revision)
    ) STRICT;
    CREATE TRIGGER equipment_type_revisions_no_update
        BEFORE UPDATE ON equipment_type_revisions
        BEGIN SELECT RAISE(ABORT, 'equipment_type_revisions is append-only'); END;
    CREATE TRIGGER equipment_type_revisions_no_delete
        BEFORE DELETE ON equipment_type_revisions
        BEGIN SELECT RAISE(ABORT, 'equipment_type_revisions is append-only'); END;
    CREATE TABLE import_batches (
        id            TEXT PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 64),
        kind          TEXT NOT NULL,
        source_name   TEXT NOT NULL,
        source_sha256 TEXT NOT NULL,
        status        TEXT NOT NULL CHECK (status IN ('staged', 'applied', 'discarded')),
        created_at    TEXT NOT NULL,
        closed_at     TEXT
    ) STRICT;
    CREATE TABLE import_staged_rows (
        batch_id      TEXT NOT NULL REFERENCES import_batches (id),
        position      INTEGER NOT NULL,
        op            TEXT NOT NULL CHECK (op IN ('add', 'changed', 'unchanged')),
        type_id       TEXT NOT NULL,
        manufacturer  TEXT NOT NULL,
        name          TEXT NOT NULL,
        fixture_type_id TEXT NOT NULL,
        source_sha256 TEXT NOT NULL,
        base_revision INTEGER,
        payload_json  TEXT NOT NULL CHECK (json_valid(payload_json)),
        diff_json     TEXT NOT NULL CHECK (json_valid(diff_json)),
        decision      TEXT NOT NULL DEFAULT 'pending' CHECK (decision IN ('pending', 'accept', 'skip')),
        PRIMARY KEY (batch_id, position)
    ) STRICT;
    ",
    ),
    (
        28,
        "gear: equipment items, modules and patches as one JSON document (versioned by its own format)",
        "
    CREATE TABLE gear_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        29,
        "show control: server, go to, countdown cue kinds, link follow, cue payload (ADR-0014 slice S)",
        "
    CREATE TABLE cues_v38 (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow','link')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT '',
        payload      TEXT NOT NULL DEFAULT '' CHECK (payload = '' OR json_valid(payload))
    ) STRICT;
    INSERT INTO cues_v38 (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args)
        SELECT id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args FROM cues;
    DROP TABLE cues;
    ALTER TABLE cues_v38 RENAME TO cues;
    ",
    ),
    (
        30,
        "show control: media servers and their typed-in elements (ADR-0014 slice S)",
        "
    CREATE TABLE show_servers (
        id       TEXT PRIMARY KEY,
        position INTEGER NOT NULL UNIQUE,
        kind     TEXT NOT NULL CHECK (kind IN ('smode','smode_osc','resolume','artnet','osc','simulation')),
        name     TEXT NOT NULL,
        host     TEXT NOT NULL DEFAULT '',
        port     INTEGER NOT NULL DEFAULT 0 CHECK (port BETWEEN 0 AND 65535),
        osc_port INTEGER NOT NULL DEFAULT 0 CHECK (osc_port BETWEEN 0 AND 65535),
        universe INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        elements TEXT NOT NULL DEFAULT '[]' CHECK (json_valid(elements))
    ) STRICT;
    ",
    ),
    (
        31,
        "stock catalogue: append-only stock item revisions from the product export (staged through import_batches)",
        "
    CREATE TABLE stock_items (
        id         TEXT PRIMARY KEY CHECK (length(id) BETWEEN 1 AND 64),
        product_id TEXT NOT NULL UNIQUE,
        name       TEXT NOT NULL
    ) STRICT;
    CREATE TABLE stock_item_revisions (
        item_id       TEXT NOT NULL REFERENCES stock_items (id),
        revision      INTEGER NOT NULL CHECK (revision >= 1),
        source_sha256 TEXT NOT NULL,
        batch_id      TEXT NOT NULL,
        applied_at    TEXT NOT NULL,
        data_json     TEXT NOT NULL CHECK (json_valid(data_json)),
        PRIMARY KEY (item_id, revision)
    ) STRICT;
    CREATE TRIGGER stock_item_revisions_no_update
        BEFORE UPDATE ON stock_item_revisions
        BEGIN SELECT RAISE(ABORT, 'stock_item_revisions is append-only'); END;
    CREATE TRIGGER stock_item_revisions_no_delete
        BEFORE DELETE ON stock_item_revisions
        BEGIN SELECT RAISE(ABORT, 'stock_item_revisions is append-only'); END;
    ",
    ),
    (
        32,
        "rigging: projector, camera and hoist-load setups as one JSON document (slice R)",
        "
    CREATE TABLE rigging_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        33,
        "racks: rack planner (placements refer to gear item ids) as one JSON document",
        "
    CREATE TABLE rack_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        34,
        "ip plan: networks, extra addresses and accepted findings as one JSON document (item addresses stay in gear)",
        "
    CREATE TABLE ip_plan_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        35,
        "run of show: the planned start time of day",
        "
    CREATE TABLE show_plan (
        id       INTEGER PRIMARY KEY CHECK (id = 1),
        start_ms INTEGER NOT NULL CHECK (start_ms BETWEEN 0 AND 86399999)
    ) STRICT;
    ",
    ),
    (
        36,
        "gear list: cases with their equipment, cable bundles and the spare percentage as one JSON document",
        "
    CREATE TABLE gear_list_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        37,
        "lighting patch: fixture group and plot position (millimetres on the plan)",
        "
    ALTER TABLE light_fixtures ADD COLUMN grp TEXT NOT NULL DEFAULT '';
    ALTER TABLE light_fixtures ADD COLUMN plot_x_mm INTEGER;
    ALTER TABLE light_fixtures ADD COLUMN plot_y_mm INTEGER;
    ",
    ),
    (
        38,
        "audio strips: what differs from a fresh console, as one JSON document",
        "
    CREATE TABLE audio_strips (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        39,
        "show control: media cue kind (audio, video, image files in the one cue list)",
        "
    CREATE TABLE cues_v39 (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown','media')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow','link')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT '',
        payload      TEXT NOT NULL DEFAULT '' CHECK (payload = '' OR json_valid(payload))
    ) STRICT;
    INSERT INTO cues_v39 (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload)
        SELECT id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload FROM cues;
    DROP TABLE cues;
    ALTER TABLE cues_v39 RENAME TO cues;
    ",
    ),
    (
        40,
        "show control: control cue kind (start, stop, pause, resume another media cue)",
        "
    CREATE TABLE cues_v40 (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown','media','control')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow','link')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT '',
        payload      TEXT NOT NULL DEFAULT '' CHECK (payload = '' OR json_valid(payload))
    ) STRICT;
    INSERT INTO cues_v40 (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload)
        SELECT id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload FROM cues;
    DROP TABLE cues;
    ALTER TABLE cues_v40 RENAME TO cues;
    ",
    ),
    (
        41,
        "show control: a note and a colour flag on every cue",
        "
    ALTER TABLE cues ADD COLUMN notes TEXT NOT NULL DEFAULT '';
    ALTER TABLE cues ADD COLUMN color TEXT NOT NULL DEFAULT '' CHECK (color IN ('','red','orange','yellow','green','blue','purple'));
    ",
    ),
    (
        42,
        "show control: triggers (hotkey, wall clock) on a cue",
        "
    ALTER TABLE cues ADD COLUMN triggers TEXT NOT NULL DEFAULT '' CHECK (triggers = '' OR json_valid(triggers));
    ",
    ),
    (
        43,
        "cable path: the built-in Audio department is shown as Sound / Son (key audio unchanged; renamed names are kept)",
        "
    UPDATE cable_departments SET name_fr = 'Son' WHERE key = 'audio' AND name_fr = 'Audio';
    UPDATE cable_departments SET name_en = 'Sound' WHERE key = 'audio' AND name_en = 'Audio';
    ",
    ),
    (
        44,
        "project intake: what each applied drop read, chose and created, as one JSON document",
        "
    CREATE TABLE intake_project (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        45,
        "ceiling height (ADR-0017): one project value the plan cannot show; a rule with approval and an append-only history",
        "
    -- Zero rows until an operator sets it: no height is ever assumed.
    CREATE TABLE ceiling_height (
        id            INTEGER PRIMARY KEY CHECK (id = 1),
        height_um     INTEGER NOT NULL CHECK (height_um > 0),
        approved_by   TEXT,
        approved_date TEXT,
        revision      INTEGER NOT NULL CHECK (revision >= 1)
    ) STRICT;
    -- One row per change, a removal included (height_um NULL).
    CREATE TABLE ceiling_height_history (
        revision      INTEGER PRIMARY KEY,
        height_um     INTEGER,
        approved_by   TEXT,
        approved_date TEXT
    ) STRICT;
    ",
    ),
    (
        46,
        "show control: lower third and still cue kinds (ADR-0018 phase 3), slide reserved for phase 2",
        "
    CREATE TABLE cues_v46 (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown','media','control','lower_third','still','slide')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow','link')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT '',
        payload      TEXT NOT NULL DEFAULT '' CHECK (payload = '' OR json_valid(payload)),
        notes        TEXT NOT NULL DEFAULT '',
        color        TEXT NOT NULL DEFAULT '' CHECK (color IN ('','red','orange','yellow','green','blue','purple')),
        triggers     TEXT NOT NULL DEFAULT '' CHECK (triggers = '' OR json_valid(triggers))
    ) STRICT;
    INSERT INTO cues_v46 (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers)
        SELECT id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers FROM cues;
    DROP TABLE cues;
    ALTER TABLE cues_v46 RENAME TO cues;
    ",
    ),
    (
        47,
        "network routes: which source feeds which screen (ADR-0019)",
        "
    CREATE TABLE net_routes (
        id   INTEGER PRIMARY KEY CHECK (id = 1),
        json TEXT NOT NULL CHECK (json_valid(json))
    ) STRICT;
    ",
    ),
    (
        48,
        "show control: text, timer, fade and group cue kinds",
        "
    CREATE TABLE cues_v48 (
        id           INTEGER PRIMARY KEY,
        position     INTEGER NOT NULL UNIQUE,
        number       TEXT NOT NULL DEFAULT '',
        name         TEXT NOT NULL DEFAULT '',
        kind         TEXT NOT NULL CHECK (kind IN ('memo','wait','light','osc','server','goto','countdown','media','control','lower_third','still','slide','text','timer','fade','group')),
        duration_ms  INTEGER NOT NULL DEFAULT 0 CHECK (duration_ms >= 0),
        pre_wait_ms  INTEGER NOT NULL DEFAULT 0 CHECK (pre_wait_ms >= 0),
        post_wait_ms INTEGER NOT NULL DEFAULT 0 CHECK (post_wait_ms >= 0),
        cont         TEXT NOT NULL DEFAULT 'none' CHECK (cont IN ('none','continue','follow','link')),
        armed        INTEGER NOT NULL DEFAULT 1 CHECK (armed IN (0,1)),
        protocol     TEXT NOT NULL DEFAULT '' CHECK (protocol IN ('','sacn','artnet')),
        universe     INTEGER NOT NULL DEFAULT 0 CHECK (universe BETWEEN 0 AND 63999),
        host         TEXT NOT NULL DEFAULT '',
        channels     TEXT NOT NULL DEFAULT '',
        fade_ms      INTEGER NOT NULL DEFAULT 0 CHECK (fade_ms >= 0),
        osc_address  TEXT NOT NULL DEFAULT '',
        osc_args     TEXT NOT NULL DEFAULT '',
        payload      TEXT NOT NULL DEFAULT '' CHECK (payload = '' OR json_valid(payload)),
        notes        TEXT NOT NULL DEFAULT '',
        color        TEXT NOT NULL DEFAULT '' CHECK (color IN ('','red','orange','yellow','green','blue','purple')),
        triggers     TEXT NOT NULL DEFAULT '' CHECK (triggers = '' OR json_valid(triggers))
    ) STRICT;
    INSERT INTO cues_v48 (id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers)
        SELECT id, position, number, name, kind, duration_ms, pre_wait_ms, post_wait_ms, cont, armed, protocol, universe, host, channels, fade_ms, osc_address, osc_args, payload, notes, color, triggers FROM cues;
    DROP TABLE cues;
    ALTER TABLE cues_v48 RENAME TO cues;
    ",
    ),
    (
        49,
        "document stamps: revision and source hash of each generated document (ideas phase 4, S1)",
        "
    CREATE TABLE doc_stamp (
        doc          TEXT NOT NULL CHECK (doc <> ''),
        revision     INTEGER NOT NULL CHECK (revision >= 1),
        source_hash  TEXT NOT NULL CHECK (length(source_hash) = 64),
        generated_at TEXT NOT NULL,
        units        TEXT NOT NULL DEFAULT '',
        unresolved   INTEGER NOT NULL DEFAULT 0 CHECK (unresolved >= 0),
        PRIMARY KEY (doc, revision)
    ) STRICT;
    CREATE TRIGGER doc_stamp_no_update BEFORE UPDATE ON doc_stamp
        BEGIN SELECT RAISE(ABORT, 'doc_stamp is append-only'); END;
    CREATE TRIGGER doc_stamp_no_delete BEFORE DELETE ON doc_stamp
        BEGIN SELECT RAISE(ABORT, 'doc_stamp is append-only'); END;
    ",
    ),
    (
        50,
        "checked-out-by notes: advisory, append-only log (ideas phase 4, S5)",
        "
    CREATE TABLE sf_checkout_log (
        id        INTEGER PRIMARY KEY AUTOINCREMENT,
        record_id TEXT NOT NULL REFERENCES sf_record(id),
        person    TEXT NOT NULL CHECK (length(trim(person)) > 0),
        action    TEXT NOT NULL CHECK (action IN ('out', 'in', 'taken')),
        note      TEXT NOT NULL DEFAULT '',
        at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
    ) STRICT;
    CREATE TRIGGER sf_checkout_log_no_update BEFORE UPDATE ON sf_checkout_log
        BEGIN SELECT RAISE(ABORT, 'sf_checkout_log is append-only'); END;
    CREATE TRIGGER sf_checkout_log_no_delete BEFORE DELETE ON sf_checkout_log
        BEGIN SELECT RAISE(ABORT, 'sf_checkout_log is append-only'); END;
    ",
    ),
    (
        51,
        "route type on each traced route: tray, conduit, rack-to-rack, room-to-room, other (ADR-0022)",
        "
    ALTER TABLE traced_routes ADD COLUMN route_type TEXT;
    ",
    ),
    (
        52,
        "cable id rule: optional pattern and one high-water counter per prefix (ADR-0022)",
        "
    CREATE TABLE cable_id_rule (
        id      INTEGER PRIMARY KEY CHECK (id = 1),
        pattern TEXT NOT NULL DEFAULT ''
    ) STRICT;
    INSERT INTO cable_id_rule (id, pattern) VALUES (1, '');
    CREATE TABLE cable_id_counter (
        prefix TEXT PRIMARY KEY,
        last   INTEGER NOT NULL CHECK (last >= 0)
    ) STRICT;
    ",
    ),
    (
        53,
        "cable label template: three text lines per label (ADR-0022)",
        "
    CREATE TABLE cable_label_template (
        id    INTEGER PRIMARY KEY CHECK (id = 1),
        line1 TEXT NOT NULL,
        line2 TEXT NOT NULL,
        line3 TEXT NOT NULL
    ) STRICT;
    INSERT INTO cable_label_template (id, line1, line2, line3)
        VALUES (1, '{cable}', '{from} > {to}', '{length}  {type}');
    ",
    ),
    (
        54,
        "cable path sections: named parts of a department, and the section of each traced route",
        "
    ALTER TABLE traced_routes ADD COLUMN section TEXT;
    CREATE TABLE cable_sections (
        department TEXT NOT NULL,
        name       TEXT NOT NULL,
        position   INTEGER NOT NULL,
        PRIMARY KEY (department, name)
    ) STRICT;
    ",
    ),
];

pub const LATEST_SCHEMA_VERSION: i64 = MIGRATIONS[MIGRATIONS.len() - 1].0;

/// One route with the rules and stock catalog it is calculated with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredRoute {
    pub label: String,
    pub route: Route,
    pub rules: Vec<RoutingRule>,
    /// `None` when no catalog was given (the domain flags it).
    pub catalog: Option<StockCatalog>,
    /// True when the route is built-in sample data (drives the UI banner).
    pub synthetic: bool,
}

/// SQL of one released migration (used by upgrade tests).
pub fn migration_sql(version: i64) -> Option<&'static str> {
    MIGRATIONS.iter().find(|m| m.0 == version).map(|m| m.2)
}

#[derive(Debug)]
pub enum StoreError {
    NotFound(PathBuf),
    AlreadyExists(PathBuf),
    /// A SQLite file that is not a CablePath project; it was not modified.
    NotAProject(PathBuf),
    /// The folder a new project should go in does not exist.
    ParentMissing(PathBuf),
    SchemaTooNew {
        found: i64,
        supported: i64,
    },
    /// Stored data that cannot be mapped back to domain values.
    Corrupt(String),
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    /// A source path must be absolute (it is recorded as evidence).
    SourceNotAbsolute(PathBuf),
    /// Missing, a folder, or otherwise not a regular file.
    SourceNotAFile(PathBuf),
    /// Files inside the project folder are not originals.
    SourceInsideProject(PathBuf),
    /// No registered source has this id.
    UnknownSource(String),
    /// A show file rule refused the write (ADR-0010). Nothing was written.
    ShowFile(cablepath_showfile::WriteError),
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::NotFound(p) => write!(f, "no project at {}", p.display()),
            StoreError::AlreadyExists(p) => write!(f, "{} already exists", p.display()),
            StoreError::NotAProject(p) => {
                write!(f, "{} is not a CablePath project", p.display())
            }
            StoreError::ParentMissing(p) => write!(f, "folder {} does not exist", p.display()),
            StoreError::SchemaTooNew { found, supported } => write!(
                f,
                "project schema version {found} is newer than this app supports ({supported})"
            ),
            StoreError::Corrupt(m) => write!(f, "corrupt project data: {m}"),
            StoreError::Io(e) => write!(f, "file error: {e}"),
            StoreError::Sqlite(e) => write!(f, "database error: {e}"),
            StoreError::SourceNotAbsolute(p) => {
                write!(f, "source path must be absolute: {}", p.display())
            }
            StoreError::SourceNotAFile(p) => write!(f, "{} is not a file", p.display()),
            StoreError::SourceInsideProject(p) => {
                write!(f, "{} is inside the project folder", p.display())
            }
            StoreError::UnknownSource(id) => write!(f, "unknown source id: {id}"),
            StoreError::ShowFile(e) => write!(f, "show file: {e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        StoreError::Sqlite(e)
    }
}

impl From<cablepath_showfile::WriteError> for StoreError {
    fn from(e: cablepath_showfile::WriteError) -> Self {
        StoreError::ShowFile(e)
    }
}

impl From<std::io::Error> for StoreError {
    fn from(e: std::io::Error) -> Self {
        StoreError::Io(e)
    }
}

#[derive(Debug)]
pub struct ProjectStore {
    conn: Connection,
    /// The `.cablepath` project folder.
    dir: PathBuf,
}

mod activity;
mod archive;
mod audio;
mod backups;
mod cable_departments;
pub mod cable_ids;
mod cable_sections;
mod ceiling;
mod changes;
mod checkouts;
mod cuelist;
mod deps;
mod docstamps;
mod drawings;
mod equipment;
mod gear;
mod intake;
mod label_template;
mod ledwall;
mod measurement;
mod net_routes;
mod package_file;
mod permissions;
mod reports;
mod revisions;
mod rigging;
mod route_type;
mod show;
mod showfile;
mod signal;
mod sources;
mod stock;
mod sync;
mod validation;
mod workspace;
pub use activity::{ActivityEvent, ActivityFilter};
pub use archive::{ARCHIVE_DIR, ArchiveInfo, MANIFEST, publish_new_file, verify_archive};
pub use backups::{
    BACKUP_DIR, BACKUP_EXT, BackupInfo, RestoreReport, check_backup, list_backups_in,
    restore_backup,
};
pub use cable_departments::{CableDepartmentRecord, check_color as check_cable_color};
pub use cable_sections::CableSectionRecord;
pub use ceiling::CeilingRecord;
pub use changes::{ChangeRecord, CoordinationSummary, NotificationRecord, Outcome};
pub use checkouts::Checkout;
pub use cuelist::{CueListRecord, CueRecord, FixtureRecord, ServerRecord};
pub use deps::{Impact, RefHit, RefRecord, RuleHit, RuleRecord, SharedResource, UnresolvedRef};
pub use docstamps::{DocStamp, source_hash as doc_source_hash};
pub use drawings::{Clash, OverlayItem};
pub use equipment::{
    ApplySummary, EquipmentError, EquipmentRecord, ImportBatch, StagedRow, StagedStatus,
};
pub use intake::IntakeDocs;
pub use label_template::{DEFAULT_LABEL_LINES, check_label_lines};
pub use package_file::{PACKAGE_EXT, read_package_file, write_package_file};
pub use permissions::GrantRecord;
pub use revisions::{FieldDiff, RevertPreview, version_label};
pub use route_type::{ROUTE_TYPES, check_route_type};
pub use show::ShowRecord;
pub use showfile::{
    DepartmentWorkspace, MasterSummary, RecordFilter, SfDepartment, SfDepartmentRevision, SfRecord,
    SfRevision, SfWrite, ShowInfo,
};
pub use signal::SignalFlowRecord;
pub use sources::{Registration, SourceCheck, SourceFile, SourcePolicy, sha256_file};
pub use stock::StockRecord;
pub use sync::{ConflictRecord, PreviewItem, Resolution, SyncLogRecord, SyncReport};
pub use validation::{DispositionHistoryRecord, DispositionRecord};
pub use workspace::{
    CableTypeRecord, PlannedRecord, SharedRunRecord, SheetEditHistoryRecord, SheetEditRecord,
    SheetLinkRecord, SheetReadingRecord, SlackRecord, StockSource, TracedRecord, WorkspaceRecord,
};

fn db_path(dir: &Path) -> PathBuf {
    dir.join("data").join("project.sqlite")
}

/// A backup name that does not overwrite an earlier backup.
fn backup_path(db: &Path, version: i64) -> PathBuf {
    let base = db.with_file_name(format!("project.sqlite.v{version}.bak"));
    if !base.exists() {
        return base;
    }
    (1..)
        .map(|n| db.with_file_name(format!("project.sqlite.v{version}.{n}.bak")))
        .find(|p| !p.exists())
        .expect("an unused backup name")
}

impl ProjectStore {
    /// Create a new project folder inside an existing parent folder. Refuses
    /// any existing path; on failure removes only what this call created.
    pub fn create(dir: &Path) -> Result<Self, StoreError> {
        let parent = match dir.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        if !parent.is_dir() {
            return Err(StoreError::ParentMissing(parent.to_path_buf()));
        }
        // Atomic: fails if anything already exists at `dir`.
        match std::fs::create_dir(dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(StoreError::AlreadyExists(dir.to_path_buf()));
            }
            Err(e) => return Err(e.into()),
        }
        let made = (|| {
            std::fs::create_dir(dir.join("data"))?;
            let mut conn = Connection::open(db_path(dir))?;
            {
                let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
                tx.execute_batch(&format!("PRAGMA application_id = {APPLICATION_ID};"))?;
                tx.execute_batch(SCHEMA_MIGRATIONS_TABLE)?;
                tx.commit()?;
            }
            Self::connect(conn, dir)
        })();
        if made.is_err() {
            let _ = std::fs::remove_dir_all(dir);
        }
        made
    }

    /// Open an existing project, applying any pending migrations.
    pub fn open(dir: &Path) -> Result<Self, StoreError> {
        let path = db_path(dir);
        if !path.is_file() {
            return Err(StoreError::NotFound(dir.to_path_buf()));
        }
        let conn = Connection::open_with_flags(
            &path,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        // Identify the file with reads only before anything is written.
        if !is_cablepath_db(&conn)? {
            return Err(StoreError::NotAProject(dir.to_path_buf()));
        }
        Self::connect(conn, dir)
    }

    fn connect(mut conn: Connection, dir: &Path) -> Result<Self, StoreError> {
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let seen = current_version(&conn)?;
        if seen > LATEST_SCHEMA_VERSION {
            return Err(StoreError::SchemaTooNew {
                found: seen,
                supported: LATEST_SCHEMA_VERSION,
            });
        }
        if seen < LATEST_SCHEMA_VERSION {
            // Re-read under the write lock: another process may have migrated.
            let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let found = current_version(&tx)?;
            if found > LATEST_SCHEMA_VERSION {
                return Err(StoreError::SchemaTooNew {
                    found,
                    supported: LATEST_SCHEMA_VERSION,
                });
            }
            if found > 0 {
                // The write lock is held and nothing is written yet, so the
                // file on disk is a consistent copy of version `found`.
                let db = db_path(dir);
                std::fs::copy(&db, backup_path(&db, found))?;
            }
            for &(version, name, sql) in MIGRATIONS.iter().filter(|m| m.0 > found) {
                tx.execute_batch(sql)?;
                tx.execute(
                    "INSERT INTO schema_migrations (version, name) VALUES (?1, ?2)",
                    params![version, name],
                )?;
            }
            tx.execute_batch(&format!("PRAGMA application_id = {APPLICATION_ID};"))?;
            tx.commit()?;
        }
        Ok(ProjectStore {
            conn,
            dir: dir.to_path_buf(),
        })
    }

    pub fn schema_version(&self) -> Result<i64, StoreError> {
        current_version(&self.conn)
    }

    /// Replace all stored routes in one transaction (all or nothing).
    /// This keeps no history: revisions and review overrides arrive with
    /// takeoff revisions (M1.5).
    pub fn save(&mut self, routes: &[StoredRoute]) -> Result<(), StoreError> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM routes", [])?;
        for (pos, r) in routes.iter().enumerate() {
            insert_route(&tx, pos as i64, r)?;
        }
        tx.commit()?;
        Ok(())
    }

    /// All stored routes, in the order they were saved.
    pub fn load(&self) -> Result<Vec<StoredRoute>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT pk, id, label, catalog_revision, synthetic FROM routes ORDER BY position",
        )?;
        let heads = stmt
            .query_map([], |row| {
                Ok((
                    row.get::<_, i64>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, Option<String>>(3)?,
                    row.get::<_, bool>(4)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        heads
            .into_iter()
            .map(|(pk, id, label, revision, synthetic)| {
                let lengths = self.load_catalog(pk)?;
                let catalog = match revision {
                    Some(revision) => Some(StockCatalog { revision, lengths }),
                    None if lengths.is_empty() => None,
                    None => {
                        return Err(StoreError::Corrupt(format!(
                            "route {id} has catalog lengths but no catalog"
                        )));
                    }
                };
                Ok(StoredRoute {
                    label,
                    rules: self.load_rules(pk, &id)?,
                    catalog,
                    synthetic,
                    route: Route {
                        segments: self.load_segments(pk, &id)?,
                        id,
                    },
                })
            })
            .collect()
    }

    fn load_segments(&self, pk: i64, route_id: &str) -> Result<Vec<RouteSegment>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, source_ref, measured_um, unresolved_reason FROM segments
             WHERE route_pk = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([pk], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, Option<i64>>(2)?,
                    row.get::<_, Option<String>>(3)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, source, um, reason)| {
                let status = match (um, reason) {
                    (Some(um), None) => SegmentStatus::Measured(Length::from_um(um)),
                    (None, Some(reason)) => SegmentStatus::Unresolved { reason },
                    _ => {
                        return Err(StoreError::Corrupt(format!(
                            "segment {route_id}/{id} is neither measured nor unresolved"
                        )));
                    }
                };
                Ok(RouteSegment {
                    id,
                    source: SourceRef(source),
                    status,
                })
            })
            .collect()
    }

    fn load_rules(&self, pk: i64, route_id: &str) -> Result<Vec<RoutingRule>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT id, name, kind, length_um, approved_by, approved_date, revision
             FROM rules WHERE route_pk = ?1 ORDER BY position",
        )?;
        let rows = stmt
            .query_map([pk], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, i64>(3)?,
                    row.get::<_, Option<String>>(4)?,
                    row.get::<_, Option<String>>(5)?,
                    row.get::<_, i64>(6)?,
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|(id, name, kind, um, by, date, revision)| {
                let corrupt =
                    |what: &str| StoreError::Corrupt(format!("rule {route_id}/{id}: {what}"));
                let kind = kind_from_str(&kind).ok_or_else(|| corrupt("unknown kind"))?;
                let approval = match (by, date) {
                    (Some(by), Some(date)) => Approval::Approved { by, date },
                    (None, None) => Approval::Pending,
                    _ => return Err(corrupt("half-recorded approval")),
                };
                let revision =
                    u32::try_from(revision).map_err(|_| corrupt("revision out of range"))?;
                Ok(RoutingRule {
                    id: id.clone(),
                    name,
                    kind,
                    length: Length::from_um(um),
                    approval,
                    revision,
                })
            })
            .collect()
    }

    fn load_catalog(&self, pk: i64) -> Result<Vec<Length>, StoreError> {
        let mut stmt = self.conn.prepare(
            "SELECT length_um FROM catalog_lengths WHERE route_pk = ?1 ORDER BY position",
        )?;
        let lengths = stmt
            .query_map([pk], |row| row.get::<_, i64>(0).map(Length::from_um))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(lengths)
    }
}

/// Read-only check: our application_id, or (projects from before v3) an
/// unmarked file whose schema has the `schema_migrations` table.
fn is_cablepath_db(conn: &Connection) -> Result<bool, StoreError> {
    let app_id: i32 = conn.query_row("PRAGMA application_id", [], |r| r.get(0))?;
    if app_id == APPLICATION_ID {
        return Ok(true);
    }
    if app_id != 0 {
        return Ok(false);
    }
    let has_migrations: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM sqlite_master
         WHERE type = 'table' AND name = 'schema_migrations')",
        [],
        |r| r.get(0),
    )?;
    Ok(has_migrations)
}

fn current_version(conn: &Connection) -> Result<i64, StoreError> {
    Ok(conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
        [],
        |r| r.get(0),
    )?)
}

fn insert_route(tx: &Transaction, pos: i64, r: &StoredRoute) -> Result<(), StoreError> {
    tx.execute(
        "INSERT INTO routes (id, position, label, catalog_revision, synthetic)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![
            r.route.id,
            pos,
            r.label,
            r.catalog.as_ref().map(|c| c.revision.as_str()),
            r.synthetic
        ],
    )?;
    let pk = tx.last_insert_rowid();
    for (i, s) in r.route.segments.iter().enumerate() {
        let (um, reason) = match &s.status {
            SegmentStatus::Measured(l) => (Some(l.um()), None),
            SegmentStatus::Unresolved { reason } => (None, Some(reason.as_str())),
        };
        tx.execute(
            "INSERT INTO segments (route_pk, position, id, source_ref, measured_um, unresolved_reason)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![pk, i as i64, s.id, s.source.0, um, reason],
        )?;
    }
    for (i, rule) in r.rules.iter().enumerate() {
        let (by, date) = match &rule.approval {
            Approval::Approved { by, date } => (Some(by.as_str()), Some(date.as_str())),
            Approval::Pending => (None, None),
        };
        tx.execute(
            "INSERT INTO rules (route_pk, position, id, name, kind, length_um, approved_by, approved_date, revision)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                pk,
                i as i64,
                rule.id,
                rule.name,
                kind_to_str(rule.kind),
                rule.length.um(),
                by,
                date,
                rule.revision
            ],
        )?;
    }
    for (i, l) in r.catalog.iter().flat_map(|c| &c.lengths).enumerate() {
        tx.execute(
            "INSERT INTO catalog_lengths (route_pk, position, length_um) VALUES (?1, ?2, ?3)",
            params![pk, i as i64, l.um()],
        )?;
    }
    Ok(())
}

fn kind_to_str(k: RuleKind) -> &'static str {
    match k {
        RuleKind::VerticalTransition => "vertical_transition",
        RuleKind::Slack => "slack",
        RuleKind::ServiceLoop => "service_loop",
        RuleKind::Allowance => "allowance",
    }
}

fn kind_from_str(s: &str) -> Option<RuleKind> {
    Some(match s {
        "vertical_transition" => RuleKind::VerticalTransition,
        "slack" => RuleKind::Slack,
        "service_loop" => RuleKind::ServiceLoop,
        "allowance" => RuleKind::Allowance,
        _ => return None,
    })
}
