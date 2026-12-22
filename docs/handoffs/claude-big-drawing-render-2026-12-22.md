# Handoff: big-drawing render freeze (2026-12-22)

Owner: Claude (thread "Fix DWG import in Cable Path"). Scope: the installed app froze after a large DWG loaded.

## Finding (MEASURED, cloud, release build, real 85 MB OneYoung DWG, not committed)
- Backend open + state: 37 s, JSON payload 23 MB.
- Plan DTO: 40,856 paths (256,029 points), 6,637 equipment, 92,581 snap points, 691 texts, 372 layers, 30,436 unsupported entities.
- `PlanView` built one reactive SVG node per item (about 140,000 nodes, each with its own closures, and `<title>` per snap). The PC saw the WebView at 100% of one core and Rust idle: a render freeze.
- The file picker works (command registered, no plugin permission needed because the dialog is called from Rust). Not a picker bug.

## Changes
- `plan.rs`: above 2,500 paths, lines are one `<path>` per layer (one hide switch per layer). Above 2,500 snaps+equipment, snap dots, equipment and tags are drawn only inside a power-of-two-quantised window around the view, and none at all when more than 1,500 would show (zoom in to see them). Small drawings render as before.
- `canvas.rs`: `cull_window`, `cull_indices` (pure, tested).
- `app.rs` + `style.css`: full-window "Lecture du dessin…" overlay while a drawing is read.

## Checks
- `cargo test -p cablepath-desktop-ui --release --test render --test canvas --test workspace_ui --test i18n`: pass (VERIFIED, cloud).
- wasm32 build and the real window with the OneYoung DWG: NOT RUN (cloud has no wasm target here, no GPU/WebView). Only the PC can confirm the freeze is gone.

## Known limits / next step
- Snap picking of non-visible dots is unavailable while culled; zoom in to pick.
- 23 MB payload and 37 s read remain; a lighter initial payload (skip hidden layers, send snaps lazily) is the next step if the PC still lags.
- Next: install this build on the PC and open OneYoung; if still slow, measure with the WebView profiler.
