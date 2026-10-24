//! CAD ingestion spike: read a DXF locally and report units, layers, block
//! attributes, and measurable route geometry with source references.
//!
//! This is a Phase 0 feasibility spike, not production code. It never guesses:
//! unknown units leave real-world lengths unresolved, and unsupported entity
//! types are listed by handle instead of being measured.

use std::path::Path;

use dxf::Drawing;
use dxf::entities::EntityType;
use dxf::enums::{AcadVersion, Units};
use serde::Serialize;
use sha2::{Digest, Sha256};

pub const SPIKE_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PARSER: &str = "dxf (crates.io) 0.6.2";

#[derive(Debug, Serialize)]
pub struct Report {
    pub spike_version: &'static str,
    pub parser: &'static str,
    pub source: SourceInfo,
    pub units: UnitsInfo,
    pub layers: Vec<String>,
    pub equipment: Vec<BlockRef>,
    pub route_geometry: Vec<MeasuredEntity>,
    pub unsupported: Vec<UnsupportedEntity>,
    pub findings: Vec<Finding>,
}

#[derive(Debug, Serialize)]
pub struct SourceInfo {
    pub file_name: String,
    pub sha256: String,
    pub bytes: u64,
    pub dxf_version: String,
}

#[derive(Debug, Serialize)]
pub struct UnitsInfo {
    /// Raw $INSUNITS value as read. None when the DXF version predates $INSUNITS (R2000).
    pub insunits_raw: Option<i32>,
    pub insunits_name: Option<String>,
    /// $MEASUREMENT (0 = English, 1 = Metric). Informational only; it does not define drawing units.
    pub measurement_raw: i32,
    /// Metres per drawing unit, only when $INSUNITS names a supported linear unit.
    pub metres_per_drawing_unit: Option<f64>,
    pub status: &'static str,
}

#[derive(Debug, Serialize)]
pub struct SourceRef {
    pub handle: String,
    pub layer: String,
    pub space: &'static str,
}

#[derive(Debug, Serialize)]
pub struct BlockRef {
    pub source: SourceRef,
    pub block_name: String,
    pub insertion_point_du: [f64; 3],
    pub rotation_deg: f64,
    pub scale: [f64; 3],
    pub attributes: Vec<(String, String)>,
}

#[derive(Debug, Serialize)]
pub struct MeasuredEntity {
    pub source: SourceRef,
    pub entity_type: &'static str,
    pub closed: bool,
    pub vertex_count: usize,
    pub segments_du: Vec<Segment>,
    pub length_du: f64,
    /// Only present when units are resolved. Never estimated.
    pub length_m: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct Segment {
    pub kind: &'static str,
    pub length_du: f64,
}

#[derive(Debug, Serialize)]
pub struct UnsupportedEntity {
    pub source: SourceRef,
    pub entity_type: String,
    pub reason: &'static str,
}

#[derive(Debug, Serialize)]
pub struct Finding {
    pub severity: &'static str,
    pub code: &'static str,
    pub message: String,
}

/// Metres per unit for the $INSUNITS values an AV venue drawing could plausibly use.
/// Anything else stays unresolved rather than being mapped to a guess.
pub fn metres_per_unit(u: Units) -> Option<f64> {
    match u {
        Units::Millimeters => Some(0.001),
        Units::Centimeters => Some(0.01),
        Units::Decimeters => Some(0.1),
        Units::Meters => Some(1.0),
        Units::Inches => Some(0.0254),
        Units::Feet => Some(0.3048),
        Units::Yards => Some(0.9144),
        Units::USSurveyFeet => Some(1200.0 / 3937.0),
        Units::USSurveyInch => Some(1200.0 / 3937.0 / 12.0),
        _ => None,
    }
}

/// Length of one polyline span. `bulge` = tan(theta/4); 0 is a straight segment.
pub fn span_length(a: [f64; 3], b: [f64; 3], bulge: f64) -> (f64, &'static str) {
    let chord = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
    // An infinite bulge would otherwise yield a huge finite arc; make it non-finite so it is rejected.
    if !bulge.is_finite() {
        return (f64::NAN, "arc");
    }
    if bulge == 0.0 || chord == 0.0 {
        return (chord, "line");
    }
    let theta = 4.0 * bulge.abs().atan();
    let radius = chord / (2.0 * (theta / 2.0).sin());
    (radius * theta, "arc")
}

pub fn polyline_spans(points: &[([f64; 3], f64)], closed: bool) -> Vec<Segment> {
    let n = points.len();
    let count = if closed { n } else { n.saturating_sub(1) };
    (0..count)
        .map(|i| {
            let (a, bulge) = points[i];
            let (b, _) = points[(i + 1) % n];
            let (length_du, kind) = span_length(a, b, bulge);
            Segment { kind, length_du }
        })
        .collect()
}

fn version_name(v: AcadVersion) -> String {
    format!("{v:?}")
}

fn supports_insunits(v: AcadVersion) -> bool {
    !matches!(
        v,
        AcadVersion::Version_1_0
            | AcadVersion::Version_1_2
            | AcadVersion::Version_1_40
            | AcadVersion::Version_2_05
            | AcadVersion::Version_2_10
            | AcadVersion::Version_2_21
            | AcadVersion::Version_2_22
            | AcadVersion::Version_2_5
            | AcadVersion::Version_2_6
            | AcadVersion::R9
            | AcadVersion::R10
            | AcadVersion::R11
            | AcadVersion::R12
            | AcadVersion::R13
            | AcadVersion::R14
    )
}

/// Parse `path` and report everything found on `route_layer` plus all block references.
pub fn inspect(path: &Path, route_layer: &str) -> Result<Report, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let drawing = Drawing::load(&mut bytes.as_slice()).map_err(|e| format!("parse: {e}"))?;
    let mut findings = Vec::new();

