//! OSC 1.0 message encoding for the StageBay Media Server bridge (ADR-0009: StageBay drives
//! the media server over local OSC, default UDP 53100). Pure; no sockets here.

/// The StageBay Media Server's default OSC input port.
pub const MEDIA_SERVER_OSC_PORT: u16 = 53100;

fn pad(b: &mut Vec<u8>) {
    b.push(0);
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
}

fn push_str(b: &mut Vec<u8>, s: &str) {
    b.extend_from_slice(s.as_bytes());
    pad(b);
}

/// One OSC message. Arguments are typed from their text: whole numbers become
/// int32, other numbers float32, everything else a string. French error text.
pub fn encode(address: &str, args: &[String]) -> Result<Vec<u8>, String> {
    let address = address.trim();
    if !address.starts_with('/') || address.contains(char::is_whitespace) || address.len() < 2 {
        return Err(format!(
            "Adresse OSC « {address} » invalide : elle doit commencer par / (ex. /go)."
        ));
    }
    if address.contains('\0') || args.iter().any(|a| a.contains('\0')) {
        return Err("Message OSC invalide : caractère nul.".into());
    }
    let mut b = Vec::new();
    push_str(&mut b, address);
    let mut tags = String::from(",");
    let mut data = Vec::new();
    for a in args {
        let t = a.trim();
        if let Ok(i) = t.parse::<i32>() {
            tags.push('i');
            data.extend_from_slice(&i.to_be_bytes());
        } else if let Ok(f) = t.parse::<f32>().and_then(|f| {
            if f.is_finite() {
                Ok(f)
            } else {
                "x".parse::<f32>()
            }
        }) {
            tags.push('f');
            data.extend_from_slice(&f.to_be_bytes());
        } else {
            tags.push('s');
            push_str(&mut data, a);
        }
    }
    push_str(&mut b, &tags);
    b.extend_from_slice(&data);
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn go_has_no_arguments() {
        assert_eq!(encode("/go", &[]).unwrap(), b"/go\0,\0\0\0");
    }

    #[test]
    fn arguments_are_typed_and_padded() {
        let m = encode("/cue/1/start", &["5".into(), "0.5".into(), "hi".into()]).unwrap();
        assert_eq!(m.len() % 4, 0);
        assert_eq!(&m[..13], b"/cue/1/start\0");
        assert_eq!(&m[16..20], b",ifs");
        assert_eq!(&m[24..28], &5i32.to_be_bytes());
        assert_eq!(&m[28..32], &0.5f32.to_be_bytes());
        assert_eq!(&m[32..], b"hi\0\0");
    }

    #[test]
    fn bad_addresses_are_refused() {
        assert!(encode("go", &[]).is_err());
        assert!(encode("/a b", &[]).is_err());
        assert!(encode("/", &[]).is_err());
        assert!(encode("/x", &["a\0b".into()]).is_err());
    }

    #[test]
    fn non_finite_numbers_stay_text() {
        let m = encode("/x", &["NaN".into()]).unwrap();
        assert_eq!(&m[4..8], b",s\0\0");
    }
}
