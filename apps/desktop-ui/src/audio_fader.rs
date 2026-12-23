//! A console fader: a vertical throw with a dB scale and a cap. Pointer drag moves
//! the level (the cap follows the pointer), Fine drags a quarter of the distance
//! from where the drag began, a double-click returns to 0 dB, arrow keys nudge.

use crate::i18n::tr;
use cablepath_audio::fader;
use leptos::prelude::*;
use leptos::wasm_bindgen::JsCast;

/// The marks beside a fader, in dB.
pub const SCALE: [f32; 8] = [10.0, 5.0, 0.0, -5.0, -10.0, -20.0, -30.0, -50.0];

/// Fine mode moves the level by this fraction of the throw for a drag of the full height.
pub const FINE_SPAN: f32 = 0.25;

/// Level after a drag step. `top` and `height` describe the throw in pixels.
/// Coarse: the cap goes to the pointer. Fine: `start` level plus a fraction of the
/// distance dragged since `start_y`.
pub fn drag_level(y: f64, top: f64, height: f64, fine: Option<(f64, f32)>) -> f32 {
    let h = height.max(1.0);
    let v = match fine {
        Some((start_y, start)) => start + ((start_y - y) / h) as f32 * FINE_SPAN,
        None => (1.0 - (y - top) / h) as f32,
    };
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// Level after an arrow key, or `None` for other keys.
pub fn key_level(key: &str, level: f32, fine: bool) -> Option<f32> {
    let step = if fine { 0.0025 } else { 0.01 };
    let v = match key {
        "ArrowUp" | "ArrowRight" => level + step,
        "ArrowDown" | "ArrowLeft" => level - step,
        "PageUp" => level + 0.05,
        "PageDown" => level - 0.05,
        "Home" => fader::db_to_level(0.0),
        "End" => 0.0,
        _ => return None,
    };
    Some(v.clamp(0.0, 1.0))
}

#[component]
pub fn Fader(
    #[prop(into)] level: Signal<f32>,
    on_set: Callback<f32>,
    #[prop(into)] fine: Signal<bool>,
    #[prop(into)] label: Signal<String>,
    #[prop(optional, into)] testid: String,
    /// Marks beside the throw (the first strip of a row shows them).
    #[prop(default = true)]
    scale: bool,
) -> impl IntoView {
    let drag = StoredValue::new(None::<(f64, f32)>);
    let throw = |e: &leptos::ev::PointerEvent| {
        e.current_target()
            .and_then(|t| t.dyn_into::<leptos::web_sys::Element>().ok())
    };
    let at = move |e: &leptos::ev::PointerEvent, start: Option<(f64, f32)>| {
        if let Some(t) = throw(e) {
            let r = t.get_bounding_client_rect();
            on_set.run(drag_level(
                f64::from(e.client_y()),
                r.top(),
                r.height(),
                start,
            ));
        }
    };
    view! {
        <div class="au-fader" class:au-noscale=!scale>
            {scale.then(|| view! {
                <div class="au-scale" aria-hidden="true">
                    {SCALE.into_iter().map(|d| view! {
                        <span class:unity=d == 0.0 style:--p=fader::db_to_level(d).to_string()>{format!("{}", d.abs())}</span>
                    }).collect_view()}
                </div>
            })}
            <div class="au-throw" role="slider" tabindex="0" data-testid=testid
                aria-label=move || label.get()
                aria-orientation="vertical"
                aria-valuemin="0" aria-valuemax="1000"
                aria-valuenow=move || (level.get() * 1000.0).round().to_string()
                aria-valuetext=move || fader::label(level.get())
                title=tr("Double-cliquer pour revenir \u{e0} 0 dB")
                style:--p=move || level.get().to_string()
                on:pointerdown=move |e| {
                    if let Some(t) = throw(&e) {
                        let _ = t.set_pointer_capture(e.pointer_id());
                    }
                    if fine.get_untracked() {
                        drag.set_value(Some((f64::from(e.client_y()), level.get_untracked())));
                    } else {
                        drag.set_value(Some((f64::NAN, 0.0)));
                        at(&e, None);
                    }
                }
                on:pointermove=move |e| {
                    if let Some((y0, v0)) = drag.get_value() {
                        at(&e, (!y0.is_nan()).then_some((y0, v0)));
                    }
                }
                on:pointerup=move |_| drag.set_value(None)
                on:pointercancel=move |_| drag.set_value(None)
                on:dblclick=move |_| on_set.run(fader::db_to_level(0.0))
                on:keydown=move |e| {
                    if let Some(v) = key_level(&e.key(), level.get_untracked(), fine.get_untracked()) {
                        e.prevent_default();
                        on_set.run(v);
                    }
                }>
                <span class="au-rail-line"></span>
                <span class="au-cap"></span>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarse_drag_puts_the_cap_under_the_pointer() {
        // Throw from y=100, 400 px high: the middle is half.
        assert_eq!(drag_level(300.0, 100.0, 400.0, None), 0.5);
        assert_eq!(drag_level(100.0, 100.0, 400.0, None), 1.0);
        assert_eq!(drag_level(900.0, 100.0, 400.0, None), 0.0);
        assert_eq!(drag_level(f64::NAN, 100.0, 400.0, None), 0.0);
    }

    #[test]
    fn fine_drag_moves_a_quarter_as_far_from_where_it_began() {
        // Began at 0.5 on y=300; 40 px up of a 400 px throw is 0.1 coarse, 0.025 fine.
        let v = drag_level(260.0, 100.0, 400.0, Some((300.0, 0.5)));
        assert!((v - 0.525).abs() < 1e-6, "{v}");
        assert_eq!(drag_level(-9000.0, 100.0, 400.0, Some((300.0, 0.5))), 1.0);
    }

    #[test]
    fn keys_nudge_and_clamp() {
        assert_eq!(key_level("ArrowUp", 0.5, false), Some(0.51));
        assert!((key_level("ArrowUp", 0.5, true).unwrap() - 0.5025).abs() < 1e-6);
        assert_eq!(key_level("ArrowDown", 0.001, false), Some(0.0));
        assert_eq!(key_level("Home", 0.1, false), Some(0.75));
        assert_eq!(key_level("a", 0.1, false), None);
    }
}
