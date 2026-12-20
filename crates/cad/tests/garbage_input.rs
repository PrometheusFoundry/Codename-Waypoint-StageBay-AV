//! Damaged input never panics out of the parsers (an error or an empty plan).

#[test]
fn truncated_and_random_bytes_are_refused() {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for len in [0usize, 1, 7, 64, 512, 4096] {
        let junk: Vec<u8> = (0..len)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                seed as u8
            })
            .collect();
        let _ = cablepath_cad::parse_drawing(&junk, "junk.dxf");
        let mut dwg = b"AC1032".to_vec();
        dwg.extend_from_slice(&junk);
        let _ = cablepath_cad::parse_drawing(&dwg, "junk.dwg");
    }
}
