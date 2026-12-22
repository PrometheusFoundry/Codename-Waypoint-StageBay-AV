# Required skill use

The user's rule (2026-10-24): check the skills in `~/.claude/skills/` and the
enabled plugin skills before starting, and use the ones that apply. Read a
skill's `SKILL.md` if it can't be invoked directly. Never claim a skill was used
unless it was read or invoked. List the skills used at completion.

## Availability (checked 2026-10-24)

Checked in the cloud session (`~/.claude/skills/`, 36 synced skills, and a
claude.ai skill search) and on the Windows PC via a session there
(2026-10-24). The PC column is what local Claude Code sessions get.

| Named skill | Cloud | PC (`~/.claude/skills`) | Cloud substitute |
|---|---|---|---|
| `using-superpowers` | UNAVAILABLE | AVAILABLE | Start-of-task skill scan against the session skill list |
| `brainstorming` | UNAVAILABLE | AVAILABLE | ADR options/trade-off tables (`docs/decisions/`) |
| `writing-plans` | UNAVAILABLE | AVAILABLE | Plan in the thread checklist + acceptance criteria in handoffs |
| `test-driven-development` | UNAVAILABLE | AVAILABLE | Write the hand-calculated golden test first, see it fail, then implement |
| `systematic-debugging` | UNAVAILABLE | AVAILABLE | Reproduce with a minimal fixture, isolate, fix, add regression test |
| `verify` | **AVAILABLE** (`anthropic-skills:verify`) | not checked | — |
| `review` | UNAVAILABLE by that name | AVAILABLE (also in oh-my-claudecode) | Built-in `code-review` and `security-review` skills |
| `unslop` | UNAVAILABLE | AVAILABLE | `deslop` (code only); for prose, plain-language editing by hand |

Domain skills available and relevant later: `xlsx` and `pdf` (export work),
`senior-architect`, `senior-frontend`, `ui-ux-pro-max` (review UI), `docs`,
`handoff`.

The seven skills exist on the PC, so local sessions must use them. Cloud
sessions use the substitutes unless they are enabled on the claude.ai account.
PC also has a `graphify` skill (graphify 0.9.77).

## Skill inventory (foundation v2, §13.8)

| Skill | Source | Author | Approval | Activation | Notes |
|---|---|---|---|---|---|
| Account skills (36, e.g. `verify`, `xlsx`, `pdf`, `deslop`) | claude.ai account, synced | User/Anthropic, not agent-generated | User-enabled before this foundation; not subject to the new-skill rule | ACTIVE in cloud sessions (VERIFIED: listed and `verify` invoked) | |
| Bundled skills (`code-review`, `security-review`, `simplify`, ...) | Claude Code | Anthropic | Built in | ACTIVE (listed) | |
| `session-start-hook` | Cloud environment `~/.claude/skills/` | Environment | Built in | ACTIVE (listed) | |
| Agent-generated skills | — | — | — | — | **None exist** (VERIFIED: no `.claude/skills/` in repo, `docs/skills-proposals/` empty) |

## Could an unapproved skill auto-load? (checked 2026-10-24)

Per the [skills docs](https://code.claude.com/docs/en/skills), skills auto-load
from `.claude/skills/` in the project **and in any subdirectory once it is
accessed**, from `~/.claude/skills/`, from enabled plugins, and from skills
enabled on the claude.ai account.

- Account skills: an agent cannot enable one; the skill-proposal card needs the
  user to save it. Technically enforced.
- Project or nested `.claude/skills/`: **file tools blocked (VERIFIED).**
  `.claude/settings.json` denies `Edit`/`Write` on `**/.claude/skills/**`
  (approved by the user 2026-10-24). A fresh session was refused writes to
  `.claude/skills/probe/SKILL.md` and `sub/.claude/skills/probe/SKILL.md`, and
  could still write `docs/`. **Remaining gap:** shell commands (`Bash`) are not
  blocked; policy and review cover that.
- Personal `~/.claude/skills/` on the PC: outside this repo's control. Not
  enforced by anything here.

## Refresh 2026-12-20 (docs refresh)

- Account and bundled skills were listed in the session (including `superpowers:*`, `anthropic-skills:verify`, `code-review`, `handoff`, `docs`); the table above (checked 2026-10-24) was **not** re-checked skill by skill, so its AVAILABLE/UNAVAILABLE entries are stale for cloud sessions: `superpowers:using-superpowers`, `brainstorming`, `writing-plans`, `test-driven-development`, `systematic-debugging` and `verification-before-completion` appeared in this session's skill list. Treat as UNVERIFIED until a session invokes each one.
- Skills actually invoked by the docs-refresh thread: see its handoff `docs/handoffs/gideon-docs-refresh-2026-12-20.md` (only invoked skills are listed there).
- Agent-generated skills: still none. `docs/skills-proposals/` holds only its README (VERIFIED by listing the folder, 2026-12-20). No `.claude/skills/` directory exists in the repo (VERIFIED by listing `.claude/`: `agents`, `settings.json`).
