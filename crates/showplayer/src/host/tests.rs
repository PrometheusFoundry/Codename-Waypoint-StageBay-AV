use super::*;
use crate::platform::{Cover, Display, Part, Picture};
use crate::testing::temp;

#[derive(Default)]
struct Seen {
    placed: Vec<(String, Placement)>,
    closed: bool,
    answer: usize,
    pick: Vec<PathBuf>,
    outputs: Vec<(String, Display)>,
    own: String,
    patch: Option<Value>,
    did: Vec<String>,
}
#[derive(Clone, Default)]
struct Fake(Arc<Mutex<Seen>>);

fn display(id: &str, primary: bool) -> Display {
    Display {
        id: id.into(),
        label: String::new(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale: 1.0,
        primary,
    }
}

impl Platform for Fake {
    fn displays(&self) -> Vec<Display> {
        vec![display("A", true), display("B", false)]
    }
    fn expect_window(&self, _: &str) {}
    fn place_window(&self, name: &str, _: Option<&str>, to: Placement) -> bool {
        lock(&self.0).placed.push((name.into(), to));
        true
    }
    fn close_window(&self, name: &str) {
        lock(&self.0).did.push(format!("close {name}"));
    }
    fn outputs(&self) -> (Vec<(String, Display)>, Option<String>) {
        let s = lock(&self.0);
        (s.outputs.clone(), Some(s.own.clone()))
    }
    fn cover(&self, why: Cover, on: &[Display]) {
        let ids: Vec<_> = on.iter().map(|d| d.id.as_str()).collect();
        lock(&self.0).did.push(format!("{why:?} {ids:?}"));
    }
    fn reload(&self, part: Part) {
        lock(&self.0).did.push(format!("reload {part:?}"));
    }
    fn patch(&self) -> Option<Value> {
        lock(&self.0).patch.clone()
    }
    fn end_playback(&self) {
        lock(&self.0).did.push("end playback".into());
    }
    fn picture(&self, window: &str, _: u32) -> Option<Picture> {
        (window == "out:main").then(|| Picture {
            width: 2,
            height: 1,
            rgba: vec![7; 8],
        })
    }
    fn pick_files(&self, _: &str, _: &[FileFilter], _: bool) -> Vec<PathBuf> {
        lock(&self.0).pick.clone()
    }
    fn pick_folder(&self, _: &str) -> Option<PathBuf> {
        None
    }
    fn save_file(&self, _: &str, name: &str, _: &FileFilter) -> Option<PathBuf> {
        let name = Path::new(name).file_name()?.to_string_lossy().into_owned();
        lock(&self.0).did.push(format!("save as {name}"));
        lock(&self.0).pick.first().cloned()
    }
    fn confirm(&self, _: &str, _: &str, _: &[String]) -> usize {
        lock(&self.0).answer
    }
    fn message(&self, _: &str, _: &str, _: bool) {}
    fn open_path(&self, _: &Path) {}
    fn reveal(&self, _: &Path) {}
    fn keep_awake(&self, _: bool) {}
    fn toggle_fullscreen(&self) {}
    fn request_quit(&self) {}
    fn close_confirmed(&self) {
        lock(&self.0).closed = true;
    }
}

fn host(name: &str) -> (Arc<Host>, Fake, PathBuf) {
    let (d, f) = (temp(name), Fake::default());
    // OSC off: tests must not fight over the port.
    fs::write(
        d.join("prefs.json"),
        json!({ "osc": { "enabled": false, "port": 53100 } }).to_string(),
    )
    .unwrap();
    (
        Host::new(
            d.clone(),
            None,
            Tools::default(),
            Default::default(),
            Box::new(f.clone()),
        ),
        f,
        d,
    )
}
fn call(h: &Host, op: &str, args: Value) -> Value {
    let r = h.handle(&Request {
        method: "POST",
        path: &format!("/__rpc/{op}"),
        query: "",
        range: None,
        body: args.to_string().as_bytes(),
    });
    assert_eq!(r.status, 200, "{op}: {}", String::from_utf8_lossy(&r.body));
    serde_json::from_slice(&r.body).unwrap()
}
fn events(h: &Host, role: Role) -> Vec<Value> {
    h.events.poll(role, 0, Duration::ZERO)["events"]
        .as_array()
        .unwrap()
        .clone()
}

#[test]
fn every_call_the_bridge_makes_is_answered() {
    let (h, _, _) = host("calls");
    let bridge = include_str!("../../host/bridge.js");
    let mut n = 0;
    for start in ["inv('", "say('", "call('", "post('", "tell('"] {
        for part in bridge.split(start).skip(1) {
            let op = part.split('\'').next().unwrap();
            if let Err(e) = h.call(op, vec![]) {
                assert!(!e.starts_with("unknown call"), "{e}");
            }
            n += 1;
        }
    }
    assert!(n > 60, "{n}");
    assert!(h.call("nope", vec![]).is_err());
}

#[test]
fn media_is_served_in_parts() {
    let (h, _, d) = host("media");
    let f = d.join("é clip.mp4");
    fs::write(&f, b"0123456789").unwrap();
    let get = |range| {
        h.handle(&Request {
            method: "GET",
            path: "/__media",
            query: &format!(
                "p={}",
                f.to_string_lossy()
                    .replace(' ', "%20")
                    .replace('é', "%C3%A9")
            ),
            range,
            body: &[],
        })
    };
    let header = |r: &Reply, k: &str| {
        r.headers
            .iter()
            .find(|(n, _)| *n == k)
            .map(|(_, v)| v.clone())
    };
    let r = get(Some("bytes=2-5"));
    assert_eq!((r.status, &r.body[..]), (206, &b"2345"[..]));
    assert_eq!(header(&r, "Content-Range").unwrap(), "bytes 2-5/10");
    assert_eq!(header(&r, "Content-Type").unwrap(), "video/mp4");
    assert_eq!(get(Some("bytes=7-")).body, b"789");
    assert_eq!(get(Some("bytes=-2")).body, b"89");
    assert_eq!(get(Some("bytes=10-")).status, 416);
    assert_eq!((get(None).status, get(None).body.len()), (200, 10));
    assert_eq!(
        h.handle(&Request {
            method: "GET",
            path: "/__media",
            query: "p=",
            range: None,
            body: &[]
        })
        .status,
        404
    );
}

#[test]
fn outputs_never_cover_the_operator_by_accident() {
    let (h, f, _) = host("place");
    let place = |id: &str, mode: &str, keep: bool| {
        call(
            &h,
            "output:place",
            json!([{ "frameName": "out:main", "mode": mode, "displayId": id, "keepIfMissing": keep }]),
        )
    };
    place("B", "fullscreen", false);
    place("gone", "fullscreen", false);
    assert_eq!(place("gone", "fullscreen", true), "missing");
    let placed: Vec<Placement> = lock(&f.0).placed.iter().map(|p| p.1.clone()).collect();
    assert_eq!(
        placed,
        [
            Placement::Fullscreen {
                display: display("B", false),
                on_top: true
            },
            Placement::Window {
                display: display("A", true)
            },
            Placement::Hide,
        ]
    );
}

#[test]
fn shows_save_open_and_become_recent() {
    let (h, f, d) = host("show");
    lock(&f.0).pick = vec![d.join("tour")];
    let file = call(
        &h,
        "show:save",
        json!([{ "file": null, "data": { "name": "T", "cues": [] } }]),
    );
    assert!(file.as_str().unwrap().ends_with("tour.stagebay-media"));
    assert_eq!(call(&h, "show:open", json!([file]))["data"]["name"], "T");
    assert_eq!(call(&h, "prefs:get", json!([]))["recent"], json!([file]));
    assert_eq!(
        call(&h, "menu:get", json!([]))[0]["submenu"][2]["submenu"][0]["label"],
        file
    );
    fs::write(d.join("bad.showplayer"), "{").unwrap();
    assert!(
        call(
            &h,
            "show:open",
            json!([d.join("bad.showplayer").to_string_lossy()])
        )
        .is_null()
    );
}

#[test]
fn an_older_recovery_copy_is_kept() {
    let (h, _, d) = host("recovery");
    fs::write(d.join("recovery.showplayer"), "{\"data\":1}").unwrap();
    assert_eq!(call(&h, "recovery:get", json!([]))["data"], 1);
    call(&h, "recovery:put", json!([{ "data": 2 }]));
    call(&h, "recovery:put", json!([{ "data": 3 }]));
    assert_eq!(call(&h, "recovery:get", json!([]))["data"], 3);
    let kept = fs::read_dir(&d)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("recovery-"))
        .count();
    assert_eq!(kept, 1);
}

