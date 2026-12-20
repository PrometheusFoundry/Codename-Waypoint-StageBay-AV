#![recursion_limit = "512"]
use cablepath_desktop_ui::components::App;
use leptos::prelude::*;

#[cfg(feature = "tauri")]
mod hook {
    use wasm_bindgen::prelude::*;
    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console)]
        fn error(s: &str);
    }
    // Without this a wasm panic is just "unreachable" and the window stays black.
    pub fn install() {
        std::panic::set_hook(Box::new(|i| error(&i.to_string())));
    }
}

fn main() {
    #[cfg(feature = "tauri")]
    hook::install();
    #[cfg(feature = "tauri")]
    wasm_bindgen_futures::spawn_local(async {
        cablepath_desktop_ui::i18n::load_saved().await;
        mount();
    });
    #[cfg(not(feature = "tauri"))]
    mount();
}

fn mount() {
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
