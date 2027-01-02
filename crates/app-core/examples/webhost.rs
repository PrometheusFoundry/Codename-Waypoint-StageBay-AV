//! Test harness, not shipped: serves a built UI folder and answers the few Tauri commands the
//! Video & LED page uses, backed by the real `ProjectWorkspace`. Lets a real browser drive the
//! real page against the real core on a machine that cannot build the Tauri shell.
//!
//! Run: `cargo run -p cablepath-app-core --example webhost -- <site-dir> <port>`
//! Local only (127.0.0.1). Commands outside the list answer an error naming themselves.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_dto::intake::{IntakeChoicesDto, IntakeStateDto};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;

fn mime(p: &str) -> &'static str {
    match p.rsplit('.').next().unwrap_or("") {
        "html" => "text/html",
        "js" => "text/javascript",
        "wasm" => "application/wasm",
        "css" => "text/css",
        "svg" => "image/svg+xml",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

fn reply(s: &mut std::net::TcpStream, code: &str, ctype: &str, body: &[u8]) {
    let h = format!(
        "HTTP/1.1 {code}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(h.as_bytes());
    let _ = s.write_all(body);
}

static NDI: std::sync::Mutex<Option<cablepath_app_core::ndiwatch::NdiWatch>> =
    std::sync::Mutex::new(None);

static PREVIEW: std::sync::Mutex<Option<cablepath_app_core::ndirecv::Preview>> =
    std::sync::Mutex::new(None);

static DMX: std::sync::Mutex<Option<cablepath_app_core::dmxwatch::DmxWatch>> =
    std::sync::Mutex::new(None);

fn invoke(ws: &mut Option<ProjectWorkspace>, cmd: &str, a: &Value) -> Result<Value, String> {
    let ser = |r: Result<_, cablepath_app_core::AppError>| -> Result<Value, String> {
        r.map_err(|e| e.to_string())
            .and_then(|v: cablepath_app_dto::WorkspaceStateDto| {
                serde_json::to_value(v).map_err(|e| e.to_string())
            })
    };
    let s = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    match cmd {
        "ws_create" => {
            let w =
                ProjectWorkspace::create(Path::new(s("path").trim())).map_err(|e| e.to_string())?;
            let st = ser(w.state());
            *ws = Some(w);
            st
        }
        "ws_open" => {
            let w =
                ProjectWorkspace::open(Path::new(s("path").trim())).map_err(|e| e.to_string())?;
            let st = ser(w.state());
            *ws = Some(w);
            st
        }
        "ws_state" => match ws.as_ref() {
            Some(w) => ser(w.state()),
            None => Ok(Value::Null),
        },
        "ws_close" => {
            *ws = None;
            Ok(Value::Null)
        }
        "ws_set_led_project" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            let p = a.get("project").and_then(Value::as_str);
            ser(w.set_led_project(p))
        }
        "ws_set_net_routes" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            ser(w.set_net_routes(a.get("routes").and_then(Value::as_str)))
        }
        "ws_set_audio_strips" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            let p = a.get("strips").and_then(Value::as_str);
            ser(w.set_audio_strips(p))
        }
        "ws_import_ledwall" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            let rep = a.get("replace").and_then(Value::as_bool).unwrap_or(false);
            ser(w.import_ledwall(Path::new(s("path").trim()), rep))
        }
        "ws_export_led" => {
            let w = ws.as_ref().ok_or("aucun projet ouvert")?;
            let r = w
                .export_led(&s("kind"), "2026-12-22T00:00:00Z")
                .map_err(|e| e.to_string())?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        // Lighting page: the patch is part of the cue list; the MVR path comes from the
        // environment (there is no file window in a browser).
        "ws_set_cue_list" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            let l: cablepath_app_dto::CueListDto =
                serde_json::from_value(a.get("cueList").cloned().unwrap_or(Value::Null))
                    .map_err(|e| e.to_string())?;
            ser(w.set_cue_list(&l))
        }
        "ws_equipment_library" => {
            let w = ws.as_ref().ok_or("aucun projet ouvert")?;
            serde_json::to_value(w.equipment_library().map_err(|e| e.to_string())?)
                .map_err(|e| e.to_string())
        }
        "ndi_start" => {
            let mut g = NDI.lock().map_err(|e| e.to_string())?;
            *g = None;
            let w = cablepath_app_core::ndiwatch::NdiWatch::start(&s("card"))?;
            let st = w.status();
            *g = Some(w);
            serde_json::to_value(st).map_err(|e| e.to_string())
        }
        "dmx_watch_start" => {
            let mut g = DMX.lock().map_err(|e| e.to_string())?;
            *g = None;
            let first = a.get("first").and_then(Value::as_u64).unwrap_or(1) as u16;
            let w = cablepath_app_core::dmxwatch::DmxWatch::start(&s("card"), first)?;
            let st = w.status();
            *g = Some(w);
            serde_json::to_value(st).map_err(|e| e.to_string())
        }
        "dmx_watch_stop" => {
            *DMX.lock().map_err(|e| e.to_string())? = None;
            Ok(Value::Null)
        }
        "dmx_watch_status" => serde_json::to_value(
            DMX.lock()
                .map_err(|e| e.to_string())?
                .as_ref()
                .map(|w| w.status())
                .unwrap_or_default(),
        )
        .map_err(|e| e.to_string()),
        "ndi_preview_start" => {
            let mut g = PREVIEW.lock().map_err(|e| e.to_string())?;
            *g = None;
            let me = std::env::current_exe().map_err(|e| e.to_string())?;
            let mut new = cablepath_app_core::ndirecv::Preview::start(&me, &s("source"), &s("address"))?;
            let st = new.status();
            *g = Some(new);
            serde_json::to_value(st).map_err(|e| e.to_string())
        }
        "ndi_preview_stop" => {
            *PREVIEW.lock().map_err(|e| e.to_string())? = None;
            Ok(Value::Null)
        }
        "ndi_preview_status" => serde_json::to_value(
            PREVIEW
                .lock()
                .map_err(|e| e.to_string())?
                .as_mut()
                .map(|p| p.status())
                .unwrap_or_default(),
        )
        .map_err(|e| e.to_string()),
        "list_monitors" => Ok(serde_json::json!([
            {"id": "\\\\.\\DISPLAY1", "width": 1920, "height": 1080, "primary": true},
            {"id": "\\\\.\\DISPLAY2", "width": 1280, "height": 720, "primary": false}
        ])),
        "ndi_stop" => {
            *NDI.lock().map_err(|e| e.to_string())? = None;
            Ok(Value::Null)
        }
        "ndi_status" => serde_json::to_value(
            NDI.lock()
                .map_err(|e| e.to_string())?
                .as_ref()
                .map(|w| w.status())
                .unwrap_or_default(),
        )
        .map_err(|e| e.to_string()),
        "ws_files_exist" => {
            let list = a.get("paths").and_then(Value::as_array).cloned().unwrap_or_default();
            Ok(Value::Array(
                list.iter()
                    .map(|p| Value::Bool(Path::new(p.as_str().unwrap_or("").trim()).exists()))
                    .collect(),
            ))
        }
        "pick_path" => Ok(std::env::var("HARNESS_PICK_PATH")
            .map(Value::String)
            .unwrap_or(Value::Null)),
        "ws_mvr_read" => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            let p = w
                .read_mvr_scene(Path::new(s("path").trim()))
                .map_err(|e| e.to_string())?;
            serde_json::to_value(p).map_err(|e| e.to_string())
        }
        // Project intake. There is no file window in a browser: files arrive in chunks.
        "pick_intake_files" => Ok(json!([])),
        cmd if cmd.starts_with("ws_intake_") => {
            let w = ws.as_mut().ok_or("aucun projet ouvert")?;
            intake(w, cmd, a)
        }
        other => Err(format!("not in harness: {other}")),
    }
}

