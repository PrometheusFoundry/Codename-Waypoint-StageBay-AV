//! EDID base block reading (128 bytes), ADR-0021 amendment. Only fields that the fixtures prove
//! are read: manufacturer letters, product code, the monitor name descriptor and the preferred
//! (first) detailed timing. Anything else stays unread. Extension blocks are not parsed.
//! The raw bytes are kept as imported (hex) so nothing is lost.

use serde::{Deserialize, Serialize};

const HEADER: [u8; 8] = [0x00, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0x00];

/// An EDID block as imported plus what was read from it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edid {
    /// The base block as imported, lower-case hex, 256 characters.
    pub raw_hex: String,
    /// PNP manufacturer letters ("SAM"), or empty when they are not letters.
    #[serde(default)]
    pub manufacturer: String,
    #[serde(default)]
    pub product_code: u16,
    /// Monitor name descriptor (tag 0xFC), empty when absent.
    #[serde(default)]
    pub name: String,
    /// Preferred detailed timing: active pixels, when the block carries one.
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    /// Refresh in millihertz (60 Hz = 60000), from pixel clock and totals.
    #[serde(default)]
    pub refresh_mhz: Option<u32>,
}

impl Edid {
    /// "3840x2160" or `None` when no preferred timing was read.
    pub fn resolution(&self) -> Option<String> {
        Some(format!("{}x{}", self.width?, self.height?))
    }
}

/// Read an EDID base block. Refuses anything that is not exactly a valid block: wrong size
/// (must be 128 bytes, or 256 with a second block that is ignored), wrong header or a
/// checksum that does not add to 0 mod 256.
pub fn parse(bytes: &[u8]) -> Result<Edid, String> {
    if bytes.len() != 128 && bytes.len() != 256 {
        return Err(format!(
            "EDID : {} octets, 128 ou 256 attendus.",
            bytes.len()
        ));
    }
    let b = &bytes[..128];
    if b[..8] != HEADER {
        return Err("EDID : en-t\u{ea}te invalide.".into());
    }
    if b.iter().fold(0u8, |a, x| a.wrapping_add(*x)) != 0 {
        return Err("EDID : somme de contr\u{f4}le invalide.".into());
    }
    let m = u16::from_be_bytes([b[8], b[9]]);
    let letter = |v: u16| (1..=26).contains(&v).then(|| (b'A' + v as u8 - 1) as char);
    let manufacturer = match (letter(m >> 10 & 31), letter(m >> 5 & 31), letter(m & 31)) {
        (Some(a), Some(c), Some(d)) => format!("{a}{c}{d}"),
        _ => String::new(),
    };
    let mut e = Edid {
        raw_hex: bytes[..128].iter().map(|x| format!("{x:02x}")).collect(),
        manufacturer,
        product_code: u16::from_le_bytes([b[10], b[11]]),
        ..Default::default()
    };
    // Four 18-byte descriptors at 54, 72, 90, 108. A non-zero pixel clock is a timing.
    for (n, d) in b[54..126].chunks(18).enumerate() {
        if d[0] != 0 || d[1] != 0 {
            if n == 0 {
                let clock = u32::from(u16::from_le_bytes([d[0], d[1]])) * 10_000;
                let ha = u32::from(d[2]) | (u32::from(d[4]) & 0xF0) << 4;
                let hb = u32::from(d[3]) | (u32::from(d[4]) & 0x0F) << 8;
                let va = u32::from(d[5]) | (u32::from(d[7]) & 0xF0) << 4;
                let vb = u32::from(d[6]) | (u32::from(d[7]) & 0x0F) << 8;
                if ha > 0 && va > 0 {
                    e.width = Some(ha);
                    e.height = Some(va);
                    let total = u64::from(ha + hb) * u64::from(va + vb);
                    e.refresh_mhz = (u64::from(clock) * 1000)
                        .checked_div(total)
                        .and_then(|v| u32::try_from(v).ok());
                }
            }
        } else if d[3] == 0xFC && e.name.is_empty() {
            e.name = d[5..18]
                .iter()
                .take_while(|c| **c != b'\n')
                .map(|c| *c as char)
                .filter(|c| c.is_ascii_graphic() || *c == ' ')
                .collect::<String>()
                .trim()
                .to_string();
        }
    }
    Ok(e)
}

/// Read EDID from text: hex digits with any spaces, commas or line breaks (a hex dump). A
/// binary file is read with [`parse`] instead.
pub fn parse_hex(text: &str) -> Result<Edid, String> {
    let digits: Vec<u8> = text
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ',')
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect::<Option<_>>()
        .ok_or("EDID : caract\u{e8}re non hexad\u{e9}cimal.")?;
    if !digits.len().is_multiple_of(2) {
        return Err("EDID : nombre impair de chiffres hexad\u{e9}cimaux.".into());
    }
    let bytes: Vec<u8> = digits.chunks(2).map(|p| p[0] << 4 | p[1]).collect();
    parse(&bytes)
}
