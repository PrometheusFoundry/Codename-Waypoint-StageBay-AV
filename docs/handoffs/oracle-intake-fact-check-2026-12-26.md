# ORACLE handoff: intake fact check (ADR-0016, slices B and C)

- **Owner:** ORACLE (Haiku 5.5), assigned by the main session. **Date:** 2026-12-26.
- **Scope:** read-only. Three checks: (1) every `tr("...")` in `apps/desktop-ui/src/intake_ui.rs` and the intake
  messages reached from `app.rs` against `apps/desktop-ui/src/i18n_en.rs`, English vs French; (2) every French
  sentence built in `crates/app-core/src/intake.rs` and `intake_bounds.rs` against `crates/app-dto/src/i18n_msg.rs`;
  (3) named facts in `docs/decisions/ADR-0016-project-intake.md` and the two FORGE intake handoffs.
- **Status:** PARTIALLY VERIFIED. Static reading and grep only. No cargo, no build, no tests run (NOT RUN, by instruction).
- **Skills used:** none invoked.
- **Files changed:** this file only.

## Sources

- Repository files at the paths and line numbers given below (working tree, branch as checked out, not committed).
- Helper scripts lived in the session scratchpad (`/tmp/claude-0/-home-user/8ae18af3-5400-5cf2-83d5-e693b7a0d6e9/scratchpad/`), outside the repository.

## Check 1: tr() texts against i18n_en.rs

- 139 `tr("...")` literals in `intake_ui.rs`, 126 unique. Every one has an `ENTRIES` key in `i18n_en.rs`. Missing: 0.
- Five department labels are passed as `tr(title)` through `fr!(...)` (`intake_ui.rs:119-123`). All five have entries
  (`Vidéo`, `Audio`, `Éclairage`, `Électricité`, `Autre`).
- `app.rs` has no intake-specific `tr` literal. Its intake messages are `intake_ui::blocked_reason()` (`app.rs:527-528`) and
  `intake_ui::refresh_failed()` (`app.rs:514`). Their literals are `intake_ui.rs:464`, `475`, `479`. All three have entries
  (`i18n_en.rs:4044`, `4072`, `4088`-`4089`).
- Numbers and negations: no digits in the intake strings. Negations (`rien`, `aucun`, `sans`, `pas`, `jamais`) are
  rendered by the English negations (`nothing`, `no`, `without`, `not`, `never`) in every entry checked.
- Page names used in the entries match the app's own labels: `Rapports` = Reports (`shell.rs:152`, `i18n_en.rs:906`);
  `Vidéo et LED` = Video & LED (`shell.rs:164`, `i18n_en.rs:794`); `Équipement et patch` = Equipment and patch
  (`shell.rs:159`, `i18n_en.rs:2561`); `Gréage et optique` = Rigging and optics (`shell.rs:160`);
  `Cable Path` = Cable Path (`shell.rs:176`).

### Mismatches (French and English do not say the same)

1. **Ticked screen (meaning differs).** `intake_ui.rs:1479`
   - FR: `Un écran coché n'a pas sa taille et ses pixels.`
   - EN (`i18n_en.rs:3968-3969`): `A ticked screen is missing its size or pixels.`
   - Code: `screen_values` (`intake_ui.rs:246-253`) returns `None` when any one of width, height, pixels-wide or
     pixels-high is missing, so the screen is blocked by any single gap. The English "or" matches the code. The French
     "n'a pas ... et ..." reads as "lacks both", which is narrower. Suggested French: `Un écran coché n'a pas sa taille ou ses pixels.`

2. **Byte units (label convention, both languages).** `intake_ui.rs:138`, `140` divide by 1024 and label the result
   `ko` / `Mo` (FR) and `kB` / `MB` (EN, `i18n_en.rs:2408-2409`). The two languages agree with each other, but `kB` and `MB`
   usually mean 1000 bytes. Suggested: `KiB` / `MiB` in English, or divide by 1000.

3. **Projection page (naming, both languages).** `intake_ui.rs:1407`
   - FR: `La distance de projection se saisit sur la page de projection.`
   - EN (`i18n_en.rs:3928-3929`): `Type the throw distance on the projection page.`
   - The throw distance is entered on the Rigging page (`rigging_ui.rs:1`, `:127-133`), whose label is `Gréage et optique` /
     `Rigging and optics` (`shell.rs:160`). Neither sentence names that page. Suggested: name it, as the button at
     `intake_ui.rs:1528` already does.

