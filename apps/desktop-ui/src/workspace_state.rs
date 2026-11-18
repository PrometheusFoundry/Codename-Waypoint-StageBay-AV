//! Shared state of the drawing workspace: the active tool, the selection and
//! the view. Canvas, context panel, takeoff dock and status bar all read and
//! write these same signals, so a click anywhere selects everywhere.
//! View values (zoom, cursor) are display geometry in drawing units, never
//! cable lengths.

use leptos::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tool {
    #[default]
    Select,
    Pan,
    Route,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Selection {
    #[default]
    None,
    /// A traced or stored route, by route id.
    Route(String),
    /// A drawing object (equipment block or vertex), by snap id.
    Object(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    Dashboard,
    Projects,
    #[default]
    Drawings,
    Takeoff,
    Reports,
    Settings,
}

/// Signals shared across the workspace. `Copy`, so it is passed by value.
#[derive(Clone, Copy)]
pub struct Workspace {
    pub tool: RwSignal<Tool>,
    pub selection: RwSignal<Selection>,
    /// Cursor position on the plan, in drawing units (`None` off canvas).
    pub cursor: RwSignal<Option<[f64; 2]>>,
    /// Zoom factor relative to "fit drawing" (1.0 = fit).
    pub zoom: RwSignal<f64>,
    /// Layers hidden by the operator (display only; tracing is unaffected).
    pub hidden_layers: RwSignal<Vec<String>>,
}

impl Workspace {
    pub fn new() -> Self {
        Workspace {
            tool: RwSignal::new(Tool::default()),
            selection: RwSignal::new(Selection::default()),
            cursor: RwSignal::new(None),
            zoom: RwSignal::new(1.0),
            hidden_layers: RwSignal::new(Vec::new()),
        }
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}
