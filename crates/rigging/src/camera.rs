//! Camera cone: what a lens frames at a distance, from sensor size and focal
//! length. Coverage is `sensor x distance / focal length`, exact in integers.
//! No angle is produced: it would need trigonometry and floating point, and
//! coverage is what the plan needs.

use crate::{Unresolved, div_round};
use cablepath_domain::Length;

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Camera {
    pub name: String,
    pub sensor_w: Length,
    pub sensor_h: Length,
    /// Shortest focal length of the lens (widest framing).
    pub focal_min: Length,
    /// Longest focal length (tightest). Equal to min for a prime.
    pub focal_max: Length,
    pub source: String,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Coverage {
    pub width: Length,
    pub height: Length,
}

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cone {
    /// Widest framing (shortest focal length).
    pub wide: Coverage,
    /// Tightest framing (longest focal length).
    pub tight: Coverage,
    pub method: &'static str,
}

fn check(c: &Camera) -> Result<(), Unresolved> {
    if c.sensor_w.um() <= 0 || c.sensor_h.um() <= 0 {
        return Err(Unresolved::Missing(format!(
            "camera {}: sensor size",
            c.name
        )));
    }
    if c.focal_min.um() <= 0 || c.focal_max < c.focal_min {
        return Err(Unresolved::Invalid(format!(
            "camera {}: focal range",
            c.name
        )));
    }
    Ok(())
}

fn cover(c: &Camera, focal: Length, distance: Length) -> Coverage {
    let f = i128::from(focal.um());
    let d = i128::from(distance.um());
    Coverage {
        width: Length::from_um(div_round(i128::from(c.sensor_w.um()) * d, f) as i64),
        height: Length::from_um(div_round(i128::from(c.sensor_h.um()) * d, f) as i64),
    }
}

pub fn cone_at(c: &Camera, distance: Length) -> Result<Cone, Unresolved> {
    check(c)?;
    if distance.um() <= 0 {
        return Err(Unresolved::Invalid("distance must be above zero".into()));
    }
    Ok(Cone {
        wide: cover(c, c.focal_min, distance),
        tight: cover(c, c.focal_max, distance),
        method: "coverage = sensor size x distance / focal length",
    })
}

/// Shortest distance at which the lens at `focal` frames at least `subject_width`.
pub fn min_distance_for_width(
    c: &Camera,
    focal: Length,
    subject_width: Length,
) -> Result<Length, Unresolved> {
    check(c)?;
    if focal < c.focal_min || focal > c.focal_max {
        return Err(Unresolved::Invalid(
            "focal length outside the lens range".into(),
        ));
    }
    // coverage(d) >= subject  <=>  d >= subject * focal / sensor_w
    Ok(Length::from_um(div_round(
        i128::from(subject_width.um()) * i128::from(focal.um()),
        i128::from(c.sensor_w.um()),
    ) as i64))
}
