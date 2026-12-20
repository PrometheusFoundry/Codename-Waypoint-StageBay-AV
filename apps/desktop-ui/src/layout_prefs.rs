//! Layout preferences kept on this computer: sidebar width, details width and
//! text size. Plain `key=value` lines (like the language file); unknown keys
//! are ignored and bad values fall back to the defaults, so an old or edited
//! file never breaks the start. Display only.

use crate::pane_resize::{
    CONTEXT_DEFAULT, CONTEXT_MAX, CONTEXT_MIN, SIDEBAR_DEFAULT, SIDEBAR_MAX, SIDEBAR_MIN,
};
use crate::typography::TextSize;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutPrefs {
    pub sidebar: f64,
    pub context: f64,
    pub text: TextSize,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        LayoutPrefs {
            sidebar: SIDEBAR_DEFAULT,
            context: CONTEXT_DEFAULT,
            text: TextSize::Standard,
        }
    }
}

impl LayoutPrefs {
    pub fn to_text(self) -> String {
        format!(
            "sidebar={:.0}\ncontext={:.0}\ntext={}\n",
            self.sidebar,
            self.context,
            self.text.code()
        )
    }

    pub fn from_text(text: &str) -> LayoutPrefs {
        let mut p = LayoutPrefs::default();
        for line in text.lines() {
            let Some((k, v)) = line.split_once('=') else {
                continue;
            };
            let (k, v) = (k.trim(), v.trim());
            match k {
                "sidebar" => {
                    if let Ok(n) = v.parse::<f64>()
                        && n.is_finite()
                    {
                        p.sidebar = n.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
                    }
                }
                "context" => {
                    if let Ok(n) = v.parse::<f64>()
                        && n.is_finite()
                    {
                        p.context = n.clamp(CONTEXT_MIN, CONTEXT_MAX);
                    }
                }
                "text" => {
                    if let Some(t) = TextSize::from_code(v) {
                        p.text = t;
                    }
                }
                _ => {}
            }
        }
        p
    }
}

/// Applies the saved layout at start and saves it half a second after the last
/// change (desktop app only). A save error is shown in the console, never
/// blocking: the layout stays as set for this session.
pub fn install(ws: crate::workspace_state::Workspace) {
    #[cfg(all(feature = "tauri", target_arch = "wasm32"))]
    {
        use leptos::prelude::*;
        let loaded = RwSignal::new(false);
        leptos::task::spawn_local(async move {
            if let Ok(Some(text)) = crate::api::load_layout().await {
                let p = LayoutPrefs::from_text(&text);
                ws.sidebar_width.set(p.sidebar);
                ws.context_width.set(p.context);
                crate::typography::set(p.text);
            }
            loaded.set(true);
        });
        let pending: StoredValue<Option<TimeoutHandle>> = StoredValue::new(None);
        Effect::new(move |_| {
            let p = LayoutPrefs {
                sidebar: ws.sidebar_width.get(),
                context: ws.context_width.get(),
                text: crate::typography::signal().get(),
            };
            if !loaded.get() {
                return;
            }
            if let Some(h) = pending.get_value() {
                h.clear();
            }
            let h = set_timeout_with_handle(
                move || {
                    leptos::task::spawn_local(async move {
                        if let Err(e) = crate::api::save_layout(&p.to_text()).await {
                            leptos::logging::warn!("layout not saved: {e}");
                        }
                    });
                },
                std::time::Duration::from_millis(500),
            );
            pending.set_value(h.ok());
        });
    }
    #[cfg(not(all(feature = "tauri", target_arch = "wasm32")))]
    let _ = ws;
}
