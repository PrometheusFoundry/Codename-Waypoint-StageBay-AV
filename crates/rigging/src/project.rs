//! The rigging document stored in the project: named setups plus one analysis
//! that runs every calculation and reports each result with its status.
//! Needs the `serde` feature (the document is stored as JSON).

use crate::camera::{self, Camera, Cone};
use crate::load::{self, Group, LoadEstimate};
use crate::projector::{self, Aspect, Fit, Lens, ShiftCheck};
use crate::{ENGINE_VERSION, Unresolved};
use cablepath_domain::Length;

/// Format version of the stored document.
pub const FORMAT: u32 = 1;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ProjectorSetup {
    pub label: String,
    pub lens: Lens,
    pub aspect: Aspect,
    pub distance: Length,
    pub wanted_width: Length,
    /// Image centre above the lens axis (negative = below), micrometres.
    pub offset_up_um: i64,
    /// Image centre right of the lens axis (negative = left), micrometres.
    pub offset_side_um: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CameraSetup {
    pub label: String,
    pub camera: Camera,
    pub distance: Length,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RiggingProject {
    #[serde(default = "default_format")]
    pub format: u32,
    #[serde(default)]
    pub projectors: Vec<ProjectorSetup>,
    #[serde(default)]
    pub cameras: Vec<CameraSetup>,
    #[serde(default)]
    pub groups: Vec<Group>,
}

fn default_format() -> u32 {
    FORMAT
}

impl Default for RiggingProject {
    fn default() -> Self {
        RiggingProject {
            format: FORMAT,
            projectors: vec![],
            cameras: vec![],
            groups: vec![],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ProjectorResult {
    pub label: String,
    pub fit: Result<Fit, Unresolved>,
    pub shift: ShiftCheck,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct CameraResult {
    pub label: String,
    pub cone: Result<Cone, Unresolved>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Report {
    pub engine_version: String,
    pub projectors: Vec<ProjectorResult>,
    pub cameras: Vec<CameraResult>,
    pub loads: Vec<LoadEstimate>,
}

/// Run every setup. Results come back in document order.
pub fn analyze(p: &RiggingProject) -> Report {
    let projectors = p
        .projectors
        .iter()
        .map(|s| {
            let fit = projector::fit(&s.lens, s.aspect, s.distance, s.wanted_width);
            let shift = match &fit {
                Ok(f) => projector::check_shift(
                    &s.lens,
                    s.wanted_width,
                    f.image_height,
                    s.offset_up_um,
                    s.offset_side_um,
                ),
                Err(e) => ShiftCheck::Unresolved(e.clone()),
            };
            ProjectorResult {
                label: s.label.clone(),
                fit,
                shift,
            }
        })
        .collect();
    let cameras = p
        .cameras
        .iter()
        .map(|s| CameraResult {
            label: s.label.clone(),
            cone: camera::cone_at(&s.camera, s.distance),
        })
        .collect();
    let loads = p.groups.iter().map(load::estimate).collect();
    Report {
        engine_version: ENGINE_VERSION.into(),
        projectors,
        cameras,
        loads,
    }
}
