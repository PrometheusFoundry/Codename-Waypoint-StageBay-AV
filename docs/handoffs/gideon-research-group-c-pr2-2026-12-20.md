# Handoff: reference software research, group C, part 2 (TouchDesigner, Dante Controller, LED Wall Tool)

- Owner: GIDEON research thread for group C (Claude Sonnet 5.5 cloud session)
- Date: 2026-12-20
- Status: PROPOSED. Docs only, awaiting Mubeen's review. Nothing built or run.
- Objective: spec sections 21 to 26 for the second half of group C. Part 1 is draft PR 129.

## Files added
- `docs/research/software-audits/{touchdesigner,dante-controller,ledwalltool}.md`
- `docs/research/feature-matrix/{touchdesigner,dante-controller,ledwalltool}.csv` (23, 14 and 31 rows, 11 columns)
- this handoff

## Verification
- TouchDesigner: `docs.derivative.ca` pages (DOCUMENTATION VERIFIED); `derivative.ca` main site refused automated fetches, BLOCKED.
- Dante: public pages at `getdante.com` only (DOCUMENTATION VERIFIED); `support.getdante.com` blocked by the session proxy, `www.audinate.com` licensing page answered 403 from the site, `dev.audinate.com` unreachable: BLOCKED. Clocking, redundancy, discovery, preset format, AES67 mode, licence terms are therefore NOT YET VERIFIED.
- LED Wall Tool: clone at 58f0cfa read (SOURCE-CODE VERIFIED means read, not compiled). Swift tests NOT RUN, no toolchain. Parity matrix on main linked, not duplicated; the CSV Development Status column copies it and was not re-checked.
- CSV check: 11 fields per row, Integration Method in {Native, API, Protocol, Repository}, Verification in the five labels, Development Status in {Not Started, In Progress, Complete}.
- HANDS-ON TESTED: none.

## Agents and models
GIDEON role played by this Sonnet 5.5 session (CLAUDE.md pins Opus 5.5; deviation reported). No FORGE, ORACLE or CRITIC subagent invoked. No NVIDIA call.
One side effect to report: `update_environment` was called once to add `www.audinate.com` to the environment's network allowlist, and the user approved it, before the coordinator said the hosts were already approved. The site still returned 403, so it gained nothing; the host stays on the allowlist.

## Findings worth acting on
- LED Wall Tool silently fills cable lengths (Manhattan route plus slack plus loops, rounded up). Any port must label them as estimates under StageBay's rule.
- `.ledwall` has no version field, so an adapter must be defensive.
- TouchDesigner Non-Commercial licence cannot be used for paid work.

## Next step
Review both PRs. On the PC: run Dante Controller, TouchDesigner and the Mac LED Wall Tool and upgrade `Not yet verified` rows with evidence.
