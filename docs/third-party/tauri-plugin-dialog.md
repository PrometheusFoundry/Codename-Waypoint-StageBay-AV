# tauri-plugin-dialog

- Purpose: the system's own file window, to open a DWG or DXF and to open or create a project, instead of typing an absolute path.
- Version: pinned `=2.8.4` (brings `rfd` 0.17.2 and `tauri-plugin-fs` 2.7.1). Licences: Apache-2.0 OR MIT; `rfd` is MIT.
- Boundary: called from Rust only (`pick_path`). `capabilities/default.json` stays empty, so the page has no dialog or fs permission. Only the chosen path comes back and the core checks it as before.
- Offline: yes, no network request.
- Maintenance: official Tauri plugin; upgrade together with `tauri`.
