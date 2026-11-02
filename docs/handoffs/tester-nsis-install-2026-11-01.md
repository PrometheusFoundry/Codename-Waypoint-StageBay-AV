# NSIS installer test

- **Task:** DT-016. **Status:** PARTIALLY VERIFIED (silent path passes; see Not run).
- **Owner:** tester on Haiku, directed by GIDEON. **Date:** 2026-11-01. **Host:** the PC, under gideon.exe, not the Claude package.
- **Build tested:** `CablePath AV_0.1.0_x64-setup.exe`, 219870866 bytes, sha256 `12A34A36ACD7DD31E2093D42FACC49C94B00D9E944D58BDBBA1697ABFCE6BBE7`. It predates the PR #1 review fixes.

| Step | Result |
|---|---|
| Before | No process, no uninstall entry, no install or data folders |
| Install `/S` | Exit 0, 22.8 s, no UAC prompt, per-user |
| Installed | HKCU uninstall entry, version 0.1.0, `%LOCALAPPDATA%\CablePath AV`, exe 9105920 bytes, Start Menu shortcut |
| Launch | Title "CablePath AV", responding, working set 32.2 MB |
| Screen | GIDEON read the capture: banner, three synthetic routes, R-001 required 25.900 m, stock 30.000 m |
| Close | Exited in 0.4 s, no webview processes left |
| Uninstall `/S` | Exit 0, 1.6 s, folder, registry entry and shortcut removed |
| Left behind | `%LOCALAPPDATA%\com.cablepath.av`, 8040638 bytes of webview data |

## Not run

- The interactive installer and uninstaller screens, and the MSI.
- The embedded WebView2 offline install: this PC already has WebView2 156.0.4314.58.
- A machine with no network.

## Known issue

The silent uninstall leaves the webview data folder in place. It holds no project data today. Revisit this when the project store lands.
