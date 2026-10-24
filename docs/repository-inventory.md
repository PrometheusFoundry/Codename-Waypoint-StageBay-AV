# Repository inventory

- Date: 2026-10-24
- Author: Claude Code (orchestrator, discovery milestone)

## Starting state

There was no existing repository. No GitHub repository is attached to this
working session and none is visible to it, so this repository was created
fresh with `git init`. Nothing was scaffolded over existing work.

Inputs available at the start:

| Item | Where | Notes |
|---|---|---|
| Starter brief | `docs/cablepath-av-claude-code-starter-brief.md` | Copied verbatim from the user's upload |
| Implementation plan | `docs/av-cable-calculator-implementation-plan.md` | Copied verbatim from the user's upload |
| Project shared folder `2026-10-23/` | outside the repo | Contains only the same two documents. No drawings, pull sheets, or cable lists |
| User's Windows device (`C:\Users\m.ahmed\paddock`) | outside the repo | Listed but **not opened**. Access needs the user's go-ahead |

**No representative inputs (DWG, PDF, CSV/XLSX pull sheets, historical cable
lists) were available.** All evidence in this milestone comes from synthetic
fixtures.

## What this milestone added

| Path | Language | Purpose |
|---|---|---|
| `README.md`, `CLAUDE.md`, `.gitignore` | Markdown | Orientation, build contract, data exclusion |
| `docs/*.md`, `docs/decisions/*.md`, `docs/handoffs/*.md` | Markdown | Inventory, matrix, ADRs, handoff |
| `scripts/generate_synthetic_dxf.py` | Python 3 + ezdxf | Dev-only fixture generator |
| `fixtures/synthetic/dxf/` | DXF, JSON, Markdown | 3 fabricated drawings, expected values, sample report |
| `spikes/cad-ingest-spike/` | Rust 2024 (cargo) | Isolated offline DXF reading spike with 5 golden tests |

## Build setup

- Rust: `cargo` in `spikes/cad-ingest-spike` (tested with rustc 1.97.0). Not a
  workspace yet; the spike is deliberately isolated from future `crates/`.
- Python: only for `scripts/` (dev-time), not part of the product.
- No Node/TypeScript, Tauri, CI, or packaging yet.

## Absent (by design, pending ADR acceptance)

`apps/desktop/`, `crates/*`, `migrations/`, `tests/{unit,integration,golden}/`,
CI, `LICENSES.md`, `docs/product-requirements.md`, `architecture.md`,
`data-dictionary.md`, `import-formats.md`, `calculation-rules.md`,
`validation-and-review.md`, `privacy-and-security.md`. These belong to Phase 1
once ADR-0001 and ADR-0002 are accepted.