4. **Minor nuance, not a contradiction.** `Fichier illisible par la fenêtre.` (`intake_ui.rs:~821`, `i18n_en.rs:3824-3825`)
   means "unreadable by the window"; EN "The window could not read the file." is close enough.

Not a mismatch, noted: `Projecteur` is translated as `Fixture` (`i18n_en.rs:3107`), the same as the existing lighting-fixture
entry, while `Projecteur vidéo` is `Video projector`.

## Check 2: French sentences in the core against i18n_msg.rs

- `i18n_msg.rs` `TEMPLATES` array is lines 12-461: 126 French/English pairs. Every pair has the same number of `{}` in both
  languages. (The file continues with code from line 464. Its string literals are not templates and were excluded.)
- Matching is run-time, on the rendered text (`i18n_msg.rs:464-508`: `capture`, `fill`, `translate`; first match wins).
  I rendered each French literal in `intake.rs` and `intake_bounds.rs` with a sample value in each `{...}` and ran the same
  capture logic. Result: every sentence that is shown to the operator has a matching template, except the cases below.
- Sentences with no template, and where they are used:
  - `intake.rs:782` `"{}, ligne {}"` and `intake.rs:1767-1768` `", page {p}"`, `"{}, ligne {}{page}"`. These are source labels
    written into the lens and item `notes` as data (`intake.rs:782`, `1768`), not refusal messages. They are not translated
    by `translate` and are French in both languages. Whether the UI shows them: UNVERIFIED.
  - `intake.rs:1090-1094`: `parsed(..., "journal d’import illisible")` builds `journal d’import illisible : {e}`. There is no
    template for that rendered form, but the error is dropped by `.unwrap_or_default()` (`intake.rs:1094`), so the operator
    does not see it. No user-visible gap found.
  - `intake.rs:229` `"{name} ({n})"` is a file-name suffix, not a sentence.
  - `intake.rs:2092`, `2098`, `2105`, `2109` are in the `#[cfg(test)]` module (starts at `intake.rs:2076`). Not shipped text.
- Pass-through messages: `{e}` from parsers and other crates is shown through templates only if its text matches one.
  Those sources (`cablepath_intake` reasons at `intake.rs:1399-1404`, `1495`; `serde_json`; `Scene::parse` at `intake.rs:1244`)
  were not checked here. UNVERIFIED.
- Display path risk (not a template gap): `refresh_failed` appends the raw core error (`intake_ui.rs:459-467`) and
  `shell.rs:111` renders the toolbar error without `tr_msg`. A core error that is French therefore shows in French on the
  English UI. Which errors reach that path: UNVERIFIED.

## Check 3: named facts in ADR-0016 and the FORGE handoffs

All of the following exist with the stated value unless listed under "Does not match".

