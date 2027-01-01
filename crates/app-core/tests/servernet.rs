//! Media server control against a fake server on this machine. Synthetic
//! data only. Real Resolume, Smode and bridge: NOT RUN.

use cablepath_app_core::servernet::ServerNet;
use cablepath_app_dto::ServerDto;
use cablepath_showctl::servers::{Action, ElementKind, ElementRef, Item};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};

type Routes = Box<dyn Fn(&str, &str) -> (u16, String, bool) + Send>;

/// Serves canned answers; `log` holds `METHOD path` of every request.
fn fake(routes: Routes) -> (u16, Arc<Mutex<Vec<String>>>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let log = Arc::new(Mutex::new(Vec::new()));
    let log2 = log.clone();
    std::thread::spawn(move || {
        for mut s in l.incoming().flatten() {
            let mut buf = vec![0u8; 8192];
            let n = s.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]).to_string();
            let mut it = req.lines().next().unwrap_or("").split_whitespace();
            let (m, p) = (it.next().unwrap_or(""), it.next().unwrap_or(""));
            log2.lock().unwrap().push(format!("{m} {p}"));
            let (code, body, chunk) = routes(m, p);
            let head = if chunk {
                format!(
                    "HTTP/1.1 {code} X\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n"
                )
            } else {
                format!(
                    "HTTP/1.1 {code} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
            };
            let _ = s.write_all(head.as_bytes());
            if chunk {
                // Two chunks, to prove they are put back together.
                let (a, b) = body.split_at(body.len() / 2);
                let _ = s.write_all(
                    format!("{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n", a.len(), b.len()).as_bytes(),
                );
            } else {
                let _ = s.write_all(body.as_bytes());
            }
        }
    });
    (port, log)
}

const COMP: &str = r#"{"columns":[{"id":1001,"name":{"value":"Intro"}}],
 "layers":[{"id":2001,"name":{"value":"Fond"},"clips":[{"id":3001,"name":{"value":"Ocean v2"}}]}]}"#;

fn srv(id: &str, kind: &str, port: u16) -> ServerDto {
    ServerDto {
        id: id.into(),
        kind: kind.into(),
        name: id.to_uppercase(),
        host: "127.0.0.1".into(),
        port: i64::from(port),
        elements: "[]".into(),
        ..ServerDto::default()
    }
}

fn clip(server: &str, uuid: &str, label: &str, parent: &str, a: Action) -> Item {
    Item {
        server: server.into(),
        element: ElementRef {
            kind: ElementKind::Clip,
            uuid: uuid.into(),
            label: label.into(),
            parent: parent.into(),
        },
        action: a,
    }
}

fn resolume() -> (u16, Arc<Mutex<Vec<String>>>) {
    fake(Box::new(|m, p| match (m, p) {
        ("GET", "/api/v1/composition") => (200, COMP.into(), true),
        ("GET", "/api/v1/product") => (200, "{}".into(), false),
        ("POST", _) => (204, String::new(), false),
        _ => (404, String::new(), false),
    }))
}

#[test]
fn every_server_is_off_at_start_and_nothing_is_sent() {
    let (port, log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    let o = net.run(&servers, &[clip("r", "3001", "Ocean", "Fond", Action::On)]);
    assert_eq!(o[0].status, "off");
    assert!(log.lock().unwrap().is_empty(), "no connection while off");
    assert_eq!(net.status(&servers[0]).online, None);
    assert!(net.browse(&servers[0]).is_err());
}

#[test]
fn resolume_clip_starts_by_id_and_the_cue_follows_the_rename() {
    let (port, log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_on("r", true);
    // The cue was saved as "Ocean" in layer "Old"; Arena now says "Ocean v2" in "Fond".
    let o = net.run(&servers, &[clip("r", "3001", "Ocean", "Old", Action::On)]);
    assert_eq!(o[0].status, "sent", "{}", o[0].message);
    let f = o[0].followed.as_ref().unwrap();
    assert_eq!((f.label.as_str(), f.parent.as_str()), ("Ocean v2", "Fond"));
    let log = log.lock().unwrap().clone();
    assert_eq!(
        log,
        vec![
            "GET /api/v1/composition",
            "POST /api/v1/composition/clips/by-id/3001/connect"
        ]
    );
}

#[test]
fn a_deleted_clip_is_not_found_and_nothing_starts() {
    let (port, log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_on("r", true);
    let o = net.run(&servers, &[clip("r", "9999", "Gone", "Fond", Action::On)]);
    assert_eq!(o[0].status, "not_found");
    assert!(o[0].message.starts_with("INTROUVABLE"));
    assert!(log.lock().unwrap().iter().all(|l| l.starts_with("GET")));
}

#[test]
fn clip_off_clears_its_layer() {
    let (port, log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_on("r", true);
    let o = net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::Off)],
    );
    assert_eq!(o[0].status, "sent");
    assert_eq!(
        log.lock().unwrap().last().unwrap(),
        "POST /api/v1/composition/layers/by-id/2001/clear"
    );
}

#[test]
fn a_refusing_server_is_an_error_not_a_success() {
    let (port, _) = fake(Box::new(|m, _| {
        if m == "GET" {
            (200, COMP.into(), false)
        } else {
            (500, String::new(), false)
        }
    }));
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_on("r", true);
    let o = net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::On)],
    );
    assert_eq!(o[0].status, "error");
    assert!(o[0].message.contains("500"));
}

