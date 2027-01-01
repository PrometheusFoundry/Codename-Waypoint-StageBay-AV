# Third-party notices

StageBay's own source is under the [MIT licence](LICENSE). That licence does **not** cover anything listed here. Each item keeps its own licence and owner.

Scan basis: `cargo metadata --locked` on 2026-12-27 (Cargo.lock at the commit of this file). Licence fields are as declared by each crate; they were not audited against the crate sources. Status: PARTIALLY VERIFIED.

## Rust dependencies (Cargo.lock)

About 650 external crates. All declare permissive terms (MIT, Apache-2.0, BSD, Zlib, ISC, Unicode-3.0, Unlicense, CC0, BSL-1.0, 0BSD) except:

| Crate(s) | Declared licence | Note |
|---|---|---|
| `acadrust`, `cssparser`, `cssparser-macros`, `selectors`, `dtoa-short`, `option-ext` | MPL-2.0 | File-level copyleft. Allowed with an MIT project while the crates are used unmodified as dependencies. If a file of these crates is ever modified or vendored, that file stays under MPL-2.0 and its source must be offered. |
| `r-efi` 5.3.0, 6.0.0 | MIT OR Apache-2.0 OR LGPL-2.1-or-later | StageBay uses it under MIT. |

`resvg` 0.51 and its `usvg`, `tiny-skia` (BSD-3-Clause) and font crates (added 2027-01-01 for the plan PNG export) declare `Apache-2.0 OR MIT` or BSD-3-Clause, used offline with no network call. Text in the PNG uses the fonts installed on the machine. Status: PARTIALLY VERIFIED (declared licences only; re-run the scan to refresh the crate count above).

No GPL or AGPL crate was found in the lock file.

## Material kept in this repository

| Material | Licence / owner | Where |
|---|---|---|
| ledwalltool by Sam Anderson | MIT | Test fixtures and ideas, see `docs/third-party/ledwalltool-*.md`. Its disclaimer applies to figures derived from it. |
| pygdtf / python-mvr (Open Stage) | MIT | Behaviour reference only, no code copied. `docs/third-party/pygdtf-NOTICE.md`. |
| Source Sans 3, Inter, JetBrains Mono | SIL OFL 1.1 | Bundled fonts, licence texts beside the files. Reserved font names stay with their authors. |
| `crates/showplayer/web` and `crates/showplayer/host` (the media player's operator page, from the owner's own player app) | Owner's own work, relicensed under StageBay's MIT | The owner confirmed it is their code. Checked 2026-12-27: all 43 files in `web/` plus the 9 in `host/` are plain, readable source (no line over 2,000 characters, no minified or bundled library, no `import`, `require` or `<script src>` pointing outside the folder, no network URLs except SVG namespaces). No third-party licence header or library signature was found, so no third-party JavaScript is copied inside. Limits: this is a text scan, not a line-by-line authorship audit. The icon paths in `icons.js` are hand-written strings with no icon-set name in them; the owner should confirm they drew them. The fonts in `web/fonts/` are the same OFL fonts listed above, with licence texts beside them. |
| `crates/library/data/avoffice-catalog.json` (device catalogue, LED tile data) | Owner's own app data. Manufacturer and model names are the property of their owners | Model names and published specifications are facts used for identification. Manufacturer trademarks are not licensed by MIT and StageBay claims no affiliation. |
| Individual crates notes | see `docs/third-party/` | png, tungstenite, Tauri plugins |

## Tools StageBay calls but does not ship in the repository

