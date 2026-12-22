# Source Sans 3 (interface font)

- Purpose: one interface face on Windows, macOS and Linux. Drawn for user interfaces, narrow enough for dense panels, with equal-width figures for lengths. Replaces Open Sans.
- Source: npm `@fontsource-variable/source-sans-3` 5.3.2 (Latin subset, weight axis 200 to 900; font version 3.052), copied unmodified to `apps/desktop-ui/fonts/source-sans-3-latin.woff2`.
- SHA-256: `19143dca075972bc84e3fd9eab7416dd40cc565dccb2435a044bdfabe060c7d5` (28,872 bytes; Open Sans was 83,336).
- Licence: SIL Open Font License 1.1, copyright 2023 Adobe, Reserved Font Name ‘Source’. Shipped beside the font as `fonts/OFL-source-sans.txt`.
- Offline: bundled in the app and loaded from its own origin (allowed by the CSP's `default-src 'self'`). No network request.
- Maintenance: none expected. To remove it, delete `fonts/`, the two `@font-face` rules and the `copy-dir` line in `index.html`; the system font takes over.
