//! Specs-only tables used to stage `.avoffice` files (ADR-0014, slice I).
//!
//! An `.avoffice` file refers to devices and LED tiles by id; the data behind an id lives in
//! the app's own library, not in the file. These tables hold only manufacturer facts (ids,
//! names, rack heights, tile pixels, size, weight, power), read from the author's own AV
//! OFFICE install with the author's permission. They carry no code, images or branding.
//!
//! An id that is not here is unknown: callers must report it, never guess a height or a
//! panel. The tables are a snapshot, so every figure is an unverified catalog value.

mod devices;
mod tiles;

/// One LED tile as AV OFFICE lists it. Integer units: micrometres, grams, watts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub id: &'static str,
    pub name: &'static str,
    pub brand: &'static str,
    pub model: &'static str,
    /// Pixel pitch in micrometres (2.9 mm = 2900).
    pub pitch_um: u32,
    pub px_w: u32,
    pub px_h: u32,
    pub width_um: u32,
    pub height_um: u32,
    pub depth_um: u32,
    pub weight_g: u32,
    /// Power of one tile in watts, as AV OFFICE computes it (per cabinet, or per m² times area).
    pub watts: u32,
    /// Tiles on one data port.
    pub per_data_port: u32,
    /// Tiles on one power circuit.
    pub per_power_circuit: u32,
}

/// Rack height in U of a library device or accessory, or `None` when the id is unknown.
/// `Some(0)` means the device is not rack mounted (a console, a screen).
pub fn rack_units(library_id: &str) -> Option<u16> {
    devices::DEVICES
        .binary_search_by(|(id, _, _)| (*id).cmp(library_id))
        .ok()
        .map(|i| devices::DEVICES[i].2)
}

/// The library name of a device id.
pub fn device_name(library_id: &str) -> Option<&'static str> {
    devices::DEVICES
        .binary_search_by(|(id, _, _)| (*id).cmp(library_id))
        .ok()
        .map(|i| devices::DEVICES[i].1)
}

pub fn tile(id: &str) -> Option<&'static Tile> {
    tiles::TILES.iter().find(|t| t.id == id)
}

pub fn device_count() -> usize {
    devices::DEVICES.len()
}

pub fn tiles() -> &'static [Tile] {
    tiles::TILES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_table_is_sorted_and_has_no_duplicates() {
        let d = devices::DEVICES;
        assert!(d.windows(2).all(|w| w[0].0 < w[1].0), "sorted, unique ids");
    }

    #[test]
    fn no_unresolved_template_ids_or_names() {
        for (id, name, _) in devices::DEVICES {
            assert!(!id.contains('$') && !name.contains('$'), "template token in {id}");
        }
        assert_eq!(rack_units("aw-zenith100"), Some(3));
        assert_eq!(rack_units("bm-vhm-8x4"), Some(1));
    }

    #[test]
    fn lookups_answer_known_ids_and_refuse_unknown_ones() {
        assert_eq!(rack_units("acc-drawer3"), Some(3));
        assert_eq!(rack_units("bm-vh-40"), Some(2));
        assert_eq!(rack_units("ma3-light"), Some(0));
        assert_eq!(rack_units("not-a-device"), None);
        assert_eq!(device_name("acc-drawer3"), Some("TIROIR 3RU"));
    }

    #[test]
    fn tiles_are_complete_and_consistent() {
        assert!(!tiles().is_empty());
        for t in tiles() {
            assert!(
                t.px_w > 0 && t.px_h > 0 && t.width_um > 0 && t.height_um > 0,
                "{}",
                t.id
            );
            assert!(
                t.pitch_um > 0 && t.per_data_port > 0 && t.per_power_circuit > 0,
                "{}",
                t.id
            );
        }
        let t = tile("led-desay-hb29d").unwrap();
        assert_eq!(
            (t.px_w, t.px_h, t.width_um, t.height_um),
            (168, 336, 500_000, 1_000_000)
        );
        assert!(tile("led-nope").is_none());
    }
}