fn intake(w: &mut ProjectWorkspace, cmd: &str, a: &Value) -> Result<Value, String> {
    let text = |k: &str| a.get(k).and_then(Value::as_str);
    let s = |k: &str| text(k).unwrap_or("");
    let n = |k: &str| a.get(k).and_then(Value::as_u64);
    let col = |k: &str| n(k).and_then(|v| u32::try_from(v).ok());
    let state = |r: Result<IntakeStateDto, cablepath_app_core::AppError>| {
        r.map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_value(v).map_err(|e| e.to_string()))
    };
    match cmd {
        "ws_intake_state" => state(w.intake_state()),
        "ws_intake_write" => {
            let last = a.get("last").and_then(Value::as_bool).unwrap_or(false);
            let offset = n("offset").ok_or("offset")?;
            w.intake_write(
                s("session"),
                s("upload"),
                s("name"),
                offset,
                s("data"),
                last,
            )
            .map(|()| Value::Null)
            .map_err(|e| e.to_string())
        }
        "ws_intake_add" => {
            let paths: Vec<String> =
                serde_json::from_value(a.get("paths").cloned().unwrap_or(Value::Null))
                    .map_err(|e| e.to_string())?;
            state(w.intake_add(s("session"), &paths))
        }
        "ws_intake_set" => state(w.intake_set(
            s("session"),
            s("file"),
            text("kind"),
            text("sheet"),
            col("header"),
            col("quantity"),
            col("name"),
        )),
        "ws_intake_remove" => state(w.intake_remove(s("session"), s("file"))),
        "ws_intake_tick" => {
            let on = a.get("on").and_then(Value::as_bool).ok_or("on")?;
            state(w.intake_tick(s("session"), s("file"), on))
        }
        "ws_intake_discard" => state(w.intake_discard(s("session"))),
        "ws_intake_apply" => {
            let c: IntakeChoicesDto =
                serde_json::from_value(a.get("choices").cloned().unwrap_or(Value::Null))
                    .map_err(|e| e.to_string())?;
            // The harness has no clock of its own: the backup gets a fixed stamp.
            let r = w
                .intake_apply(&c, "2026-12-26T00:00:00Z")
                .map_err(|e| e.to_string())?;
            serde_json::to_value(r).map_err(|e| e.to_string())
        }
        other => Err(format!("not in harness: {other}")),
    }
}

