//! Flashback Player inside StageBay (ADR-0012): gives `cablepath-showplayer`
//! its private address, its output windows, displays and native dialogs.

mod covers;
#[cfg(windows)]
mod win;

use cablepath_app_core::dmxout::Shared;
use cablepath_showplayer::platform::{Cover, Display, FileFilter, Part, Picture, Placement};
use cablepath_showplayer::{Host, Platform, Request, Tools};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::http;
use tauri::webview::{NewWindowFeatures, NewWindowResponse, WebviewWindowBuilder};
use tauri::{
    AppHandle, Manager, PhysicalPosition, PhysicalSize, Runtime, UriSchemeContext,
    UriSchemeResponder, WebviewUrl, WebviewWindow, Window, WindowEvent,
};
use tauri_plugin_dialog::{
    DialogExt, FilePath, MessageDialogButtons, MessageDialogKind, MessageDialogResult,
};

/// `http://flashback.localhost/` on Windows, `flashback://localhost/` elsewhere.
pub const SCHEME: &str = "flashback";
/// The playback page answers at an address of its own, so that the web view
/// runs it in its own process, as Flashback did.
pub const ENGINE_SCHEME: &str = "flashback-engine";

const BLACKOUT_KEY: &str = "CommandOrControl+Shift+F12";

static HOST: OnceLock<Arc<Host>> = OnceLock::new();
static WINDOWS: Mutex<Windows> = Mutex::new(Windows {
    next: None,
    count: 0,
    open: Vec::new(),
});

/// The player's own names for its windows (`out:main`) against ours
/// (`player-3`): a label may never be used twice while the old window closes.
struct Windows {
    next: Option<String>,
    count: u32,
    open: Vec<(String, String)>,
}

fn windows() -> std::sync::MutexGuard<'static, Windows> {
    WINDOWS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Keeps cues and fades at full speed behind other windows. The first two are
/// the defaults these arguments replace.
#[cfg(windows)]
const BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion,ThrottleUnimportantFrameTimers,ThrottleDisplayNoneAndVisibilityHiddenCrossOriginIframes --autoplay-policy=no-user-gesture-required --disable-background-timer-throttling --disable-renderer-backgrounding --disable-backgrounding-occluded-windows";

/// The show among these arguments goes to the player, once its page is up.
fn open_show(args: impl Iterator<Item = std::ffi::OsString>, cwd: &Path) -> bool {
    let mut files = args.map(|a| cwd.join(a));
    let show = files.find(|f| cablepath_showplayer::is_show(f) && f.is_file());
    let (Some(show), Some(host)) = (show, HOST.get()) else {
        return false;
    };
    host.open_show(&show);
    true
}

/// StageBay was started again, perhaps by a double-click on a show.
pub fn started_again(main: &WebviewWindow, args: Vec<String>, cwd: &str) {
    if open_show(args.into_iter().skip(1).map(Into::into), Path::new(cwd)) {
        let _ = main.eval("window.stagebayShowPlayer()");
    }
}

