# Privacy and secrets gate

Status: PARTIALLY VERIFIED (tested on synthetic leaks and the full tree in a Linux shell; NOT RUN on Windows Git Bash).

`scripts/security/privacy-gate.sh` blocks a commit or push that would publish personal details, session links, local user paths, credential-like strings or banned local-provider names. It prints `file:line` and the kind of problem, never the matched value.

## Install
`bash scripts/security/install-hooks.sh` installs a `pre-commit` hook (staged diff) and a `pre-push` hook (added lines and commit messages of the pushed range). Hooks are local, so each clone must install them.

## Modes
- `privacy-gate.sh staged` checks the staged diff.
- `privacy-gate.sh range <base>..<head>` checks added lines, commit messages and author addresses.
- `privacy-gate.sh tree` audits every tracked file.

## What it checks
Local user paths on Windows, macOS and Linux (placeholders such as `td`, `<user>`, `user` are allowed); session links and `Claude-Session` trailers; attribution and "Requested by" lines; email addresses (except noreply and example domains); AWS keys, common token formats, private key blocks; the word for a local model provider that public docs must not name.

## CI
`.github/workflows/privacy-gate.yml` runs `tree` on every push and pull request, and `range` on pull requests, so a skipped hook is still caught. The CI run cannot use your personal-name denylist (it is local by design), so it covers paths, links, emails and key patterns only. A CI failure blocks nothing by itself until the check is marked required in the branch rules.

## Personal names
Names cannot be in a tracked rule list, because the list itself would publish them. Put one regex per line in `.git/info/privacy-denylist` (local, untracked). The gate blocks any added line or commit message that matches.

## TruffleHog (optional, stronger secret scan)
If `trufflehog` is on `PATH`, the pre-push range check also runs it with `--no-verification`. Never turn verification on: it sends found keys to the provider. TruffleHog is AGPL-3.0, so it is used only as a separate program.

## Limits
- Regex rules miss anything they do not describe. The gate lowers risk; it does not prove a repository is clean.
- Hooks can be skipped with `--no-verify`. Repeat the check in CI or before a release (`tree` mode), and treat a skipped hook as a finding.
- It cannot change history, PR text or GitHub edit history. Old leaks need an owner decision.
