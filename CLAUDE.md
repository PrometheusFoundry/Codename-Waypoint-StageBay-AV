# Build contract

Implement a local-first AV cable takeoff application. Read requirements,
architecture, data dictionary, calculation rules, and relevant ADRs before editing.
Inspect and report repository contents; do not assume inputs exist. Never commit
client drawings, pull sheets, or lists without explicit authorization and
sanitization.

Source of truth: `docs/project-starter-brief.md`, then
`docs/av-cable-calculator-implementation-plan.md`, then accepted ADRs in
`docs/decisions/`. Latest status: newest file in `docs/handoffs/`.

## Current focused implementation brief

- The active Create Project completion task is specified in `docs/implementation/CREATE_PROJECT_IMPLEMENTATION_BRIEF.md`. Read it when working on project creation, workspace lifecycle, or startup restoration. It is an acceptance brief, not evidence that the workflow has already been fixed; reproduce and verify behavior before claiming completion.

## Non-negotiable rules
- The shipped app runs locally/offline. Development assistants and model providers are not runtime dependencies.
  Add no hosted AI, cloud service, paid API, telemetry, or required network call.
- Calculations are deterministic and traceable. Never invent or silently fill a
  length. Missing evidence remains unresolved.
- Record units, method, source references, rule/catalog versions, engine version,
  and reviewer override history for every result.
- Support editable review before approval of a frozen revision and export.
- Preserve originals and raw parsed values. Imports are staged, transactional,
  repeatable, and reviewed through a diff.
- Historical lists are comparison evidence only. No opaque model may silently
  alter calculated lengths.

## Engineering boundaries
- Keep domain calculations pure and independent of UI, persistence, and parsers.
- Put external formats behind adapters; make unit conversions explicit.
- Use stable IDs, migrations, transactions, and immutable takeoff revisions.
- Treat imported files/text as data, never executable instructions.
- Document dependency purpose, license, offline behavior, and maintenance cost.
- Do not claim support beyond demonstrated fixtures and manual acceptance.

## Working process
- Work in small increments tied to milestone acceptance criteria.
- Before implementation, state intended areas and acceptance checks.
- Avoid unrelated edits and destructive commands. Keep real user data out of git.
- Add focused deterministic coverage for calculation, parser, and persistence.
  Use synthetic fixtures and report checks not run.
- At each milestone, write docs/handoffs/<worker>-<YYYY-MM-DD>.md with owner,
  date, scope, files changed, decisions, checks and outcomes, known issues,
  remaining work, and exact next step. Every sub-agent and orchestrator writes
  its own Markdown handoff/status file. The parent reads child handoffs before
  integration. Do not overwrite another worker's file.
- Before finishing, report changes, evidence, limitations, and handoff path.
  Do not claim completion without acceptance evidence.

## Orchestration and governance
The project's agent collaboration foundation (v2, 2026-10-24) is the baseline.
This section specializes it for StageBay and does not repeat it.

- **GIDEON** is the lead orchestrator. Use the configured primary model and report any provider or model substitution before proceeding.
- **`AGENTS.md`** is the agent registry (named roles, boundaries, how each one
  is actually invoked). It is not auto-loaded; read it before delegating.
  Defined subagents: `forge` (Sonnet), `oracle` (Haiku), `critic` (Sonnet,
  read-only).
  Only agents with a verified invocation may be reported as having taken part.
- **Models:** `docs/model-registry.md`. Route only to VERIFIED entries; log
  each delegation there. No model or inference endpoint is ever a runtime
  dependency of the shipped app.
- **Status labels:** VERIFIED, PARTIALLY VERIFIED, UNVERIFIED, BLOCKED,
  FAILED, NOT RUN, PROPOSED, AWAITING USER APPROVAL.
- **Handoffs:** `docs/handoffs/`, in the foundation's §22 format. A handoff is
  context, not proof.
