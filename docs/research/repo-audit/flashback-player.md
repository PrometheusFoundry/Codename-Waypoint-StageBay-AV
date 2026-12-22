# flashback-player

Owner: GIDEON audit thread. Date: 2026-12-22. Status: PROPOSED. Docs only.
Upstream: `ahmedibnmubeen-ops/flashback-player`, Mubeen's own Electron app. Cloned read-only on 2026-12-22 after he confirmed it is his repository (it was first missed because it was outside the session's scope). Audited at `2b48716` (2026-12-22), v1.3.0; the earlier in-repo audit and ADR-0012 cite `db654a7`, so they predate this head. Nothing was run. Labels: **VERIFIED** / **UNVERIFIED**.
Depth: structural survey (manifest, file list, line counts, main-process requires, IPC count, tests list, selected greps); not a line-by-line read.

## What the clone shows
- ~14,300 lines of JS/HTML/CSS. Main process `main.js` (936 lines, 56 `ipcMain.handle` channels, **VERIFIED**), `preload.js`, 10 modules in `lib/` (`osc`, `dmx`, `media`, `midicfg`, `netsend`, `settingsio`, `versions`, `vsthost`, `watchdog`, `applog`), renderer in `src/` (`engine.js` 1,445 lines, `app.js` 2,092, `inspector.js`, `cart.js`, `waveform.js`, `lights.js`, `patch.js`, MIDI, VST host, audio worklets for denoise, de-esser and compressor).
- 31 test files under `tests/` run with `node --test` (**VERIFIED** by listing; not executed). Docs in `docs/`: `process-split.md`, `qlab5-parity.md`, `stage2-show-control.md`, `rig-test-step3.md`, `script-cue-review.md`.
- It has its own lighting patch and DMX output (`src/patch.js`, `lib/dmx.js`: sACN and Art-Net with range checks), a MIDI map and OSC for Companion on `/showplayer/` and `/flashback/` prefixes. **VERIFIED**
- FFmpeg is expected under `native/` (Windows) or Homebrew paths (macOS) (`lib/media.js`); the `native/` folder is not in the repo, so the bundled FFmpeg build and its licence are **UNVERIFIED**.
- `package.json`: `"license": "UNLICENSED"`, author "FL Medias", `private: true`. **VERIFIED**

## Overlap to resolve (new from this audit)
Flashback's lights, patch and DMX output duplicate StageBay's `crates/showctl` (patch, Art-Net and sACN packets). ADR-0012 already lists "two cue lists" as open; add **two patch tables and two DMX senders** to that item. Recommendation: one patch and one sender (StageBay's), with Flashback's light cues calling it. GDTF import (python-gdtf file) should feed that single patch.

## Where the earlier work is
Audit `docs/research/software-audits/flashback-player.md`, parity matrix `docs/design/flashback-parity-matrix-2026-12-20.md`, ADR-0012 (Flashback screens and engine inside StageBay, `crates/showplayer` replacing Electron main), first slice draft PR 183; Windows, macOS, projector, sound card and MIDI are NOT RUN.

## Licence
Owner's own work, `UNLICENSED` in the manifest. Open: FFmpeg build licence (GPL builds would bind the installer) and VST3 SDK terms.

## Decision
Already in progress as native hosting. GStreamer and OBS do not replace the Flashback engine; Companion reaches it from outside (OSC). Head `2b48716` is newer than the parity matrix's `db654a7`: the host thread should diff the two before the next sync of `crates/showplayer/web`.
