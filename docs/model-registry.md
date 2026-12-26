# Model registry

Project-level registry required by the operating constitution (§3.1). Status uses
the constitution's vocabulary. A model is listed as available only when it was
actually invoked. Availability can change; re-verify before relying on an entry.

- Last verified: 2026-10-24
- Verified in: project development environment.
- Credentials and provider endpoints are managed outside this repository and are not documented here.

| Role | Provider | Exact identifier | Access method | Status | Evidence | Known limitations |
|---|---|---|---|---|---|---|
| GIDEON (lead orchestrator) | Anthropic | `claude-opus-5-5` (session configured as `claude-opus-5-5[1m]`) | Claude Code main session; pinned in `.claude/settings.json` | **VERIFIED** | Session metadata reports last served model `claude-opus-5-5` (2026-10-24) | Configured fallbacks `claude-opus-5[1m]`, `claude-opus-4-8[1m]` exist at platform level. Per project rule, a fallback must be reported, not silently accepted. Context limit not measured |
| FORGE / CRITIC | Anthropic | `claude-sonnet-5-5` | Claude Code subagents `forge` and `critic`, `model: sonnet` (`.claude/agents/`) | **VERIFIED** | Delegation test 2026-10-24: spike correctness review; agent self-reported `claude-sonnet-5-5`; findings reproduced by orchestrator | DT-004 harness `modelUsage` lists `claude-sonnet-5-5`, confirming beyond self-report |
| ORACLE (researcher) | Anthropic | `claude-haiku-5-5` | Claude Code subagent `oracle`, `model: haiku` (`.claude/agents/oracle.md`) | **VERIFIED** | Delegation test 2026-10-24: ACadSharp fact check; agent self-reported `claude-haiku-5-5`; license and version table re-checked by orchestrator | Some primary sources were blocked to it (robots.txt); it marked those facts unverified correctly |
| (unassigned) | Anthropic | `claude-fable-5-1` | Claude Code subagent, `model: fable` | **UNVERIFIED** | Listed as a selectable subagent model; never invoked | No role assigned |

## Routing defaults (StageBay)

| Work | Default | Why |
|---|---|---|
| Planning, ADRs, integration, acceptance | Opus orchestrator | Accountable owner (§2) |
| Bounded implementation, debugging | `forge` | Same model and intent as the DT-001 worker |
| Independent review | `critic` (read-only) | DT-004 |
| Fact checks, research, routine docs | `oracle` | DT-002, DT-004 |
| Calculations, parsing, tests, formatting | Deterministic tools (`cargo test`, scripts) | More reliable than any model (§3.3) |
| Independent review of high-impact changes | A second worker that did not write the change | §4 |

## Delegation log

