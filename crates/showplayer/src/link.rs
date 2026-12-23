//! The way of a plug-in's sound between the playback page and this program: a
//! WebSocket on this computer only (127.0.0.1). A request to the player's
//! address passes the window's own thread, which stands still for a moment
//! when the window is moved, and the sound then has a gap.

use crate::vst::Vst;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::net::{Ipv4Addr, Shutdown, TcpListener, TcpStream};
use std::sync::Weak;
use std::sync::mpsc::sync_channel;
use std::time::Duration;
use tungstenite::handshake::server::{ErrorResponse, Request, Response};
use tungstenite::protocol::{Role, WebSocket, WebSocketConfig};
use tungstenite::{Message, accept_hdr_with_config};

/// Blocks waiting for the page, about 2.7 s of sound: more is a dead page.
const WAITING: usize = 512;

/// Opens the door and returns its address. Only a page that was told the
/// address, with its key, gets in.
pub fn open(vst: Weak<Vst>) -> std::io::Result<String> {
    let door = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    // Each `RandomState` has keys from the system's random source.
    let random = || RandomState::new().build_hasher().finish();
    let key = format!("{:016x}{:016x}", random(), random());
    let address = format!("ws://127.0.0.1:{}/{key}/", door.local_addr()?.port());
    std::thread::spawn(move || {
        for s in door.incoming().flatten() {
            if vst.strong_count() == 0 {
                return;
            }
            let (vst, start) = (vst.clone(), format!("/{key}/"));
            std::thread::spawn(move || serve(s, &vst, &start));
        }
    });
    Ok(address)
}

/// The isolated playback page, on any system: `http://stagebay-media-engine.localhost` or
/// `stagebay-media-engine://localhost`.
fn from_player(r: &Request) -> bool {
    r.headers()
        .get("Origin")
        .and_then(|o| o.to_str().ok())
        .is_some_and(|o| {
            o.contains("://stagebay-media-engine.") || o.starts_with("stagebay-media-engine://")
        })
}

// The type of a refused handshake is the library's.
#[allow(clippy::result_large_err)]
fn serve(s: TcpStream, vst: &Weak<Vst>, start: &str) {
    let limits = WebSocketConfig::default()
        .max_message_size(Some(1 << 20))
        .max_frame_size(Some(1 << 20));
    let mut id = None;
    let greet = |r: &Request, answer: Response| -> Result<Response, ErrorResponse> {
        id = r
            .uri()
            .path()
            .strip_prefix(start)
            .and_then(|n| n.parse().ok());
        if id.is_some() && from_player(r) {
            return Ok(answer);
        }
        let mut no = ErrorResponse::new(None);
        *no.status_mut() = tungstenite::http::StatusCode::FORBIDDEN;
        Err(no)
    };
    let _ = s.set_nodelay(true);
    // A stranger that connects and says nothing must not stay.
    let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
    let Ok(mut from_page) = accept_hdr_with_config(s, greet, Some(limits)) else {
        return;
    };
    let _ = from_page.get_ref().set_read_timeout(None);
    let (Some(id), Ok(back)) = (id, from_page.get_ref().try_clone()) else {
        return;
    };
    let (to_page, blocks) = sync_channel::<Vec<u8>>(WAITING);
    if !vst.upgrade().is_some_and(|v| v.attach(id, to_page)) {
        return;
    }
    // Both directions at once: a slow block on its way in holds up none on
    // its way out. The end of the port ends the list, and so the connection.
    std::thread::spawn(move || {
        let mut to_page = WebSocket::from_raw_socket(back, Role::Server, None);
        for b in blocks {
            if to_page.send(Message::binary(b)).is_err() {
                break;
            }
        }
        let _ = to_page.get_ref().shutdown(Shutdown::Both);
    });
    while let Ok(m) = from_page.read() {
        if let Message::Binary(b) = m
            && !vst.upgrade().is_some_and(|v| v.sound_in(id, &b))
        {
            break;
        }
    }
    if let Some(v) = vst.upgrade() {
        v.close_port(id);
    }
}
