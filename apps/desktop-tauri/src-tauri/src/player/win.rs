//! What only Windows can tell or do: which page crashed, black covers, a
//! picture of an output.

use super::{ENGINE_SCHEME, SCHEME, lost};
use cablepath_showplayer::platform::{Display, Part, Picture};
use std::ptr::{null, null_mut};
use tauri::webview::PlatformWebview;
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::{
    FrameCreatedEventHandler, FrameWebMessageReceivedEventHandler,
    GetProcessExtendedInfosCompletedHandler, PermissionRequestedEventHandler,
    ProcessFailedEventHandler, take_pwstr,
};
use windows_core::{BOOL, Interface, PWSTR, w};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, RECT};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::{PW_CLIENTONLY, PrintWindow};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Addresses of the pages in a list of frames.
unsafe fn sources(frames: &ICoreWebView2FrameInfoCollection) -> windows_core::Result<Vec<String>> {
    let mut out = Vec::new();
    // SAFETY: plain COM calls on the thread that owns the web view.
    unsafe {
        let it = frames.GetIterator()?;
        let mut more = BOOL(0);
        it.HasCurrent(&mut more)?;
        while more.as_bool() {
            let mut s = PWSTR::null();
            it.GetCurrent()?.Source(&mut s)?;
            out.push(take_pwstr(s));
            it.MoveNext(&mut more)?;
        }
    }
    Ok(out)
}

fn is_page(source: &str, scheme: &str) -> bool {
    ["http", "https"]
        .iter()
        .any(|p| source.starts_with(&format!("{p}://{scheme}.localhost/")))
}

/// `http://name` of an address.
fn origin(address: &str) -> &str {
    let start = address.find("://").map_or(0, |i| i + 3);
    let end = address[start..]
        .find('/')
        .map_or(address.len(), |i| start + i);
    &address[..end]
}

