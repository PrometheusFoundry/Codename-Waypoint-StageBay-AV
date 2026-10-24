# Model registry

Project-level registry required by the operating constitution (§3.1). Status uses
the constitution's vocabulary. A model is listed as available only when it was
actually invoked. Availability can change; re-verify before relying on an entry.

- Last verified: 2026-10-24
- Verified in: Claude Code CLI `2.1.310`, cloud session (Anthropic API,
  `ANTHROPIC_BASE_URL=https://api.anthropic.com`)
- Credentials: managed by the Claude Code environment. None are stored here.

| Role | Provider | Exact identifier | Access method | Status | Evidence | Known limitations |
|---|---|---|---|---|---|---|
| GIDEON (lead orchestrator) | Anthropic | `claude-opus-5-5` (session configured as `claude-opus-5-5[1m]`) | Claude Code main session; pinned in `.claude/settings.json` | **VERIFIED** | Session metadata reports last served model `claude-opus-5-5` (2026-10-24) | Configured fallbacks `claude-opus-5[1m]`, `claude-opus-4-8[1m]` exist at platform level. Per project rule, a fallback must be reported, not silently accepted. Context limit not measured |
| FORGE / CRITIC | Anthropic | `claude-sonnet-5-5` | Claude Code subagents `forge` and `critic`, `model: sonnet` (`.claude/agents/`) | **VERIFIED** | Delegation test 2026-10-24: spike correctness review; agent self-reported `claude-sonnet-5-5`; findings reproduced by orchestrator | DT-004 harness `modelUsage` lists `claude-sonnet-5-5`, confirming beyond self-report |
| ORACLE (researcher) | Anthropic | `claude-haiku-5-5` | Claude Code subagent `oracle`, `model: haiku` (`.claude/agents/oracle.md`) | **VERIFIED** | Delegation test 2026-10-24: ACadSharp fact check; agent self-reported `claude-haiku-5-5`; license and version table re-checked by orchestrator | Some primary sources were blocked to it (robots.txt); it marked those facts unverified correctly |
| (unassigned) | Anthropic | `claude-fable-5-1` | Claude Code subagent, `model: fable` | **UNVERIFIED** | Listed as a selectable subagent model; never invoked | No role assigned |
| Specialist (requested) | NVIDIA | none known | none found | **BLOCKED** | Cloud env: no NVIDIA env vars, endpoints, keys, or MCP servers. Windows device: `localMcpServers` is empty (2026-10-24) | Needs the real model IDs, endpoint, and access method from the user. An HTTP API alone is not a Claude Code subagent; it needs an MCP server or adapter |
| Local inference (candidate) | LM Studio | unknown | unknown | **UNVERIFIED** | A `.lmstudio` folder exists in the Windows home directory (name only; not opened) | Not reachable from cloud sessions; no MCP bridge configured |

## Routing defaults (CablePath AV)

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
