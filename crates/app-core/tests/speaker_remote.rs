//! The speaker remote over a real socket on this computer only.
use cablepath_app_core::speaker_remote::Remote;
use cablepath_liveops::remote::{Press, SlideState};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpStream};

fn ask(port: u16, method: &str, path: &str, code: Option<&str>) -> (u16, String) {
    let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
    let header = code.map(|c| format!("X-Code: {c}\r\n")).unwrap_or_default();
    write!(s, "{method} {path} HTTP/1.1\r\nHost: x\r\n{header}\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out.split(' ').nth(1).unwrap().parse().unwrap();
    (status, out.split_once("\r\n\r\n").unwrap().1.to_string())
}

fn state() -> SlideState {
    SlideState {
        current: 1,
        total: 2,
        notes: "welcome".into(),
        ..SlideState::default()
    }
}

#[test]
fn a_remote_with_the_code_reads_notes_and_presses() {
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    r.set_auto_allow(true);
    assert_eq!(r.code.len(), 8);
    assert!(r.sync(state()).is_empty());
    let (s, body) = ask(r.port, "GET", "/", None);
    assert!(s == 200 && body.contains("StageBay") && !body.contains("welcome"));
    let (s, body) = ask(r.port, "GET", "/state", Some(&r.code));
    assert!(s == 200 && body.contains("welcome"));
    assert_eq!(ask(r.port, "POST", "/next", Some(&r.code)).0, 200);
    assert_eq!(ask(r.port, "POST", "/previous", Some(&r.code)).0, 200);
    assert_eq!(r.sync(state()), [Press::Next, Press::Previous]);
    assert!(r.sync(state()).is_empty(), "a press is taken once");
}

#[test]
fn guessing_is_shut_out_and_presses_nothing() {
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    r.sync(state());
    for _ in 0..10 {
        assert_eq!(ask(r.port, "POST", "/next", Some("AAAAAAAA")).0, 403);
    }
    // Even the right code is refused from an address that guessed too much.
    assert_eq!(ask(r.port, "POST", "/next", Some(&r.code)).0, 429);
    assert_eq!(ask(r.port, "GET", "/state", Some(&r.code)).0, 429);
    assert!(r.sync(state()).is_empty());
}

#[test]
fn switching_it_off_closes_the_door_and_the_next_code_differs() {
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    let (port, code) = (r.port, r.code.clone());
    drop(r);
    assert!(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err());
    assert_ne!(
        Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap().code,
        code
    );
}

#[test]
fn the_next_picture_goes_to_the_phone_with_the_code_and_no_path() {
    let dir = std::env::temp_dir().join(format!("sb-remote-e2e-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let pic = dir.join("next.png");
    std::fs::write(&pic, b"PNGDATA").unwrap();
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    r.set_auto_allow(true);
    r.sync(SlideState {
        next_file: pic.to_string_lossy().into_owned(),
        ..state()
    });
    let (s, body) = ask(r.port, "GET", "/state", Some(&r.code));
    assert!(s == 200 && body.contains("\"next_picture\":true") && !body.contains("sb-remote-e2e"));
    assert_eq!(ask(r.port, "GET", "/next-picture", None).0, 403);
    assert_eq!(ask(r.port, "GET", "/next-picture", Some(&r.code)), (200, "PNGDATA".into()));
    // Without a picture file the phone gets a plain refusal, not a crash.
    r.sync(state());
    assert_eq!(ask(r.port, "GET", "/next-picture", Some(&r.code)).0, 404);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_new_device_waits_for_the_operator_and_is_listed() {
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    r.sync(state());
    assert!(r.devices().is_empty());
    // A wrong code never makes a list entry.
    assert_eq!(ask(r.port, "GET", "/state", Some("WRONGCODE")).0, 403);
    assert!(r.devices().is_empty());
    // The right code: it waits, sees nothing, presses nothing.
    let (s, body) = ask(r.port, "GET", "/state", Some(&r.code));
    assert_eq!((s, body.as_str()), (202, "pending"));
    assert_eq!(ask(r.port, "POST", "/next", Some(&r.code)).0, 202);
    assert!(r.sync(state()).is_empty(), "a waiting device presses nothing");
    let list = r.devices();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].ip.as_str(), list[0].verdict.as_str()), ("127.0.0.1", "pending"));
    // The operator allows it: it reads and presses.
    r.decide("127.0.0.1", true);
    let (s, body) = ask(r.port, "GET", "/state", Some(&r.code));
    assert!(s == 200 && body.contains("welcome"));
    assert_eq!(ask(r.port, "POST", "/next", Some(&r.code)).0, 200);
    assert_eq!(r.sync(state()), [Press::Next]);
    assert_eq!(r.devices()[0].verdict, "allowed");
    // The operator refuses it: locked out even with the right code.
    r.decide("127.0.0.1", false);
    assert_eq!(ask(r.port, "GET", "/state", Some(&r.code)).0, 423);
    assert_eq!(ask(r.port, "POST", "/next", Some(&r.code)).0, 423);
    assert!(r.sync(state()).is_empty());
    assert_eq!(r.devices()[0].verdict, "refused");
    // The page itself stays public so a refused phone can read why.
    assert_eq!(ask(r.port, "GET", "/", None).0, 200);
}

#[test]
fn the_let_everyone_in_switch_skips_the_question() {
    let r = Remote::start(Ipv4Addr::LOCALHOST.into()).unwrap();
    r.sync(state());
    r.set_auto_allow(true);
    assert_eq!(ask(r.port, "GET", "/state", Some(&r.code)).0, 200);
    assert_eq!(r.devices()[0].verdict, "allowed");
}
