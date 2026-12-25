//! Custom projection screens: a free-size picture area (name, physical size, pixel resolution) that
//! sits in the comp next to the LED walls. It has no panels, power or data runs. Not in ledwalltool;
//! added for StageBay. Integer units; the physical size is a [`Length`], the picture is in pixels.

use crate::CompPlacement;
use cablepath_domain::Length;

/// Largest physical side (100 m) and pixel side accepted.
pub const MAX_SIDE_UM: i64 = 100_000_000;
pub const MAX_PX: u32 = 65_536;

/// Common aspect ratios offered next to the size fields: (label, width, height).
pub const ASPECTS: [(&str, u32, u32); 6] = [
    ("16:9", 16, 9),
    ("16:10", 16, 10),
    ("4:3", 4, 3),
    ("21:9", 21, 9),
    ("2.35:1", 47, 20),
    ("1:1", 1, 1),
];

#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screen {
    pub name: String,
    pub width: Length,
    pub height: Length,
    pub px_w: u32,
    pub px_h: u32,
    /// Hand placement in the comp; `None` = laid out to the right of the walls.
    pub comp: Option<CompPlacement>,
}

/// Why a screen was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenError {
    Name,
    Size,
    Pixels,
}

impl Screen {
    /// Validate and build. Sizes must be above zero and within the limits.
    pub fn new(
        name: &str,
        width: Length,
        height: Length,
        px_w: u32,
        px_h: u32,
    ) -> Result<Screen, ScreenError> {
        let name = name.trim();
        if name.is_empty() || name.len() > 80 {
            return Err(ScreenError::Name);
        }
        let ok = |l: Length| l.um() > 0 && l.um() <= MAX_SIDE_UM;
        if !ok(width) || !ok(height) {
            return Err(ScreenError::Size);
        }
        if px_w == 0 || px_h == 0 || px_w > MAX_PX || px_h > MAX_PX {
            return Err(ScreenError::Pixels);
        }
        Ok(Screen {
            name: name.to_string(),
            width,
            height,
            px_w,
            px_h,
            comp: None,
        })
    }

    /// Pixel aspect ratio in lowest terms, e.g. `(16, 9)`.
    pub fn aspect(&self) -> (u32, u32) {
        let (mut a, mut b) = (self.px_w, self.px_h);
        while b != 0 {
            (a, b) = (b, a % b);
        }
        (self.px_w / a.max(1), self.px_h / a.max(1))
    }

    /// Physical pixel pitch across the width in micrometres, rounded to nearest.
    pub fn pitch_um(&self) -> i64 {
        let px = i64::from(self.px_w).max(1);
        (self.width.um() + px / 2) / px
    }
}

/// Pixels for a physical width at a given aspect (rounded to nearest), for the form's helper.
pub fn height_for_aspect(width_px: u32, aspect: (u32, u32)) -> u32 {
    let (aw, ah) = (u64::from(aspect.0.max(1)), u64::from(aspect.1.max(1)));
    ((u64::from(width_px) * ah + aw / 2) / aw) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mm(v: i64) -> Length {
        Length::from_mm(v).expect("fits")
    }

    #[test]
    fn a_screen_is_validated_and_reports_its_aspect() {
        let s = Screen::new(" Main ", mm(6000), mm(3375), 1920, 1080).expect("ok");
        assert_eq!(s.name, "Main");
        assert_eq!(s.aspect(), (16, 9));
        assert_eq!(s.pitch_um(), 3125);
        assert_eq!(Screen::new("", mm(1), mm(1), 1, 1), Err(ScreenError::Name));
        assert_eq!(Screen::new("a", mm(0), mm(1), 1, 1), Err(ScreenError::Size));
        assert_eq!(
            Screen::new("a", mm(200_000), mm(1), 1, 1),
            Err(ScreenError::Size)
        );
        assert_eq!(
            Screen::new("a", mm(1), mm(1), 0, 1),
            Err(ScreenError::Pixels)
        );
        assert_eq!(height_for_aspect(1920, (16, 9)), 1080);
        assert_eq!(height_for_aspect(1000, (47, 20)), 426);
    }
}