#[test]
fn status_is_green_when_it_answers_and_red_when_it_does_not() {
    let (port, _) = resolume();
    let mut net = ServerNet::new();
    let up = srv("r", "resolume", port);
    net.set_on("r", true);
    assert_eq!(net.status(&up).online, Some(true));
    // A port nobody listens on.
    let free = TcpListener::bind("127.0.0.1:0").unwrap();
    let dead = srv("r", "resolume", free.local_addr().unwrap().port());
    drop(free);
    assert_eq!(net.status(&dead).online, Some(false));
    net.set_on("r", false);
    assert_eq!(net.status(&up).online, None, "off is not contacted");
}

#[test]
fn smode_bridge_lists_and_plays_a_timeline() {
    let contents = r#"[{"uuid":"sc-1","label":"Scene A","animationUuid":"tl-1","actions":[]}]"#;
    let (port, log) = fake(Box::new(move |m, p| match (m, p) {
        ("GET", "/api/live/contents") => (200, contents.into(), false),
        ("GET", "/api/live/softwareVersion") => (200, "{}".into(), false),
        ("POST", _) => (200, "{}".into(), false),
        _ => (404, String::new(), false),
    }));
    let mut net = ServerNet::new();
    let servers = [srv("s", "smode", port)];
    net.set_on("s", true);
    let list = net.browse(&servers[0]).unwrap();
    assert_eq!(list.len(), 2);
    let item = Item {
        server: "s".into(),
        element: ElementRef {
            kind: ElementKind::Timeline,
            uuid: "tl-1".into(),
            label: "Scene A".into(),
            parent: String::new(),
        },
        action: Action::On,
    };
    let o = net.run(&servers, &[item]);
    assert_eq!(o[0].status, "sent", "{}", o[0].message);
    assert_eq!(
        log.lock().unwrap().last().unwrap(),
        "POST /api/live/animations/tl-1/trigger?state=play"
    );
}

#[test]
fn addresses_outside_the_local_network_and_host_names_are_refused() {
    let mut net = ServerNet::new();
    for host in ["8.8.8.8", "example.com", "255.255.255.255"] {
        let mut s = srv("r", "resolume", 8080);
        s.host = host.into();
        net.set_on("r", true);
        let o = net.run(
            std::slice::from_ref(&s),
            &[clip("r", "1", "x", "", Action::On)],
        );
        assert_eq!(o[0].status, "error", "{host}");
        assert!(o[0].message.contains("refus"), "{host}: {}", o[0].message);
        assert_eq!(net.status(&s).online, Some(false));
    }
}

#[test]
fn art_net_triggers_come_back_for_the_one_lighting_sender() {
    let mut net = ServerNet::new();
    let mut s = srv("a", "artnet", 0);
    s.universe = 2;
    net.set_on("a", true);
    let it = Item {
        server: "a".into(),
        element: ElementRef {
            kind: ElementKind::Trigger,
            uuid: "5".into(),
            label: "Col 1".into(),
            parent: String::new(),
        },
        action: Action::On,
    };
    let o = net.run(&[s], &[it]);
    assert_eq!(o[0].status, "sent");
    assert_eq!(
        (
            o[0].dmx[0].channel,
            o[0].dmx[0].value,
            o[0].dmx[0].server.as_str()
        ),
        (5, 255, "a")
    );
}