    let version = drawing.header.version;
    let (insunits_raw, insunits_name, mpu, status) = if supports_insunits(version) {
        let u = drawing.header.default_drawing_units;
        let mpu = metres_per_unit(u);
        let status = if mpu.is_some() {
            "resolved"
        } else {
            "unresolved"
        };
        if mpu.is_none() {
            findings.push(Finding {
                severity: "error",
                code: "UNITS_UNRESOLVED",
                message: format!(
                    "$INSUNITS is {u:?}; real-world lengths need a confirmed unit or calibration"
                ),
            });
        }
        (Some(u as i32), Some(format!("{u:?}")), mpu, status)
    } else {
        findings.push(Finding {
            severity: "error",
            code: "UNITS_UNRESOLVED",
            message: format!(
                "{} predates $INSUNITS; drawing unit must be confirmed by a person",
                version_name(version)
            ),
        });
        (None, None, None, "unresolved")
    };

    let mut layers: Vec<String> = drawing.layers().map(|l| l.name.clone()).collect();
    layers.sort();
    if !layers.iter().any(|l| l == route_layer) {
        findings.push(Finding {
            severity: "warning",
            code: "ROUTE_LAYER_MISSING",
            message: format!("route layer '{route_layer}' not found; layer mapping needed"),
        });
    }

    let mut equipment = Vec::new();
    let mut route_geometry = Vec::new();
    let mut unsupported = Vec::new();

