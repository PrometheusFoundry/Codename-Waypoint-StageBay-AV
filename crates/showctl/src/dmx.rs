//! Art-Net (OpDmx) and sACN (E1.31) packets. Layouts follow the public
//! specifications; UNVERIFIED against real equipment.

pub const ARTNET_PORT: u16 = 6454;
pub const SACN_PORT: u16 = 5568;

/// "Art-Net\0", OpDmx 0x5000 (low byte first), protocol 14, sequence, physical,
/// SubUni, Net, length (high byte first, even), data.
pub fn artnet_packet(universe: u16, seq: u8, data: &[u8]) -> Vec<u8> {
    let n = data.len() + (data.len() & 1);
    let mut b = vec![0u8; 18 + n];
    b[..8].copy_from_slice(b"Art-Net\0");
    b[8..10].copy_from_slice(&0x5000u16.to_le_bytes());
    b[10..12].copy_from_slice(&14u16.to_be_bytes());
    b[12] = seq;
    b[14] = (universe & 255) as u8;
    b[15] = ((universe >> 8) & 127) as u8;
    b[16..18].copy_from_slice(&(n as u16).to_be_bytes());
    b[18..18 + data.len()].copy_from_slice(data);
    b
}

/// E1.31: root layer, framing layer (source name, priority, sequence,
/// universe), DMP layer (start code 0, then the slots).
pub fn sacn_packet(
    universe: u16,
    seq: u8,
    cid: [u8; 16],
    name: &str,
    priority: u8,
    data: &[u8],
) -> Vec<u8> {
    let cnt = data.len() + 1;
    let mut b = vec![0u8; 125 + cnt];
    let len = b.len();
    b[0..2].copy_from_slice(&0x0010u16.to_be_bytes());
    b[4..16].copy_from_slice(b"ASC-E1.17\0\0\0");
    b[16..18].copy_from_slice(&(0x7000 | (len - 16) as u16).to_be_bytes());
    b[18..22].copy_from_slice(&4u32.to_be_bytes());
    b[22..38].copy_from_slice(&cid);
    b[38..40].copy_from_slice(&(0x7000 | (len - 38) as u16).to_be_bytes());
    b[40..44].copy_from_slice(&2u32.to_be_bytes());
    let nb = name.as_bytes();
    let take = nb.len().min(63);
    b[44..44 + take].copy_from_slice(&nb[..take]);
    b[108] = priority.min(200);
    b[111] = seq;
    b[113..115].copy_from_slice(&universe.to_be_bytes());
    b[115..117].copy_from_slice(&(0x7000 | (len - 115) as u16).to_be_bytes());
    b[117] = 2;
    b[118] = 0xa1;
    b[121..123].copy_from_slice(&1u16.to_be_bytes());
    b[123..125].copy_from_slice(&(cnt as u16).to_be_bytes());
    b[126..].copy_from_slice(data);
    b
}

/// The sACN multicast address of a universe.
pub fn sacn_multicast(universe: u16) -> String {
    format!("239.255.{}.{}", (universe >> 8) & 255, universe & 255)
}

/// Is this address on the local network (private, loopback, link-local,
/// broadcast, or the sACN multicast block)? Show-control lighting data never
/// leaves the building: anything else is refused.
pub fn is_local(ip: std::net::Ipv4Addr) -> bool {
    let o = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || (o[0] == 239 && o[1] == 255)
}

/// What to put on the wire for one frame: destination and bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Datagram {
    pub addr: std::net::SocketAddrV4,
    pub bytes: Vec<u8>,
}

