//! Drag handle between docked panes (sidebar and details). Pointer drag, arrow
//! keys, and a double-click that restores the default width. Display geometry
//! only: widths never touch a calculation. Not saved across restarts yet.

use leptos::prelude::*;

pub const SIDEBAR_DEFAULT: f64 = 232.0;
pub const SIDEBAR_MIN: f64 = 180.0;
pub const SIDEBAR_MAX: f64 = 360.0;
pub const CONTEXT_DEFAULT: f64 = 300.0;
pub const CONTEXT_MIN: f64 = 240.0;
pub const CONTEXT_MAX: f64 = 520.0;
/// The centre pane never drops under this share of the window width.
pub const CENTRE_MIN_PX: f64 = 420.0;

/// Clamps a dragged width to `min..=max`, and leaves `CENTRE_MIN_PX` for the
/// centre pane when the window is narrow (`other_px` = width taken by the
/// other docked pane). The minimum always wins over the centre reserve.
pub fn clamp_width(width: f64, min: f64, max: f64, window_px: f64, other_px: f64) -> f64 {
    let room = (window_px - other_px - CENTRE_MIN_PX).max(min);
    width.clamp(min, max.min(room))
}

/// Which side of the pane the handle sits on: dragging right grows a pane
/// whose handle is on its right edge, and shrinks one with it on its left.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Right,
    Left,
}

#[component]
pub fn PaneResize(
    /// Width in px, kept by the caller.
    width: RwSignal<f64>,
    edge: Edge,
    min: f64,
    max: f64,
    default: f64,
    /// Width of the other docked pane, for the centre reserve.
    other: Signal<f64>,
    label: &'static str,
    testid: &'static str,
) -> impl IntoView {
    // (pointer x, width) when the drag started.
    let drag: RwSignal<Option<(f64, f64)>> = RwSignal::new(None);
    let sign = if edge == Edge::Right { 1.0 } else { -1.0 };
    let window_px = move || {
        leptos::prelude::window()
            .inner_width()
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(1600.0)
    };
    let apply =
        move |w: f64| width.set(clamp_width(w, min, max, window_px(), other.get_untracked()));
    #[cfg(target_arch = "wasm32")]
    {
        let mv = window_event_listener(leptos::ev::pointermove, move |ev| {
            if let Some((x0, w0)) = drag.get_untracked() {
                apply(w0 + sign * (f64::from(ev.client_x()) - x0));
            }
        });
        let up = window_event_listener(leptos::ev::pointerup, move |_| drag.set(None));
        on_cleanup(move || {
            mv.remove();
            up.remove();
        });
    }
    let on_key = move |ev: leptos::ev::KeyboardEvent| {
        let delta = match ev.key().as_str() {
            "ArrowRight" => 16.0 * sign,
            "ArrowLeft" => -16.0 * sign,
            "Home" => {
                ev.prevent_default();
                apply(default);
                return;
            }
            _ => return,
        };
        ev.prevent_default();
        apply(width.get_untracked() + delta);
    };
    view! {
        <div class=if edge == Edge::Right { "pane-resize on-right" } else { "pane-resize on-left" }
            class:dragging=move || drag.get().is_some()
            role="separator" aria-orientation="vertical" tabindex="0"
            aria-label=label data-testid=testid
            aria-valuemin=min as i64 aria-valuemax=max as i64
            aria-valuenow=move || width.get().round() as i64
            on:pointerdown=move |ev| {
                ev.prevent_default();
                drag.set(Some((f64::from(ev.client_x()), width.get_untracked())));
            }
            on:dblclick=move |_| width.set(default)
            on:keydown=on_key></div>
    }
}
