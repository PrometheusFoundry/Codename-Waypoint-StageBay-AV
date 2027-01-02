//! EDID reading. SYNTHETIC blocks built here (no real device data).
use cablepath_gear::Gear;
use cablepath_gear::edid::{parse, parse_hex};

/// A valid 128-byte block: maker "ABC", product 0x1234, 3840x2160 at 60 Hz (CTA-style totals
/// 4400x2250, clock 594 MHz), name "SYNTH-4K".
fn block() -> Vec<u8> {
    let mut b = vec![0u8; 128];
    b[..8].copy_from_slice(&[0, 255, 255, 255, 255, 255, 255, 0]);
    let m: u16 = (1 << 10) | (2 << 5) | 3; // A B C
    b[8..10].copy_from_slice(&m.to_be_bytes());
    b[10..12].copy_from_slice(&0x1234u16.to_le_bytes());
    let d = &mut b[54..72];
    d[..2].copy_from_slice(&59_400u16.to_le_bytes()); // 594.00 MHz in 10 kHz units
    let (ha, hb, va, vb) = (3840u32, 560u32, 2160u32, 90u32);
    d[2] = ha as u8;
    d[3] = hb as u8;
    d[4] = ((ha >> 4) & 0xF0) as u8 | ((hb >> 8) & 0x0F) as u8;
    d[5] = va as u8;
    d[6] = vb as u8;
    d[7] = ((va >> 4) & 0xF0) as u8 | ((vb >> 8) & 0x0F) as u8;
    let n = &mut b[72..90];
    n[3] = 0xFC;
    n[5..18].copy_from_slice(b"SYNTH-4K\n    ");
    let sum = b[..127].iter().fold(0u8, |a, x| a.wrapping_add(*x));
    b[127] = 0u8.wrapping_sub(sum);
    b
}

#[test]
fn reads_maker_product_name_and_preferred_timing() {
    let e = parse(&block()).unwrap();
    assert_eq!(e.manufacturer, "ABC");
    assert_eq!(e.product_code, 0x1234);
    assert_eq!(e.name, "SYNTH-4K");
    assert_eq!(e.resolution().as_deref(), Some("3840x2160"));
    assert_eq!(e.refresh_mhz, Some(60_000));
    assert_eq!(e.raw_hex.len(), 256);
}

#[test]
fn refuses_wrong_size_header_and_checksum() {
    assert!(parse(&block()[..100]).is_err());
    let mut b = block();
    b[0] = 1;
    assert!(parse(&b).unwrap_err().contains("en-t"));
    let mut b = block();
    b[20] ^= 1;
    assert!(parse(&b).unwrap_err().contains("contr"));
}

#[test]
fn a_block_with_no_timing_reads_no_resolution_never_a_guess() {
    let mut b = block();
    b[54..72].fill(0);
    let sum = b[..127].iter().fold(0u8, |a, x| a.wrapping_add(*x));
    b[127] = 0u8.wrapping_sub(sum);
    let e = parse(&b).unwrap();
    assert_eq!(e.width, None);
    assert_eq!(e.refresh_mhz, None);
    assert_eq!(e.resolution(), None);
}

#[test]
fn hex_dump_reads_the_same_and_bad_text_is_refused() {
    let dump: String = block().iter().map(|x| format!("{x:02X} ")).collect();
    assert_eq!(parse_hex(&dump).unwrap(), parse(&block()).unwrap());
    assert!(parse_hex("zz").is_err());
    assert!(parse_hex("abc").is_err());
}

#[test]
fn an_edid_is_kept_on_the_item_and_survives_save_and_load() {
    let mut g = Gear::default();
    g.add_item("D", "Display").unwrap();
    g.set_edid("D", Some(parse(&block()).unwrap())).unwrap();
    let back: Gear = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    assert_eq!(back.item("D").unwrap().edid, g.item("D").unwrap().edid);
    g.set_edid("D", None).unwrap();
    assert!(g.item("D").unwrap().edid.is_none());
    assert!(g.set_edid("Z", None).is_err());
}
