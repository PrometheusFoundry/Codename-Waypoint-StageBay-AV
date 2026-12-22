# Open Sans (interface font)

- Purpose: one interface face on Windows, macOS and Linux, with equal-width figures for lengths.
- Source: npm `@fontsource-variable/open-sans` 5.3.1, file `files/open-sans-latin-standard-normal.woff2` (Latin subset, weight and width axes), copied unmodified to `apps/desktop-ui/fonts/open-sans-latin.woff2`.
- SHA-256: `9b806284e1e5fb52cf403cc0dcc95f148b483b0bba1299ce67150476c63f617e` (83,336 bytes).
- Licence: SIL Open Font License 1.1, shipped beside the font as `fonts/OFL.txt`.
- Offline: bundled in the app and loaded from its own origin (allowed by the CSP's `default-src 'self'`). No network request.
- Maintenance: none expected. To remove it, delete `fonts/`, the `@font-face` rule and the `copy-dir` line in `index.html`; the system font takes over.
