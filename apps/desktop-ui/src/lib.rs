//! Leptos calculation screen. Displays core values only; never computes a length.
#![recursion_limit = "512"]
pub mod api;
pub mod app;
pub mod backups_ui;
pub mod canvas;
pub mod components;
pub mod details;
pub mod findings;
pub mod format;
pub mod icons;
pub mod inspector;
pub mod inventory;
pub mod keymap;
pub mod library_ui;
pub mod palette;
pub mod pick_edit;
pub mod plan;
#[cfg(all(feature = "demo", not(feature = "tauri")))]
pub mod plan_demo;
pub mod project_ui;
pub mod sections;
pub mod shell;
pub mod shortcuts_ui;
pub mod takeoff;
pub mod validation_ui;
pub mod workspace;
pub mod workspace_state;