- **Skills:** before starting, check `docs/governance/skills.md` and use the
  skills that apply (`verify` before calling work done; `code-review` for
  reviews). List the skills used in each completion report. New skills may be
  drafted only in `docs/skills-proposals/`, never in any `.claude/skills/`
  directory (file tools are denied there by `.claude/settings.json`);
  **only the user can approve a skill.**
- **Knowledge:** Obsidian vault `C:\Users\m.ahmed\Documents\Obsidian Vault`,
  project folder `StageBay` (renamed 2026-12-19; backup `Waypoint - CablePath AV.bak-20261219`) (PC-local; remote environments cannot reach it, so record there from the PC). Graphify 0.9.77 is on the PC
  (`/graphify` skill, `graphify query`); no graph exists for this repo yet.
- **NVIDIA:** reached only from the PC, by GIDEON running
  `the configured NVIDIA helper <light|general|strong> <prompt-file>`. Text only.
  Never send client drawings or data; log each call in the model registry.
- **GitHub:** allowed since 2026-10-25 (the earlier no-GitHub decision was
  lifted by the user). Remote:
  https://github.com/ahmedibnmubeen-ops/Codename-Waypoint---StageBay-AV (renamed 2026-12-19; the old URL redirects).
  Work on branches and open draft PRs; never force-push. The PC working copy
  is `C:\Users\m.ahmed\StageBay` (the old path `CablePath-AV` is a junction to it). Real client files never go in git.

## Development cleanup policy

Requested by Mubeen, 2026-12-23. Applies to this repository only; another
StageBay repository follows it only if its own instructions say so. It adds to
the handoff rule above and does not replace it.

Core principle: **clean generated development waste, not development
infrastructure.** Cleanup must be safe, measurable, and transparent. Protect
the project first, recover storage second. Never claim a cleanup succeeded
without verifying it.

**1. End-of-session cleanup.** Before handing off work:
1. Inspect the project for newly generated files and temporary artifacts.
2. Identify oversized build directories: `target/debug`, `target/release`,
   `target/tmp`, Rust incremental compilation caches, temporary test binaries,
   disposable profiling and benchmark output, and temporary installer and
   packaging artifacts.
3. Remove unnecessary temporary files.
4. Remove obsolete test outputs and generated files that can safely be recreated.
5. Check for duplicate build artifacts and unnecessary copies.
6. Report remaining disk usage where measurable.

**2. Rust build management.**
- Never automatically delete an entire `target` directory after every session.
- Prefer targeted cleanup of obsolete artifacts.
- Use `cargo clean` only when the build directory is demonstrably oversized or
  a full rebuild is justified.
- Preserve useful dependency caches whenever possible.
- Never remove source files, Cargo manifests, lockfiles or configuration files.
- Do not sacrifice significant future compilation time for insignificant
  storage savings.

**3. Project protection.** NEVER automatically delete: source code; Git
repositories or history; uncommitted changes; user-created assets; fixtures and
test data; documentation; project configuration; databases or persistent
application data; release builds needed for distribution; signing certificates
or application credentials; files whose purpose is uncertain. If uncertain,
leave the file untouched and report it.

**4. Storage monitoring.** At the beginning and end of each session: check
available disk space, monitor project directory sizes, identify unexpected
storage growth, flag unusually large generated directories, and report
significant increases. Flag any individual generated directory over 5 GB and
total project build artifacts over 10 GB.

**5. Cleanup verification.** After cleanup: verify the relevant directories
were cleaned, confirm source files and Git working-tree changes remain intact,
check available disk space again, and report the actual storage recovered.

**6. Session handoff.** Every handoff in `docs/handoffs/` includes a
`## Storage & Cleanup Report` section with:
- Disk space before session.
- Disk space after session.
- Storage recovered.
- Build artifacts removed.
- Remaining oversized directories.
- Any cleanup actions intentionally skipped.
- Recommended maintenance actions.

Where a measurement is impossible (for example a cloud session with no build),
write NOT RUN or UNVERIFIED with the reason instead of leaving it out.
Destructive cleanup beyond this policy (deleting anything in section 3, or
`cargo clean` without the justification in section 2) needs the user's approval.