/// `wire` is the lighting output, shared with the Cues page.
pub fn set_up(app: &tauri::App, wire: Shared) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let dir = app.path().app_config_dir()?.join("flashback");
    let standalone = app
        .path()
        .config_dir()
        .map(|d| d.join("Flashback Player").join("prefs.json"))
        .ok();
    let host = Host::new(
        dir,
        standalone.as_deref(),
        tools(app),
        wire,
        Box::new(Shell(handle.clone())),
    );
    let _ = HOST.set(host.clone());
    {
        use tauri_plugin_global_shortcut::GlobalShortcutExt;
        if let Err(e) = handle.global_shortcut().register(BLACKOUT_KEY) {
            host.log(
                "ERROR",
                &format!("Emergency blackout key {BLACKOUT_KEY} not available: {e}"),
            );
        }
    }

    let config = app
        .config()
        .app
        .windows
        .iter()
        .find(|w| w.label == "main")
        .ok_or("tauri.conf.json has no main window")?;
    let cwd = std::env::current_dir().unwrap_or_default();
    let opened = open_show(std::env::args_os().skip(1), &cwd);
    let opener = handle.clone();
    let main = WebviewWindowBuilder::from_config(&handle, config)?
        .title(super::window_title())
        .on_new_window(move |_, features| open_window(&opener, features))
        // The StageBay right-click menu pastes; without this Windows asks first.
        .enable_clipboard_access();
    let main = if opened {
        main.initialization_script("window.stagebayOpened = true")
    } else {
        main
    };
    #[cfg(windows)]
    let main = main.additional_browser_args(BROWSER_ARGS);
    let main = main.build()?;
    #[cfg(target_os = "linux")]
    main.with_webview(|w| {
        use webkit2gtk::{SettingsExt, WebViewExt};
        if let Some(s) = WebViewExt::settings(&w.inner()) {
            s.set_javascript_can_open_windows_automatically(true);
        }
        w.inner()
            .connect_web_process_terminated(|_, why| lost(Part::All, format!("{why:?}")));
    })?;
    #[cfg(windows)]
    main.with_webview(|w| {
        if let Err(e) = listen_for_drops(&w)
            && let Some(h) = HOST.get()
        {
            h.log(
                "WARN",
                &format!("Files cannot be dropped on the player: {e}"),
            );
        }
        if let Err(e) = win::allow_devices(&w)
            && let Some(h) = HOST.get()
        {
            h.log(
                "ERROR",
                &format!("Sound and MIDI devices may ask first: {e}"),
            );
        }
        if let Err(e) = win::listen_for_crashes(&w)
            && let Some(h) = HOST.get()
        {
            h.log("ERROR", &format!("Crashes will not be noticed: {e}"));
        }
    })?;
    #[cfg(target_os = "macos")]
    drop(main);

    std::thread::spawn(move || {
        let mut last = displays(&handle);
        loop {
            std::thread::sleep(Duration::from_secs(2));
            let now = displays(&handle);
            // An empty answer is a screen switching mode, not a missing screen.
            if now != last && !now.is_empty() {
                last = now;
                host.displays_changed();
            }
        }
    });
    Ok(())
}

/// Ctrl+Shift+F12 (Cmd on a Mac) blacks out the outputs from any program.
pub fn blackout_key() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    use tauri_plugin_global_shortcut::{Builder, ShortcutState};
    Builder::new()
        .with_handler(|_, _, event| {
            if event.state == ShortcutState::Pressed
                && let Some(h) = HOST.get()
            {
                h.blackout_key();
            }
        })
        .build()
}

/// Off the window's thread: what follows moves windows and shows a message.
fn lost(part: Part, reason: String) {
    std::thread::spawn(move || {
        if let Some(h) = HOST.get() {
            h.lost(part, &reason);
        }
    });
}

/// StageBay's own copies of the helper programs, then the ones Flashback
/// Player installed.
fn tools(app: &tauri::App) -> Tools {
    let mut t = Tools::default();
    if let Some(d) = std::env::current_exe()
        .ok()
        .as_deref()
        .and_then(Path::parent)
    {
        t.ffmpeg.push(d.join("ffmpeg"));
        t.vst.push(d.join("vst"));
    }
    if cfg!(windows) {
        let shared = std::env::var_os("CommonProgramFiles")
            .unwrap_or_else(|| "C:\\Program Files\\Common Files".into());
        t.vst_plugins.push(PathBuf::from(shared).join("VST3"));
        if let Ok(d) = app.path().local_data_dir() {
            let r = d
                .join("Programs")
                .join("Flashback Player")
                .join("resources");
            for p in ["app.asar.unpacked", "app"] {
                let native = r.join(p).join("native");
                t.ffmpeg.push(native.join("ffmpeg"));
                t.vst.push(native.join("bin"));
                // Steinberg's sample plug-in: something to try on any computer.
                let sample = native.join("test-plugins");
                if sample.is_dir() {
                    t.vst_plugins.push(sample);
                }
            }
        }
    } else {
        t.ffmpeg
            .extend(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from));
    }
    t
}