| Tool | Licence | Note |
|---|---|---|
| FFmpeg | LGPL-2.1+ or GPL-2.0+ depending on the build | StageBay runs it as a separate program (`crates/showplayer/src/media.rs`, `Command::new`). **Checked 2026-12-27: the installer does not ship FFmpeg.** `tauri.conf.json` has no `resources` or `externalBin`, and no FFmpeg file is in the repository. StageBay looks for `ffmpeg` beside its own program, in a Flashback Player install, or (macOS) in `/opt/homebrew/bin` and `/usr/local/bin`. Whatever the operator installs there is the operator's own copy under its own licence. **If a future installer bundles FFmpeg**, that release must also ship: the FFmpeg licence text (LGPL-2.1 or GPL-2.0/3.0, matching the exact build), a written offer or link for the matching FFmpeg source and the build configuration, and a notice that StageBay is a separate program. Prefer an LGPL build (no `--enable-gpl`, no `--enable-nonfree`) and check its codec patent position before shipping. |
| NDI® (Vizrt NDI AB) | Proprietary SDK licence, royalty-free; headers MIT for open-source projects | **No NDI file is in the repository or the installer.** Discovery reads the public `_ndi._tcp` mDNS announcement itself (`crates/signalnet`). The video preview (slice 4) loads the NDI runtime already installed on the computer, in a separate helper process (`crates/app-core/src/ndirecv.rs`); its C declarations are UNVERIFIED against the SDK. Before a release that uses or ships it, confirm the full SDK agreement; the release must: load the runtime dynamically, keep NDI DLLs in the application folder (never the system path), show a link to ndi.video near every place NDI is selected, add "NDI® is a registered trademark of Vizrt NDI AB" in About and docs, ship `Processing.NDI.Lib.Licenses.txt` with any DLL, and not redistribute NDI Tools. Source: docs.ndi.video SDK Licensing, Software Distribution and 3rd Party Rights pages, read 2026-12-27. The full SDK agreement (inside the SDK download) was NOT read: UNVERIFIED. |
| WebView2 (Windows), WebKit (macOS), GTK/WebKitGTK (Linux) | Microsoft terms / LGPL | System components used through Tauri. The Windows installer is set to `offlineInstaller` in `tauri.conf.json`, which bundles the WebView2 runtime under Microsoft's redistribution terms. |
| `sp-vsthost` (VST3 helper program) | Not in this repository; owner's own helper from Flashback | **Checked 2026-12-27: not shipped in the installer and its source is not in this repository.** `crates/showplayer/src/vst.rs` only starts it as a separate program, found in a `vst` folder beside StageBay or in a Flashback Player install. Only its message protocol is in StageBay's source, and that is the owner's own work. **UNVERIFIED:** what the helper is built from. If it was built with Steinberg's VST3 SDK, the SDK terms depend on the version (older versions: GPL-3.0 or Steinberg's proprietary licence with a VST3 logo licence agreement; recent versions: MIT, which I could not confirm from here). Before the helper is ever added to an installer or to this repository, the owner must state which SDK version was used and keep that SDK's licence file with the helper. "VST" is a trademark of Steinberg Media Technologies GmbH. |
| Microsoft PowerPoint (Windows) | Microsoft terms; the operator's own copy | Slide import drives the installed PowerPoint through Windows PowerShell (`crates/app-core/src/pptx_export.ps1`), read-only with macros disabled. Nothing from Microsoft is shipped. |
| VST3 plug-ins | Each vendor's own | Loaded by the operator; not shipped. The sample plug-in from a Flashback Player install is only used if it is already there. |

## Data built into the program by the PDF renderer

`hayro` (Apache-2.0 OR MIT) draws PDF pages for slide import. It compiles these into StageBay, so a release must carry their notices. They are read from the crate sources, not from this repository.

| Data | Licence | Crate |
|---|---|---|
| Foxit substitute fonts for the 14 standard PDF fonts (from PDFium) | BSD-3-Clause, copyright The PDFium Authors | `hayro-font`, `assets/LICENSE_FOXIT` |
| Character maps (from Adobe's `cmap-resources`) | BSD-3-Clause, copyright Adobe | `hayro-cmap`, `assets/LICENSE.txt` |
| Two colour profiles | CC0-1.0 | `hayro-interpret`, `assets/` |

Full BSD texts: `docs/third-party/hayro-data-NOTICES.txt`. **NOT DONE:** the installer does not yet show or ship these notices.

## Reference products

OfficeAV, I Miss My Cue, QLab, Resolume, PlaybackPro, DaVinci Resolve, GearConnect, AutoCAD, Vectorworks, Companion, OBS Studio, Dante, Ableton Live, Mixing Station, MadMapper, TouchDesigner, myPresenter and others are independent products used as research references only. No code was copied from them. myPresenter is GPL-3.0 and is deliberately not used as a source of code. All names are trademarks of their owners.
