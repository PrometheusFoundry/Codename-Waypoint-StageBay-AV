# Tauri window E2E (Linux, cloud or CI)

Drives the real `cablepath-desktop-tauri` window through WebDriver. Inputs are
read from `$ORIGINALS` (default `/tmp/cpav-e2e/originals`) and are **never**
committed: use synthetic files only (`venue.dxf`, `ProductList.csv`,
`pull.csv`). Outputs go to `/tmp/cpav-e2e/<RUN>/`.

Setup: Xvfb on `:99`, `cargo install tauri-driver`, `apt install
webkit2gtk-driver`, `pip install selenium` (4.53 tested).

Build: in `apps/desktop-ui`, `trunk build --release --no-default-features
--features tauri --config Trunk.toml`; then `cargo build -p
cablepath-desktop-tauri --features tauri/custom-protocol`.

Run: `flow.py` holds the shared helpers; `run1.py` (create project, import
DXF, trace), `run2.py` (inventory, slack, pull sheet, joined trace, exports),
`run3.py` (reopen and check persistence), in that order.

`player-browser.js` checks Flashback (Media Server page) in Chromium without
the Tauri window; its header says how to run it.