/// WebView2 hands the files of a drop to the program with their real path.
/// Only StageBay's own page may ask, and only it can pass a file on.
#[cfg(windows)]
fn listen_for_drops(w: &tauri::webview::PlatformWebview) -> windows_core::Result<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2,
    };
    use webview2_com::{WebMessageReceivedEventHandler, take_pwstr};
    use windows_core::{Interface, PWSTR};
    let mut token = 0;
    // SAFETY: plain COM calls on the window's own thread, as Tauri makes them.
    unsafe {
        w.controller().CoreWebView2()?.add_WebMessageReceived(
            &WebMessageReceivedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut s = PWSTR::null();
                args.Source(&mut s)?;
                let from = take_pwstr(s);
                if !["http://tauri.localhost/", "https://tauri.localhost/"]
                    .iter()
                    .any(|o| from.starts_with(o))
                {
                    return Ok(());
                }
                let mut s = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut s).is_err() {
                    return Ok(());
                }
                let text = take_pwstr(s);
                let Some(id) = text.strip_prefix("flashback-drop:") else {
                    return Ok(());
                };
                let files = args
                    .cast::<ICoreWebView2WebMessageReceivedEventArgs2>()?
                    .AdditionalObjects()?;
                let mut n = 0;
                files.Count(&mut n)?;
                let mut paths = Vec::new();
                for i in 0..n {
                    let mut p = PWSTR::null();
                    let path = files
                        .GetValueAtIndex(i)
                        .and_then(|o| o.cast::<ICoreWebView2File>())
                        .and_then(|f| f.Path(&mut p))
                        .map(|()| take_pwstr(p));
                    paths.push(path.unwrap_or_default());
                }
                if let Some(h) = HOST.get() {
                    h.dropped(id, paths);
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Answers the player's page. Each request has its own thread: some wait for
/// an event or for a dialog, and none may hold up the window.
pub fn serve<R: Runtime>(
    _: UriSchemeContext<'_, R>,
    request: http::Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    std::thread::spawn(move || {
        let answer = HOST.get().map(|h| {
            h.handle(&Request {
                method: request.method().as_str(),
                path: request.uri().path(),
                query: request.uri().query().unwrap_or(""),
                range: request
                    .headers()
                    .get(http::header::RANGE)
                    .and_then(|v| v.to_str().ok()),
                body: request.body(),
            })
        });
        let mut out = http::Response::builder();
        let body = match answer {
            Some(a) => {
                out = out.status(a.status);
                for (k, v) in a.headers {
                    out = out.header(k, v);
                }
                a.body
            }
            None => {
                out = out.status(503);
                Vec::new()
            }
        };
        if let Ok(r) = out.body(body) {
            responder.respond(r);
        }
    });
}

/// A `window.open` of the page. Only a window the player announced opens.
fn open_window(app: &AppHandle, features: NewWindowFeatures) -> NewWindowResponse<tauri::Wry> {
    let (name, label) = {
        let mut w = windows();
        let Some(name) = w.next.take() else {
            return NewWindowResponse::Deny;
        };
        w.count += 1;
        (name, format!("player-{}", w.count))
    };
    let Ok(blank) = "about:blank".parse() else {
        return NewWindowResponse::Deny;
    };
    let cart = name.starts_with("cart:");
    let builder = WebviewWindowBuilder::new(app, &label, WebviewUrl::External(blank))
        .window_features(features)
        .title(if cart {
            "StageBay \u{b7} Cart"
        } else {
            "StageBay \u{b7} Output"
        })
        .background_color(tauri::window::Color(0, 0, 0, 255))
        // Opening an output must not take the keyboard from GO.
        .focused(cart);
    #[cfg(windows)]
    let builder = builder.additional_browser_args(BROWSER_ARGS);
    match builder.build() {
        Ok(window) => {
            windows().open.push((name, label));
            NewWindowResponse::Create { window }
        }
        Err(e) => {
            if let Some(h) = HOST.get() {
                h.log("ERROR", &format!("{name}: window not created: {e}"));
            }
            NewWindowResponse::Deny
        }
    }
}

pub fn on_window_event(window: &Window, event: &WindowEvent) {
    let Some(host) = HOST.get() else { return };
    match event {
        WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
            if !host.may_close() {
                api.prevent_close();
            }
        }
        // Outputs are windows too: StageBay ends with its main window.
        WindowEvent::Destroyed if window.label() == "main" => {
            host.shut_down();
            window.app_handle().exit(0);
        }
        WindowEvent::Destroyed => {
            let name = {
                let mut w = windows();
                let i = w.open.iter().position(|(_, l)| l == window.label());
                i.map(|i| w.open.remove(i).0)
            };
            if let Some(n) = name {
                host.window_closed(&n);
            }
        }
        _ => {}
    }
}

fn displays(app: &AppHandle) -> Vec<Display> {
    let all = app.available_monitors().unwrap_or_default();
    let primary = app.primary_monitor().ok().flatten();
    all.iter()
        .enumerate()
        .map(|(i, m)| Display {
            id: m
                .name()
                .cloned()
                .unwrap_or_else(|| format!("display-{}", i + 1)),
            label: String::new(),
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
            primary: primary
                .as_ref()
                .map_or(i == 0, |p| p.position() == m.position()),
        })
        .collect()
}

struct Shell(AppHandle);

impl Shell {
    fn main(&self) -> Option<WebviewWindow> {
        self.0.get_webview_window("main")
    }
    fn window(&self, name: &str) -> Option<WebviewWindow> {
        let label = windows()
            .open
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, l)| l.clone())?;
        self.0.get_webview_window(&label)
    }
    fn files(&self, title: &str) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
        let mut d = self.0.dialog().file();
        if !title.is_empty() {
            d = d.set_title(title);
        }
        match self.main() {
            Some(w) => d.set_parent(&w),
            None => d,
        }
    }
}

