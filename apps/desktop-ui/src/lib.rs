//! Leptos calculation screen. Displays core values only; never computes a length.
pub mod api;
pub mod components;
pub mod findings;
pub mod format;
pub mod icons;
pub mod plan;
#[cfg(all(feature = "demo", not(feature = "tauri")))]
pub mod plan_demo;