#[test]
fn closing_waits_for_the_page_and_never_forever() {
    let (h, f, _) = host("close");
    assert!(h.may_close(), "no page open");
    h.events.poll(Role::Ui, -1, Duration::ZERO);
    assert!(!h.may_close());
    assert_eq!(events(&h, Role::Ui)[0][0], "app:request-close");
    call(&h, "app:close-seen", json!([]));
    // Cancelled in the dialog; a later close asks again.
    assert!(!h.may_close());
    assert!(!lock(&f.0).closed);
    lock(&h.closing).asked = Instant::now().checked_sub(CLOSE_GRACE * 2);
    h.events.poll(Role::Ui, 0, Duration::ZERO);
    assert!(h.may_close(), "asked, never answered");
    call(&h, "app:close-confirmed", json!([]));
    assert!(lock(&f.0).closed);
}

#[test]
fn batches_keep_order_and_carry_errors() {
    let (h, _, _) = host("batch");
    let r = call(
        &h,
        "batch",
        json!([[["net:get", []], ["nope", []], ["dmx:send", [{}]]]]),
    );
    assert_eq!(r[0]["allowPublic"], false);
    assert!(r[1]["error"].is_string() && r[2]["error"].is_string());
}

#[test]
fn osc_reaches_the_playback_page() {
    let (h, _, _) = host("osc");
    let free = UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    call(
        &h,
        "prefs:set-osc",
        json!([{ "enabled": true, "port": free, "bindAddress": "127.0.0.1", "allowWrite": true }]),
    );
    assert_eq!(events(&h, Role::Ui).last().unwrap()[1][0]["running"], true);
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .send_to(&osc::encode("/go", &[]), ("127.0.0.1", free))
        .unwrap();
    let e = h.events.poll(Role::Playback, 0, Duration::from_secs(5));
    assert_eq!(e["events"][0][1][0]["address"], "/go");
    assert_eq!(e["events"][0][1][0]["write"], true);
    call(&h, "prefs:set-osc", json!([{ "enabled": false }]));
    assert!(
        UdpSocket::bind(("127.0.0.1", free)).is_ok(),
        "the port is free again"
    );
}