fn path_of(f: FilePath) -> Option<PathBuf> {
    f.into_path().ok()
}

fn put(w: &WebviewWindow, x: i32, y: i32, width: u32, height: u32) -> tauri::Result<()> {
    w.set_position(PhysicalPosition::new(x, y))?;
    w.set_size(PhysicalSize::new(width, height))?;
    // Moving to a screen with another scale makes Windows resize the window.
    w.set_position(PhysicalPosition::new(x, y))?;
    w.set_size(PhysicalSize::new(width, height))
}

fn place(w: &WebviewWindow, to: &Placement) -> tauri::Result<()> {
    match to {
        Placement::Hide => {
            w.set_always_on_top(false)?;
            w.hide()
        }
        Placement::Fullscreen { display: d, on_top } => {
            w.set_decorations(false)?;
            w.set_resizable(false)?;
            #[cfg(windows)]
            w.set_shadow(false)?;
            put(w, d.x, d.y, d.width, d.height)?;
            // A borderless window over the whole screen on Windows; the other
            // systems keep their menu bar on top of it unless asked.
            #[cfg(not(windows))]
            w.set_fullscreen(true)?;
            w.set_always_on_top(*on_top)?;
            w.show()
        }
        Placement::Window { display: d } => {
            #[cfg(not(windows))]
            w.set_fullscreen(false)?;
            w.set_always_on_top(false)?;
            w.set_decorations(true)?;
            w.set_resizable(true)?;
            let width = ((960.0 * d.scale) as u32).min(d.width);
            let height = width * 9 / 16;
            put(
                w,
                d.x + (d.width - width) as i32 / 2,
                d.y + d.height.saturating_sub(height) as i32 / 2,
                width,
                height,
            )?;
            w.show()
        }
    }
}

