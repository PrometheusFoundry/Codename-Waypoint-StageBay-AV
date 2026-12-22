//! Hand-calculated checks of the canvas view geometry (display only).
#![recursion_limit = "512"]
use cablepath_desktop_ui::canvas::*;

#[test]
fn fit_flips_y_and_adds_a_four_percent_margin() {
    // span 100 -> margin 4. y range [20, 70] flips to [-74, -16].
    let vb = fit_view_box([0.0, 20.0, 100.0, 70.0]);
    assert_eq!(vb, [-4.0, -74.0, 108.0, 58.0]);
}

#[test]
fn screen_point_maps_through_the_centred_meet_box() {
    // vb 100x50 in a 400x400 frame: s = 4, box 400x200 centred -> off_y = 100.
    let vb = [0.0, 0.0, 100.0, 50.0];
    let size = [400.0, 400.0];
    assert_eq!(px_per_unit(vb, size), Some(4.0));
    assert_eq!(screen_to_user(vb, size, 0.0, 100.0), Some([0.0, 0.0]));
    assert_eq!(screen_to_user(vb, size, 400.0, 300.0), Some([100.0, 50.0]));
    assert_eq!(screen_to_user(vb, size, 200.0, 200.0), Some([50.0, 25.0]));
    assert_eq!(screen_to_user(vb, [0.0, 0.0], 1.0, 1.0), None);
    assert_eq!(user_to_drawing([3.0, -7.0]), [3.0, 7.0]);
}

#[test]
fn zoom_keeps_the_point_under_the_cursor_fixed() {
    let fit = [0.0, 0.0, 100.0, 50.0];
    let size = [400.0, 400.0];
    let p = screen_to_user(fit, size, 100.0, 150.0).unwrap(); // (25, 12.5)
    assert_eq!(p, [25.0, 12.5]);
    let vb = zoom_about(fit, fit, p, 2.0);
    assert_eq!(vb, [12.5, 6.25, 50.0, 25.0]);
    assert_eq!(zoom_factor(fit, vb), 2.0);
    // Same screen pixel still shows the same user point.
    assert_eq!(screen_to_user(vb, size, 100.0, 150.0), Some(p));
}

#[test]
fn zoom_is_clamped_and_pan_follows_the_pointer() {
    let fit = [0.0, 0.0, 100.0, 50.0];
    let far = zoom_about(fit, fit, [0.0, 0.0], 1.0e9);
    assert_eq!(zoom_factor(fit, far), MAX_ZOOM);
    let out = zoom_about(fit, fit, [0.0, 0.0], 1.0e-9);
    assert_eq!(zoom_factor(fit, out), MIN_ZOOM);
    // 40 px right/20 px down at 4 px per unit: content moves with the pointer.
    let panned = pan_by(fit, [400.0, 400.0], 40.0, 20.0);
    assert_eq!(panned, [-10.0, -5.0, 100.0, 50.0]);
    assert_eq!(centre(fit), [50.0, 25.0]);
}

#[test]
fn user_to_screen_inverts_screen_to_user() {
    // vb 0 0 100 50 in a 200x200 frame: s = 2, off_y = (200 - 100) / 2 = 50.
    let (vb, size) = ([0.0, 0.0, 100.0, 50.0], [200.0, 200.0]);
    assert_eq!(user_to_screen(vb, size, [10.0, 5.0]), Some([20.0, 60.0]));
    let back = screen_to_user(vb, size, 20.0, 60.0).unwrap();
    assert_eq!(back, [10.0, 5.0]);
    assert_eq!(user_to_screen(vb, [0.0, 0.0], [1.0, 1.0]), None);
}

#[test]
fn badge_sits_on_the_middle_segment() {
    assert_eq!(badge_anchor(&[]), None);
    assert_eq!(badge_anchor(&[[1.0, 2.0]]), Some([1.0, 2.0]));
    // 2 points: the one segment. 3 points: the first segment. 4: the middle one.
    assert_eq!(badge_anchor(&[[0.0, 0.0], [10.0, 4.0]]), Some([5.0, 2.0]));
    assert_eq!(
        badge_anchor(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]),
        Some([5.0, 0.0])
    );
    assert_eq!(
        badge_anchor(&[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [8.0, 2.0]]),
        Some([2.0, 1.0])
    );
}

#[test]
fn scale_bar_steps_are_round() {
    // Metric: largest 1/2/5 x 10^k um not above the target.
    assert_eq!(scale_bar_step_um(7_300_000.0, false), 5_000_000);
    assert_eq!(scale_bar_step_um(23_000_000.0, false), 20_000_000);
    assert_eq!(scale_bar_step_um(120_000.0, false), 100_000);
    assert_eq!(scale_bar_step_um(99_999.0, false), 50_000);
    assert_eq!(scale_bar_step_um(0.2, false), 1);
    // Imperial: 5 m = 196.85 in -> 120 in (10 ft) = 3 048 000 um.
    assert_eq!(scale_bar_step_um(5_000_000.0, true), 3_048_000);
    // 100 in -> 60 in (5 ft) = 1 524 000 um.
    assert_eq!(scale_bar_step_um(2_540_000.0, true), 1_524_000);
    // 2.5 in -> 2 in = 50 800 um; below one inch it stays 1 in.
    assert_eq!(scale_bar_step_um(63_500.0, true), 50_800);
    assert_eq!(scale_bar_step_um(100.0, true), 25_400);
    // 70 ft = 21 336 000 um -> 50 ft = 15 240 000 um.
    assert_eq!(scale_bar_step_um(21_336_000.0, true), 15_240_000);
}

#[test]
fn ortho_keeps_the_leg_horizontal_or_vertical() {
    use cablepath_desktop_ui::canvas::ortho;
    assert_eq!(ortho(None, [3.0, 4.0]), [3.0, 4.0]);
    // Mostly horizontal: y snaps to the previous point.
    assert_eq!(ortho(Some([0.0, 0.0]), [10.0, 2.0]), [10.0, 0.0]);
    // Mostly vertical: x snaps.
    assert_eq!(ortho(Some([5.0, 5.0]), [6.0, -20.0]), [5.0, -20.0]);
}

#[test]
fn culling_keeps_points_in_the_window_and_draws_none_past_the_cap() {
    // drawing (x, y) sits at user (x, -y).
    let pts = [[10.0, -10.0], [500.0, 0.0], [20.0, -30.0], [-900.0, 5.0]];
    let win = [0.0, 0.0, 100.0, 100.0];
    assert_eq!(cull_indices(&pts, win, 10), vec![0, 2]);
    assert!(
        cull_indices(&pts, win, 1).is_empty(),
        "over the cap: draw none"
    );
    // a small pan keeps the same window (no rebuild); a big one changes it.
    let a = cull_window([0.0, 0.0, 100.0, 100.0]);
    assert_eq!(a, cull_window([1.0, 1.0, 100.0, 100.0]));
    assert_ne!(a, cull_window([400.0, 0.0, 100.0, 100.0]));
    // the window always contains the view it was made for.
    assert!(a[0] <= 0.0 && a[1] <= 0.0 && a[2] >= 100.0 && a[3] >= 100.0);
}
