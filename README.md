# CablePath AV

Local-first application for producing traceable AV cable route takeoffs and cable
lists from drawings, pull sheets, and explicit routing rules. Every length is a
measured route plus named, approved rules; anything without evidence stays
unresolved. Runs offline.

**Status:** working prototype on synthetic data only. The Rust calculation core
(`crates/domain`), the DTO layer (`crates/app-dto`), the Leptos UI
(`apps/desktop-ui`) and the Tauri 2 Windows shell (`apps/desktop-tauri`) build
and pass tests. Not yet built: the project store (save/load) and real DXF
import. Latest handoff:
[`docs/handoffs/forge-tauri-shell-2026-11-01.md`](docs/handoffs/forge-tauri-shell-2026-11-01.md).

## Where things are

| Path | What |
|---|---|
| `docs/cablepath-av-claude-code-starter-brief.md` | Product brief (source of truth for requirements) |
| `docs/av-cable-calculator-implementation-plan.md` | Companion implementation plan |
| `docs/repository-inventory.md` | What exists and what is absent |
| `docs/format-support-matrix.md` | Formats, parser options, demonstrated status |
| `docs/decisions/` | ADRs (CAD ingestion, desktop stack) |
| `docs/handoffs/` | Worker/orchestrator handoff files |
| `spikes/cad-ingest-spike/` | Isolated offline DXF reading spike (Rust) |
| `fixtures/synthetic/` | Fabricated, redistributable test inputs only |
| `scripts/` | Dev-time helpers (never shipped) |

## Build and test

`apps/desktop-ui/dist` is gitignored and the Tauri crate embeds it at compile time, so a clean clone cannot build or test that crate until the UI is built. Run in this order:

```sh
cargo test --workspace --exclude cablepath-desktop-tauri
cd apps/desktop-tauri
cargo tauri build   # beforeBuildCommand runs trunk first
```

## Run the spike

```sh
cd spikes/cad-ingest-spike
cargo test
cargo run -- ../../fixtures/synthetic/dxf/synthetic-ballroom-mm-r2018.dxf AV-CABLE-ROUTE
```