impl Platform for Shell {
    fn patch(&self) -> Option<serde_json::Value> {
        // Never wait: a large drawing can hold the project for seconds.
        let ws = self.0.state::<super::Workspace>();
        let open = ws.try_lock().ok()?;
        let fixtures = open.as_ref().map(|w| w.fixtures()).transpose().ok()?;
        serde_json::to_value(fixtures.unwrap_or_default()).ok()
    }
    fn displays(&self) -> Vec<Display> {
        displays(&self.0)
    }
    fn expect_window(&self, name: &str) {
        windows().next = Some(name.into());
    }
    fn place_window(&self, name: &str, title: Option<&str>, to: Placement) -> bool {
        let Some(w) = self.window(name) else {
            return false;
        };
        if let Some(t) = title {
            let _ = w.set_title(t);
        }
        let ok = place(&w, &to).is_ok();
        // An output moved during a blackout must stay under it.
        covers::raise(&self.0);
        ok
    }
    fn outputs(&self) -> (Vec<(String, Display)>, Option<String>) {
        let all = displays(&self.0);
        let on = |w: &WebviewWindow| {
            let m = w.current_monitor().ok().flatten()?;
            all.iter()
                .find(|d| (d.x, d.y) == (m.position().x, m.position().y))
                .cloned()
        };
        let names: Vec<String> = windows()
            .open
            .iter()
            .filter(|(n, _)| n.starts_with("out:"))
            .map(|(n, _)| n.clone())
            .collect();
        let outputs = names
            .into_iter()
            .filter_map(|n| {
                let d = on(&self.window(&n)?)?;
                Some((n, d))
            })
            .collect();
        (outputs, self.main().and_then(|w| on(&w)).map(|d| d.id))
    }
    fn cover(&self, why: Cover, displays: &[Display]) {
        covers::set(&self.0, why, displays);
    }
    fn reload(&self, part: Part) {
        let Some(w) = self.main() else { return };
        let r = match part {
            Part::All => w.reload(),
            Part::Ui => w.eval("stagebayPlayerReload('ui')"),
            Part::Playback => w.eval("stagebayPlayerReload('pb')"),
        };
        if let (Err(e), Some(h)) = (r, HOST.get()) {
            h.log("ERROR", &format!("{part:?} not loaded again: {e}"));
        }
    }
    fn end_playback(&self) {
        #[cfg(windows)]
        if let Some(w) = self.main() {
            let _ = w.with_webview(|w| {
                if let Err(e) = win::end_playback(&w)
                    && let Some(h) = HOST.get()
                {
                    h.log("ERROR", &format!("Playback page not restarted: {e}"));
                }
            });
        }
    }
    fn picture(&self, window: &str, max_width: u32) -> Option<Picture> {
        #[cfg(windows)]
        {
            let w = self.window(window)?;
            if !w.is_visible().unwrap_or(false) || w.is_minimized().unwrap_or(false) {
                return None;
            }
            let (p, s) = (w.inner_position().ok()?, w.inner_size().ok()?);
            win::picture(p.x, p.y, s.width, s.height, max_width)
        }
        #[cfg(not(windows))]
        {
            let _ = (window, max_width);
            None
        }
    }
    fn close_window(&self, name: &str) {
        let Some(w) = self.window(name) else { return };
        // The page already knows. A late "closed" would hit the output it opens
        // next under the same name.
        if name.starts_with("out:") {
            windows().open.retain(|(_, l)| l != w.label());
        }
        let _ = w.destroy();
    }
    fn pick_files(&self, title: &str, filters: &[FileFilter], multiple: bool) -> Vec<PathBuf> {
        let mut d = self.files(title);
        for f in filters {
            d = d.add_filter(f.name, f.extensions);
        }
        let picked = if multiple {
            d.blocking_pick_files().unwrap_or_default()
        } else {
            d.blocking_pick_file().into_iter().collect()
        };
        picked.into_iter().filter_map(path_of).collect()
    }
    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        self.files(title).blocking_pick_folder().and_then(path_of)
    }
    fn save_file(&self, title: &str, default: &str, filter: &FileFilter) -> Option<PathBuf> {
        let path = Path::new(default);
        let mut d = self.files(title).add_filter(filter.name, filter.extensions);
        if let Some(n) = path.file_name() {
            d = d.set_file_name(n.to_string_lossy());
        }
        if let Some(p) = path.parent().filter(|p| p.is_dir()) {
            d = d.set_directory(p);
        }
        d.blocking_save_file().and_then(path_of)
    }
    fn confirm(&self, message: &str, detail: &str, buttons: &[String]) -> usize {
        let last = buttons.len().saturating_sub(1);
        let choice = match buttons {
            [a, b, c] => MessageDialogButtons::YesNoCancelCustom(a.clone(), b.clone(), c.clone()),
            [a, b] => MessageDialogButtons::OkCancelCustom(a.clone(), b.clone()),
            [a] => MessageDialogButtons::OkCustom(a.clone()),
            _ => MessageDialogButtons::Ok,
        };
        let text = if detail.is_empty() {
            message.to_string()
        } else {
            format!("{message}\n\n{detail}")
        };
        let mut d = self
            .0
            .dialog()
            .message(text)
            .title("StageBay")
            .kind(MessageDialogKind::Warning)
            .buttons(choice);
        if let Some(w) = self.main() {
            d = d.parent(&w);
        }
        match d.blocking_show_with_result() {
            MessageDialogResult::Custom(t) => buttons.iter().position(|b| *b == t).unwrap_or(last),
            MessageDialogResult::Yes | MessageDialogResult::Ok => 0,
            MessageDialogResult::No => 1.min(last),
            MessageDialogResult::Cancel => last,
        }
    }
    fn message(&self, title: &str, detail: &str, error: bool) {
        let kind = if error {
            MessageDialogKind::Error
        } else {
            MessageDialogKind::Info
        };
        let mut d = self.0.dialog().message(detail).title(title).kind(kind);
        if let Some(w) = self.main() {
            d = d.parent(&w);
        }
        d.blocking_show();
    }
    fn open_path(&self, path: &Path) {
        open(path, false);
    }
    fn reveal(&self, path: &Path) {
        open(path, true);
    }
    fn keep_awake(&self, on: bool) {
        keep_awake(&self.0, on);
    }
    fn toggle_fullscreen(&self) {
        if let Some(w) = self.main() {
            let _ = w.set_fullscreen(!w.is_fullscreen().unwrap_or(false));
        }
    }
    fn request_quit(&self) {
        if let Some(w) = self.main() {
            let _ = w.close();
        }
    }
    fn close_confirmed(&self) {
        if let Some(w) = self.main() {
            let _ = w.destroy();
        }
    }
}

