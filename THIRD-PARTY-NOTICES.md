# Third-party notices

StageBay's own source is under the [MIT licence](LICENSE). That licence does **not** cover anything listed here. Each item keeps its own licence and owner.

Scan basis: `cargo metadata --locked` on 2026-12-27 (Cargo.lock at the commit of this file). Licence fields are as declared by each crate; they were not audited against the crate sources. Status: PARTIALLY VERIFIED.

## Rust dependencies (Cargo.lock)

About 610 external crates. All declare permissive terms (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, Unlicense, CC0, BSL-1.0, 0BSD) except:

| Crate(s) | Declared licence | Note |
|---|---|---|
| `acadrust`, `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext` | MPL-2.0 | File-level copyleft. Allowed with an MIT project while the crates are used unmodified as dependencies. If a file of these crates is ever modified or vendored, that file stays under MPL-2.0 and its source must be offered. |
| `r-efi` 5.3.0, 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | StageBay uses it under MIT. |

No GPL or AGPL crate was found in the lock file.

## Material kept in this repository

| Material | Licence / owner | Where |
|---|---|---|
| ledwalltool by Sam Anderson | MIT | Test fixtures and ideas, see `docs/third-party/ledwalltool-*.md`. Its disclaimer applies to figures derived from it. |
| pygdtf / python-mvr (Open Stage) | MIT | Behaviour reference only, no code copied. `docs/third-party/pygdtf-NOTICE.md`. |
| Source Sans 3, Inter, JetBrains Mono | SIL OFL 1.1 | Bundled fonts, licence texts beside the files. Reserved font names stay with their authors. |
| `crates/showplayer/web` (the media player's operator page, from the owner's own player app) | Owner's own work, relicensed under StageBay's MIT | The owner confirmed it is their code. Anything vendored inside it keeps its own licence. |
| `crates/library/data/avoffice-catalog.json` (device catalogue, LED tile data) | Owner's own app data. Manufacturer and model names are the property of their owners | Model names and published specifications are facts used for identification. Manufacturer trademarks are not licensed by MIT and StageBay claims no affiliation. |
| Individual crates notes | see `docs/third-party/` | png, tungstenite, Tauri plugins |

## Tools StageBay calls but does not ship in the repository

| Tool | Licence | Note |
|---|---|---|
| FFmpeg | LGPL-2.1+ or GPL-2.0+ depending on the build | StageBay runs it as a separate program. **Open question:** if the installer ever ships an FFmpeg binary, the binary's own licence and source offer must come with it. Not decided; see `docs/media-formats.md`. |
| WebView2 (Windows), WebKit (macOS), GTK/WebKitGTK (Linux) | Microsoft terms / LGPL | System components used through Tauri. The offline installer bundles the WebView2 runtime under Microsoft's terms. |
| VST3 plug-ins | Each vendor's own | Loaded by the operator; not shipped. |

## Reference products

OfficeAV, I Miss My Cue, QLab, Resolume, PlaybackPro, DaVinci Resolve, GearConnect, AutoCAD, Vectorworks, Companion, OBS Studio, Dante, Ableton Live, Mixing Station, MadMapper, TouchDesigner, myPresenter and others are independent products used as research references only. No code was copied from them. myPresenter is GPL-3.0 and is deliberately not used as a source of code. All names are trademarks of their owners.
