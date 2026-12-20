//! Plain channel syntax: `1=255 2-4=50% 10=full 11=off`.

use crate::ShowError;
use std::collections::BTreeMap;

/// DMX channel (1 to 512) to level (0 to 255).
pub type Levels = BTreeMap<u16, u8>;

/// A level word: 0 to 255, a percent up to 100%, `full` or `off`.
pub fn parse_level(v: &str) -> Option<u8> {
    let v = v.to_lowercase();
    match v.as_str() {
        "full" => Some(255),
        "off" => Some(0),
        _ => {
            if let Some(p) = v.strip_suffix('%') {
                let p: f64 = p.parse().ok()?;
                if !(0.0..=100.0).contains(&p) {
                    return None;
                }
                Some((p * 255.0 / 100.0).round() as u8)
            } else {
                if v.len() > 3 || !v.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
                let n: u16 = v.parse().ok()?;
                u8::try_from(n).ok()
            }
        }
    }
}

/// Separators are spaces or commas.
pub fn parse_channels(text: &str) -> Result<Levels, ShowError> {
    let mut out = Levels::new();
    let mut any = false;
    for t in text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
    {
        any = true;
        let bad = || ShowError::BadToken(t.to_string());
        let (chans, level) = t.split_once('=').ok_or_else(bad)?;
        let (a, b) = match chans.split_once('-') {
            Some((a, b)) => (a, b),
            None => (chans, chans),
        };
        let num = |s: &str| -> Result<u16, ShowError> {
            if s.is_empty() || s.len() > 3 || !s.bytes().all(|c| c.is_ascii_digit()) {
                return Err(bad());
            }
            s.parse().map_err(|_| bad())
        };
        let (a, b) = (num(a)?, num(b)?);
        if a < 1 || b > 512 || b < a {
            return Err(ShowError::ChannelRange(t.to_string()));
        }
        let lvl = parse_level(level).ok_or_else(|| ShowError::BadLevel(t.to_string()))?;
        for c in a..=b {
            out.insert(c, lvl);
        }
    }
    if any {
        Ok(out)
    } else {
        Err(ShowError::NoChannels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranges_percent_and_words() {
        let m = parse_channels("1=255 2-4=50% 10=full, 11=off").unwrap();
        assert_eq!(m[&1], 255);
        assert_eq!(m[&2], 128);
        assert_eq!(m[&4], 128);
        assert_eq!(m[&10], 255);
        assert_eq!(m[&11], 0);
        assert_eq!(m.len(), 6);
    }

    #[test]
    fn refuses_bad_input_without_guessing() {
        assert_eq!(parse_channels("  "), Err(ShowError::NoChannels));
        assert!(matches!(parse_channels("1"), Err(ShowError::BadToken(_))));
        assert!(matches!(
            parse_channels("0=5"),
            Err(ShowError::ChannelRange(_))
        ));
        assert!(matches!(
            parse_channels("513=5"),
            Err(ShowError::ChannelRange(_))
        ));
        assert!(matches!(
            parse_channels("5-3=5"),
            Err(ShowError::ChannelRange(_))
        ));
        assert!(matches!(
            parse_channels("1=256"),
            Err(ShowError::BadLevel(_))
        ));
        assert!(matches!(
            parse_channels("1=101%"),
            Err(ShowError::BadLevel(_))
        ));
        assert!(matches!(parse_channels("a=1"), Err(ShowError::BadToken(_))));
        // One bad token refuses the whole text: nothing is half applied.
        assert!(parse_channels("1=255 2=x").is_err());
    }

    #[test]
    fn case_insensitive_words() {
        assert_eq!(parse_channels("1=FULL 2=Off").unwrap()[&1], 255);
    }
}
