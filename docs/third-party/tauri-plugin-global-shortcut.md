# tauri-plugin-global-shortcut

- Purpose: one key, Ctrl+Shift+F12, that blacks out the outputs while any program has the keyboard. A key inside the page would not work when the page hangs.
- Version: pinned `=2.4.1` (brings `global-hotkey` 0.8.0). Licences: Apache-2.0 OR MIT for both.
- Boundary: registered from Rust only (`player.rs`). `capabilities/default.json` stays empty, so no page can register a key.
- Offline: yes, no network request.
- Limits: another program that already owns the key wins. StageBay then writes it in the player's log. The installed Flashback uses the same key.
- Maintenance: official Tauri plugin; upgrade together with `tauri`.
