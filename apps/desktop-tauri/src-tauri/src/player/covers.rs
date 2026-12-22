//! Plain black windows over the outputs. On Windows they are bare system
//! windows: they must appear at once, also when the web view is what broke.

use cablepath_showplayer::platform::{Cover, Display};
use std::sync::Mutex;
use tauri::AppHandle;

#[cfg(windows)]
use super::win::Black;

/// Tests on Linux, and macOS until it has its own.
#[cfg(not(windows))]
struct Black(tauri::WebviewWindow);

#[cfg(not(windows))]
impl Black {
    fn new(app: &AppHandle, d: &Display) -> Option<Self> {
        let label = {
            let mut w = super::windows();
            w.count += 1;
            format!("cover-{}", w.count)
        };
        let w = tauri::WebviewWindowBuilder::new(
            app,
            label,
            tauri::WebviewUrl::External("about:blank".parse().ok()?),
        )
        .title("StageBay \u{b7} Black")
        .background_color(tauri::window::Color(0, 0, 0, 255))
        .decorations(false)
        // Linux window managers keep a full-screen window above the rest only
        // while it has the keyboard; the other systems must not give it away.
        .focused(cfg!(target_os = "linux"))
        .focusable(cfg!(target_os = "linux"))
        .skip_taskbar(true)
        .always_on_top(true)
        .build()
        .ok()?;
        super::put(&w, d.x, d.y, d.width, d.height).ok()?;
        w.set_fullscreen(true).ok()?;
        Some(Self(w))
    }
    fn raise(&self) {
        let _ = self.0.set_always_on_top(true);
    }
}

#[cfg(not(windows))]
impl Drop for Black {
    fn drop(&mut self) {
        let _ = self.0.destroy();
    }
}

static COVERS: Mutex<Vec<(Cover, Black)>> = Mutex::new(Vec::new());

/// Windows belong to the thread that made them: everything here runs on the
/// main one, in the order it was asked for.
pub fn set(app: &AppHandle, why: Cover, displays: &[Display]) {
    let (handle, displays) = (app.clone(), displays.to_vec());
    let _ = app.run_on_main_thread(move || {
        let _ = &handle;
        let mut c = COVERS.lock().unwrap_or_else(|e| e.into_inner());
        c.retain(|(w, _)| *w != why);
        for d in &displays {
            #[cfg(windows)]
            let black = Black::new(d);
            #[cfg(not(windows))]
            let black = Black::new(&handle, d);
            match black {
                Some(b) => c.push((why, b)),
                None => {
                    if let Some(h) = super::HOST.get() {
                        h.log("ERROR", &format!("No black cover on {}", d.id));
                    }
                }
            }
        }
    });
}

pub fn raise(app: &AppHandle) {
    let _ = app.run_on_main_thread(|| {
        for (_, b) in &*COVERS.lock().unwrap_or_else(|e| e.into_inner()) {
            b.raise();
        }
    });
}
