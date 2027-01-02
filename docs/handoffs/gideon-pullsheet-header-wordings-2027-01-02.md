# Pull sheet header wordings (2027-01-02)

Owner: Claude (cloud session). Scope: a cable sheet whose headers are worded differently from the
alias table read as zero cables.

## Found (VERIFIED, synthetic CSV probe, 17 wordings)
11 of 17 realistic header wordings gave `missing` columns and no rows: `Source Location` / `Destination Location`,
`From Location`, `Loc A`/`Loc B`, `Start`/`End`, `Vers`, `From Device`, `From (Source)`, `Cable Name`, `Run`, `Line`.
Headers were matched by exact name only.

## Changed
- `crates/pullsheet/src/lib.rs`: more aliases; a second pass that matches a name as whole words inside a
  header (names under four letters only at the start, so `Qty to pull` is never a destination);
  when no line maps, the guessed header line is the one naming the most columns, not line 1.
- Tests: `crates/pullsheet/tests/header_mapping.rs` (three new tests); two existing fixtures used
  `Start`/`End` as "unknown" names and now use `Alpha`/`Omega`.

## Checks
| Check | Status |
|---|---|
| `cargo test -p cablepath-pullsheet -p cablepath-intake -p cablepath-app-core` | VERIFIED, 0 failures |
| clippy `-D warnings` on cablepath-pullsheet | VERIFIED |
| A real client pull sheet | NOT RUN: none available, never in git |
| Windows window, Tauri UI walk-through | NOT RUN |

## Not done / next
- Real pull sheets are often packing checklists (QTÉ | OUT | item) with no origin/destination: they go through
  the intake equipment reader, not the cable-per-row takeoff.
- Plain-language wording of the "columns not found" message (French text in `auto_mapping`) left unchanged:
  it is translated through i18n tables; needs a UI pass with a visual check.
- Ease-of-use review of the takeoff screens needs a running window (PC or cloud Tauri E2E).

## Storage & Cleanup Report
- Disk space before: 60 GB available. After: not re-measured (NOT RUN).
- Build artifacts removed: none. `target/` kept for rebuild speed.
- Skipped: `cargo clean` (not justified).

## Addendum: Cable Path sections and department pop-up (same day)
- Migration 54 (`cable_sections`, `traced_routes.section`); `trace_with_section`, `add_section`, `set_section_many` in app-core; Tauri commands `ws_add_section`, `ws_set_section_many`, `ws_trace_typed` takes `section`.
- UI: department pop-up opens when the route tool starts, then asks the section; "You are making cables for" bar; sections listed under each department; ceiling height card has a help line. Exports write `Department > Section`.
- Checks: tests pass for pullsheet, intake, project-store, app-core (`sections.rs`), export, app-dto, desktop-ui (VERIFIED, Linux). Real Tauri window in Xvfb (tauri-driver): create project, import synthetic DXF, start path, pick Sound, type a new section, trace, no second pop-up: VERIFIED. Windows, macOS, real client files: NOT RUN.
- Not done: assigning a section to an already traced cable from the takeoff table; per-section ceiling height (one project height only).

## Storage & Cleanup Report (addendum)
- Disk: 60 GB free at start; the volume filled once during UI test builds (`target/debug` reached 49 GB). Removed with `cargo clean -p` for desktop-ui, app-core, project-store, export and the incremental cache (about 43 GB). 39 GB free at the end. `target/` remains the largest directory (over the 5 GB flag).

## Addendum: plain words pass

Scope: wording only, no calculation or storage change.

- Cable list and details badge: a cable whose drawing is fully measured and whose only blocking finding is `STOCK_CATALOG_MISSING` now shows "Type de câble requis" / "Needs a cable type". Any other cause keeps NON RÉSOLU / UNRESOLVED (unchanged in exports, inspector and rigging).
- Takeoff summary hint "exclus du total" becomes "pas encore mesurés" / "not measured yet".
- "Par chemin" becomes "Saisir l'emplacement du fichier" / "Type the file location" (project, drawing and LED wall pages).
- Checks: desktop-ui `render` 108, `workspace_ui` 28, `i18n_msg` 5, `start_guide` 1, `department_prompt` 6, lib 67 all passed (debug info off, -j2). NOT RUN: export tests (no export text changed), real window, Windows.

### Storage & Cleanup Report
- Disk before/after: UNVERIFIED (cloud session, not measured at start). Build artifacts removed: `cargo clean -p cablepath-desktop-ui`. Skipped: full `cargo clean` (policy). Recommended: keep using `cargo clean -p` after UI test runs.