/// Build the datagram for a frame. An empty host means sACN multicast or
/// Art-Net broadcast. Only IPv4 literals on the local network are accepted;
/// host names are refused (no DNS lookups). French messages, shown to the user.
pub fn encode(
    spec: &crate::UniverseSpec,
    seq: u8,
    cid: [u8; 16],
    data: &[u8],
) -> Result<Datagram, String> {
    use crate::Protocol;
    let port = match spec.protocol {
        Protocol::ArtNet => ARTNET_PORT,
        Protocol::Sacn => SACN_PORT,
    };
    let ip: std::net::Ipv4Addr = if spec.host.trim().is_empty() {
        match spec.protocol {
            Protocol::ArtNet => std::net::Ipv4Addr::BROADCAST,
            Protocol::Sacn => sacn_multicast(spec.universe)
                .parse()
                .map_err(|_| "Univers sACN invalide.".to_string())?,
        }
    } else {
        spec.host.trim().parse().map_err(|_| {
            format!(
                "Adresse « {} » refusée : entrez une adresse IPv4 (pas de nom d'hôte).",
                spec.host
            )
        })?
    };
    if !is_local(ip) {
        return Err(format!(
            "Adresse {ip} refusée : l'éclairage ne sort que sur le réseau local."
        ));
    }
    let bytes = match spec.protocol {
        Protocol::ArtNet => artnet_packet(spec.universe, seq, data),
        Protocol::Sacn => sacn_packet(spec.universe, seq, cid, "StageBay", 100, data),
    };
    Ok(Datagram {
        addr: std::net::SocketAddrV4::new(ip, port),
        bytes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_defaults_and_guard() {
        use crate::{Protocol, UniverseSpec};
        let s = |p, h: &str| UniverseSpec {
            protocol: p,
            universe: 1,
            host: h.into(),
        };
        let a = encode(&s(Protocol::ArtNet, ""), 1, [0; 16], &[1, 2]).unwrap();
        assert_eq!(a.addr.to_string(), "255.255.255.255:6454");
        let c = encode(&s(Protocol::Sacn, ""), 1, [0; 16], &[1, 2]).unwrap();
        assert_eq!(c.addr.to_string(), "239.255.0.1:5568");
        let d = encode(&s(Protocol::ArtNet, " 192.168.1.20 "), 1, [0; 16], &[1]).unwrap();
        assert_eq!(d.addr.to_string(), "192.168.1.20:6454");
        assert!(encode(&s(Protocol::ArtNet, "8.8.8.8"), 0, [0; 16], &[1]).is_err());
        assert!(encode(&s(Protocol::Sacn, "example.com"), 0, [0; 16], &[1]).is_err());
        assert!(encode(&s(Protocol::ArtNet, "172.32.0.1"), 0, [0; 16], &[1]).is_err());
        assert!(encode(&s(Protocol::ArtNet, "172.16.0.1"), 0, [0; 16], &[1]).is_ok());
        assert!(encode(&s(Protocol::ArtNet, "127.0.0.1"), 0, [0; 16], &[1]).is_ok());
    }

    #[test]
    fn artnet_layout() {
        let p = artnet_packet(0x0102, 7, &[1, 2, 3]);
        assert_eq!(&p[..8], b"Art-Net\0");
        assert_eq!(&p[8..10], &[0x00, 0x50]);
        assert_eq!(&p[10..12], &[0, 14]);
        assert_eq!(p[12], 7);
        assert_eq!((p[14], p[15]), (2, 1));
        assert_eq!(&p[16..18], &[0, 4], "odd data is padded to even");
        assert_eq!(&p[18..], &[1, 2, 3, 0]);
    }

    #[test]
    fn sacn_layout() {
        let p = sacn_packet(1, 9, [0xAB; 16], "StageBay", 100, &[10, 20]);
        assert_eq!(p.len(), 125 + 3);
        assert_eq!(&p[4..13], b"ASC-E1.17");
        assert_eq!(
            u16::from_be_bytes([p[16], p[17]]),
            0x7000 | (p.len() - 16) as u16
        );
        assert_eq!(&p[22..38], &[0xAB; 16]);
        assert_eq!(&p[44..52], b"StageBay");
        assert_eq!((p[108], p[111]), (100, 9));
        assert_eq!(u16::from_be_bytes([p[113], p[114]]), 1);
        assert_eq!(u16::from_be_bytes([p[123], p[124]]), 3);
        assert_eq!(&p[125..], &[0, 10, 20], "start code 0 then slots");
    }

    #[test]
    fn sacn_priority_is_capped_and_name_cut() {
        let p = sacn_packet(5, 0, [0; 16], &"x".repeat(100), 255, &[1]);
        assert_eq!(p[108], 200);
        assert_eq!(p[44 + 62], b'x');
        assert_eq!(p[44 + 63], 0);
    }

    #[test]
    fn multicast_address() {
        assert_eq!(sacn_multicast(1), "239.255.0.1");
        assert_eq!(sacn_multicast(257), "239.255.1.1");
    }
}
