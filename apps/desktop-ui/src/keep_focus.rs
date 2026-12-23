//! Keeps the keyboard in place when a panel is redrawn. Saving one field redraws its panel, and by
//! then the user has often moved on to the next field: without this, the focus and what was being
//! typed there are lost.

/// Call at the start of a view closure, while its old fields are still on the page. The field in
/// use is found again by its `data-testid` once the new ones are drawn.
#[cfg(target_arch = "wasm32")]
pub fn keep_focus() {
    use leptos::prelude::*;
    use leptos::wasm_bindgen::{JsCast, closure::Closure};
    use leptos::web_sys::{AddEventListenerOptions, Event, HtmlElement, HtmlInputElement};
    let Some(old) = document().active_element() else {
        return;
    };
    let Some(id) = old.get_attribute("data-testid") else {
        return;
    };
    let value_of = |e: &leptos::web_sys::Element| {
        e.dyn_ref::<HtmlInputElement>()
            .filter(|i| matches!(i.type_().as_str(), "text" | "number" | "search"))
            .map(|i| i.value())
    };
    let first = value_of(&old);
    request_animation_frame(move || {
        // Typed between the save and the redraw: read it as late as possible.
        let typed = value_of(&old).or(first);
        if old.is_connected()
            || document()
                .active_element()
                .is_some_and(|e| e.tag_name() != "BODY")
        {
            return;
        }
        let Ok(Some(new)) = document().query_selector(&format!("[data-testid=\"{id}\"]")) else {
            return;
        };
        if let Some(e) = new.dyn_ref::<HtmlElement>() {
            let _ = e.focus();
        }
        let (Some(input), Some(typed)) = (new.dyn_ref::<HtmlInputElement>(), typed) else {
            return;
        };
        if input.value() == typed {
            input.select();
            return;
        }
        input.set_value(&typed);
        if let Ok(ev) = Event::new("input") {
            let _ = input.dispatch_event(&ev);
        }
        // A value set by a script is not saved when the field is left, so save it then.
        let target = input.clone();
        let save = Closure::once_into_js(move || {
            if let Ok(ev) = Event::new("change") {
                let _ = target.dispatch_event(&ev);
            }
        });
        let once = AddEventListenerOptions::new();
        once.set_once(true);
        let _ = input.add_event_listener_with_callback_and_add_event_listener_options(
            "blur",
            save.unchecked_ref(),
            &once,
        );
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn keep_focus() {}

/// Puts the saved value back in a field whose change was refused. Redrawing the panel does not:
/// the saved value has not changed, so the field keeps what was typed.
#[cfg(target_arch = "wasm32")]
pub fn restore(ev: &leptos::web_sys::Event, value: &str) {
    use leptos::wasm_bindgen::JsCast;
    use leptos::web_sys::{HtmlInputElement, HtmlSelectElement};
    let Some(t) = ev.target() else { return };
    if let Some(i) = t.dyn_ref::<HtmlInputElement>() {
        i.set_value(value);
    } else if let Some(s) = t.dyn_ref::<HtmlSelectElement>() {
        s.set_value(value);
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn restore(_: &leptos::web_sys::Event, _: &str) {}
