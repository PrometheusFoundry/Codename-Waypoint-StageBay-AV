//! Minimal OSC 1.0 codec for console traffic: int32, float32, string, blob.
//! Decoding is strict and never panics on hostile datagrams.

#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Int(i32),
    Float(f32),
    Str(String),
    Blob(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub address: String,
    pub args: Vec<Arg>,
}

impl Message {
    pub fn new(address: impl Into<String>, args: Vec<Arg>) -> Self {
        Self {
            address: address.into(),
            args,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        push_str(&mut b, &self.address);
        let mut tags = String::from(",");
        let mut data = Vec::new();
        for a in &self.args {
            match a {
                Arg::Int(i) => {
                    tags.push('i');
                    data.extend_from_slice(&i.to_be_bytes());
                }
                Arg::Float(f) => {
                    tags.push('f');
                    data.extend_from_slice(&f.to_be_bytes());
                }
                Arg::Str(s) => {
                    tags.push('s');
                    push_str(&mut data, s);
                }
                Arg::Blob(v) => {
                    tags.push('b');
                    data.extend_from_slice(&(v.len() as i32).to_be_bytes());
                    data.extend_from_slice(v);
                    while !data.len().is_multiple_of(4) {
                        data.push(0);
                    }
                }
            }
        }
        push_str(&mut b, &tags);
        b.extend_from_slice(&data);
        b
    }

    /// Decode one datagram (bundles are not used by these consoles).
    pub fn decode(d: &[u8]) -> Result<Self, String> {
        let mut at = 0;
        let address = read_str(d, &mut at)?;
        if !address.starts_with('/') {
            return Err("adresse OSC sans /".into());
        }
        let tags = if at < d.len() {
            read_str(d, &mut at)?
        } else {
            String::new()
        };
        let mut args = Vec::new();
        for t in tags.strip_prefix(',').unwrap_or("").chars() {
            match t {
                'i' => args.push(Arg::Int(i32::from_be_bytes(take4(d, &mut at)?))),
                'f' => args.push(Arg::Float(f32::from_be_bytes(take4(d, &mut at)?))),
                's' => args.push(Arg::Str(read_str(d, &mut at)?)),
                'b' => {
                    let n = i32::from_be_bytes(take4(d, &mut at)?);
                    let n = usize::try_from(n).map_err(|_| "blob négatif".to_string())?;
                    let end = at.checked_add(n).filter(|e| *e <= d.len());
                    let end = end.ok_or("blob tronqué")?;
                    args.push(Arg::Blob(d[at..end].to_vec()));
                    at = (end + 3) & !3;
                }
                other => return Err(format!("type OSC non pris en charge : {other}")),
            }
        }
        Ok(Self { address, args })
    }
}

fn push_str(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(s.as_bytes());
    b.push(0);
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
}

fn take4(d: &[u8], at: &mut usize) -> Result<[u8; 4], String> {
    let end = *at + 4;
    let s = d.get(*at..end).ok_or("message tronqué")?;
    *at = end;
    Ok([s[0], s[1], s[2], s[3]])
}

fn read_str(d: &[u8], at: &mut usize) -> Result<String, String> {
    let rest = d.get(*at..).ok_or("message tronqué")?;
    let n = rest
        .iter()
        .position(|b| *b == 0)
        .ok_or("chaîne non terminée")?;
    let s = String::from_utf8_lossy(&rest[..n]).into_owned();
    *at += (n + 4) & !3;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let m = Message::new(
            "/ch/01/mix/fader",
            vec![
                Arg::Float(0.75),
                Arg::Int(-3),
                Arg::Str("Kick".into()),
                Arg::Blob(vec![1, 2, 3]),
            ],
        );
        let e = m.encode();
        assert_eq!(e.len() % 4, 0);
        assert_eq!(Message::decode(&e).unwrap(), m);
    }

    #[test]
    fn no_arguments_and_missing_tags() {
        assert_eq!(
            Message::new("/xremote", vec![]).encode(),
            b"/xremote\0\0\0\0,\0\0\0"
        );
        let m = Message::decode(b"/info\0\0\0").unwrap();
        assert!(m.args.is_empty());
    }

    #[test]
    fn hostile_input_is_an_error_not_a_panic() {
        for d in [
            &b""[..],
            b"nope\0\0\0\0",
            b"/a\0\0,i\0\0",
            b"/a\0\0,b\0\0\x7f\xff\xff\xff",
            b"/a\0\0,b\0\0\xff\xff\xff\xff",
            b"/a\0\0,q\0\0",
            b"/unterminated",
        ] {
            assert!(Message::decode(d).is_err(), "{d:?}");
        }
    }
}