/// Opens a path with the system's file manager or its own program.
fn open(path: &Path, select: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let p = path.display();
        let arg = if select {
            format!("/select,\"{p}\"")
        } else {
            format!("\"{p}\"")
        };
        let _ = std::process::Command::new("explorer.exe")
            .raw_arg(arg)
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = std::process::Command::new("open");
        if select {
            c.arg("-R");
        }
        let _ = c.arg(path).spawn();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let p = if select {
            path.parent().unwrap_or(path)
        } else {
            path
        };
        let _ = std::process::Command::new("xdg-open").arg(p).spawn();
    }
}

#[cfg(windows)]
fn keep_awake(app: &AppHandle, on: bool) {
    use windows_sys::Win32::System::Power::{
        ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
    };
    // The request lasts as long as the thread that made it: use the main one.
    let _ = app.run_on_main_thread(move || {
        let state = if on {
            ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED
        } else {
            ES_CONTINUOUS
        };
        // SAFETY: a flag-only call into kernel32, no pointers.
        unsafe { SetThreadExecutionState(state) };
    });
}

#[cfg(target_os = "macos")]
fn keep_awake(_: &AppHandle, on: bool) {
    static CHILD: Mutex<Option<std::process::Child>> = Mutex::new(None);
    let mut c = CHILD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(mut old) = c.take() {
        let _ = old.kill();
        let _ = old.wait();
    }
    if on {
        let me = std::process::id().to_string();
        *c = std::process::Command::new("caffeinate")
            .args(["-d", "-w", &me])
            .spawn()
            .ok();
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
fn keep_awake(_: &AppHandle, _: bool) {}
