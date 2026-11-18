//! Display geometry of the plan canvas: viewBox fit, zoom, pan and the
//! screen -> drawing mapping. Everything here is in drawing units or pixels
//! and is for drawing only: no function in this module yields a cable length
//! (lengths come from the core).
//!
//! A view box is `[x, y, w, h]` in SVG user space. The plan is drawn in a
//! group flipped with `scale(1,-1)`, so a drawing point `(x, y)` sits at user
//! point `(x, -y)`. The `<svg>` uses `preserveAspectRatio="xMidYMid meet"`.

/// Zoom limits, as a factor relative to "fit drawing".
pub const MIN_ZOOM: f64 = 0.2;
pub const MAX_ZOOM: f64 = 400.0;
/// Step of the zoom buttons and keys.
pub const ZOOM_STEP: f64 = 1.25;

pub type ViewBox = [f64; 4];

/// The "fit drawing" view box for `extents = [min_x, min_y, max_x, max_y]`
/// (4 % margin around the drawing, y flipped).
pub fn fit_view_box(extents: [f64; 4]) -> ViewBox {
    let [x0, y0, x1, y1] = extents;
    let span = (x1 - x0).max(y1 - y0).max(1.0);
    let margin = span * 0.04;
    [
        x0 - margin,
        -(y1 + margin),
        (x1 - x0) + 2.0 * margin,
        (y1 - y0) + 2.0 * margin,
    ]
}

/// Zoom factor of `vb` relative to `fit` (1.0 = fit).
pub fn zoom_factor(fit: ViewBox, vb: ViewBox) -> f64 {
    fit[2] / vb[2]
}

/// Pixels per user unit of an `meet`-fitted view box in a `size` (px) frame.
/// `None` while the frame has no size (hidden or not laid out).
pub fn px_per_unit(vb: ViewBox, size: [f64; 2]) -> Option<f64> {
    (size[0] > 0.0 && size[1] > 0.0 && vb[2] > 0.0 && vb[3] > 0.0)
        .then(|| (size[0] / vb[2]).min(size[1] / vb[3]))
}

/// User-space point under a frame-relative pixel (`px`, `py` from the frame's
/// top-left corner). `meet` centres the view box in the frame.
pub fn screen_to_user(vb: ViewBox, size: [f64; 2], px: f64, py: f64) -> Option<[f64; 2]> {
    let s = px_per_unit(vb, size)?;
    let off_x = (size[0] - s * vb[2]) / 2.0;
    let off_y = (size[1] - s * vb[3]) / 2.0;
    Some([vb[0] + (px - off_x) / s, vb[1] + (py - off_y) / s])
}

/// User point to drawing coordinates (undo the y flip).
pub fn user_to_drawing(p: [f64; 2]) -> [f64; 2] {
    [p[0], -p[1]]
}

/// Zoom by `factor` (> 1 zooms in) keeping the user point `at` fixed on screen.
/// The result is clamped to [`MIN_ZOOM`], [`MAX_ZOOM`] relative to `fit`.
pub fn zoom_about(fit: ViewBox, vb: ViewBox, at: [f64; 2], factor: f64) -> ViewBox {
    let want = zoom_factor(fit, vb) * factor;
    let clamped = want.clamp(MIN_ZOOM, MAX_ZOOM);
    let f = clamped / zoom_factor(fit, vb);
    [
        at[0] - (at[0] - vb[0]) / f,
        at[1] - (at[1] - vb[1]) / f,
        vb[2] / f,
        vb[3] / f,
    ]
}

/// Centre of the visible area, in user space.
pub fn centre(vb: ViewBox) -> [f64; 2] {
    [vb[0] + vb[2] / 2.0, vb[1] + vb[3] / 2.0]
}

/// Pan by a pixel delta (content follows the pointer).
pub fn pan_by(vb: ViewBox, size: [f64; 2], dx_px: f64, dy_px: f64) -> ViewBox {
    match px_per_unit(vb, size) {
        Some(s) => [vb[0] - dx_px / s, vb[1] - dy_px / s, vb[2], vb[3]],
        None => vb,
    }
}

/// `viewBox` attribute text.
pub fn attr(vb: ViewBox) -> String {
    format!("{} {} {} {}", vb[0], vb[1], vb[2], vb[3])
}
