//! OSC 1.0 decoding and Flashback's `/showplayer/...` feedback (ADR-0009).
//! Pure. Mirrors what Flashback's `lib/osc.js` sends: messages and bundles,
//! types i f s S d h T F N b. Malformed packets are refused, never guessed.

const MAX_DEPTH: u8 = 8;
const MAX_MSGS: usize = 512;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
    Nil,
    Blob(Vec<u8>),
}

impl Value {
    fn text(&self) -> String {
        match self {
            Value::Int(i) => i.to_string(),
            Value::Float(f) => f.to_string(),
            Value::Text(s) => s.clone(),
            Value::Bool(b) => b.to_string(),
            Value::Nil | Value::Blob(_) => String::new(),
        }
    }
    fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Float(f) if f.is_finite() => Some(*f as i64),
            Value::Bool(b) => Some(i64::from(*b)),
            Value::Text(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub address: String,
    pub args: Vec<Value>,
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
    stop: usize,
}

impl<'a> Rd<'a> {
    fn need(&self, n: usize) -> Result<(), String> {
        if self.at + n > self.stop {
            Err("OSC : lecture au-del\u{e0} de la fin du paquet".into())
        } else {
            Ok(())
        }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        self.need(n)?;
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn string(&mut self) -> Result<String, String> {
        let end = self.b[self.at..self.stop]
            .iter()
            .position(|&c| c == 0)
            .ok_or("OSC : cha\u{ee}ne non termin\u{e9}e")?
            + self.at;
        let s = String::from_utf8_lossy(&self.b[self.at..end]).into_owned();
        self.at = ((end + 4) & !3).min(self.stop);
        Ok(s)
    }
}

fn parse(
    b: &[u8],
    off: usize,
    len: usize,
    depth: u8,
    out: &mut Vec<Message>,
) -> Result<(), String> {
    let stop = (off + len).min(b.len());
    let mut r = Rd { b, at: off, stop };
    let address = r.string()?;
    if address == "#bundle" {
        if depth >= MAX_DEPTH {
            return Err("OSC : bundle trop imbriqu\u{e9}".into());
        }
        r.take(8)?;
        while r.at + 4 <= stop {
            let size = i32::from_be_bytes(r.take(4)?.try_into().unwrap());
            if size <= 0 || size % 4 != 0 || r.at + size as usize > stop {
                return Err(format!(
                    "OSC : taille d'\u{e9}l\u{e9}ment de bundle invalide ({size})"
                ));
            }
            parse(b, r.at, size as usize, depth + 1, out)?;
            r.at += size as usize;
        }
        return Ok(());
    }
    if out.len() >= MAX_MSGS {
        return Err("OSC : trop de messages dans le paquet".into());
    }
    let mut args = Vec::new();
    if r.at < stop && b[r.at] == b',' {
        let tags = r.string()?;
        for t in tags.chars().skip(1) {
            match t {
                'i' => args.push(Value::Int(i64::from(i32::from_be_bytes(
                    r.take(4)?.try_into().unwrap(),
                )))),
                'f' => args.push(Value::Float(f64::from(f32::from_be_bytes(
                    r.take(4)?.try_into().unwrap(),
                )))),
                'd' => args.push(Value::Float(f64::from_be_bytes(
                    r.take(8)?.try_into().unwrap(),
                ))),
                'h' => args.push(Value::Int(i64::from_be_bytes(
                    r.take(8)?.try_into().unwrap(),
                ))),
                's' | 'S' => args.push(Value::Text(r.string()?)),
                'b' => {
                    let n = i32::from_be_bytes(r.take(4)?.try_into().unwrap());
                    if n < 0 {
                        return Err("OSC : longueur de blob invalide".into());
                    }
                    let n = n as usize;
                    args.push(Value::Blob(r.take(n)?.to_vec()));
                    r.at = ((r.at + 3) & !3).min(stop);
                }
                'T' => args.push(Value::Bool(true)),
                'F' => args.push(Value::Bool(false)),
                'N' => args.push(Value::Nil),
                _ => {}
            }
        }
    }
    out.push(Message { address, args });
    Ok(())
}

/// Every message in a packet (a bare message or a bundle, nested up to 8 deep).
pub fn decode(packet: &[u8]) -> Result<Vec<Message>, String> {
    let mut out = Vec::new();
    parse(packet, 0, packet.len(), 0, &mut out)?;
    Ok(out)
}

/// What Flashback last told us about itself (`/showplayer/...`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayerStatus {
    pub playhead_number: String,
    pub playhead_name: String,
    pub active_number: String,
    pub active_name: String,
    pub elapsed: String,
    pub remaining: String,
    pub active_count: i64,
    /// `idle`, `playing` or `paused`; empty until Flashback has reported.
    pub state: String,
    pub blackout: bool,
}

impl PlayerStatus {
    /// Fold one message in. Returns true when it was a status address.
    /// Addresses may carry the `/flashback` prefix instead of `/showplayer`.
    pub fn apply(&mut self, m: &Message) -> bool {
        let a = m.address.as_str();
        let a = a.strip_prefix("/flashback").unwrap_or(a);
        let a = a.strip_prefix("/showplayer").unwrap_or(a);
        let v = m.args.first();
        let txt = || v.map(Value::text).unwrap_or_default();
        match a {
            "/playhead/number" => self.playhead_number = txt(),
            "/playhead/name" => self.playhead_name = txt(),
            "/active/number" => self.active_number = txt(),
            "/active/name" => self.active_name = txt(),
            "/active/elapsed" => self.elapsed = txt(),
            "/active/remaining" => self.remaining = txt(),
            "/active/count" => self.active_count = v.and_then(Value::int).unwrap_or(0).max(0),
            "/state" => self.state = txt(),
            "/blackout" => self.blackout = v.and_then(Value::int).unwrap_or(0) != 0,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::osc::encode;

    fn one(address: &str, args: &[&str]) -> Message {
        let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        decode(&encode(address, &a).unwrap()).unwrap().remove(0)
    }

    #[test]
    fn round_trips_what_the_encoder_makes() {
        let m = one("/cue/1/start", &["5", "0.5", "hi"]);
        assert_eq!(m.address, "/cue/1/start");
        assert_eq!(
            m.args,
            vec![Value::Int(5), Value::Float(0.5), Value::Text("hi".into())]
        );
        assert_eq!(one("/go", &[]).args, vec![]);
    }

    #[test]
    fn bundles_are_unpacked() {
        let a = encode("/a", &["1".into()]).unwrap();
        let b = encode("/b", &[]).unwrap();
        let mut p = b"#bundle\0".to_vec();
        p.extend_from_slice(&[0; 8]);
        for m in [&a, &b] {
            p.extend_from_slice(&(m.len() as i32).to_be_bytes());
            p.extend_from_slice(m);
        }
        let got = decode(&p).unwrap();
        assert_eq!(
            got.iter().map(|m| m.address.as_str()).collect::<Vec<_>>(),
            ["/a", "/b"]
        );
    }

    #[test]
    fn malformed_packets_are_refused() {
        assert!(decode(b"/go").is_err(), "unterminated");
        assert!(decode(b"/x\0\0,i\0\0\0\0").is_err(), "int cut short");
        let mut p = b"#bundle\0".to_vec();
        p.extend_from_slice(&[0; 8]);
        p.extend_from_slice(&7i32.to_be_bytes());
        assert!(decode(&p).is_err(), "bad element size");
        assert!(
            decode(b"/x\0\0,b\0\0\x7f\xff\xff\xff").is_err(),
            "huge blob"
        );
    }

    #[test]
    fn status_follows_flashback_feedback() {
        let mut s = PlayerStatus::default();
        for (a, v) in [
            ("/showplayer/playhead/number", "12"),
            ("/showplayer/active/name", "Intro"),
            ("/showplayer/active/count", "2"),
            ("/showplayer/state", "playing"),
            ("/showplayer/blackout", "1"),
            ("/flashback/active/elapsed", "00:05"),
        ] {
            assert!(s.apply(&one(a, &[v])), "{a}");
        }
        assert_eq!(s.playhead_number, "12");
        assert_eq!((s.active_name.as_str(), s.active_count), ("Intro", 2));
        assert_eq!((s.state.as_str(), s.blackout), ("playing", true));
        assert_eq!(s.elapsed, "00:05");
        assert!(!s.apply(&one("/go", &[])), "not a status address");
    }
}
