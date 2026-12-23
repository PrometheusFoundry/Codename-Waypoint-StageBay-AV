# Handoff: README refresh (haiku, 2026-11-29)

- Owner: ORACLE worker (model `claude-haiku-5-5`), dispatched by GIDEON
- Date: 2026-11-29
- Branch: `claude/project-thread-e5eyjq` (not committed, not pushed)

## Scope

Bring `README.md` up to date with the repo as it is now: workspace crates, built
features on synthetic data, current screenshots, honest status and roadmap, build
notes, and the agent roles. Documentation only. No Rust was built and no code,
fixtures or other docs were touched.

## Files changed

- `README.md` (rewritten in the same style: centred header, badges, emoji
  headings, pitch, "A length with receipts", rules table, FAQ, footer)
- `docs/handoffs/haiku-readme-2026-11-29.md` (this file)

## Decisions

- Test total stated as 476 passed, 0 failed, from `cargo test --workspace --exclude cablepath-desktop-tauri` (2026-11-28), as given by GIDEON and recorded in `docs/handoffs/gideon-pullsheet-pdf-2026-11-28.md`. Not re-run by this worker. The old per-feature counts (33, 28) were removed.
- Status wording: "Built" means automated tests and cloud runs on synthetic data. Windows NOT RUN and real-client NOT RUN are stated where they apply.
- "What it looks like today" uses `docs/screenshots/command-center-synthetic.png` and `docs/screenshots/plan-tracing-synthetic.png`. Both were viewed with Read. The retired `docs/screens/ui-*.png` pair is kept in a collapsed "first prototype" block.
- Architecture diagram: built nodes are the domain, DTO, app-core, cad, pullsheet, inventory, export, project store, UI and shell. The only dashed (planned) input is PDF drawings.
- Roadmap: replaced the phase table with a short ordered "next" list. `docs/roadmap.md` is linked, and the README says its statuses are older.
- Build section: the Tauri build now shows the `trunk build --release --no-default-features --features tauri --config Trunk.toml` step inside `apps/desktop-ui` before `cargo tauri build`. The `.vscode/tasks.json` line was kept; the file exists.
- Synthetic fixtures tracked in git: DXF fixtures under `fixtures/synthetic/dxf/` and pull sheet fixtures under `crates/pullsheet/tests/fixtures/` (per `.gitignore` exceptions). Stated in the README.
- Imperial 1/16 in rounded up: stated as the team's primary display, citing ADR-0004 (its decision note dated 2026-11-18).
- DWG: listed as deferred, with ADR-0001 noted as still proposed.

## Checks

- Every local link and image path in the README was checked with `test -e` from the repo root: all exist (AGENTS.md, CLAUDE.md, docs/roadmap.md, docs/model-registry.md, docs/av-cable-calculator-implementation-plan.md, ADR-0001 to ADR-0006, two handoffs, four screenshot/screen PNGs, docs/handoffs/).
- `.vscode/tasks.json` exists.
- Crate descriptions and the Tauri command count (58 `#[tauri::command]` in `apps/desktop-tauri/src-tauri/src/lib.rs`) were checked against the source.
- Migrations: the project store defines `MIGRATIONS` in `crates/project-store/src/lib.rs` with a backup before migrating (the file header says so). The count 1–12 comes from the handoffs and was not counted by this worker.
- `git status`: only `README.md` modified, plus this new handoff.
- Not run: `cargo`, `trunk`, any test, the Tauri build, rendering of the README on GitHub.

## Known issues and unverified points

- "Live takeoff" is listed as planned, following GIDEON's note "§10 live takeoff (spec §10)". This worker could not find that term in `docs/av-cable-calculator-implementation-plan.md` (its §10 is "Milestones and exit criteria") or in the starter brief. UNVERIFIED wording. GIDEON should confirm the name or drop the item.
- The 476-test count and the "clippy, wasm32 build, real Tauri window on Linux" claims come from handoffs. They were not re-run here.
- The 58-command count is a grep of `#[tauri::command]`, not a runtime check.
- Migration count 1–12 is from handoffs (`gideon-pullsheet-*` and the store handoffs), not recounted.
- "Rental-house stock CSV" and "cable library CSV" are described as built on synthetic data, per `forge-stock-inventory-2026-11-18.md` and `gideon-library-files-2026-11-25.md`. Those handoffs were not re-read in full.
- The Windows statement is "latest stages NOT RUN", following the handoffs. The older Windows installer claim from the previous README was dropped because it was not re-verified for the current build.

## Risks

- Readers may treat "Built" as "accepted". The README says synthetic data only and that real-sample acceptance is BLOCKED, but any later edit should keep that line.
- Screenshots show synthetic data labelled as such in the UI.

## Next step

GIDEON reviews the README diff (`git diff -- README.md`), confirms or fixes the "live takeoff" name, and decides whether to commit. No commit or push was made by this worker.

## GIDEON review (2026-11-29)
- The "current desktop build" caption was wrong: `docs/screenshots/command-center-synthetic.png` and `plan-tracing-synthetic.png` date from 2026-11-17, before the workspace revamp. Replaced with three synthetic shots from the current layout (`plan-workspace-synthetic.png` from the 2026-11-25 shared-runs E2E, `takeoff-reconciliation-synthetic.png` and `pullsheet-review-synthetic.png` from the 2026-11-28 PDF E2E); the older ones are linked under "More screens".
- "Live takeoff" confirmed: it is §10 of the product revamp specification (not in the repo docs); labelled "revamp spec §10".
- All local links and image paths re-checked: present.
- DT-023 logged in docs/model-registry.md.