#[test]
fn a_drop_waits_for_its_paths() {
    let (h, _, _) = host("drop");
    let late = h.clone();
    let t = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        late.dropped("other", vec!["x".into()]);
        late.dropped("d1", vec!["C:\\a.mp4".into()]);
    });
    assert_eq!(call(&h, "drop:paths", json!(["d1"])), json!(["C:\\a.mp4"]));
    t.join().unwrap();
}

#[test]
fn font_names() {
    let reg = "\r\nHKEY\r\n    Arial Bold (TrueType)    REG_SZ    a.ttf\r\n    Arial (TrueType)    REG_SZ    b.ttf\r\n    Cambria & Cambria Math (TrueType)    REG_SZ    c.ttc\r\n    8514oem    REG_SZ    x.fon\r\n";
    assert_eq!(font_families(reg), ["Arial", "Cambria", "Cambria Math"]);
}

fn with_outputs(f: &Fake) {
    let mut s = lock(&f.0);
    s.own = "C".into();
    s.outputs = [
        ("out:a", "A"),
        ("out:b", "B"),
        ("out:b2", "B"),
        ("out:c", "C"),
    ]
    .map(|(n, d)| (n.to_string(), display(d, d == "A")))
    .to_vec();
}
fn did(f: &Fake) -> Vec<String> {
    std::mem::take(&mut lock(&f.0).did)
}

#[test]
fn the_blackout_key_covers_outputs_but_never_the_operator() {
    let (h, f, _) = host("blackout");
    h.blackout_key();
    assert_eq!(did(&f), ["Blackout []"], "no output: nothing to cover");
    with_outputs(&f);
    h.blackout_key();
    assert_eq!(did(&f), ["Blackout [\"B\"]"]);
    h.blackout_key();
    assert_eq!(did(&f), ["Blackout []"]);
}

#[test]
fn a_playback_crash_covers_then_closes_then_reloads() {
    let (h, f, _) = host("crash");
    with_outputs(&f);
    h.lost(Part::Playback, "crashed");
    assert_eq!(
        did(&f),
        [
            "Crash [\"B\"]",
            "close out:a",
            "close out:b",
            "close out:b2",
            "close out:c",
            "reload Playback"
        ]
    );
    assert_eq!(
        events(&h, Role::Ui),
        [json!(["pb:health", [{ "level": "crashed", "reason": "crashed" }]])]
    );
    call(&h, "outputs:restored", json!([]));
    call(&h, "outputs:restored", json!([]));
    assert_eq!(did(&f), ["Crash []"], "lifted once");
    // The operator screen alone: the show goes on.
    h.lost(Part::Ui, "crashed");
    assert_eq!(did(&f), ["reload Ui"]);
    h.lost(Part::Playback, "crashed");
    did(&f);
    h.lost(Part::Playback, "crashed");
    assert!(!did(&f).iter().any(|d| d.starts_with("reload")), "4th time");
    h.blackout_key();
    assert_eq!(did(&f)[0], "Crash []", "the key frees the outputs");
}

