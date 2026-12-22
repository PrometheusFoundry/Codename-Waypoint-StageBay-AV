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

/// Orthogonal constraint (Shift): keep `at` on the horizontal or vertical
/// through `prev`, whichever is closer. No previous point: `at` unchanged.
pub fn ortho(prev: Option<[f64; 2]>, at: [f64; 2]) -> [f64; 2] {
    match prev {
        Some([px, py]) if (at[0] - px).abs() >= (at[1] - py).abs() => [at[0], py],
        Some([px, _]) => [px, at[1]],
        None => at,
    }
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

/// View box framing a traced route (`points` in drawing units), with a 15 %
/// margin, never zoomed in past [`MAX_ZOOM`] nor out past "fit drawing".
/// `None` without points.
pub fn route_view_box(points: &[[f64; 2]], fit: ViewBox) -> Option<ViewBox> {
    let first = points.first()?;
    let (mut x0, mut y0, mut x1, mut y1) = (first[0], first[1], first[0], first[1]);
    for p in points {
        x0 = x0.min(p[0]);
        y0 = y0.min(p[1]);
        x1 = x1.max(p[0]);
        y1 = y1.max(p[1]);
    }
    let min_side = fit[2].max(fit[3]) / MAX_ZOOM;
    let side = ((x1 - x0).max(y1 - y0) * 1.3).max(min_side);
    if side >= fit[2].max(fit[3]) {
        return Some(fit);
    }
    let (cx, cy) = ((x0 + x1) / 2.0, -(y0 + y1) / 2.0);
    Some([cx - side / 2.0, cy - side / 2.0, side, side])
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

/// Frame-relative pixel of a user-space point (inverse of [`screen_to_user`]).
/// Used to place HTML overlays (badge, callouts) over the SVG.
pub fn user_to_screen(vb: ViewBox, size: [f64; 2], p: [f64; 2]) -> Option<[f64; 2]> {
    let s = px_per_unit(vb, size)?;
    let off_x = (size[0] - s * vb[2]) / 2.0;
    let off_y = (size[1] - s * vb[3]) / 2.0;
    Some([off_x + (p[0] - vb[0]) * s, off_y + (p[1] - vb[1]) * s])
}

/// Midpoint of the middle segment of a polyline, in drawing coordinates:
/// where the route badge sits. Display placement only; no path length is
/// summed.
pub fn badge_anchor(points: &[[f64; 2]]) -> Option<[f64; 2]> {
    let n = points.len();
    if n == 0 {
        return None;
    }
    if n == 1 {
        return Some(points[0]);
    }
    let k = (n - 2) / 2;
    let (a, b) = (points[k], points[k + 1]);
    Some([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0])
}

/// Scale-bar length in micrometres: the largest round step not above
/// `target_um`. Metric steps are 1/2/5 x 10^k um; imperial steps are
/// 1, 2, 3, 6 in below a foot, then 1/2/5 x 10^k ft. It is display geometry
/// for the ruler, never a cable length.
pub fn scale_bar_step_um(target_um: f64, imperial: bool) -> i64 {
    const IN_UM: f64 = 25_400.0;
    if imperial {
        let mut steps: Vec<f64> = vec![1.0, 2.0, 3.0, 6.0];
        let mut decade = 12.0;
        for _ in 0..10 {
            steps.extend([decade, 2.0 * decade, 5.0 * decade]);
            decade *= 10.0;
        }
        let target_in = target_um / IN_UM;
        let inches = steps
            .iter()
            .copied()
            .filter(|s| *s <= target_in)
            .fold(1.0, f64::max);
        (inches * IN_UM).round() as i64
    } else {
        if target_um < 1.0 {
            return 1;
        }
        let base = 10f64.powi(target_um.log10().floor() as i32);
        [5.0, 2.0, 1.0]
            .iter()
            .map(|m| m * base)
            .find(|s| *s <= target_um)
            .unwrap_or(base)
            .round() as i64
    }
}

/// Drawings with more point objects (snap dots, equipment) than this are drawn
/// only inside the visible window; below it everything is drawn as before.
pub const CULL_ABOVE: usize = 2500;
/// The most point objects drawn at once in a culled drawing. Zoomed out past
/// this, none are drawn (the lines still show the plan) instead of an
/// arbitrary subset, which would look like missing equipment.
pub const CULL_CAP: usize = 1500;

/// The visible window for culling, in user space: `vb` grown by half its
/// size on each side and snapped outward to a power-of-two grid, so a small
/// pan or zoom gives the same window and the dots are not rebuilt.
pub fn cull_window(vb: ViewBox) -> [f64; 4] {
    let step = 2f64.powf(
        (vb[2].max(vb[3]).max(f64::MIN_POSITIVE) / 4.0)
            .log2()
            .floor(),
    );
    let snap_lo = |v: f64| (v / step).floor() * step;
    let snap_hi = |v: f64| (v / step).ceil() * step;
    [
        snap_lo(vb[0] - vb[2] * 0.5),
        snap_lo(vb[1] - vb[3] * 0.5),
        snap_hi(vb[0] + vb[2] * 1.5),
        snap_hi(vb[1] + vb[3] * 1.5),
    ]
}

/// Indexes of the `points` (drawing coordinates, y up) inside `win` (user
/// space, y down). Empty when more than `cap` fall inside. Display only.
pub fn cull_indices(points: &[[f64; 2]], win: [f64; 4], cap: usize) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, p) in points.iter().enumerate() {
        if p[0] >= win[0] && p[0] <= win[2] && -p[1] >= win[1] && -p[1] <= win[3] {
            if out.len() >= cap {
                return Vec::new();
            }
            out.push(i);
        }
    }
    out
}
