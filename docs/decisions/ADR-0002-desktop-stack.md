# ADR-0002: Target OS and desktop stack

- Status: **Accepted, amended 2026-10-25**. Mubeen confirmed Tauri 2 + Rust core, Windows 10/11 first, offline, on 2026-10-24. On 2026-10-25 Mubeen chose an all-Rust UI: **Leptos inside Tauri 2** replaces React/TS.
- Date: 2026-10-24
- Deciders: Mubeen (product owner), Claude Code (proposal)

## Context

The app must install and run offline on staff machines, keep a pure
deterministic calculation core, render drawings with route overlays, and export
CSV/XLSX/PDF. The only user device visible to this work is a Windows machine
(`C:\Users\...`), which suggests TKNL staff use Windows, but this is not
confirmed.

## Options

| Option | Pros | Cons |
|---|---|---|
| **Tauri 2 + React/TypeScript UI + Rust core** | Small installer; Rust core shares code with the proven DXF spike; strong typing for the domain; MSI/NSIS installers on Windows | Needs WebView2 on Windows (must be bundled for offline install); Rust skills required |
| Electron + TypeScript | One language; mature ecosystem; Chromium bundled (no WebView dependency) | Large installer (~100 MB+); DXF parsing and calculation in TS means re-proving the spike; heavier memory |
| .NET (WPF/Avalonia) | Natural fit if ACadSharp becomes the DWG path; Windows-native | Separate UI tech from web; less fluid UI iteration |

## Decision (proposed)

- **Target OS: Windows 10/11 x64 first.** macOS only if the user confirms it is
  needed; the architecture keeps it possible.
- **Stack: Tauri 2 + React/TypeScript + Rust**, per the implementation plan.
  The DXF spike already runs in Rust, so the domain core and CAD adapter can
  start there with no rewrite.
- **Offline install:** bundle WebView2 using Tauri's offline-installer or
  fixed-runtime mode so a machine with no network can install. Verify on a
  clean Windows VM with networking disabled (Phase 5 exit check).
- **Persistence:** SQLite (via `rusqlite`, bundled) in a user-chosen project
  folder, per the plan.
- **Fallback:** Electron + TypeScript if Rust is judged unmaintainable by the
  team; the domain boundaries stay the same.

## Unresolved questions

1. Confirm Windows-only for v1? Any Macs among TDs?
2. Are installs allowed on TKNL machines (MSI vs per-user NSIS), and is code
   signing required by IT?
3. Is WebView2 already deployed on managed machines?
4. Who maintains the code after handoff, and is Rust acceptable for them?
5. Typical drawing size (MB, entity count) for performance targets.

## Consequences

- UI work starts only after Phase 1 (domain core + golden calculation tests).
- Electron remains a documented fallback, not a parallel track.

## Amendment 2026-10-25: Leptos replaces React/TypeScript

- **Decision (Mubeen):** the screen layer is Rust too, built with Leptos (client-side, compiled to WebAssembly) inside the Tauri 2 webview.
- **Why:** the UI and the core share the same Rust types (`cablepath-app-dto`), so the TypeScript copy of the result can't drift from the core. Tauri packaging and the existing CSS look are kept.
- **Cost:** fewer ready-made table and drawing-viewer components than React has. The React screen from DT-011 is retired; it stays in git history.
- **Unchanged:** offline install with bundled WebView2, SQLite persistence, and the UI contract in `docs/ui/ui-contract.md` (rules 1 to 4 and 6; rule 5 now means the Tauri 2 `invoke` binding from Rust/wasm).

## Implementation notes (DT-014, 2026-11-01)

- The shell is `apps/desktop-tauri/src-tauri` (Tauri `=2.12.4`, tauri-build `=2.7.3`, both 2026-10-14). It exposes `list_routes` and `calculate_route` and delegates to the pure `crates/app-core` (`ProjectSource`); today it serves a synthetic in-memory project.
- The webview loads the Leptos build from `apps/desktop-ui/dist` (`build.beforeBuildCommand` runs `trunk build --release --no-default-features --features tauri` in `apps/desktop-ui` during `cargo tauri build`; the object form `{script, cwd}` is used because the hook's default cwd is the app folder, and an explicit `cwd` resolves against `src-tauri`, like `frontendDist`), with `withGlobalTauri: true`, no remote URLs, and a CSP limited to `'self'` plus the IPC origin.
- Windows bundles: `nsis` and `msi`, `webviewInstallMode` = `offlineInstaller` (embeds the WebView2 installer, larger bundle). `fixedRuntime` remains the alternative if IT forbids a runtime install; it needs the runtime folder shipped with the app. Neither has been exercised on Windows (UNVERIFIED; Phase 5 exit check still applies).
- Linux builds need webkit2gtk-4.1, gtk3 and libsoup3 development packages. The icons in `icons/` are placeholders.
