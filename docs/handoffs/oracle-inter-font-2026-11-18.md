# ORACLE handoff: Inter typeface bundling

- Owner: ORACLE (researcher), assigned by GIDEON
- Date: 2026-11-18
- Scope: licence, file set, offline source, CSP for bundling Inter in the Tauri 2 / Leptos app. Research only; no repository edits other than this file. No downloads.

## Sources (primary unless noted)
- Licence text, tag v4.1: https://github.com/rsms/inter/blob/v4.1/LICENSE.txt (SIL OFL 1.1, "Copyright (c) 2016 The Inter Project Authors"; "may be bundled, redistributed and/or sold with any software"; "Neither the Font Software nor any of its individual components ... may be sold by itself"; no Reserved Font Name line present in the file).
- Latest release: https://github.com/rsms/inter/releases/latest, tag v4.1, marked Latest, "released 16 Nov" (year not shown in fetch).
- Download/file names: https://rsms.me/inter/download. Archive `Inter-4.1.zip` at https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip. Named files: `Inter.ttc`, `InterVariable.ttf`, `InterVariable-Italic.ttf`.
- Feature docs: https://rsms.me/inter/ (tnum: "Fixed-width numbers ... tnum enables an entire set of dedicated glyphs"; CSS sample uses font-feature-settings 'liga' 1, 'calt' 1).
- Standard CSS: https://developer.mozilla.org/en-US/docs/Web/CSS/font-variant-numeric (tabular-nums = OpenType tnum; Baseline widely available since Jan 2020).
- CSP fallback: https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/font-src (default-src fallback when font-src absent).
- Tauri CSP: https://v2.tauri.app/security/csp/ (nonces/hashes added to bundled assets; no statement on font-src for custom protocol origin).
- Third-party packaging (secondary): https://registry.npmjs.org/@fontsource-variable/inter/latest (version 5.3.0, license OFL-1.1, tarball https://registry.npmjs.org/@fontsource-variable/inter/-/inter-5.3.0.tgz); CSS listing via https://unpkg.com/@fontsource-variable/inter@5.3.0/ (seven WOFF2 subsets under ./files/, e.g. inter-latin-wght-normal.woff2).

## Findings
1. Licence: SIL OFL 1.1 (VERIFIED, source above). Redistribution in an installer is permitted. Requirements: ship every copy with the copyright notice and licence text (a LICENSE/OFL.txt file next to the font, or an equivalent in the app's about/licences screen); do not sell the font files by themselves; a modified version must not use a Reserved Font Name (none is declared in the v4.1 LICENSE.txt, so renaming is not required, but keep the name if the files are altered). Not legal advice.
2. Files: the v4.1 release does NOT, as far as fetched, ship InterVariable.woff2. The release asset names confirmed are TTF/TTC (`InterVariable.ttf`, `InterVariable-Italic.ttf`, `Inter.ttc`). Release notes mention "hinted woff font files" (issue #654) but no woff2 file name was confirmed. Woff2 would have to be produced from the TTF (a format conversion, which OFL permits) or taken from a packager. Fontsource 5.3.0 ships per-subset woff2 (latin, latin-ext, greek, cyrillic, vietnamese, each variable weight) under OFL-1.1; the upstream Inter version it bundles is NOT confirmed. Italic variable woff2: not confirmed in either source.
   - Sizes: UNVERIFIED (no size found for Inter-4.1.zip or woff2 files; the 4.0 source zip is listed as 12.1 MB on SourceForge mirror, https://sourceforge.net/projects/inter.mirror/files/v4.0 — a different artifact, indicative only).
3. Offline source and pinning:
   - GitHub release asset: https://github.com/rsms/inter/releases/download/v4.1/Inter-4.1.zip. GitHub's release page showed no SHA256 digest, so the hash must be computed locally after an approved download and pinned in the repo's asset manifest. Not downloaded here.
   - npm: @fontsource-variable/inter@5.3.0 (OFL-1.1). Pin the exact version and use the lockfile integrity (sha512) hash; the integrity value was NOT retrieved (UNVERIFIED).
4. CSP: `default-src 'self'` covers `@font-face` loaded from the app's own origin, because font-src falls back to default-src when absent (VERIFIED, MDN). The current CSP `default-src 'self'; style-src 'self'` therefore already allows same-origin fonts. Adding an explicit `font-src 'self'` is clearer and harmless. Do not add data: URIs to the policy unless needed; if fonts are embedded as data: URLs, font-src must allow data:. The origin of Tauri custom-protocol pages (tauri:// or http://tauri.localhost) was NOT confirmed from the Tauri page; `'self'` resolves to the document's own origin, so bundled fonts load from it (reasoning, UNVERIFIED on Windows/macOS/Linux builds — test in the built app).
5. tnum: Inter supports the `tnum` feature (VERIFIED, rsms.me). `font-variant-numeric: tabular-nums` is the standard CSS equivalent (VERIFIED, MDN). Prefer `font-variant-numeric: tabular-nums` over raw `font-feature-settings: "tnum"`. Do not rely on the rsms.me CSS sample's 'liga'/'calt' line; it is a Chrome workaround.
6. Not verified: exact Inter version behind Fontsource 5.3.0; actual woff2 sizes; per-browser rendering of tnum in the Tauri webview (WebView2 / WebKitGTK / WKWebView); whether the Italic variable font is needed (not confirmed as a separate woff2).

## Known issues / risks
- Premise correction: the request assumed InterVariable.woff2 in the release; only TTF/TTC names were confirmed.
- Font file provenance: Fontsource repackages the font; check the bundled version and hash before shipping.
- Licence notice must ship inside the installer, or the app violates OFL condition 1.
- Repository constraint: adding font binaries to git is a new asset; not a client file, so no sanitisation issue, but record the dependency's purpose, licence, offline behaviour and maintenance cost per CLAUDE.md.

## Remaining work
- Decide the source (Inter-4.1 TTF converted to woff2, or Fontsource 5.3.0 woff2 subsets).
- With approval, download once, record SHA256 and sizes, add OFL.txt, and test in the built Tauri app under the CSP.

## Recommendation
Bundle Inter under OFL 1.1 as self-hosted files in the app's assets. Prefer the Inter 4.1 release as the upstream source: take `InterVariable.ttf` (and Italic if needed), convert to woff2 locally, and pin the SHA256 of the upstream zip and the generated woff2. Use Fontsource 5.3.0 only as a fallback, since its upstream Inter version is not verified. Ship the OFL licence text with the installer, add an explicit `font-src 'self'` to the CSP, and use `font-variant-numeric: tabular-nums` for numeric columns. Status: PARTIALLY VERIFIED (licence, CSP, tnum VERIFIED; file set, sizes, versions UNVERIFIED).

## Next step
GIDEON or FORGE: approve the single download of Inter-4.1.zip (or the Fontsource tarball) on the PC, record its SHA256, and confirm the woff2 conversion route before implementation.
