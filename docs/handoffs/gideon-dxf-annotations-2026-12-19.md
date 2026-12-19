# Handoff: stage 14 DXF annotation export (GIDEON, 2026-12-19)

Scope: spec §14. `cablepath_cad::annotate_dxf(source, annotations, text_height)` (pure) writes a copy of the drawing with one open polyline and one text per traced cable on layer `STAGEBAY-ROUTES`. `ProjectWorkspace::export_annotated_dxf` reads the verified stored original, labels each cable `<id> <type> <required length in the project format>` ("non résolu" when unresolved, never a guess), writes `exports/<name>-annotations-<stamp>.dxf` (never replaces a file). Tauri `ws_export_annotated_dxf`; Rapports card button and result.

Files: crates/cad/src/lib.rs (+tests/venue.rs), crates/app-core/src/workspace.rs (+tests/annotations.rs), apps/desktop-tauri/src-tauri/src/lib.rs, apps/desktop-ui/src/{api,app,project_ui}.rs (+tests/annot_ui.rs).

Decisions: original entities, layers and header are kept as parsed by dxf 0.6.2 and re-saved; text height = 1/150 of the traced extent; lengths are the required (stock-aware) length, not the raw path. Paths are the traced polylines (arcs sampled as the trace gives them).

Checks (Linux): fmt, workspace tests, native/wasm/Tauri clippy clean. NOT RUN: opening the output in AutoCAD LT or another CAD viewer (needs a real viewer; synthetic round-trip through our own parser only), window check, Windows/macOS.
Risk: dxf-crate re-save may drop entity types it does not model; check on a real authorised drawing before relying on it.
Next: window check of the button; §15 virtualised tables; restore from archive.
