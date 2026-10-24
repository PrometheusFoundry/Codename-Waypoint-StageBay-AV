# Build contract

Implement a local-first AV cable takeoff application. Read requirements,
architecture, data dictionary, calculation rules, and relevant ADRs before editing.
Inspect and report repository contents; do not assume inputs exist. Never commit
client drawings, pull sheets, or lists without explicit authorization and
sanitization.

Source of truth: `docs/cablepath-av-claude-code-starter-brief.md`, then
`docs/av-cable-calculator-implementation-plan.md`, then accepted ADRs in
`docs/decisions/`. Latest status: newest file in `docs/handoffs/`.

## Non-negotiable rules
- The shipped app runs locally/offline. Claude Code is not a runtime dependency.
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
The user's operating constitution (2026-10-24) is the baseline. This section
specializes it for CablePath AV; it does not repeat it.

- Lead orchestrator: **Claude Opus 5.5** (`claude-opus-5-5`, pinned in
  `.claude/settings.json`). It owns planning, delegation, integration, review,
  and acceptance. If it is unavailable or a fallback serves the session, report
  it and ask before accepting another orchestrator.
- Models and their verified status live in `docs/model-registry.md`. Route work
  only to entries marked VERIFIED; update the registry and its delegation log
  when a model is added, fails, or is substituted. NVIDIA models are BLOCKED
  until real identifiers and an access method exist. No model, hosted AI, or
  inference endpoint is ever a runtime dependency of the shipped app.
- Workers: `.claude/agents/sonnet-implementer.md`, `.claude/agents/haiku-scout.md`.
  Every delegated task states identity, one deliverable, acceptance criteria,
  files it may touch, and files it must not touch. Agent output is a proposal
  until the orchestrator checks the source and re-runs the tests.
- Report with: VERIFIED, PARTIALLY VERIFIED, UNVERIFIED, BLOCKED, FAILED,
  NOT RUN. Never report an intended action as done.
- Handoffs (`docs/handoffs/<worker>-<YYYY-MM-DD>.md`) use the constitution's
  §14 structure: Task ID, Status, Objective, Verified accomplishments, Files
  changed, Verification, Architecture and decisions, Model and agent usage,
  Outstanding work, Next actions. A handoff is context, not authority: check it
  against the repo before relying on it.
- Knowledge layer: Obsidian vault is not configured for this project
  (UNVERIFIED location). Until it is, `docs/` is the project's documentation
  and is not a substitute for the vault. Graphify: not installed (UNVERIFIED on
  the Windows device); use targeted repo search.
- Skills: before starting, scan available skills and use the ones that apply
  (`verify` before reporting implementation complete; `code-review` for
  reviews; `xlsx`/`pdf` for export work). Several skills the user named are not
  installed here; see `docs/governance/skills.md` for status and substitutes.
  List the skills used in each completion report.
