# Required skill use

The user's rule (2026-10-24): check the skills in `~/.claude/skills/` and the
enabled plugin skills before starting, and use the ones that apply. Read a
skill's `SKILL.md` if it can't be invoked directly. Never claim a skill was used
unless it was read or invoked. List the skills used at completion.

## Availability (checked 2026-10-24)

Checked in the cloud session: `~/.claude/skills/` (36 synced SKILL.md files),
the session's skill list, and a claude.ai skill search. The Windows PC's
`~/.claude` was **not** checked because remote folder access can't reach
Claude's own folders.

| Named skill | Status here | Use instead |
|---|---|---|
| `using-superpowers` | UNAVAILABLE | Start-of-task skill scan against the session skill list |
| `brainstorming` | UNAVAILABLE | ADR options/trade-off tables (`docs/decisions/`) |
| `writing-plans` | UNAVAILABLE | Plan in the thread checklist + acceptance criteria in handoffs |
| `test-driven-development` | UNAVAILABLE | Write the hand-calculated golden test first, see it fail, then implement |
| `systematic-debugging` | UNAVAILABLE | Reproduce with a minimal fixture, isolate, fix, add regression test |
| `verify` | **AVAILABLE** (`anthropic-skills:verify`) | — |
| `review` | UNAVAILABLE by that name | Built-in `code-review` and `security-review` skills |
| `unslop` | UNAVAILABLE | `deslop` (code only); for prose, plain-language editing by hand |

Domain skills available and relevant later: `xlsx` and `pdf` (export work),
`senior-architect`, `senior-frontend`, `ui-ux-pro-max` (review UI), `docs`,
`handoff`.

If the missing skills are installed on the PC (for example as the
`superpowers` plugin), they will apply only to Claude Code sessions run there.
To use them in cloud sessions, enable them on the claude.ai account.