#[test]
fn a_silent_playback_page_is_reported_and_restarted_only_if_asked() {
    let (h, f, _) = host("frozen");
    let later = |s| Instant::now() + Duration::from_secs(s);
    h.look(later(100));
    assert!(events(&h, Role::Ui).is_empty(), "not loaded yet");
    call(&h, "page:ready", json!(["pb"]));
    h.look(later(4));
    h.look(later(500));
    call(&h, "pb:beat", json!([]));
    h.look(later(0));
    let said: Vec<_> = events(&h, Role::Ui)
        .iter()
        .map(|e| e[1][0]["level"].clone())
        .collect();
    assert_eq!(said, ["frozen", "ok"]);
    assert!(did(&f).is_empty());
    h.change_prefs(|p| p["watchdog"]["restartSecs"] = json!(10));
    h.look(later(11));
    assert_eq!(did(&f), ["end playback"]);
}

#[test]
fn the_preview_gets_a_small_picture() {
    let (h, f, _) = host("picture");
    assert_eq!(
        call(&h, "output:source-id", json!(["out:main"])),
        "out:main"
    );
    assert_eq!(call(&h, "output:source-id", json!(["out:x"])), Value::Null);
    let picture = || {
        h.handle(&Request {
            method: "GET",
            path: "/__picture",
            query: "w=out%3Amain",
            range: None,
            body: b"",
        })
        .body
    };
    let shown = [2, 0, 0, 0, 1, 0, 0, 0, 7, 7, 7, 7, 7, 7, 7, 7];
    assert_eq!(picture(), shown);
    lock(&f.0).outputs = vec![("out:main".into(), display("B", false))];
    h.blackout_key();
    assert_eq!(
        picture()[8..],
        [0, 0, 0, 7, 0, 0, 0, 7],
        "black, as outside"
    );
    h.blackout_key();
    assert_eq!(picture(), shown);
}

#[test]
fn the_name_of_the_show_file_outlives_one_operator_screen() {
    let (h, _, _) = host("showfile");
    call(&h, "show:file-is", json!(["C:\\a.stagebay-media"]));
    assert_eq!(call(&h, "show:file-was", json!([])), "C:\\a.stagebay-media");
    assert_eq!(call(&h, "show:file-was", json!([])), Value::Null, "once");
    call(&h, "show:file-is", json!(["b"]));
    call(&h, "show:file-is", json!([null]));
    assert_eq!(call(&h, "show:file-was", json!([])), Value::Null);
}

/// The pretend helper that `cargo test` builds beside this test.
fn helper(d: &Path) -> Option<PathBuf> {
    let exe = std::env::consts::EXE_SUFFIX;
    let me = std::env::current_exe().unwrap();
    let built = me
        .parent()?
        .parent()?
        .join("examples")
        .join(format!("pretend-vsthost{exe}"));
    if !built.is_file() {
        eprintln!("SKIPPED: build the example pretend-vsthost first");
        return None;
    }
    let dir = d.join("vst");
    fs::create_dir_all(&dir).unwrap();
    fs::copy(built, dir.join(format!("sp-vsthost{exe}"))).unwrap();
    Some(dir)
}

