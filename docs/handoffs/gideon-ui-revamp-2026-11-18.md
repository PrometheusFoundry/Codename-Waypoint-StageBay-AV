# Handoff: UI revamp "Instrument" (GIDEON, 2026-11-18)

- Owner: GIDEON. Implementer: FORGE (Sonnet, `.claude/agents/forge.md`; see `forge-ui-revamp-2026-11-17.md`). Reviewer: CRITIC (Sonnet, read-only; findings recorded here because CRITIC cannot write).
- Scope: full UI revamp per `docs/design/ui-revamp-2026-11-17.md` (skills: ui-ux-pro-max rules file, emil-design-eng, deslop, caveman).

## CRITIC findings and disposition
| # | Finding | Disposition |
|---|---|---|
| 1 | Inspector tabs wrap at 300–360 px | FIXED: shorter labels, `nowrap`, tabs share the width |
| 2 | Plan crushed below 1100 px | FIXED: page scrolls below 1100 px and the plan keeps 60vh (min 360 px); 1024×768 checked, plan 490 px |
| 3 | Focus ring clipped on unit buttons; search ring weak | FIXED: inset ring; `.search:has(input:focus-visible)` ring |
| 4–5 | Draw-in animation fragile and replays on the wrong path | REMOVED (deslop): risk outweighs value |
| 6 | Danger red 4.4:1 on its tint | FIXED: `--danger` #b91c1c |
| 7 | Selection fades 120 ms (spec: instant) | FIXED: colour transitions only on `:hover` |
| 8 | Cable labels truncated without a tooltip | FIXED: `title` on the label |
| 9 | Title bar overflows below 640 px | FIXED: engine version hidden below 800 px |
| 10 | Formula panel jargon and wrapping | FIXED: "Total requis", margin sentence in text font |
| 11 | Dead tokens and CSS | FIXED: unused tokens, `.accent`, `!important`, duplicate `.num`, stray `margin-left: auto` removed |
| 12 | Tauri CSP with CSSOM `flex-grow`, tabpanel a11y | OPEN: CSP is checked in the PC window run; tabpanel/arrow keys left for later |

## Checks
- VERIFIED: `cargo test -p cablepath-desktop-ui` (49), UI clippy for wasm `demo` and `tauri` and `--all-targets`, `cargo fmt --check`.
- VERIFIED: browser demo build, 3 traces → 87.000 m, no console errors. At 1600×960 with the dock open, nothing is covered. At 1024×768 the page scrolls and the plan is 490 px tall.
- NOT RUN at handoff: Windows window on the PC (next step).
