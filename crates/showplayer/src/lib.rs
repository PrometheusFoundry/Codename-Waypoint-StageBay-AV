//! StageBay media playback engine (ADR-0015).
//!
//! The web operator interface and playback engine run in a dedicated page.
//! This crate provides the local Rust host for filesystem access, dialogs,
//! output windows, OSC, lighting, menus and media services. Requests use a
//! local protocol so the desktop shell and tests can communicate with the host.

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
            std::env::temp_dir().join(format!("stagebay-media-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}
