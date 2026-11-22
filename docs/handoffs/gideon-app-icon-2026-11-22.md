# Handoff: CablePath AV app icon

- **Owner:** GIDEON (cloud thread "Add the CablePath AV app icon")
- **Date:** 2026-11-22
- **Scope:** turn Mubeen's icon concept into the app icon (Tauri bundle) and the
  in-app logo/favicon. Icon assets and config only; no engine, joining or
  domain code touched.

## Files changed

- `assets/brand/cablepath-icon.svg` (new): master SVG.
- `assets/brand/cablepath-icon-small.svg` (new): 16–32 px variant.
- `assets/brand/README.md` (new): palette, which file is used where, how to regenerate.
- `apps/desktop-tauri/src-tauri/icons/`: replaced the placeholder `32x32.png`,
  `icon.ico`, `icon.png`; added `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`.
- `apps/desktop-tauri/src-tauri/tauri.conf.json`: `bundle.icon` lists the full set.
- `apps/desktop-ui/favicon.svg` (new) and `index.html`: Trunk `rel="icon"` link.
- `apps/desktop-ui/src/icons.rs`: `brand()` draws the mark (was a generic stroke icon).
- `apps/desktop-ui/style.css`: `.logo` drops its blue fill, since the mark carries its own tile.

## Decisions

- Two drawings, one mark: the master loses its nodes and inner core under
  32 px, so 16/24/32 px use a heavier variant (standard practice for app icons).
- Icon set generated with the official `@tauri-apps/cli@2.5.0 icon` (dev tool,
  run via npx, not an app dependency). `.ico` assembled from both variants.
- Caption text in the concept ("CablePath AV / Waypoint · Minimal icon concept")
  is not part of the icon.

## Checks and outcomes

- VERIFIED: `icon.ico` holds 16, 24, 32, 48, 64, 256 px frames, each pixel-identical
  to the generator output (Pillow diff bbox `None`).
- VERIFIED: `tauri.conf.json` parses; all listed files exist with the expected sizes (`file`).
- VERIFIED: `cargo test -p cablepath-desktop-ui` passes (native build of the UI crate).
- VERIFIED: rendered the sidebar mark at 26 px and the favicon at 16 px in Chromium
  (preview: project files `cablepath/icon/cablepath-icon-preview.png`).
- VERIFIED: `cargo check -p cablepath-desktop-tauri` passes on Linux in the cloud (Tauri `generate_context!` reads the new config and icons; a throwaway `desktop-ui/dist` stand-in was used because dist is gitignored, then removed).
- NOT RUN: Windows `cargo tauri build` / installer on the PC (can't run from the
  cloud). Not checked: icon in the taskbar, Start menu, NSIS installer and
  Add/Remove Programs; Trunk build of the favicon (Trunk not installed in the cloud).

## Known issues

- `favicon.svg` is a copy of `cablepath-icon-small.svg`; keep them in sync.
- Windows caches icons: after installing, an old icon may show until the icon
  cache refreshes (or the shortcut is recreated).

## Next step

On the PC: `cargo tauri build`, install, and check the icon in the window title
bar, taskbar, Start menu, installer and Add/Remove Programs.
