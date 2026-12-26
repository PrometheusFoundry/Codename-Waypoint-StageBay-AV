//! Free memory and the room a big drawing needs. Reading a DWG builds the whole drawing in
//! memory, then its DXF text, then the plan: about 40 times the file size on a real 85 MB
//! drawing (measured 3.5 GB), and more on dense synthetic ones. When the PC does not have it
//! the system ends the process with no message, so the import is refused up front instead.
//!
//! Linux reads `/proc/meminfo`. Windows has no safe std call: the desktop shell registers a
//! probe ([`set_probe`]) that uses the system API, which keeps this crate free of `unsafe`.

use crate::AppError;
use std::sync::OnceLock;

/// Bytes of memory a DWG of this size needs, measured and rounded up (real: 41 times).
const DWG_FACTOR: u64 = 50;
/// Never ask for less than this to start a DWG read.
const DWG_FLOOR: u64 = 512 * 1024 * 1024;

static PROBE: OnceLock<fn() -> Option<u64>> = OnceLock::new();

/// Registers the platform's way to read free physical memory (bytes). First call wins.
pub fn set_probe(f: fn() -> Option<u64>) {
    let _ = PROBE.set(f);
}

/// Free memory in bytes, when the platform can tell.
pub fn available_bytes() -> Option<u64> {
    if let Some(f) = PROBE.get() {
        return f();
    }
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let kb: u64 = text
            .lines()
            .find(|l| l.starts_with("MemAvailable:"))?
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        return Some(kb * 1024);
    }
    #[allow(unreachable_code)]
    None
}

/// "6.2 GiB" or "unknown", for logs.
pub fn describe() -> String {
    available_bytes().map_or("unknown".to_string(), gib)
}

fn gib(bytes: u64) -> String {
    format!("{:.1} GiB", bytes as f64 / (1024.0 * 1024.0 * 1024.0))
}

/// Memory needed to read a DWG of `len` bytes.
pub fn dwg_need(len: u64) -> u64 {
    len.saturating_mul(DWG_FACTOR).max(DWG_FLOOR)
}

/// The pure decision: refuse when free memory is known and below the need.
pub fn check_room(len: u64, available: Option<u64>) -> Result<(), AppError> {
    match available {
        Some(a) if a < dwg_need(len) => Err(AppError::Plan(format!(
            "mémoire libre insuffisante pour lire ce DWG : {} libres, environ {} nécessaires ; fermez d'autres programmes et recommencez",
            gib(a),
            gib(dwg_need(len))
        ))),
        _ => Ok(()),
    }
}

/// Refuses a DWG that the free memory cannot hold (a DXF is not checked).
pub fn ensure_room_for_drawing(bytes: &[u8]) -> Result<(), AppError> {
    if cablepath_cad::dwg::is_dwg(bytes) {
        check_room(bytes.len() as u64, available_bytes())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn a_small_drawing_needs_the_floor_and_a_big_one_scales() {
        assert_eq!(dwg_need(MIB), DWG_FLOOR);
        assert_eq!(dwg_need(85 * MIB), 85 * MIB * 50);
    }

    #[test]
    fn it_refuses_only_when_free_memory_is_known_and_too_low() {
        // 85 MB drawing on a PC with 3 GiB free: refused, with both numbers named.
        let e = check_room(85 * MIB, Some(3 * 1024 * MIB))
            .unwrap_err()
            .to_string();
        assert!(
            e.contains("mémoire libre insuffisante") && e.contains("3.0 GiB"),
            "{e}"
        );
        assert!(check_room(85 * MIB, Some(8 * 1024 * MIB)).is_ok());
        assert!(check_room(85 * MIB, None).is_ok());
    }

    #[test]
    fn only_a_dwg_is_checked() {
        assert!(ensure_room_for_drawing(b"0\nSECTION\n2\nHEADER\n").is_ok());
    }
}
