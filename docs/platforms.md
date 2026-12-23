# Windows and macOS support (stage 13d)

Status labels: VERIFIED, NOT RUN, PROPOSED.

| Area | Windows | macOS | Linux |
|---|---|---|---|
| Unit tests and clippy | VERIFIED on the PC (380 workspace + 210 UI tests, main @ 0492f6c) | NOT RUN (no Mac, no paid CI) | VERIFIED (cloud) |
| Tauri window check | VERIFIED earlier on PC (core flow, 2026-11-22) | NOT RUN | VERIFIED (cloud, WebDriver) |
| Installer | nsis/msi built earlier on PC | `.app`/`.dmg` config added, NOT RUN | n/a |
| Signing / notarization | not done | not done | n/a |

## Audit and changes
- Publishing exports/archives no longer uses hard links (fail on exFAT/FAT and some shares): `publish_new_file` claims the name with `create_new`, then renames.
- Shortcuts: Ctrl and Cmd are one modifier. macOS shows Apple order and symbols (⇧⌘T). Ctrl+Q/W/H/M are refused as system keys; on macOS Option+letter/digit is refused (types other characters).
- Path placeholders are platform neutral. The app has no file dialogs: paths are typed and `~` is not expanded.
- `is_remote_path` detects only `//` and `\\`; macOS network mounts under `/Volumes` look local (known limit).
- Fonts: mono stack now includes SF Mono and Menlo. CSV exports use CRLF by design.
- `.gitattributes`: LF for text, binary for pdf/xlsx/images/zip/sqlite.
- `tauri.macos.conf.json` overrides bundle targets to app and dmg (min macOS 11).
- `.github/workflows/ci.yml` (manual trigger only since 2026-12-19: GitHub-hosted minutes are not paid for): check (fmt on Linux, clippy, wasm clippy, tests, `--locked`) on ubuntu/windows/macos; bundle jobs on windows/macos upload unsigned installers.

## Follow-ups (need the project owner's approval)
- Code signing and notarization (outward-facing, paid accounts).
- Pin actions by SHA.
- Some tests use unix paths (`/tmp`, `/home`); the first Windows CI run will show them.
- A Mac run by a person before calling Mac VERIFIED.