#[test]
fn the_simulation_server_sends_nothing_over_the_network() {
    let mut net = ServerNet::new();
    let mut s = srv("sim", "simulation", 0);
    s.host = String::new();
    s.elements = r#"[{"kind":"clip","uuid":"c1","label":"Demo"}]"#.into();
    net.set_on("sim", true);
    assert_eq!(net.status(&s).online, Some(true));
    let o = net.run(
        &[s],
        &[
            clip("sim", "c1", "Demo", "", Action::On),
            clip("sim", "c2", "Lost", "", Action::On),
        ],
    );
    assert_eq!(o[0].status, "simulated");
    assert_eq!(o[1].status, "not_found");
    assert_eq!(net.simulated.len(), 1);
}

#[test]
fn manual_osc_commands_go_to_the_server_as_osc() {
    let rx = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    rx.set_read_timeout(Some(std::time::Duration::from_secs(2)))
        .unwrap();
    let mut s = srv("o", "osc", rx.local_addr().unwrap().port());
    s.elements =
        r#"[{"kind":"command","uuid":"/scene/1/go","label":"Scene 1","on_args":["1"]}]"#.into();
    let mut net = ServerNet::new();
    net.set_on("o", true);
    let it = Item {
        server: "o".into(),
        element: ElementRef {
            kind: ElementKind::Command,
            uuid: "/scene/1/go".into(),
            label: "Scene 1".into(),
            parent: String::new(),
        },
        action: Action::On,
    };
    let o = net.run(&[s], &[it]);
    assert_eq!(o[0].status, "sent", "{}", o[0].message);
    let mut buf = [0u8; 64];
    let n = rx.recv(&mut buf).unwrap();
    assert!(buf[..n].starts_with(b"/scene/1/go\0"));
}

#[test]
fn ledger_keeps_sent_apart_from_acknowledged() {
    use cablepath_showctl::command::CommandState;
    let (port, _log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_context(7, 1000);

    // Off: nothing sent, Failed with a reason.
    net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::On)],
    );
    let r = &net.ledger().records()[0];
    assert_eq!((r.cue_id, r.state), (7, CommandState::Failed));
    assert!(r.reason.as_deref().is_some_and(|s| !s.is_empty()));

    // On: an HTTP 2xx answer is the only thing that confirms.
    net.set_on("r", true);
    net.set_context(7, 2000);
    let o = net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::On)],
    );
    assert_eq!(o[0].status, "sent", "{}", o[0].message);
    let r = &net.ledger().records()[1];
    assert_eq!(r.state, CommandState::Acknowledged);
    assert_eq!(r.at_ms, 2000);
}

#[test]
fn simulation_commands_stay_sent_never_confirmed() {
    use cablepath_showctl::command::CommandState;
    let mut net = ServerNet::new();
    let mut m = srv("m", "simulation", 0);
    m.host = String::new();
    m.elements = r#"[{"kind":"clip","uuid":"c1","label":"Demo"}]"#.into();
    let servers = [m];
    net.set_on("m", true);
    let o = net.run(
        &servers,
        &[
            clip("m", "c1", "Demo", "", Action::On),
            clip("m", "c2", "Lost", "", Action::On),
        ],
    );
    assert_eq!(o[0].status, "simulated", "{}", o[0].message);
    assert_eq!(o[1].status, "not_found");
    assert_eq!(net.ledger().records()[1].state, CommandState::Failed);
    let r = &net.ledger().records()[0];
    assert_eq!(r.state, CommandState::Sent);
    assert!(!r.can_acknowledge);
}

#[test]
fn ledger_rows_for_the_screen_list_newest_first_and_only_acknowledged_is_confirmed() {
    let (port, _log) = resolume();
    let mut net = ServerNet::new();
    let servers = [srv("r", "resolume", port)];
    net.set_context(7, 1000);
    net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::On)],
    );
    net.set_on("r", true);
    net.set_context(7, 2000);
    net.run(
        &servers,
        &[clip("r", "3001", "Ocean v2", "Fond", Action::On)],
    );
    let rows = net.ledger_rows();
    assert_eq!(rows.len(), 2);
    // newest first
    assert_eq!((rows[0].state.as_str(), rows[0].confirmed), ("acknowledged", true));
    assert_eq!((rows[1].state.as_str(), rows[1].confirmed), ("failed", false));
    assert!(rows[1].reason.as_deref().is_some_and(|s| !s.is_empty()));
    assert_eq!(rows[0].cue_id, 7);
}