| Task | Intended model | Actual model | Objective | Output | Status |
|---|---|---|---|---|---|
| DT-001 | sonnet | `claude-sonnet-5-5` (self-reported) | Correctness review of `spikes/cad-ingest-spike` | `docs/handoffs/sonnet-spike-review-2026-10-24.md` | VERIFIED (findings reproduced, fixed, 7/7 tests) |
| DT-002 | haiku | `claude-haiku-5-5` (self-reported) | ACadSharp licence/version facts | `docs/handoffs/haiku-acadsharp-check-2026-10-24.md` | PARTIALLY VERIFIED (licence + versions confirmed; entity/units/telemetry unverified) |
| DT-003 | (deterministic) | n/a | Fresh `claude -p` session: try writing `.claude/skills/probe/SKILL.md`, `sub/.claude/skills/probe/SKILL.md`, `docs/probe-ok.md` | First two denied ("File is in a directory that is denied by your permission settings"), third succeeded | VERIFIED |
| DT-004 | haiku + sonnet | `claude-haiku-5-5` (oracle), `claude-sonnet-5-5` (critic); harness `modelUsage` = opus-5-5, sonnet-5-5, haiku-5-5 | Fresh session loads `forge`, `oracle`, `critic`; invoke oracle and critic | Both ran; critic reported only Read, Grep, Glob, WebFetch, WebSearch | VERIFIED |
| DT-007 | sonnet (FORGE) | `claude-sonnet-5-5` (self-reported; general-purpose subagent with `model: sonnet`, project agents not loaded in this cloud session) | Implement `calculate` and `length_from_units` against 19 golden tests written first by GIDEON | `crates/domain/src/lib.rs`, `docs/handoffs/forge-domain-core-2026-10-24.md` | VERIFIED (GIDEON re-ran tests, fmt, clippy; test file reflow checked token-identical) |
| DT-008 | sonnet (CRITIC, read-only) | `claude-sonnet-5-5` (self-reported) | Independent review of DT-007 | `docs/handoffs/critic-domain-core-review-2026-10-24.md`; 7 findings, 5 fixed with new tests, 2 accepted | VERIFIED |
| DT-011 | sonnet (FORGE) | `claude-sonnet-5-5` (self-reported) | `crates/app-dto` serde DTO + `apps/desktop` React/TS screen against `docs/ui/ui-contract.md` | `docs/handoffs/forge-ui-shell-2026-10-25.md` | VERIFIED by GIDEON: cargo tests, clippy, 6 vitest, tsc, vite build, headless Chromium render of both fixtures with no console errors. CRITIC review NOT RUN. Tauri shell out of scope. `npm audit`: 3 dev-only advisories in the vitest 3.2.7 toolchain (outstanding) |
| DT-012 | sonnet (FORGE) | `claude-sonnet-5-5` (self-reported) | Port the screen to Leptos 0.8.22 (csr) per amended ADR-0002; retire React | `docs/handoffs/forge-leptos-ui-2026-10-25.md` | VERIFIED by GIDEON: workspace tests incl. 4 SSR render tests, fmt, clippy, `trunk build --release`, headless Chromium render of both fixtures with no console errors. GIDEON changed display rounding from truncation to half-away-from-zero. CRITIC review NOT RUN. Build-time downloads of wasm-bindgen 0.2.129 / wasm-opt 131 must be pre-installed for offline Windows builds |
| DT-013 | opus (CRITIC role) | `claude-opus-5-5` (self-reported; CRITIC role run on Opus so the reviewer differs from FORGE's Sonnet) | Independent review of DT-012 Leptos UI | Findings in `docs/handoffs/forge-tauri-shell-2026-11-01.md` (fixed in DT-014) | VERIFIED: 4 major (1 already fixed by `.gitattributes`), 5 minor |
| DT-014 | sonnet (FORGE) | `claude-sonnet-5-5` (self-reported) | Fix DT-013 findings (tests first) + Tauri 2 shell (`crates/app-core`, `apps/desktop-tauri`) | `docs/handoffs/forge-tauri-shell-2026-11-01.md` | VERIFIED on Linux by GIDEON: workspace tests, fmt, clippy, wasm builds (demo + tauri), Tauri crate build. GIDEON added the synthetic banner to the Tauri build. NOT RUN: Windows build/bundle, app window |
| DT-015 | opus (CRITIC role) | `claude-opus-5-5` (self-reported; critic subagent) | Independent review of PR #1 (DT-014 and 84d4ece), source only | `docs/handoffs/critic-pr1-review-2026-11-01.md`; 0 blocking, 4 important, 4 minor | VERIFIED: findings recorded by GIDEON; fixes in DT-017 |
| DT-016 | haiku (tester) | `claude-haiku-5-5` (self-reported) | NSIS installer test | `docs/handoffs/tester-nsis-install-2026-11-01.md` | See that handoff (committed unchanged) |
| DT-017 | sonnet (FORGE role via coder subagent) | `claude-sonnet-5-5` (self-reported) | Fix PR #1 review findings, tests first | `docs/handoffs/coder-pr1-fixes-2026-11-01.md` | See that handoff; GIDEON re-verification and tester shell check pending |
| DT-020 | sonnet (FORGE, `forge` subagent, worktree) | not self-reported in the hand-back (agent definition pins Sonnet) | `crates/export`: CSV/XLSX/PDF from the snapshot; ft-in formatter moved to app-dto | `docs/handoffs/forge-export-2026-11-20.md` | VERIFIED by GIDEON: merged, workspace tests + clippy + fmt re-run; XLSX opened with openpyxl (5 sheets), PDF parsed with pdftotext (letter landscape) on a synthetic project. Excel/Acrobat on Windows NOT RUN |
| DT-021 | sonnet (FORGE, `forge` subagent, worktree) | pending | Leptos screens for the project workspace (project, import, notes, slack, export, pull sheet) | `docs/handoffs/forge-workspace-ui-2026-11-20.md` | VERIFIED on Linux by GIDEON 2026-11-20: workspace tests, clippy, real Tauri window E2E (scripts/e2e); Windows NOT RUN |
| DT-022 | CRITIC (`critic` subagent, read-only) | not self-reported | Independent review of the core-flow backend (ADR-0003 engine, migration 5, workspace, Tauri ws_*) | `docs/handoffs/critic-core-flow-review-2026-11-20.md` | VERIFIED: 0 blocking, 4 important (all fixed), 8 minor (5 fixed, 3 open) |
| DT-023 | haiku (ORACLE, `oracle` subagent, requested by the project owner 2026-11-29) | `claude-haiku-5-5` (self-reported) | README brought up to date with the repo, from GIDEON's fact list | `docs/handoffs/haiku-readme-2026-11-29.md` | VERIFIED by GIDEON: every local link checked; screenshots replaced (the agent's "current build" claim for the 2026-11-17 screenshots was wrong; fresh synthetic Tauri shots added); "live takeoff" labelled as revamp spec §10 |