#[test]
fn plug_ins_are_found_loaded_and_process_sound_and_a_crash_is_survived() {
    let d = temp("vst");
    let Some(dir) = helper(&d) else { return };
    let plugins = d.join("plugins");
    fs::create_dir_all(plugins.join("sub/Half.vst3")).unwrap();
    fs::create_dir_all(plugins.join("again")).unwrap();
    fs::write(plugins.join("again/half.VST3"), "").unwrap();
    fs::write(plugins.join("broken.vst3"), "").unwrap();
    fs::write(
        d.join("prefs.json"),
        json!({ "osc": { "enabled": false } }).to_string(),
    )
    .unwrap();
    let tools = Tools {
        vst: vec![dir],
        vst_plugins: vec![plugins],
        ..Tools::default()
    };
    let h = Host::new(
        d.clone(),
        None,
        tools,
        Default::default(),
        Box::new(Fake::default()),
    );

    let r = call(&h, "vst:scan", json!([]));
    assert_eq!((&r["files"], &r["failed"]), (&json!(3), &json!(1)), "{r}");
    assert_eq!(r["plugins"].as_array().unwrap().len(), 1, "same one twice");
    let s = call(&h, "vst:status", json!([]));
    assert_eq!(
        (&s["available"], &s["running"]),
        (&json!(true), &json!(false))
    );
    assert_eq!(s["plugins"][0]["name"], "Half");

    let ok = call(&h, "vst:cmd", json!([{ "cmd": "load", "chain": "cue-1" }]));
    assert_eq!((&ok["ok"], &ok["num"]), (&json!(true), &json!(1)));
    let port = call(&h, "vst:open-port", json!(["cue-1"]));
    let sound = |n: usize| {
        let body: Vec<u8> = (0..n * 512).flat_map(|_| 0.5f32.to_le_bytes()).collect();
        h.handle(&Request {
            method: "POST",
            path: "/__vst",
            query: &format!("port={port}"),
            range: None,
            body: &body,
        })
    };
    // Late blocks may come with the next answer, but none is lost.
    let mut back = sound(3).body;
    while back.len() < 3 * 2048 {
        back.extend(sound(0).body);
    }
    assert_eq!(back.len(), 3 * 2048);
    assert!(back.chunks(4).all(|s| s == 0.25f32.to_le_bytes()));

    // The same over the link, which the window's own thread has no part in.
    let link = call(&h, "vst:link", json!([]));
    #[allow(clippy::result_large_err)] // the library's type
    let connect = |path: String, origin: &'static str| {
        use tungstenite::client::IntoClientRequest;
        let mut r = path.into_client_request().unwrap();
        r.headers_mut().insert(
            "Origin",
            tungstenite::http::HeaderValue::from_static(origin),
        );
        let s = std::net::TcpStream::connect(r.uri().authority().unwrap().as_str()).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        tungstenite::client(r, s).map(|c| c.0)
    };
    let (link, page) = (
        link.as_str().unwrap(),
        "http://stagebay-media-engine.localhost",
    );
    let port = call(&h, "vst:open-port", json!(["cue-1"]));
    assert!(connect(format!("{link}{port}"), "https://example.com").is_err());
    assert!(connect(format!("{link}999"), page).is_ok_and(|mut c| c.read().is_err()));
    let door = link.rsplitn(3, '/').last().unwrap();
    assert!(
        connect(format!("{door}/0123/{port}"), page).is_err(),
        "no key"
    );
    let mut c = connect(format!("{link}{port}"), page).unwrap();
    let mut back = Vec::new();
    for _ in 0..3 {
        let b: Vec<u8> = (0..512).flat_map(|_| 0.5f32.to_le_bytes()).collect();
        c.send(tungstenite::Message::binary(b)).unwrap();
        back.extend(c.read().unwrap().into_data());
    }
    assert_eq!(back.len(), 3 * 2048);
    assert!(back.chunks(4).all(|s| s == 0.25f32.to_le_bytes()));

    let r = call(&h, "vst:cmd", json!([{ "cmd": "crash" }]));
    assert_eq!(r["error"], "VST host exited");
    assert_eq!(sound(1).status, 404, "the page falls back to dry sound");
    assert!(c.read().is_err(), "the link ends with the helper");
    let ev = json!(["vst:event", [{ "ev": "host-exit", "reason": "(exit code 3)" }]]);
    std::thread::sleep(Duration::from_millis(200));
    for role in [Role::Ui, Role::Playback] {
        assert!(events(&h, role).contains(&ev));
    }
    let r = call(&h, "vst:cmd", json!([{ "cmd": "load", "chain": "cue-1" }]));
    assert_eq!(r["ok"], true, "started again on next use");
}

#[test]
fn light_cues_know_the_open_projects_fixtures() {
    let (h, f, _d) = host("patch");
    assert_eq!(call(&h, "patch:get", json!([])), json!([]));
    let lamp = json!([{ "name": "Front Wash", "address": 1 }]);
    lock(&f.0).patch = Some(lamp.clone());
    h.read_patch();
    assert_eq!(call(&h, "patch:get", json!([])), lamp);
    // The project is busy: a show must not lose its lamps for that.
    lock(&f.0).patch = None;
    h.read_patch();
    assert_eq!(call(&h, "patch:get", json!([])), lamp);
    lock(&f.0).patch = Some(json!([]));
    h.read_patch();
    assert_eq!(call(&h, "patch:get", json!([])), json!([]));
}

