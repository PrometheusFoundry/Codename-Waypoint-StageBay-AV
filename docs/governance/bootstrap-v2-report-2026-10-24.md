# Foundation v2 bootstrap (Part XIV): CablePath AV

- Task ID: GOV-002
- Status: **PARTIALLY VERIFIED**. Documentation changes are made and checked. Two config changes are **AWAITING USER APPROVAL**. personal knowledge base, code knowledge graph and external model provider are **BLOCKED** on input from the user.
- Supersedes: `bootstrap-report-2026-10-24.md` (v1). Everything that report verified still holds.

## Discovery (steps 1–11)

| Step | Finding | Status |
|---|---|---|
| 1 Repo | `a temporary development directory`, `main`, clean, no remote. Bundle and zip are in the project files | VERIFIED |
| 2 Instructions | Global: none in the cloud, and the Windows file has not been placed yet (v1 decision card still open). Project: `CLAUDE.md` | VERIFIED |
| 3 Registries | No `AGENTS.md` existed. Existing registries: `.claude/agents/` (2 definitions), `docs/model-registry.md`, `docs/governance/skills.md` | VERIFIED |
| 3b AGENTS.md loading | The docs say Claude Code reads `AGENTS.md` only when no `CLAUDE.md` exists ([memory docs](https://code.claude.com/docs/en/memory)). This repo has a `CLAUDE.md`, so `AGENTS.md` loads only by import or by being read on purpose | VERIFIED (docs) |
| 4 Structure | Unchanged from v1. Rust spike: 7 tests pass offline | VERIFIED |
| 5 Models | Opus 5.5, Sonnet 5.5 and Haiku 5.5 have all been invoked. external model provider: none found | VERIFIED / BLOCKED |
| 6 Skills | 36 synced account skills plus bundled skills. No agent-generated skills | VERIFIED |
| 7 personal knowledge base | No vault found and no integration | BLOCKED (need the path) |
| 8 code knowledge graph | Not installed in the cloud, and no MCP server on the PC | UNVERIFIED |
| 9 Conventions | ADRs, per-worker handoffs, thread checklist. No TASKS/CHANGELOG, and they aren't needed yet | VERIFIED |
| 10 Auto-load of unapproved skills | **Yes, possible**: an agent could write `.claude/skills/<x>/SKILL.md` in the repo or a subfolder and it would load in local sessions. Account skills need the user to save them, so they are already gated | VERIFIED (docs), gap open |

## Changes made (reversible, documentation only)
- `AGENTS.md` (new): GIDEON and the 11 specialists, shared rules, and an entry for each agent. Only GIDEON, FORGE and ORACLE have a verified invocation. The rest are marked PROPOSED.
- `CLAUDE.md`: governance section updated for v2 (GIDEON, pointer to AGENTS.md, the 8 status labels, where skills may be drafted, user-only approval).
- `docs/governance/skills.md`: skill inventory and the auto-load analysis added.
- `docs/skills-proposals/README.md` (new): quarantine folder and its rules. Proposals use `SKILL.proposed.md` so they can never be picked up as a skill.
- `docs/model-registry.md`: roles relabelled GIDEON / FORGE / ORACLE.

Checks: diffs reviewed; `CLAUDE.md` is 71 lines (docs advise under 200); tests re-run with 7 passing.

## Agent mapping (justification)
- GIDEON is this Opus 5.5 main session, which is verified as serving.
- FORGE is `sonnet-implementer`. Its definition is implementation and analysis.
- ORACLE is `haiku-scout`. Its definition covers exploration and fact checks, and its only task was research.
- The Sonnet review (DT-001) was CRITIC work. It counts as independent only because Sonnet didn't write that code.

## AWAITING USER APPROVAL (smallest set)
1. **Rename and extend agent definitions:** `sonnet-implementer.md` becomes `forge.md`, `haiku-scout.md` becomes `oracle.md`, and add `critic.md` (Sonnet, read-only tools). The other 9 stay documented only, until a task needs them.
2. **Skill quarantine guard** in `.claude/settings.json`:
   ```json
   "permissions": { "deny": ["Edit(**/.claude/skills/**)", "Write(**/.claude/skills/**)"] }
   ```
   This stops the file tools writing into any auto-loaded skill folder in the repo. Known gap: shell commands can still write there, so policy and review still apply. I'll test it in a fresh session after approval, and it stays UNVERIFIED until then.
3. Still open from v1: the global `CLAUDE.md` on your PC, which should be updated to the v2 text if approved. Also still needed: the personal knowledge base vault path, code knowledge graph details, external model provider IDs/endpoint, and the GitHub repo.

## Skills used this round
None invoked. This was governance discovery, so no domain skill applied. `verify` ran in the previous round.

## Update 2026-10-24 15:00 UTC: approved changes applied
The user approved both changes ("approuve").
- Agents: `sonnet-implementer.md` renamed to `forge.md`, `haiku-scout.md` to
  `oracle.md` (via `git mv`, prompts updated to the named roles), and
  `critic.md` added (Sonnet; tools Read, Grep, Glob, WebFetch, WebSearch).
  VERIFIED: a fresh `claude -p` session listed `critic`, `forge`, `oracle`, and
  ran `oracle` and `critic`; harness `modelUsage` showed claude-haiku-5-5 and
  claude-sonnet-5-5. `forge` was not run under its new name (same model and
  prompt intent as before): NOT RUN.
- Skill guard: deny rules added. VERIFIED (DT-003, see model registry).
  Shell writes remain an open gap.
