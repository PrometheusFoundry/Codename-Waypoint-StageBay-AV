//! Whole-drawing display list (the "AutoCAD viewer" picture of a DWG/DXF).
//!
//! Display only. Nothing here measures a cable: lengths come from the
//! traced routes in `cablepath-cad` and the engine. The list is a flat set of
//! polyline strokes per (layer, colour), with a bounding box per stroke so the
//! UI can cull and draw big strokes first.
//!
//! Coordinates are stored relative to `origin` as `f32` (drawings sit far from
//! 0,0; absolute f32 would lose precision). Y is the drawing's Y (up).

mod format;
pub use format::*;

#[cfg(feature = "build")]
mod build;
#[cfg(feature = "build")]
pub use build::{ViewError, build_view};
