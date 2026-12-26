# CRITIC: project intake reviews, 2026-12-26

Owner: CRITIC (Sonnet, read-only subagent, four separate runs). Recorded by GIDEON, because
the agent cannot write files. Every finding came from reading; the implementer reproduced each
with a failing test, or says below that it did not reproduce.

| Round | Scope | Findings | Outcome |
|---|---|---|---|
| 1 | `crates/intake`, `read_raw` | 11, 7 of them serious (separator sniffing, inch mark swallowing lines, lines lost silently, wrong kinds and models, other worksheets, key collisions) | All fixed with tests |
| 2 | The page | 8 (3 serious: files dropped outside the areas, an upload landing in the next project, the list shown differing from what is applied) plus small ones | All fixed; `session` and core-side ticks added |
| 3 | The core | 9 (4 serious: screens and projectors duplicated on re-apply, staged files lost on a failed save, files applied unseen, planned lines replaced without a diff) | All fixed; `revision` and `review` added |
| 4 | Everything together | 8 (2 serious: several large sheets passing the memory bound together, `.avoffice` cables not announced) plus the ADR text | All fixed. Understated zip sizes and a parser panic during apply did not reproduce; a guard and a test were kept |

Not reviewed again after round 4: its own fixes were read and re-tested by GIDEON only.

## Storage & Cleanup Report
NOT RUN: a read-only review writes nothing. See the GIDEON handoff.
