// Hide the console window in Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // NDI preview runs in its own process (ADR-0019): no window, no project.
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some(cablepath_app_core::ndirecv::HELPER_ARG) {
        cablepath_app_core::ndirecv::helper_main(&args[1..]);
        return;
    }
    cablepath_desktop_tauri_lib::run()
}
