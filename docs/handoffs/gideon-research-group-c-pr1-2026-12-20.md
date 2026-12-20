# Handoff: reference software research, group C, part 1 (Mixing Station, Companion, OBS Studio)

- Owner: GIDEON research thread for group C (Claude Sonnet 5.5 cloud session)
- Date: 2026-12-20
- Status: PROPOSED. Docs only, awaiting Mubeen's review. Nothing built or run.
- Objective: master spec sections 21 to 26, deliver per-application audits and feature matrices for Mixing Station, Bitfocus Companion and OBS Studio.

## Files added
- `docs/research/software-audits/{mixing-station,companion,obs}.md`
- `docs/research/feature-matrix/{mixing-station,companion,obs}.csv` (29, 32 and 34 rows, 11 columns of spec 26.5)
- this handoff

## Verification
- Companion and OBS: shallow clones of `bitfocus/companion` (329b988) and `obsproject/obs-studio` (8057a2e) plus `obsproject/obs-websocket` (920bef7) read; files cited in the audits. Nothing built, nothing run. SOURCE-CODE VERIFIED means read.
- Mixing Station: public docs at mixingstation.app (API page, print page, licence, Companion page). DOCUMENTATION VERIFIED. The earlier draft table in project files was used as a cross-check.
- CSV check: every row has 11 fields; Integration Method in {Native, API, Protocol, Repository}; Verification in the five labels the lead thread set. Development Status is Not Started for every row.
- HANDS-ON TESTED: none. The cloud has no access to the apps or consoles.

## Agents and models
GIDEON role only, played by this Sonnet 5.5 session (the CLAUDE.md pin to Opus 5.5 was not met in this thread; reported, not accepted silently). No FORGE, ORACLE or CRITIC subagent was invoked. No NVIDIA call. No model-registry entry added.
Skills: none from `docs/governance/skills.md` was invoked as a skill; `verify`-style checks were done by hand (CSV validation above).

## Known gaps
- Mixing Station endpoint list, auth details and several feature pages are `Not yet verified` (the live API page is served by the app).
- OBS: docs.obsproject.com not read; scene collection JSON schema not extracted; obs-browser not in the clone.
- Companion: module developer docs and the REST API pages were not read.

## Next step
Review these three; then PR 2 (TouchDesigner, Dante Controller, LED Wall Tool). On the PC: run each app and upgrade `Not yet verified` rows with evidence.
