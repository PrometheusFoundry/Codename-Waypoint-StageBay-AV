//! StageBay Media Server inside the desktop application (ADR-0012).
//!
//! `web/` is the media operator screen and playback engine.
//! It needs a Chromium page and, underneath, what its Electron main process
//! did: files, dialogs, output windows, OSC, lighting, menus. [`Host`] is that
//! process in Rust. It answers plain requests, so the Tauri shell can put it
//! behind a private address and the tests can put it behind a local socket.

mod events;
mod health;
mod host;
mod link;
mod look;
mod media;
mod menu;
mod net;
mod osc;
pub mod platform;
mod shows;
mod store;
mod synctest;
mod vst;
mod web;

pub use host::{Host, Reply, Request, Tools, is_show};
pub use platform::Platform;

#[cfg(test)]
pub(crate) mod testing {
    /// A fresh, empty folder for one test.
    pub fn temp(name: &str) -> std::path::PathBuf {
        let d =
            std::env::temp_dir().join(format!("stagebay-showplayer-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
