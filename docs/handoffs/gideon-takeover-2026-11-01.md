# Handoff: CablePath AV to GIDEON (full takeover)

- **Date:** 2026-11-01
- **From:** Claude Code cloud project thread (orchestrator for Phase 0 through the Tauri shell)
- **To:** GIDEON on the PC (`C:\Users\m.ahmed\gideon`), which manages the project from now on
- **Requested by:** Mubeen, 2026-11-01: "send the entire project to gideon and gideon will manage from there"

## 1. What the project is

CablePath AV (codename Waypoint) is a local, offline Windows app for traceable AV cable route
takeoffs. Every length is a measured route plus named, approved rules. Anything without evidence
stays **unresolved** and is never estimated. All lengths are integer micrometres (`i64`).

## 2. Where everything is

| Thing | Location |
|---|---|
| Working copy (PC) | `C:\Users\m.ahmed\CablePath-AV` |
| GitHub | https://github.com/ahmedibnmubeen-ops/Codename-Waypoint---CablePath-AV |
| Default branch | `main` (108830f) |
| Active branch | `feat/tauri-shell`, draft **PR #1** "Tauri 2 desktop shell and UI review fixes" |
| Requirements | `docs/cablepath-av-claude-code-starter-brief.md`, `docs/av-cable-calculator-implementation-plan.md` |
| Decisions | `docs/decisions/ADR-0001-cad-ingestion.md`, `ADR-0002-desktop-stack.md` |
| UI contract | `docs/ui/ui-contract.md` (the Rust `app-dto` types are authoritative) |
| Model registry and delegation log | `docs/model-registry.md` (DT-001 to DT-014) |
| Handoffs | `docs/handoffs/` (latest worker handoff: `forge-tauri-shell-2026-11-01.md`) |
| Obsidian | `Gideon/Projects.md`, `Waypoint - CablePath AV/Home.md`, `Waypoint - CablePath AV/CablePath Status.md` |
| Windows build output | `target\release\cablepath-desktop-tauri.exe`, `target\release\bundle\nsis\`, `target\release\bundle\msi\` |

The user's other clone `C:\Users\m.ahmed\Codename-Waypoint---CablePath-AV` is theirs. Leave it alone.
`C:\Users\m.ahmed\paddock` is a different app. Do not modify it.

## 3. Architecture (as built)

| Crate / app | Role |
|---|---|
| `crates/domain` | Pure calculation core. `Length(i64 µm)`, exact up to 2^53 µm. Finding codes are listed in `lib.rs`. |
| `crates/app-dto` | serde mirror of the domain types. `*_um` fields are explicit nulls. Generates the UI fixtures (`UPDATE_FIXTURES=1`). |
| `crates/app-core` | `ProjectSource` trait plus `SyntheticProject`, the only source so far. |
| `apps/desktop-ui` | Leptos `=0.8.22` CSR/wasm, built with trunk 0.22.0. Feature `demo` (default) embeds fixtures; feature `tauri` calls the backend. |
| `apps/desktop-tauri/src-tauri` | `tauri =2.12.4`. Commands `list_routes` and `calculate_route(route_id)`. Strict CSP (`connect-src 'self' ipc: http://ipc.localhost`). NSIS and MSI bundles. |

## 4. Verified state (2026-11-01)

| Item | Status | Evidence |
|---|---|---|
| `cargo test --workspace` on Windows | VERIFIED | 52 passed, 0 failed (PC session, after 84d4ece) |
| `trunk build --release --no-default-features --features tauri` | VERIFIED | `apps\desktop-ui\dist` |
| `cargo tauri build` (exe, NSIS, MSI) | VERIFIED | Sizes 8.7 MiB, 209.69 MiB, 208.15 MiB |
| Release window on synthetic data | VERIFIED | R-001 resolved (required length 25.900 m, 30 m stock). R-002 is NOT RESOLVED (SEGMENT_UNRESOLVED). R-003 is NOT RESOLVED (STOCK_CATALOG_INVALID). Screenshot: `Downloads\cablepath-tauri-window.png` |
| CSP blank-window bug | VERIFIED fixed | 84d4ece added `'self'` to `connect-src` |
| Independent review of the 84d4ece CSP fix and DT-014 | NOT RUN | |
| Installing the NSIS/MSI | NOT RUN | |
| A real drawing | NOT RUN | No authorised sample yet |

## 5. Open items for GIDEON (priority order)

1. **Register on the Gideon board.** The user does Open project on `C:\Users\m.ahmed\CablePath-AV`.
   Edit `boards.json` only with Gideon closed and from outside the Claude package.
2. **PR #1.** Run a CRITIC review of DT-014 and 84d4ece (not by the worker who wrote them).
   Answer the review comments. The user merges; never merge it yourself.
3. **Test the installer.** Install the NSIS build on the PC, launch it, uninstall it and record the results.
4. **Offline builds.** Pin wasm-bindgen 0.2.129 and wasm-opt 131 so trunk does not download them at
   build time. Note that the installers embed the WebView2 offline installer (around 200 MB).
5. **Update log.** Add one row per verified major update to the Google Sheet in the Project Overwatch layout
   (French, Waypoint tab). Check for duplicates first and never change formatting or sharing.
6. **Next milestone: project store.** Save and load a project file, versioned, without losing anything.
7. **Then: real DXF import.** Use the `dxf` 0.6.2 crate per ADR-0001. Direct DWG stays deferred.
   This needs an authorised sample from the user.
8. **Vault lint.** `npm run check -- vault` reports 7 failures, which are not in CablePath notes. One is a
   broken `[[Patterns]]` link in `Gideon/Decisions.md`. Ask before fixing other folders.

## 6. Rules that carry over

- Never commit or upload real client data (drawings, pull sheets, lists, `.dwl`, PDFs, spreadsheets).
  `.gitignore` blocks the usual types.
- Never send client data to NVIDIA. Use `nv.mjs` for text only, pass the full model id
  (the `strong` alias now maps to the lightning 30B), and log each call in the model registry.
- Never print secrets (`NVIDIA_API_KEY`).
- Never force-push. Work on branches and open draft PRs.
- Ask before consequential config or global changes. Only the user approves skills.
- Use the status vocabulary: VERIFIED, PARTIALLY VERIFIED, UNVERIFIED, BLOCKED, FAILED, NOT RUN,
  PROPOSED, AWAITING USER APPROVAL. Never claim a run that did not happen.
- Never estimate an unresolved length.

## 7. Skills and models used to reach this state

Opus orchestrator, plus FORGE (Sonnet) for DT-007, DT-011, DT-012 and DT-014. CRITIC was Sonnet for DT-008 and Opus for DT-013.
ORACLE (Haiku) did DT-002 and DT-004, and NVIDIA did DT-005, DT-006, DT-009 and DT-010. No skills were installed.
