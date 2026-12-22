# StageBay brand assets

The app icon is a C-shaped cable route with two connection nodes, ice blue on
deep navy. Recreated as SVG from the concept Mubeen sent on 2026-11-22 (the
concept image is not in git).

| File | Use |
|---|---|
| `stagebay-logo.svg` | Primary StageBay logo, scalable SVG for README, documentation, splash screens and brand placements. |
| `cablepath-icon.svg` | App icon master. 48 px and larger: installer, taskbar at 125 %+, Alt-Tab, Start, macOS. |
| `cablepath-icon-small.svg` | Small-size variant for 16, 24 and 32 px: fuller tile, heavier route, bigger nodes. The master loses its nodes below 32 px. |
| `apps/desktop-ui/favicon.svg` | Copy of the small variant, so Trunk can bundle it next to `index.html`. Keep it identical. |
| `apps/desktop-ui/src/icons.rs` `brand()` | Sidebar logo: the small variant inline, flat colours (no gradient ids), 26 px. |

Colours: tile `#132132`→`#0d1824`, border `#2c4058` (small: `#3a5574`), route
sheath `#f4f9ff`→`#8db3e8`, core and nodes `#24c2f5`.

## Regenerating the Tauri icon set

Uses the official Tauri CLI generator (renders SVG with resvg, offline once
installed). It is a dev tool only, not an app dependency.

```sh
npx -y @tauri-apps/cli@2.5.0 icon assets/brand/cablepath-icon.svg -o /tmp/icon-big
npx -y @tauri-apps/cli@2.5.0 icon assets/brand/cablepath-icon-small.svg -o /tmp/icon-small
```

Then into `apps/desktop-tauri/src-tauri/icons/`:

- from `/tmp/icon-big`: `64x64.png`, `128x128.png`, `128x128@2x.png`, `icon.png`, `icon.icns`
- from `/tmp/icon-small`: `32x32.png`
- `icon.ico`: 16, 24, 32 frames from `/tmp/icon-small/icon.ico` plus 48, 64,
  256 from `/tmp/icon-big/icon.ico` (Pillow, `append_images`; PNG frames,
  as Tauri writes them).

The Windows Store `Square*Logo.png`, `StoreLogo.png`, Android and iOS outputs
are not used (the bundle targets are NSIS and MSI).
