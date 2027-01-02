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
