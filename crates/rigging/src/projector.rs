//! Projector throw, zoom range and lens shift.
//!
//! Throw ratio is distance divided by image width, stored in thousandths
//! (1.50:1 is 1500). Lens shift is stored in thousandths of the image height
//! (vertical) or width (horizontal), per direction, as makers publish it.
//! Combined V and H shift limits (the "diamond") are not modelled: a result
//! that uses both axes is flagged `combined_shift_unchecked`.

use crate::{Unresolved, div_ceil, div_round};
use cablepath_domain::Length;

/// A projector lens as taken from a datasheet. `source` names the document.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lens {
    pub name: String,
    /// Shortest throw ratio (widest image per metre), thousandths.
    pub throw_min_milli: u32,
    /// Longest throw ratio, thousandths. Equal to min for a fixed lens.
    pub throw_max_milli: u32,
    /// Image may sit this many thousandths of its height above the lens axis.
    pub shift_up_milli: Option<u32>,
    /// ... and below it.
    pub shift_down_milli: Option<u32>,
    /// Horizontal shift to each side, thousandths of image width.
    pub shift_side_milli: Option<u32>,
    pub source: String,
}

/// Picture shape, `w:h`.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Aspect {
    pub w: u32,
    pub h: u32,
}

impl Aspect {
    pub const SIXTEEN_NINE: Aspect = Aspect { w: 16, h: 9 };
    pub const SIXTEEN_TEN: Aspect = Aspect { w: 16, h: 10 };
    pub const FOUR_THREE: Aspect = Aspect { w: 4, h: 3 };
}

fn check_lens(l: &Lens) -> Result<(), Unresolved> {
    if l.throw_min_milli == 0 || l.throw_max_milli < l.throw_min_milli {
        return Err(Unresolved::Invalid(format!("lens {}: throw range", l.name)));
    }
    Ok(())
}

fn check_aspect(a: Aspect) -> Result<(), Unresolved> {
    if a.w == 0 || a.h == 0 {
        return Err(Unresolved::Invalid("aspect ratio".into()));
    }
    Ok(())
}

/// Image width produced at `distance` with throw ratio `throw_milli`.
pub fn image_width_at(distance: Length, throw_milli: u32) -> Result<Length, Unresolved> {
    if throw_milli == 0 {
        return Err(Unresolved::Invalid("throw ratio".into()));
    }
    let um = div_round(i128::from(distance.um()) * 1000, i128::from(throw_milli));
    Ok(Length::from_um(um as i64))
}

/// Distance needed for an image of `width` at `throw_milli`.
pub fn distance_for_width(width: Length, throw_milli: u32) -> Length {
    let um = div_round(i128::from(width.um()) * i128::from(throw_milli), 1000);
    Length::from_um(um as i64)
}

pub fn image_height(width: Length, aspect: Aspect) -> Result<Length, Unresolved> {
    check_aspect(aspect)?;
    let um = div_round(
        i128::from(width.um()) * i128::from(aspect.h),
        i128::from(aspect.w),
    );
    Ok(Length::from_um(um as i64))
}

/// Where a lens can place an image of a given width.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThrowRange {
    /// Shortest distance, at the lens's shortest throw ratio.
    pub distance_min: Length,
    /// Longest distance, at the longest throw ratio.
    pub distance_max: Length,
    pub method: &'static str,
}

pub fn throw_range_for_width(lens: &Lens, width: Length) -> Result<ThrowRange, Unresolved> {
    check_lens(lens)?;
    Ok(ThrowRange {
        distance_min: distance_for_width(width, lens.throw_min_milli),
        distance_max: distance_for_width(width, lens.throw_max_milli),
        method: "distance = image width x throw ratio",
    })
}

/// Image sizes a lens gives at a fixed distance.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidthRange {
    /// Smallest image (longest throw ratio).
    pub width_min: Length,
    /// Largest image (shortest throw ratio).
    pub width_max: Length,
    pub height_min: Length,
    pub height_max: Length,
    pub method: &'static str,
}