| Claim | Where | Evidence |
|---|---|---|
| `crates/intake` crate, `cablepath_intake::detect`, `INTAKE-…` version | ADR §1, §3 | `crates/intake/src/lib.rs:26` (`INTAKE-2026-12-26`), `:86` (`detect`); package name `cablepath-intake`, `crates/intake/Cargo.toml` |
| DWG/DXF/.avoffice/.ledwall recognised by extension | ADR §1 | `crates/intake/src/lib.rs:86-91` |
| `add_drawing` | ADR §4 | `crates/app-core/src/workspace.rs:1851` |
| Migration 44, table `intake_project` | ADR §9; core handoff | `crates/project-store/src/lib.rs:1193-1196` (last migration 44), `:1196` (table) |
| `ps-<name>-<n>` item ids | ADR §8 | `crates/app-core/src/intake.rs:928` (`ps-{}-{n}`, key from `crates/intake/src/product.rs:138` slug) |
| 1920 x 1080 default screen pixels | ADR §5 | `crates/app-core/src/intake.rs:807` |
| 32 microphone channels | ADR §6 | `crates/app-core/src/intake.rs:37` (`MAX_MICROPHONES = 32`), `:847` |
| More than 50 units = one grouped item | ADR §8 | `crates/intake/src/product.rs:11` (`MAX_UNITS = 50`), used at `intake.rs:898` (`p.quantity > MAX_UNITS`) |
| 500-unit apply refusal | ADR §8 | `crates/app-core/src/intake.rs:42` (`MAX_EXPANDED = 500`), `:1595-1600` |
| Walls 1 to 500 per side | core handoff (not ADR) | `crates/app-core/src/intake.rs:40`, `:1477` |
| Staged file at most 512 MB | ADR §12; both handoffs | `crates/app-core/src/intake.rs:34` (`512 * 1024 * 1024`) |
| Table read up to 32 MB | ADR §12 | `crates/app-core/src/intake.rs:36` (`32 * 1024 * 1024`), `:525` |
| Cable sheet up to 16 MB | ADR §12 | `crates/app-core/src/workspace.rs:4024` (`MAX_SHEET_BYTES = 16 * 1024 * 1024`), used at `intake.rs:606`; message `intake.rs:607` |
| 5,000 lines per list, 5,000 items | ADR §12; core handoff | `crates/app-core/src/intake.rs:44` (`MAX_LINES`), `:46` (`MAX_ITEMS`), `:556`, `:566`, `:1585` |
| Workbook cells, 6,000,000 across all worksheets | ADR §12 | `crates/app-core/src/intake_bounds.rs:15` (`MAX_AREA`), `:55` (`before + area`, cumulative) |
| Workbook 256 MB unpacked | ADR §12 | `crates/app-core/src/intake_bounds.rs:19`, `:104` |
| Backup before any write | ADR §10 | `crates/app-core/src/intake.rs:1616` (`create_backup`); test `crates/app-core/tests/intake.rs:1498` |
| SHA-256 per file | ADR §9 | `crates/app-core/src/intake.rs:224` (`sha256_file`); `crates/project-store/src/sources.rs:70` |
| Feet-inches name `9' x 16'` | ADR §5 | `crates/intake/src/figures.rs:58`; test input `crates/app-core/tests/intake.rs:1108` |
| Staging `<temp>/stagebay-intake-<pid>-<n>`, mode 0700 | core handoff | `crates/app-core/src/intake.rs:171`, `:174`, `:1060` |
| Second file with same name shown `name (2)` | core handoff | `crates/app-core/src/intake.rs:228-232` |
| Commands `ws_intake_state`, `ws_intake_write`, `ws_intake_add`, `pick_intake_files`, `ws_intake_set`, `ws_intake_tick`, `ws_intake_remove`, `ws_intake_discard`, `ws_intake_apply` | core and UI handoffs | `apps/desktop-tauri/src-tauri/src/lib.rs:1632`, `1637`, `1652`, `1662`, `1684`, `1708`, `1718`, `1727`, `1735` |
| `intake_apply(choices, at)` | core handoff | `crates/app-core/src/intake.rs:1570-1573` |
| `intake_set`, `intake_tick` | core handoff | `crates/app-core/src/intake.rs:1343`, `:1389` |
| `release_intake` on exit; sweep at start | ADR §2 | `apps/desktop-tauri/src-tauri/src/lib.rs:2146-2151` (`RunEvent::Exit`), `:1974` (`sweep_intake_staging`); `intake.rs:1038`, `:1072` |
| `save_scratch_as` takes `&mut` | core handoff | `crates/app-core/src/scratch.rs:61-62` |
| `IntakeDocs` gained `racks`, `ip_plan` | core handoff | `crates/project-store/src/intake.rs:9-17` |
| `IntakeFileDto.note`, `IntakeSourceDto.file`, `extra_count` | core and UI handoffs | `crates/app-dto/src/intake.rs:45`, `:94`, `:126` |
| `guarded_apply`, `guarded`, panic test | core handoff | `crates/app-core/src/intake.rs:505`, `:683`; test `a_panic_in_a_reader_refuses_the_file` in the same file's test module |
| `process_alive` (Windows/macOS branch) | core handoff | `apps/desktop-tauri/src-tauri/src/lib.rs:1745` |
| `base64` 0.22.1, `calamine` 0.39.0, `quick-xml` 0.42.0, `zip` 9.10.0, `cfb` 0.16.0 | core and last-round handoffs | `crates/app-core/Cargo.toml:40`, `:43`, `:44`, `:45`, `:46`; `Cargo.lock` (`base64` 0.22.1 at line 331, `calamine` 0.39.0 at 842, `cfb` 0.16.0 at 939, `quick-xml` 0.42.0 at 4112, `zip` 9.10.0 at 6915) |
| `rusqlite` is a dev-dependency only | core handoff | `crates/app-core/Cargo.toml:50` (`[dev-dependencies]`), `:53` |
| Upload slice 2 097 150 bytes | UI handoff | `apps/desktop-ui/src/intake_ui.rs:19` (`CHUNK`) |
| `parse_length_text` | UI handoff | `apps/desktop-ui/src/format.rs:223` |
| `KEPT` audio copy | UI handoff | `apps/desktop-ui/src/audio_ui.rs:184` |
| `intake-cancel` test id | UI handoff | `apps/desktop-ui/src/intake_ui.rs:1631` |
| `.help` rule in `style.css` | UI handoff | `apps/desktop-ui/style.css:824` |
| Files named in the handoffs (all paths) | both handoffs | all listed paths exist (checked with `ls`/`test -e`); `apps/desktop-ui/intake.css`, `apps/desktop-ui/tests/intake_ui.rs`, `crates/app-core/tests/intake.rs`, `crates/project-store/tests/intake_doc.rs` |
| ADR-0005, 0006, 0011, 0014 exist, titles match | ADR "Builds on" | `docs/decisions/ADR-0005-xlsx-pull-sheets.md` ... `ADR-0014-avoffice-...md` (titles on line 1) |
| Named tests exist | both handoffs | All backticked `a_...` test names in both handoffs and the ADR (about 30) were found as `fn` in `crates/app-core/tests/intake.rs` or `crates/app-core/src/intake.rs` |
| Test counts | core handoff (last round) | `crates/app-core/tests/intake.rs` has 44 `#[test]` (matches "intake (44)"); `crates/intake/tests/intake.rs` has 34 (matches "34"); `apps/desktop-ui/tests/intake_ui.rs` has 22. Pass/fail NOT RUN |
| Stray `/t.py` | UI handoff | `/t.py` exists, 0 bytes, outside the repository. Not removed |