#[test]
fn light_cues_and_the_cues_page_leave_as_one_source() {
    use cablepath_showctl::{Protocol, wire::*};
    let l = UdpSocket::bind("127.0.0.1:0").unwrap();
    l.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let wire = Shared::default();
    lock(&wire).redirect = l.local_addr().ok();
    let d = temp("wire");
    fs::write(
        d.join("prefs.json"),
        json!({ "osc": { "enabled": false } }).to_string(),
    )
    .unwrap();
    let h = Host::new(
        d,
        None,
        Tools::default(),
        wire.clone(),
        Box::new(Fake::default()),
    );
    let cues = Send {
        protocol: Protocol::Sacn,
        universe: 1,
        to: "239.255.0.1:5568".parse().unwrap(),
        priority: 100,
        data: &[200, 0],
    };
    lock(&wire).send(Part::Cues, &cues).unwrap();
    let f = json!({ "protocol": "sacn", "universe": 1, "host": "", "data": [0, 90] });
    assert_eq!(call(&h, "dmx:send", json!([f])), json!({ "ok": true }));
    let mut b = [[0u8; 600]; 2];
    let n = b.each_mut().map(|b| l.recv(b).unwrap());
    assert_eq!(&b[1][126..n[1]], [200, 90]);
    assert_eq!(b[0][22..38], b[1][22..38]);
    assert_eq!((b[0][111], b[1][111]), (1, 2));
}

#[test]
fn a_flashback_show_opens_and_save_as_makes_it_ours() {
    let (h, f, d) = host("old-show");
    let old = d.join("Gala.v2.showplayer");
    fs::write(&old, "{\"name\":\"G\",\"cues\":[]}").unwrap();
    let data = call(&h, "show:open", json!([old]))["data"].clone();
    // A plain save stays in the old file, so Flashback can still open it.
    let save = |to_new: bool| json!([{ "file": old, "saveAs": to_new, "data": data }]);
    assert_eq!(call(&h, "show:save", save(false)), json!(old));
    lock(&f.0).pick = vec![d.join("Gala.v3")];
    let new = call(&h, "show:save", save(true));
    assert_eq!(new, json!(d.join("Gala.v3.stagebay-media")));
    assert!(
        lock(&f.0)
            .did
            .contains(&"save as Gala.v2.stagebay-media".into())
    );
    assert!(is_show(&old) && is_show(Path::new("A.STAGEBAY-MEDIA")) && !is_show(&d));
}

#[test]
fn a_double_clicked_show_waits_for_the_page() {
    let (h, _f, _d) = host("asked");
    let heard = |after| {
        let v = h.events.poll(Role::Ui, after, Duration::ZERO);
        let files = v["events"].as_array().unwrap().iter();
        let of = |e: &&Value| e[0] == "show:asked";
        (
            v["seq"].as_i64().unwrap(),
            files
                .filter(of)
                .map(|e| e[1][0].clone())
                .collect::<Vec<_>>(),
        )
    };
    let (at, _) = heard(-1);
    h.open_show(Path::new("a"));
    assert!(heard(at).1.is_empty());
    call(&h, "page:ready", json!(["ui"]));
    let (at, got) = heard(at);
    assert_eq!(got, ["a"]);
    h.open_show(Path::new("b"));
    assert_eq!(heard(at).1, ["b"]);
}

#[test]
fn media_door_serves_media_and_picked_files_only() {
    let (h, _f, d) = host("media-door");
    let clip = d.join("clip.MP4");
    let note = d.join("notes.txt");
    let odd = d.join("footage.xyz");
    for p in [&clip, &note, &odd] {
        fs::write(p, b"data").unwrap();
    }
    let path = |p: &PathBuf| p.to_string_lossy().to_string();
    assert_eq!(
        h.media(&path(&clip), None).status,
        200,
        "media extension, any case"
    );
    assert_eq!(
        h.media(&path(&note), None).status,
        403,
        "a document is refused"
    );
    assert_eq!(
        h.media(&path(&odd), None).status,
        403,
        "an unknown extension is refused"
    );
    // A file the operator drops (or picks in a dialog) is served whatever its name.
    h.dropped("d1", vec![path(&odd)]);
    assert_eq!(h.media(&path(&odd), None).status, 200);
    assert_eq!(h.media(&path(&note), None).status, 403, "still refused");
}