    for e in drawing.entities() {
        let source = SourceRef {
            handle: format!("{:X}", e.common.handle.0),
            layer: e.common.layer.clone(),
            space: if e.common.is_in_paper_space {
                "paper"
            } else {
                "model"
            },
        };
        if let EntityType::Insert(ins) = &e.specific {
            equipment.push(BlockRef {
                source,
                block_name: ins.name.clone(),
                insertion_point_du: [ins.location.x, ins.location.y, ins.location.z],
                rotation_deg: ins.rotation,
                scale: [ins.x_scale_factor, ins.y_scale_factor, ins.z_scale_factor],
                attributes: ins
                    .attributes()
                    .map(|a| (a.attribute_tag.clone(), a.value.clone()))
                    .collect(),
            });
            continue;
        }
        if e.common.layer != route_layer {
            continue;
        }
        let measured = match &e.specific {
            EntityType::Line(l) => Some((
                "LINE",
                false,
                2,
                polyline_spans(
                    &[
                        ([l.p1.x, l.p1.y, l.p1.z], 0.0),
                        ([l.p2.x, l.p2.y, l.p2.z], 0.0),
                    ],
                    false,
                ),
            )),
            EntityType::LwPolyline(p) => {
                let pts: Vec<_> = p
                    .vertices
                    .iter()
                    .map(|v| ([v.x, v.y, 0.0], v.bulge))
                    .collect();
                Some((
                    "LWPOLYLINE",
                    p.is_closed(),
                    pts.len(),
                    polyline_spans(&pts, p.is_closed()),
                ))
            }
            // Meshes and curve/spline-fit polylines carry vertices that are not a cable path.
            EntityType::Polyline(p)
                if !(p.is_3d_polygon_mesh()
                    || p.is_polyface_mesh()
                    || p.curve_fit_vertices_added()
                    || p.spline_fit_vertices_added()) =>
            {
                // 2D POLYLINE vertex Z is not geometry (elevation lives on the entity), so only
                // 3D polylines contribute Z.
                let is_3d = p.is_3d_polyline();
                let pts: Vec<_> = p
                    .vertices()
                    .map(|v| {
                        (
                            [
                                v.location.x,
                                v.location.y,
                                if is_3d { v.location.z } else { 0.0 },
                            ],
                            v.bulge,
                        )
                    })
                    .collect();
                Some((
                    "POLYLINE",
                    p.is_closed(),
                    pts.len(),
                    polyline_spans(&pts, p.is_closed()),
                ))
            }
            _ => None,
        };
        // A non-finite bulge or coordinate must never become a length.
        let measured = match measured {
            Some(m) if m.3.iter().all(|s| s.length_du.is_finite()) => Some(m),
            Some(_) => {
                findings.push(Finding {
                    severity: "error",
                    code: "ROUTE_GEOMETRY_INVALID",
                    message: format!(
                        "entity {} has non-finite geometry; not measured",
                        source.handle
                    ),
                });
                unsupported.push(UnsupportedEntity {
                    source,
                    entity_type: "invalid geometry".into(),
                    reason: "non-finite coordinate or bulge",
                });
                continue;
            }
            None => None,
        };
        match measured {
            Some((entity_type, closed, vertex_count, segments_du)) => {
                let length_du: f64 = segments_du.iter().map(|s| s.length_du).sum();
                if length_du == 0.0 {
                    findings.push(Finding {
                        severity: "warning",
                        code: "ROUTE_ZERO_LENGTH",
                        message: format!("{entity_type} {} has zero length", source.handle),
                    });
                }
                // Paper-space units depend on viewport scale, so they are never real-world metres.
                let in_model = source.space == "model";
                if !in_model {
                    findings.push(Finding {
                        severity: "warning",
                        code: "ROUTE_IN_PAPER_SPACE",
                        message: format!(
                            "{entity_type} {} is in paper space; metres unresolved",
                            source.handle
                        ),
                    });
                }
                route_geometry.push(MeasuredEntity {
                    source,
                    entity_type,
                    closed,
                    vertex_count,
                    segments_du,
                    length_du,
                    length_m: mpu.filter(|_| in_model).map(|m| length_du * m),
                });
            }
            None => {
                let entity_type = format!("{:?}", e.specific)
                    .split('(')
                    .next()
                    .unwrap_or("?")
                    .to_string();
                findings.push(Finding {
                    severity: "warning",
                    code: "ROUTE_ENTITY_UNSUPPORTED",
                    message: format!(
                        "{entity_type} {} on route layer was not measured",
                        source.handle
                    ),
                });
                unsupported.push(UnsupportedEntity {
                    source,
                    entity_type,
                    reason: "spike measures LINE, LWPOLYLINE and plain 2D/3D POLYLINE only (no meshes or fitted curves)",
                });
            }
        }
    }

    // Route geometry inside block definitions is not transformed by this spike. Report it so a
    // cable path is never silently dropped.
    for block in drawing.blocks() {
        for e in block
            .entities
            .iter()
            .filter(|e| e.common.layer == route_layer)
        {
            let handle = format!("{:X}", e.common.handle.0);
            findings.push(Finding {
                severity: "warning",
                code: "ROUTE_GEOMETRY_IN_BLOCK",
                message: format!(
                    "block '{}' contains route-layer entity {handle}; not measured",
                    block.name
                ),
            });
            unsupported.push(UnsupportedEntity {
                source: SourceRef {
                    handle,
                    layer: e.common.layer.clone(),
                    space: "block",
                },
                entity_type: format!("{:?}", e.specific)
                    .split('(')
                    .next()
                    .unwrap_or("?")
                    .to_string(),
                reason: "geometry inside a block definition needs INSERT transforms (not in spike)",
            });
        }
    }

    Ok(Report {
        spike_version: SPIKE_VERSION,
        parser: PARSER,
        source: SourceInfo {
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            sha256,
            bytes: bytes.len() as u64,
            dxf_version: version_name(version),
        },
        units: UnitsInfo {
            insunits_raw,
            insunits_name,
            measurement_raw: drawing.header.drawing_units as i32,
            metres_per_drawing_unit: mpu,
            status,
        },
        layers,
        equipment,
        route_geometry,
        unsupported,
        findings,
    })
}
