# Constitution first-run bootstrap: CablePath AV

HANDOFF
- Task ID: GOV-001
- Status: **PARTIALLY VERIFIED** (discovery done; repo-local changes made;
  global, personal knowledge base, code knowledge graph, and external model provider items BLOCKED on user input)
- Objective: apply the operating constitution §16 to CablePath AV without
  rebuilding what already satisfies it.

## 1. Discovery results

| # | Item | Status | Evidence |
|---|---|---|---|
| 1 | Working directory / repo | VERIFIED | `a temporary development directory` (cloud container), branch `main`, 2 commits before this task, clean tree, **no remote** (GitHub repo not yet created). Copies in project files: `cablepath-av/CablePath-AV.bundle` and `.zip` |
| 2 | Global instructions | VERIFIED absent (cloud) / UNVERIFIED (Windows) | Cloud `~/.claude/CLAUDE.md` does not exist. Documented user-level location is `~/.claude/CLAUDE.md` ([memory docs](https://code.claude.com/docs/en/memory)); on Windows that is `C:\Users\m.ahmed\.claude\CLAUDE.md`. Not inspected: Claude's own folders are protected from remote folder access |
| 2b | Project instructions | VERIFIED | `CLAUDE.md` (build contract + orchestration), brief and plan in `docs/` |
| 3 | Structure, git, config | VERIFIED | See `docs/repository-inventory.md`. Config: `.claude/settings.json` (`model: claude-opus-5-5`), `.claude/agents/` (2 workers) |
| 4 | Stack and tests | VERIFIED | Rust spike only. `unshare -rn cargo test --offline` in `spikes/cad-ingest-spike`: 7 passed. No app code, CI, or lint config yet |
| 5 | Claude Code capabilities | VERIFIED | CLI `2.1.310`; subagents with per-agent `model`; Opus 5.5, Sonnet 5.5, Haiku 5.5 invoked successfully (see `docs/model-registry.md`) |
| 5b | external model provider models | BLOCKED | No external provider configuration in the cloud environment; Windows desktop reports no local MCP servers |
| 6 | personal knowledge base vault | UNVERIFIED | No `.obsidian` folder in the cloud container; no personal knowledge base MCP/integration. Windows home folder names show no obvious vault at top level (it may be inside `Documents`, `OneDrive`, or `Dropbox`); vault list lives in `%APPDATA%\obsidian\obsidian.json`, not inspected |
| 7 | code knowledge graph | UNVERIFIED | Not installed in cloud (no binary, pip/npm package, skill, or MCP server). No local MCP server on Windows. Unknown whether installed there another way |
| 8 | Docs / tasks / logs / handoffs | VERIFIED | ADRs in `docs/decisions/`, handoffs in `docs/handoffs/`, format matrix, inventory. No `TASKS.md`/`CHANGELOG.md`; the thread checklist and handoffs cover this for now |

## 2. Already satisfied (kept as is)
Handoff files per worker, ADRs, orchestrator pinned, worker agents with bounded
roles, evidence-based verification of agent output, offline test evidence.

## 3. Changes made (repo-local, reversible)
- `docs/model-registry.md`: new. Verified registry, routing defaults, delegation log.
- `CLAUDE.md`: orchestration section rewritten to point at the registry, adopt
  the status vocabulary and §14 handoff structure, and state the personal knowledge base and
  code knowledge graph gaps. Does not duplicate the constitution.
- `docs/governance/bootstrap-report-2026-10-24.md`: this file.

Verification: files reviewed in diff; `cargo test --offline` re-run: 7 passed.

## 4. Proposed, needs approval or input
1. **Global constitution** at `C:\Users\m.ahmed\.claude\CLAUDE.md`. Draft:
   `proposed-global-CLAUDE.md` in project files (~90 lines, condensed because
   the docs advise under 200 lines per CLAUDE.md). Cloud sessions do not read
   your Windows home folder, so project `CLAUDE.md` files still carry the
   essentials. Placement: you copy it, or approve a Remote Control session on
   your PC to write it (it would first show any existing file).
2. **personal knowledge base:** vault path and whether this project should get a folder in it.
3. **code knowledge graph:** whether it is installed on your PC, and how it is run.
4. **external model provider:** exact model IDs, endpoint, and how Claude Code should call them
   (MCP server or adapter).
5. **GitHub repo** for CablePath AV (still pending).

## Next actions
1. On approval of item 1, place the global file and confirm by reading it back.
2. With vault path, read relevant notes, create the project note, verify write.
3. First verification after resuming: `git log`, `cargo test --offline`, read
   this file and `docs/model-registry.md`.