/// The player uses sound devices and MIDI without a question, as Flashback
/// did. WebView2 names the player's page or StageBay's own page around it as
/// the one that asks. MIDI without system exclusive has no kind of its own.
/// The log tells of anything else that still asks.
pub fn allow_devices(w: &PlatformWebview) -> windows_core::Result<()> {
    let mut token = 0;
    // SAFETY: plain COM calls on the window's own thread, as Tauri makes them.
    unsafe {
        w.controller().CoreWebView2()?.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|web, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                let mut s = PWSTR::null();
                args.Uri(&mut s)?;
                let from = take_pwstr(s);
                let mut s = PWSTR::null();
                if let Some(web) = web {
                    web.Source(&mut s)?;
                }
                let stagebay = take_pwstr(s);
                let ours = is_page(&from, SCHEME)
                    || is_page(&from, ENGINE_SCHEME)
                    || !stagebay.is_empty() && origin(&from) == origin(&stagebay);
                if ours
                    && matches!(
                        kind,
                        COREWEBVIEW2_PERMISSION_KIND_MICROPHONE
                            | COREWEBVIEW2_PERMISSION_KIND_MIDI_SYSTEM_EXCLUSIVE_MESSAGES
                            | COREWEBVIEW2_PERMISSION_KIND_UNKNOWN_PERMISSION
                    )
                {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                } else if let Some(h) = super::HOST.get() {
                    let what = format!("The web view may ask: permission {} for {from}", kind.0);
                    h.log("WARN", &what);
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

/// WebView2 hands the files of a drop to the program with their real path. The
/// page they were dropped on must send them itself: WebView2 ends a page that
/// passes on a file it got from another process, and StageBay's own page did.
pub fn listen_for_drops(w: &PlatformWebview) -> windows_core::Result<()> {
    let mut token = 0;
    // SAFETY: plain COM calls on the window's own thread, as Tauri makes them.
    unsafe {
        w.controller()
            .CoreWebView2()?
            .cast::<ICoreWebView2_4>()?
            .add_FrameCreated(
                &FrameCreatedEventHandler::create(Box::new(|_, args| {
                    let Some(args) = args else { return Ok(()) };
                    let mut token = 0;
                    args.Frame()?
                        .cast::<ICoreWebView2Frame2>()?
                        .add_WebMessageReceived(
                            &FrameWebMessageReceivedEventHandler::create(Box::new(|_, args| {
                                args.map_or(Ok(()), |a| take_drop(&a))
                            })),
                            &mut token,
                        )
                })),
                &mut token,
            )
    }
}

fn take_drop(args: &ICoreWebView2WebMessageReceivedEventArgs) -> windows_core::Result<()> {
    // SAFETY: plain COM calls on the thread that delivers the message.
    unsafe {
        let mut s = PWSTR::null();
        args.Source(&mut s)?;
        if !is_page(&take_pwstr(s), SCHEME) {
            return Ok(());
        }
        let mut s = PWSTR::null();
        if args.TryGetWebMessageAsString(&mut s).is_err() {
            return Ok(());
        }
        let text = take_pwstr(s);
        let Some(id) = text.strip_prefix("stagebay-media-drop:") else {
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
        if let Some(h) = super::HOST.get() {
            h.dropped(id, paths);
        }
        Ok(())
    }
}

pub fn listen_for_crashes(w: &PlatformWebview) -> windows_core::Result<()> {
    let mut token = 0;
    // SAFETY: plain COM calls on the window's own thread, as Tauri makes them.
    unsafe {
        w.controller().CoreWebView2()?.add_ProcessFailed(
            &ProcessFailedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                let mut reason = COREWEBVIEW2_PROCESS_FAILED_REASON::default();
                let mut frames = Vec::new();
                if let Ok(a) = args.cast::<ICoreWebView2ProcessFailedEventArgs2>() {
                    a.Reason(&mut reason)?;
                    if let Ok(f) = a.FrameInfosForFailedProcess() {
                        frames = sources(&f)?;
                    }
                }
                let why = match reason {
                    COREWEBVIEW2_PROCESS_FAILED_REASON_OUT_OF_MEMORY => "out of memory".into(),
                    COREWEBVIEW2_PROCESS_FAILED_REASON_TERMINATED => "ended".into(),
                    COREWEBVIEW2_PROCESS_FAILED_REASON_CRASHED => "crashed".into(),
                    r => format!("code {}", r.0),
                };
                match kind {
                    COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED
                    | COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => {
                        lost(Part::All, why)
                    }
                    COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED => {
                        if frames.iter().any(|s| is_page(s, ENGINE_SCHEME)) {
                            lost(Part::Playback, why.clone());
                        }
                        if frames.iter().any(|s| is_page(s, SCHEME)) {
                            lost(Part::Ui, why);
                        }
                    }
                    // A graphics or helper process: the web view starts it again.
                    _ => {
                        if let Some(h) = super::HOST.get() {
                            h.log("WARN", &format!("Web view process {} ended: {why}", kind.0));
                        }
                    }
                }
                Ok(())
            })),
            &mut token,
        )
    }
}

/// Ends the process of a playback page that hangs; `listen_for_crashes` then
/// hears of it.
pub fn end_playback(w: &PlatformWebview) -> windows_core::Result<()> {
    // SAFETY: plain COM calls on the window's own thread. The process ended is
    // one the web view itself says runs the playback page.
    unsafe {
        w.environment()
            .cast::<ICoreWebView2Environment13>()?
            .GetProcessExtendedInfos(&GetProcessExtendedInfosCompletedHandler::create(Box::new(
                |r, list| {
                    r?;
                    let Some(list) = list else { return Ok(()) };
                    let mut n = 0;
                    list.Count(&mut n)?;
                    for i in 0..n {
                        let p = list.GetValueAtIndex(i)?;
                        if !sources(&p.AssociatedFrameInfos()?)?
                            .iter()
                            .any(|s| is_page(s, ENGINE_SCHEME))
                        {
                            continue;
                        }
                        let mut id = 0;
                        p.ProcessInfo()?.ProcessId(&mut id)?;
                        let h = OpenProcess(PROCESS_TERMINATE, 0, id as u32);
                        if !h.is_null() {
                            TerminateProcess(h, 1);
                            CloseHandle(h);
                        }
                    }
                    Ok(())
                },
            )))
    }
}

/// A black window over one display. Made, raised and removed on the main
/// thread only.
pub struct Black(HWND);

// SAFETY: the handle is only used on the main thread (see `covers`).
unsafe impl Send for Black {}

impl Black {
    pub fn new(d: &Display) -> Option<Self> {
        let class = w!("StageBayBlack");
        // SAFETY: a window of a class registered just before, with the
        // system's own window procedure; the class name lives forever.
        unsafe {
            let module = GetModuleHandleW(null());
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(DefWindowProcW),
                hInstance: module,
                hbrBackground: GetStockObject(BLACK_BRUSH),
                lpszClassName: class.as_ptr(),
                ..std::mem::zeroed()
            });
            let h = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                class.as_ptr(),
                class.as_ptr(),
                WS_POPUP,
                d.x,
                d.y,
                d.width as i32,
                d.height as i32,
                null_mut(),
                null_mut(),
                module,
                null(),
            );
            if h.is_null() {
                return None;
            }
            let b = Self(h);
            b.raise();
            UpdateWindow(h);
            Some(b)
        }
    }
    pub fn raise(&self) {
        // SAFETY: a live window of ours.
        unsafe {
            SetWindowPos(
                self.0,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
        };
    }
}