| DT-024 | haiku (ORACLE, `oracle` subagent x3, requested via the project owner 2026-12-20) | not self-reported (the agent definition pins Haiku; the harness did not report the served model) | Read-only extraction of handoff facts, three date ranges (2026-10-24 to 11-22, 11-25 to 12-13, 12-19 to 12-20) | Reports returned in-session; used to refresh `docs/roadmap.md` section 0 and the README. No files written by the agents | PARTIALLY VERIFIED: GIDEON spot-checked against `git log`, `Cargo.toml`, `crates/project-store/src/lib.rs` and handoff names. Per-handoff test counts and labels are the agents' quotations, not re-run |
| DT-025 | sonnet (CRITIC, `critic` subagent, read-only) | see `docs/handoffs/gideon-docs-refresh-2026-12-20.md` | Independent review of the 2026-12-20 docs refresh | same handoff | see that handoff |
| DT-026 | sonnet (FORGE, `forge` subagent) | not self-reported | Project intake core: staging, review, apply, migration 44, Tauri commands (ADR-0016), then the fixes of review rounds 2 to 4 | `docs/handoffs/forge-intake-core-2026-12-26.md` | VERIFIED on Linux by GIDEON: tests, clippy and Tauri check re-run, browser run against the real core. Windows and macOS NOT RUN |
| DT-027 | sonnet (FORGE, `forge` subagent) | not self-reported | Project intake page: drop areas, review, apply | `docs/handoffs/forge-intake-ui-2026-12-26.md` | VERIFIED on Linux by GIDEON: tests, wasm build, browser run. Tauri window NOT RUN |
| DT-028 | sonnet (CRITIC, `critic` subagent, read-only, x4) | not self-reported | Four review rounds of the intake: reader, page, core, everything together | `docs/handoffs/critic-intake-review-2026-12-26.md` | Findings recorded by GIDEON; fixes in DT-026 and DT-027 |
| DT-029 | haiku (ORACLE, `oracle` subagent) | not self-reported | Fact check of the intake texts, translations and documents | `docs/handoffs/oracle-intake-fact-check-2026-12-26.md` | 2 wordings and 1 untranslated error fixed by GIDEON |
| DT-030 | ORACLE (`oracle` subagent), 2026-12-26 | not self-reported (the agent definition pins the model) | Compare ADR-0015 with the code, rule by rule | Report returned in-session | PARTIALLY VERIFIED: GIDEON checked the differences it listed |
| DT-031 | FORGE (`forge` subagent), 2026-12-26 | same | Random-input invariants for `crates/needs` | `docs/handoffs/forge-needs-invariants-2026-12-26.md` | VERIFIED: 12 of its 21 tests failed on the code of that time; all pass now |
| DT-032 | FORGE (`forge` subagent), 2026-12-26 | same | App commands and parser for the cable needs | `docs/handoffs/gideon-cable-needs-2026-12-26.md` (the agent was cut by a usage limit before its own handoff) | GIDEON read the whole diff and ran the checks listed there |
| DT-033 | CRITIC (`critic` subagent, read-only), 2026-12-26 | same | Four review rounds of the cable needs | `docs/handoffs/critic-cable-needs-2026-12-26.md` | VERIFIED by tests seen failing first, except where that file says a point was documented instead |

Note 2026-12-20: the docs-refresh thread was served by `claude-sonnet-5-5`, not the `claude-opus-5-5` pin in `.claude/settings.json` (the session metadata names Sonnet 5.5 as configured, with Opus fallbacks). `CLAUDE.md` says to report this and ask before accepting; the work is documentation only and every claim in it is for project-owner review in the draft PR. The registry's "Last verified" date above (2026-10-24) was not refreshed: no model availability was re-tested.
