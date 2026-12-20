#![recursion_limit = "512"]
use cablepath_desktop_ui::components::App;
use leptos::prelude::*;

fn main() {
    cablepath_desktop_ui::i18n::load_saved();
    // The whole app is rebuilt when the language changes, so every text
    // picks the new language (state lives in the backend and the root
    // signals of `App`, which are created again on load).
    mount_to_body(|| {
        view! {
            {move || {
                cablepath_desktop_ui::i18n::revision().track();
                view! { <App /> }
            }}
        }
    });
}
