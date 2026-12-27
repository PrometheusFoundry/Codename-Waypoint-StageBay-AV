//! Reading Art-Net and sACN from the network (ADR-0019, lighting input). The
//! inverse of `dmx`. Malformed packets give `None`, never a panic.
//! UNVERIFIED against real equipment.

/// One universe frame as heard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard<'a> {
    pub universe: u16,
    /// sACN only.
    pub priority: Option<u8>,
    /// sACN source name; empty for Art-Net.
    pub source: String,
    pub data: &'a [u8],
}

fn text(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim().to_owned()
}

/// Art-Net OpDmx.
pub fn parse_artnet_dmx(b: &[u8]) -> Option<Heard<'_>> {
    if b.get(..8)? != b"Art-Net\0" || b.get(8..10)? != 0x5000u16.to_le_bytes() {
        return None;
    }
    let universe = u16::from(*b.get(14)?) | (u16::from(*b.get(15)? & 127) << 8);
    let n = usize::from(u16::from_be_bytes([*b.get(16)?, *b.get(17)?]));
    if n == 0 || n > 512 {
        return None;
    }
    Some(Heard {
        universe,
        priority: None,
        source: String::new(),
        data: b.get(18..18 + n)?,
    })
}

/// E1.31 data packet with the null start code. Preview data, stream
/// terminated and synchronization packets are not levels, so they give `None`.
pub fn parse_sacn(b: &[u8]) -> Option<Heard<'_>> {
    if b.get(4..16)? != b"ASC-E1.17\0\0\0"
        || b.get(18..22)? != 4u32.to_be_bytes()
        || b.get(40..44)? != 2u32.to_be_bytes()
        || *b.get(117)? != 2
        || *b.get(125)? != 0
        || *b.get(112)? & 0xC0 != 0
    {
        return None;
    }
    let count = usize::from(u16::from_be_bytes([*b.get(123)?, *b.get(124)?]));
    if count == 0 || count > 513 {
        return None;
    }
    Some(Heard {
        universe: u16::from_be_bytes([*b.get(113)?, *b.get(114)?]),
        priority: Some(*b.get(108)?),
        source: text(b.get(44..108)?),
        data: b.get(126..125 + count)?,
    })
}

/// ArtPoll: asks every Art-Net node to describe itself. It carries no levels.
pub fn artpoll_packet() -> Vec<u8> {
    let mut b = b"Art-Net\0".to_vec();
    b.extend_from_slice(&0x2000u16.to_le_bytes());
    b.extend_from_slice(&[0, 14, 0, 0]);
    b
}

/// The names in an ArtPollReply: (short name, long name).
pub fn parse_artpoll_reply(b: &[u8]) -> Option<(String, String)> {
    if b.get(..8)? != b"Art-Net\0" || b.get(8..10)? != 0x2100u16.to_le_bytes() {
        return None;
    }
    Some((text(b.get(26..44)?), text(b.get(44..108)?)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::{artnet_packet, sacn_packet};

    #[test]
    fn reads_back_what_the_sender_builds() {
        let p = artnet_packet(0x0123, 1, &[10, 20, 30, 40]);
        let h = parse_artnet_dmx(&p).unwrap();
        assert_eq!((h.universe, h.data), (0x0123, &[10, 20, 30, 40][..]));
        let p = sacn_packet(7, 1, [1; 16], "Desk", 100, &[5, 6, 7]);
        let h = parse_sacn(&p).unwrap();
        assert_eq!(h.universe, 7);
        assert_eq!(h.priority, Some(100));
        assert_eq!(h.source, "Desk");
        assert_eq!(h.data, &[5, 6, 7]);
    }

    #[test]
    fn preview_and_terminated_streams_are_not_levels() {
        for flag in [0x80u8, 0x40] {
            let mut p = sacn_packet(1, 1, [0; 16], "x", 100, &[1]);
            p[112] = flag;
            assert!(parse_sacn(&p).is_none());
        }
    }

    #[test]
    fn truncated_packets_never_panic() {
        let a = artnet_packet(1, 1, &[1; 512]);
        let s = sacn_packet(1, 1, [0; 16], "x", 100, &[1; 512]);
        for n in 0..s.len() {
            let _ = parse_sacn(&s[..n]);
            let _ = parse_artnet_dmx(&a[..n.min(a.len())]);
            let _ = parse_artpoll_reply(&s[..n]);
        }
        assert!(parse_artnet_dmx(&[0; 40]).is_none());
    }

    #[test]
    fn poll_reply_names() {
        let mut r = vec![0u8; 239];
        r[..8].copy_from_slice(b"Art-Net\0");
        r[8..10].copy_from_slice(&0x2100u16.to_le_bytes());
        r[26..30].copy_from_slice(b"Node");
        r[44..53].copy_from_slice(b"Stage box");
        assert_eq!(
            parse_artpoll_reply(&r),
            Some(("Node".into(), "Stage box".into()))
        );
        assert_eq!(&artpoll_packet()[8..10], &[0, 0x20]);
    }
}
