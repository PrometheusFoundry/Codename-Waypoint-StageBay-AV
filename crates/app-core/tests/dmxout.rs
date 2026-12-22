use cablepath_app_core::dmxout::DmxSender;
use cablepath_app_dto::FrameDto;
use std::net::{SocketAddrV4, UdpSocket};
use std::time::Duration;

fn frame(protocol: &str, host: &str, data: Vec<u8>) -> FrameDto {
    FrameDto {
        protocol: protocol.into(),
        universe: 3,
        host: host.into(),
        data,
    }
}

fn listener() -> (UdpSocket, SocketAddrV4) {
    let l = UdpSocket::bind("127.0.0.1:0").unwrap();
    l.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let addr = match l.local_addr().unwrap() {
        std::net::SocketAddr::V4(a) => a,
        _ => unreachable!(),
    };
    (l, addr)
}

#[test]
fn artnet_frame_arrives_with_rising_sequence() {
    let (l, addr) = listener();
    let mut s = DmxSender::new().unwrap();
    s.redirect_to(addr);
    assert_eq!(
        s.send(&[frame("artnet", "192.168.1.9", vec![9, 8])])
            .unwrap(),
        1
    );
    s.send(&[frame("artnet", "192.168.1.9", vec![9, 8])])
        .unwrap();
    let mut buf = [0u8; 600];
    let n = l.recv(&mut buf).unwrap();
    assert_eq!(&buf[..8], b"Art-Net\0");
    assert_eq!((buf[12], buf[14], &buf[18..n]), (1, 3, &[9u8, 8][..]));
    l.recv(&mut buf).unwrap();
    assert_eq!(buf[12], 2);
}

#[test]
fn sacn_frame_arrives_with_a_stable_source_id() {
    let (l, addr) = listener();
    let mut s = DmxSender::new().unwrap();
    s.redirect_to(addr);
    s.send(&[frame("sacn", "", vec![5, 6])]).unwrap();
    s.send(&[frame("sacn", "", vec![5, 7])]).unwrap();
    let (mut a, mut b) = ([0u8; 200], [0u8; 200]);
    let n = l.recv(&mut a).unwrap();
    l.recv(&mut b).unwrap();
    assert_eq!(&a[4..13], b"ASC-E1.17");
    assert_eq!(&a[22..38], &b[22..38], "same CID");
    assert_eq!((a[111], b[111]), (1, 2));
    assert_eq!(&a[125..n], &[0, 5, 6]);
}

#[test]
fn public_addresses_and_host_names_are_refused_before_sending() {
    let (l, addr) = listener();
    l.set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();
    let mut s = DmxSender::new().unwrap();
    s.redirect_to(addr);
    let e = s
        .send(&[frame("artnet", "8.8.8.8", vec![1, 2])])
        .unwrap_err();
    assert!(e.contains("réseau local"), "{e}");
    assert!(s.send(&[frame("sacn", "example.com", vec![1, 2])]).is_err());
    assert!(s.send(&[frame("midi", "", vec![1, 2])]).is_err());
    assert!(l.recv(&mut [0u8; 64]).is_err(), "nothing was sent");
}

#[test]
fn osc_message_reaches_a_local_listener_and_public_hosts_are_refused() {
    use cablepath_app_core::dmxout::OscSender;
    let l = UdpSocket::bind("127.0.0.1:0").unwrap();
    l.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let port = l.local_addr().unwrap().port();
    let s = OscSender::new().unwrap();
    s.send("", port, "/go", &[]).unwrap();
    let mut buf = [0u8; 64];
    let n = l.recv(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"/go\0,\0\0\0");
    assert!(s.send("8.8.8.8", port, "/go", &[]).is_err());
    assert!(s.send("255.255.255.255", port, "/go", &[]).is_err());
    assert!(s.send("host.local", port, "/go", &[]).is_err());
    assert!(s.send("", port, "go", &[]).is_err());
}