fn main() {
    let all: Vec<String> = std::env::args().skip(1).collect();
    if all.first().map(String::as_str) == Some(cablepath_app_core::ndirecv::HELPER_ARG) {
        cablepath_app_core::ndirecv::helper_main(&all[1..]);
        return;
    }
    let mut args = all.into_iter();
    let site = args.next().expect("site dir");
    let port = args.next().unwrap_or_else(|| "8765".into());
    let l = TcpListener::bind(format!("127.0.0.1:{port}")).expect("bind");
    let mut ws: Option<ProjectWorkspace> = None;
    for conn in l.incoming() {
        let Ok(mut s) = conn else { continue };
        let mut buf = vec![0u8; 1 << 16];
        let mut n = 0;
        // Read until headers and the declared body are complete.
        while let Ok(k) = s.read(&mut buf[n..]) {
            if k == 0 {
                break;
            }
            n += k;
            let text = String::from_utf8_lossy(&buf[..n]).to_string();
            if let Some(i) = text.find("\r\n\r\n") {
                let cl = text[..i]
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                if n >= i + 4 + cl {
                    break;
                }
            }
            if n == buf.len() {
                buf.resize(buf.len() * 2, 0);
            }
        }
        let text = String::from_utf8_lossy(&buf[..n]).to_string();
        let first = text.lines().next().unwrap_or("");
        let mut it = first.split_whitespace();
        let (method, path) = (it.next().unwrap_or(""), it.next().unwrap_or("/"));
        if method == "POST" && path.starts_with("/invoke/") {
            let body = text.split("\r\n\r\n").nth(1).unwrap_or("{}");
            let a: Value = serde_json::from_str(body).unwrap_or(json!({}));
            // Binary, as in the desktop shell: the page gets an `ArrayBuffer`.
            if path == "/invoke/ws_plan_view" {
                let view = ws
                    .as_ref()
                    .ok_or("aucun projet ouvert".to_string())
                    .and_then(|w| w.open_drawing_bytes().map_err(|e| e.to_string()))
                    .and_then(|(_, b)| cablepath_view::build_view(&b).map_err(|e| e.to_string()));
                match view {
                    Ok(v) => reply(&mut s, "200 OK", "application/octet-stream", &v.encode()),
                    Err(e) => reply(
                        &mut s,
                        "500 Error",
                        "application/json",
                        json!(e).to_string().as_bytes(),
                    ),
                }
                continue;
            }
            match invoke(&mut ws, &path["/invoke/".len()..], &a) {
                Ok(v) => reply(
                    &mut s,
                    "200 OK",
                    "application/json",
                    v.to_string().as_bytes(),
                ),
                Err(e) => {
                    eprintln!("invoke error: {e}");
                    reply(
                        &mut s,
                        "500 Error",
                        "application/json",
                        json!(e).to_string().as_bytes(),
                    )
                }
            }
        } else {
            let rel = if path == "/" {
                "index.html"
            } else {
                path.trim_start_matches('/')
            };
            if rel.contains("..") {
                reply(&mut s, "400 Bad", "text/plain", b"bad");
                continue;
            }
            match std::fs::read(Path::new(&site).join(rel)) {
                Ok(b) => reply(&mut s, "200 OK", mime(rel), &b),
                Err(_) => reply(&mut s, "404 Not Found", "text/plain", b"nf"),
            }
        }
    }
}
