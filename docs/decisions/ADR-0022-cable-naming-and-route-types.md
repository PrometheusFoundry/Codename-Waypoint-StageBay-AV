# ADR-0022: Cable naming and route types

Status: ACCEPTED. Route types (PR 411), JSON export (PR 412) and the cable ID rule are built; five-length columns follow.

## Decisions
- Route type is one optional value per traced route: `tray`, `conduit`,
  `rack_to_rack`, `room_to_room`, `other:<text>` (1 to 40 characters) or not set.
  Not set is the default and never blocks a cable.
- It is a label for reports and filtering. No length, slack or stock choice
  depends on it (tested).
- Stored in `traced_routes.route_type` (migration 51), saved with the workspace.
- Cable ID format (decided by the project owner): `{DEPT}-{TYPE}-{nnn}`, for
  example `AUD-XLR-001`, counter per department + type pair, IDs never reused.
  Default stays `C-nnn` until a project opts in. Not built yet.
- Five lengths: screen shows measured, final and standard stock with a details
  fold; XLSX details sheet and JSON carry all five. Not built yet.

## Consequences
Old projects open unchanged (column is nullable). Tests that rewind the schema
must drop the column.
