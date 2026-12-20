# Security and data-safety audit, 2026-12-20

Owner: thread session (Sonnet 5.5) with CRITIC x2 and ORACLE subagents. Static read; no fuzzing, no release build.
Agents invoked: CRITIC (parsers), CRITIC (Tauri/UI, AEGIS-style), ORACLE (cargo-audit). SENTINEL/AEGIS are PROPOSED roles, not defined agents; their audit style was applied by the above.

## Findings
| # | Sev | Status | Finding | Action |
|---|---|---|---|---|
| 1 | MED | VERIFIED (cargo-audit) | calamine 0.38.0 RUSTSEC-2026-0628 (fixed >=0.39.0), reachable from user .xls/.xlsb/.ods import (`pullsheet/src/lib.rs` workbook_source) | NOT FIXED: exact pin, ADR-0005; needs approved bump |
| 2 | MED | VERIFIED (cargo-audit); reach UNVERIFIED | zip 7.4.0 advisories (0368/0369/0545-0548/0367/0429, fixed >=9.0.5); archive.rs uses only ZipArchive read APIs | NOT FIXED: major bump |
| 3 | MED | UNVERIFIED | DXF/DWG third-party readers could panic on damaged files | FIXED: catch_unwind in parse_dxf and dwg_to_dxf; garbage-input test |
| 4 | MED | VERIFIED | Size caps apply to compressed file only: xlsx zip bomb / sparse sheet, DXF cap 256 MB, `verify_archive` buffers the whole DB entry in memory | NOT FIXED: needs a pre-scan of zip central directory (new dependency in pullsheet) |
| 5 | LOW | VERIFIED | metadata() then fs::read: file can grow or be a special file after the cap check | FIXED: `read_capped` (take(max+1)) in DXF, inventory, pull sheet, library CSV, stored source reads |
| 6 | LOW | VERIFIED | CSV formula guard missed leading blank/NUL/LF before `= + - @` | FIXED in export and labels (still two copies; merge later) |
| 7 | LOW | VERIFIED | serde_json 1.0.154 (0649/0650/0659), url, cookie advisories; typed parse only | NOT FIXED, low reach |
| 8 | INFO | VERIFIED | Webview-supplied absolute paths (open/import/archive dest). Mitigated: `.cablepath` check, UNC/`..` rejected, exports and archives never overwrite, restore name from list, backup restore only into a new folder. Compromised webview could read any user-readable file via previews | Accepted; native dialog + allowlist is the long-term fix |
| 9 | INFO | VERIFIED | No outbound network in apps/; CSP strict; no fs/shell/http plugins; no inner_html; offline WebView2 installer | none |
| 10 | LOW | VERIFIED | `write_new_file`/archive temp names (`.<name>.part`) are predictable and written with fs::write (follows a pre-planted symlink); local attacker only | NOT FIXED |
| 11 | LOW | UNVERIFIED | `create_archive` dest accepts UNC paths (check_project_path rejects them, archive does not) | NOT FIXED |
| 12 | WARN | VERIFIED | Unmaintained: chrono, paste, proc-macro-error, ttf-parser, zbus*; yanked serde 1.0.229 | none |

## Checks
- cargo test (workspace minus desktop-ui/tauri): all suites pass after fixes, 1 new cad test, 1 new export test. clippy on touched crates: 0 warnings.
- NOT RUN: Tauri/desktop-ui build and tests (needs trunk/webkit), Windows/macOS, fuzzing, xlsx zip-bomb RSS measurement, release-bundle CSP check, macOS config check, cargo tree for transitive HTTP crates.

## Next step
User decision on bumping calamine (>=0.39) and zip (>=9.0.5), each its own ADR-backed PR.