pub fn width_range_at(
    lens: &Lens,
    distance: Length,
    aspect: Aspect,
) -> Result<WidthRange, Unresolved> {
    check_lens(lens)?;
    let width_min = image_width_at(distance, lens.throw_max_milli)?;
    let width_max = image_width_at(distance, lens.throw_min_milli)?;
    Ok(WidthRange {
        width_min,
        width_max,
        height_min: image_height(width_min, aspect)?,
        height_max: image_height(width_max, aspect)?,
        method: "image width = distance / throw ratio",
    })
}

/// Result of fitting a wanted image width at a distance.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fit {
    /// Throw ratio the setup needs, thousandths (rounded to nearest).
    pub required_throw_milli: u32,
    pub in_range: bool,
    pub image_height: Length,
    pub method: &'static str,
}

pub fn fit(
    lens: &Lens,
    aspect: Aspect,
    distance: Length,
    wanted_width: Length,
) -> Result<Fit, Unresolved> {
    check_lens(lens)?;
    if wanted_width.um() <= 0 || distance.um() <= 0 {
        return Err(Unresolved::Invalid(
            "distance and width must be above zero".into(),
        ));
    }
    let req = div_round(
        i128::from(distance.um()) * 1000,
        i128::from(wanted_width.um()),
    );
    let req = u32::try_from(req)
        .map_err(|_| Unresolved::Invalid("required throw ratio too large".into()))?;
    Ok(Fit {
        required_throw_milli: req,
        in_range: req >= lens.throw_min_milli && req <= lens.throw_max_milli,
        image_height: image_height(wanted_width, aspect)?,
        method: "required throw ratio = distance / image width",
    })
}

/// Outcome of a lens-shift check.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShiftCheck {
    Within {
        /// Spare shift on the tightest side, in micrometres.
        margin_um: i64,
        /// True when both axes are used; the maker's combined limit is not checked.
        combined_shift_unchecked: bool,
    },
    /// Beyond the published range; `by_um` is how far.
    Exceeds {
        axis: &'static str,
        by_um: i64,
    },
    Unresolved(Unresolved),
}

/// Check where the image centre sits relative to the lens axis.
/// `offset_up` is positive when the image is above the axis, `offset_side`
/// positive to the right. Both in micrometres.
pub fn check_shift(
    lens: &Lens,
    image_w: Length,
    image_h: Length,
    offset_up: i64,
    offset_side: i64,
) -> ShiftCheck {
    let h = i128::from(image_h.um());
    let w = i128::from(image_w.um());
    let mut margin = i128::MAX;
    if offset_up != 0 {
        let (limit, side) = if offset_up > 0 {
            (lens.shift_up_milli, "vertical up")
        } else {
            (lens.shift_down_milli, "vertical down")
        };
        let Some(m) = limit else {
            return ShiftCheck::Unresolved(Unresolved::Missing(format!(
                "lens {}: {side} shift",
                lens.name
            )));
        };
        let allowed = div_ceil(h * i128::from(m), 1000);
        let over = i128::from(offset_up).abs() - allowed;
        if over > 0 {
            return ShiftCheck::Exceeds {
                axis: side,
                by_um: over as i64,
            };
        }
        margin = margin.min(-over);
    }
    if offset_side != 0 {
        let Some(m) = lens.shift_side_milli else {
            return ShiftCheck::Unresolved(Unresolved::Missing(format!(
                "lens {}: horizontal shift",
                lens.name
            )));
        };
        let allowed = div_ceil(w * i128::from(m), 1000);
        let over = i128::from(offset_side).abs() - allowed;
        if over > 0 {
            return ShiftCheck::Exceeds {
                axis: "horizontal",
                by_um: over as i64,
            };
        }
        margin = margin.min(-over);
    }
    ShiftCheck::Within {
        margin_um: if margin == i128::MAX {
            0
        } else {
            margin as i64
        },
        combined_shift_unchecked: offset_up != 0 && offset_side != 0,
    }
}