impl Drop for Black {
    fn drop(&mut self) {
        // SAFETY: a live window of ours, removed once.
        unsafe { DestroyWindow(self.0) };
    }
}

/// `PrintWindow` then also draws what the graphics card composes, which is all
/// of a web view. Windows 8.1 and later; not in the `windows-sys` bindings.
const PW_RENDERFULLCONTENT: u32 = 2;

/// What this window itself shows, made smaller. Never a copy of the screen: an
/// operator's mail may lie on top of the output.
pub fn picture(window: *mut std::ffi::c_void, max_width: u32) -> Option<Picture> {
    let mut r = RECT::default();
    // SAFETY: fills in the rectangle; a window that is gone gives an error.
    if unsafe { GetClientRect(window, &mut r) } == 0 || r.right <= 0 || r.bottom <= 0 {
        return None;
    }
    let (width, height) = (r.right, r.bottom);
    let w = (width as u32).min(max_width);
    let h = (height as u64 * w as u64 / width as u64).max(1) as u32;
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    // SAFETY: every handle made here is released here, and the buffer has the
    // size the header states (32 bits a pixel, so rows need no padding).
    let ok = unsafe {
        let screen = GetDC(null_mut());
        let full = CreateCompatibleDC(screen);
        let full_bitmap = CreateCompatibleBitmap(screen, width, height);
        let full_old = SelectObject(full, full_bitmap);
        let printed = PrintWindow(window, full, PW_CLIENTONLY | PW_RENDERFULLCONTENT);
        let mem = CreateCompatibleDC(screen);
        let bitmap = CreateCompatibleBitmap(screen, w as i32, h as i32);
        let old = SelectObject(mem, bitmap);
        SetStretchBltMode(mem, HALFTONE);
        let copied = printed != 0
            && StretchBlt(
                mem, 0, 0, w as i32, h as i32, full, 0, 0, width, height, SRCCOPY,
            ) != 0;
        SelectObject(full, full_old);
        DeleteObject(full_bitmap);
        DeleteDC(full);
        // GetDIBits wants the bitmap out of the device context.
        SelectObject(mem, old);
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB,
            ..std::mem::zeroed()
        };
        let lines = GetDIBits(
            screen,
            bitmap,
            0,
            h,
            rgba.as_mut_ptr().cast(),
            &mut info,
            DIB_RGB_COLORS,
        );
        DeleteObject(bitmap);
        DeleteDC(mem);
        ReleaseDC(null_mut(), screen);
        copied && lines == h as i32
    };
    if !ok {
        return None;
    }
    // Windows gives blue first and no opacity.
    for p in rgba.chunks_exact_mut(4) {
        p.swap(0, 2);
        p[3] = 255;
    }
    Some(Picture {
        width: w,
        height: h,
        rgba,
    })
}
