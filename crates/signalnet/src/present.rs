//! Picture fitting for the screen output (ADR-0019 slice 8): the pure part of
//! drawing one NDI frame on one monitor.
//!
//! `fit` keeps the picture's shape inside the window (black bars, never
//! stretched); `blit_bgra` copies a frame into a window buffer of `0x00RRGGBB`
//! words (what `softbuffer` wants), nearest-neighbour, honouring the source line
//! stride. It reads only inside the bytes it is given and refuses a frame whose
//! data is shorter than its size says. No window, no NDI, no clock.

/// Where the picture lands in the window, in window pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// Largest rectangle of the picture's shape that fits the window, centred.
/// `None` when any size is zero.
pub fn fit(src_w: u32, src_h: u32, dst_w: u32, dst_h: u32) -> Option<Rect> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return None;
    }
    // Compare src_w/src_h with dst_w/dst_h without floats.
    let (w, h) = if u64::from(src_w) * u64::from(dst_h) >= u64::from(dst_w) * u64::from(src_h) {
        // Picture is wider (or equal): fill the width.
        let h = (u64::from(dst_w) * u64::from(src_h) / u64::from(src_w)).max(1) as u32;
        (dst_w, h.min(dst_h))
    } else {
        let w = (u64::from(dst_h) * u64::from(src_w) / u64::from(src_h)).max(1) as u32;
        (w.min(dst_w), dst_h)
    };
    Some(Rect {
        x: (dst_w - w) / 2,
        y: (dst_h - h) / 2,
        width: w,
        height: h,
    })
}

#[derive(Debug, PartialEq, Eq)]
pub enum PresentError {
    /// A size is zero, or the window buffer does not match its size.
    BadSize,
    /// The frame data is shorter than its size and stride say.
    ShortFrame,
}

/// Draw a BGRA/BGRX frame (`stride` bytes per line) into `dst`, which is
/// `dst_w * dst_h` words of `0x00RRGGBB`. Bars are black. Alpha is ignored.
pub fn blit_bgra(
    src: &[u8],
    src_w: u32,
    src_h: u32,
    stride: usize,
    dst: &mut [u32],
    dst_w: u32,
    dst_h: u32,
) -> Result<Rect, PresentError> {
    let area = u64::from(dst_w) * u64::from(dst_h);
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 || dst.len() as u64 != area {
        return Err(PresentError::BadSize);
    }
    let line = src_w as usize * 4;
    if stride < line {
        return Err(PresentError::BadSize);
    }
    let need = stride
        .checked_mul(src_h as usize - 1)
        .and_then(|n| n.checked_add(line))
        .ok_or(PresentError::BadSize)?;
    if src.len() < need {
        return Err(PresentError::ShortFrame);
    }
    let r = fit(src_w, src_h, dst_w, dst_h).ok_or(PresentError::BadSize)?;
    dst.fill(0);
    let xs: Vec<usize> = (0..r.width)
        .map(|x| (u64::from(x) * u64::from(src_w) / u64::from(r.width)) as usize * 4)
        .collect();
    for y in 0..r.height {
        let sy = (u64::from(y) * u64::from(src_h) / u64::from(r.height)) as usize;
        let row = &src[sy * stride..sy * stride + line];
        let out = ((r.y + y) as usize) * dst_w as usize + r.x as usize;
        for (x, sx) in xs.iter().enumerate() {
            let (b, g, rr) = (row[*sx], row[*sx + 1], row[*sx + 2]);
            dst[out + x] = u32::from(rr) << 16 | u32::from(g) << 8 | u32::from(b);
        }
    }
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_letterboxes_and_pillarboxes_without_stretching() {
        // 16:9 picture on a 16:10 window: bars top and bottom.
        assert_eq!(
            fit(1920, 1080, 1920, 1200),
            Some(Rect {
                x: 0,
                y: 60,
                width: 1920,
                height: 1080
            })
        );
        // 4:3 picture on a 16:9 window: bars left and right.
        assert_eq!(
            fit(640, 480, 1920, 1080),
            Some(Rect {
                x: 240,
                y: 0,
                width: 1440,
                height: 1080
            })
        );
        // Same shape fills it; zero sizes give nothing.
        assert_eq!(
            fit(1280, 720, 1920, 1080),
            Some(Rect {
                x: 0,
                y: 0,
                width: 1920,
                height: 1080
            })
        );
        assert_eq!(fit(0, 1, 10, 10), None);
        assert_eq!(fit(1, 1, 10, 0), None);
    }

    #[test]
    fn fit_never_leaves_the_window() {
        for (sw, sh, dw, dh) in [
            (1, 1, 1, 1),
            (7, 3, 5, 5),
            (3, 7, 5, 5),
            (4000, 1, 10, 10),
            (1, 4000, 10, 10),
        ] {
            let r = fit(sw, sh, dw, dh).unwrap();
            assert!(r.width >= 1 && r.height >= 1);
            assert!(
                r.x + r.width <= dw && r.y + r.height <= dh,
                "{sw}x{sh} in {dw}x{dh}"
            );
        }
    }

    /// 2x2 frame: blue, green / red, white (BGRA), stride with 4 spare bytes.
    fn frame() -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255, 9, 9, 9, 9]);
        v.extend_from_slice(&[0, 0, 255, 255, 255, 255, 255, 255, 9, 9, 9, 9]);
        v
    }

    #[test]
    fn blit_scales_up_with_bars_and_honours_stride() {
        // 2x2 into a 6x4 window: picture is 4x4 centred, one bar column each side.
        let mut dst = vec![1u32; 24];
        let r = blit_bgra(&frame(), 2, 2, 12, &mut dst, 6, 4).unwrap();
        assert_eq!(
            r,
            Rect {
                x: 1,
                y: 0,
                width: 4,
                height: 4
            }
        );
        let at = |x: usize, y: usize| dst[y * 6 + x];
        assert_eq!(at(0, 0), 0); // bar
        assert_eq!(at(5, 3), 0); // bar
        assert_eq!(at(1, 0), 0x0000FF); // blue
        assert_eq!(at(4, 0), 0x00FF00); // green
        assert_eq!(at(1, 3), 0xFF0000); // red
        assert_eq!(at(4, 3), 0xFFFFFF); // white
    }

    #[test]
    fn blit_refuses_short_or_mismatched_data() {
        let mut dst = vec![0u32; 4];
        assert_eq!(
            blit_bgra(&frame()[..10], 2, 2, 12, &mut dst, 2, 2),
            Err(PresentError::ShortFrame)
        );
        assert_eq!(
            blit_bgra(&frame(), 2, 2, 7, &mut dst, 2, 2),
            Err(PresentError::BadSize)
        );
        assert_eq!(
            blit_bgra(&frame(), 2, 2, 12, &mut dst, 3, 2),
            Err(PresentError::BadSize)
        );
        assert_eq!(
            blit_bgra(&frame(), 0, 2, 12, &mut dst, 2, 2),
            Err(PresentError::BadSize)
        );
        // Last line needs no trailing stride padding.
        assert!(blit_bgra(&frame()[..20], 2, 2, 12, &mut dst, 2, 2).is_ok());
    }
}