### Does not match or is stale

1. **Core handoff, check line.** `cargo clippy --no-deps -p app-core -p project-store --all-targets -D warnings` is marked VERIFIED.
   The package names are `cablepath-app-core` (`crates/app-core/Cargo.toml`) and `cablepath-project-store`
   (`crates/project-store/Cargo.toml`), so `-p app-core` and `-p project-store` do not name packages as written.
   Status: UNVERIFIED by run (cargo not run here), but the names do not match. Re-run with the full names.
2. **Core handoff, limits line.** "a 6,000,000-cell rectangle per worksheet" is the first-round wording. The last-round
   section says one bound over all sheets, and the code does that (`intake_bounds.rs:55`). The ADR ("worksheets together")
   matches the code. The handoff's own "where sections disagree, the last one holds" rule covers this. Stale wording only.
3. **Handoffs' "16 MB cable sheet" location.** The constant is in `workspace.rs:4024`, not in `intake.rs`. The value matches.

## Storage & Cleanup Report

- Disk space before session: 48 GB free of 252 GB (`df /`, 32% used).
- Disk space after session: 48 GB free (no build run, no files changed except this handoff).
- Storage recovered: none. No cleanup was attempted (read-only task).
- Build artifacts removed: none.
- Remaining oversized directories: `target/` 9.5 GB (under the 10 GB project flag, 5 GB per-directory flag not reached).
- Cleanup intentionally skipped: all. `/t.py` (0 bytes) is outside the repository and was left for the user, as the UI handoff asks.
- Recommended maintenance: prune `target/debug/incremental` and old test executables after the intake slices are merged.

## Checks not run

- No cargo, no tests, no clippy, no wasm build (instruction: a build is running). Test pass/fail is UNVERIFIED.
- Runtime behaviour: no page, no Tauri window, no drop, no upload, no staging folder behaviour, no `sweep` at startup.
- Content of the English word tables in `crates/intake`, and the `cablepath_intake` reason strings beyond the call sites.
- Sources of `{e}` pass-through messages (parsers, `serde_json`, `Scene::parse`).
- ADR claims without a name (for example "read-only copies", "Projects page", "one place", "license of dependencies").
- Whether the French source labels in check 2 (`intake.rs:782`, `1767-1768`) are displayed anywhere.

## Risks and open items

- French in the English UI: the toolbar error path (`shell.rs:111`) and `refresh_failed` (`intake_ui.rs:459-467`) show raw
  core text. Which core messages reach it is UNVERIFIED.
- Translation is first-match on rendered text (`i18n_msg.rs:499-508`). A future French sentence that happens to match an
  earlier template with `{}` slots would be translated with the wrong English. Not observed here; noted as a design risk.
- Items 1 to 3 under Check 1 are wording fixes; item 1 changes meaning and should be fixed before the English page is shown
  to an operator.

## Next step

Main session to decide on: (a) the screen-size wording (`intake_ui.rs:1479` and `i18n_en.rs:3968-3969`); (b) the
kB/MB convention; (c) naming the Rigging page in the projection hint (`intake_ui.rs:1407`, `i18n_en.rs:3928-3929`);
(d) re-running the clippy command with package names; (e) adding a template or confirming the display of the
`intake.rs:782` / `1767-1768` source labels.
