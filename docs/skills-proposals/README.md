# Skill proposals (quarantine)

Agent-drafted skills live here until the user approves them. Nothing in this
folder is loaded by Claude Code: skills only auto-load from `.claude/skills/`
directories (project, nested, personal, managed), plugins, and skills enabled
on the user's claude.ai account.

Rules (foundation v2, Part VIII):
- One folder per proposal: `docs/skills-proposals/<name>/`, with the skill
  file named `SKILL.proposed.md` (not `SKILL.md`) and a `PROPOSAL.md` holding
  the nine-part package (identity, purpose, scope, implementation,
  dependencies, security, validation, maintenance, approval request).
- Lifecycle: IDENTIFIED → DRAFTED → TESTED → SUBMITTED FOR APPROVAL →
  APPROVED or REJECTED. Status lives in `docs/governance/skills.md`.
- Never copy, rename, or symlink a proposal into any `.claude/skills/`
  directory, a plugin, or an account. Only the user approves; after approval,
  activation goes through a supported path (for account skills, the
  skill-proposal card the user saves themselves) and is verified.
