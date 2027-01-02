//! Company inventory list (CSV) to equipment types. Pure: no I/O, no network.
//!
//! The list is the user's own private data. It is read only when the user picks a file, and
//! the result goes to that project's library, never into the repository. Nothing is invented:
//! an empty manufacturer, part number or weight stays empty or unknown. The department is a
//! keyword guess from the name (`department_of`), shown in review and `other` when no keyword
//! matches.

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

use crate::{EquipmentType, kg_to_g, type_id};

pub const SOURCE_INVENTORY: &str = "inventory";
/// Name of the `raw_properties` entry that carries the inventory columns.
pub const PROP: &str = "inventory";

/// Split CSV text into records. Quoted fields may hold commas, doubled quotes and line breaks.
fn records(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut field) = (Vec::new(), Vec::new(), String::new());
    let (mut quoted, mut chars) = (false, text.chars().peekable());
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            (true, '"') => quoted = false,
            (true, _) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, _) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Trim and drop zero-width spaces, which some exports use as "empty".
fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{200b}' | '\u{feff}'))
        .collect::<String>()
        .trim()
        .to_string()
}

fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'à' | 'â' => 'a',
            'î' | 'ï' => 'i',
            'ô' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

/// Department key (`video`, `led`, `audio`, `lighting`, `network`, `power`, `control`, `other`)
/// guessed from the first keyword found in the name. Order matters: the first group that
/// matches wins.
pub fn department_of(name: &str) -> &'static str {
    const GROUPS: [(&str, &[&str]); 7] = [
        (
            "led",
            &["led wall", "mur led", "tuile", "panneau led", "led tile"],
        ),
        (
            "audio",
            &[
                "micro",
                "xlr",
                "speakon",
                "console",
                "ampli",
                "haut-parleur",
                "speaker",
                "enceinte",
                "subwoofer",
                "stage box",
                "stagebox",
                "snake",
                "mixer",
                "table de mixage",
                "retour",
                "monitor wedge",
                "sans fil",
                "wireless",
                "dante",
                "casque",
            ],
        ),
        (
            "lighting",
            &[
                "projecteur",
                "par ",
                "lyre",
                "gradateur",
                "dimmer",
                "dmx",
                "fresnel",
                "spot",
                "light",
                "eclairage",
                "gobo",
                "strobe",
            ],
        ),
        (
            "network",
            &[
                "switch", "routeur", "router", "ethernet", "rj45", "cat5", "cat6", "wifi", "fibre",
            ],
        ),
        (
            "power",
            &[
                "alimentation",
                "barre d'alim",
                "rallonge",
                "power",
                "edison",
                "powercon",
                "ups",
                "disjoncteur",
                "distro",
                "cam-lok",
                "camlok",
                "prise",
            ],
        ),
        (
            "control",
            &[
                "controleur",
                "controller",
                "telecommande",
                "midi",
                "tally",
                "intercom",
                "clearcom",
            ],
        ),
        (
            "video",
            &[
                "hdmi",
                "sdi",
                "camera",
                "ecran",
                "moniteur",
                "projecteur video",
                "vga",
                "displayport",
                "video",
                "tv ",
                "melangeur",
                "switcher",
                "convertisseur",
            ],
        ),
    ];
    let n = fold(name);
    GROUPS
        .iter()
        .find(|(_, kws)| kws.iter().any(|k| n.contains(k)))
        .map_or("other", |(d, _)| d)
}

/// Read the inventory CSV (columns by header name: `Product Id`, `Product Name`, `Manufacturer`,
/// `Part #`, `Owned`, `Weight (Kg)`, `Is Package`). Section banner rows (names made of `#` runs)
/// and nameless rows are left out. Returns the types and one note per skipped row group.
pub fn from_inventory_csv(bytes: &[u8]) -> Result<(Vec<EquipmentType>, Vec<String>), String> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| "le fichier n'est pas en UTF-8".to_string())?;
    let rows = records(text);
    let head = rows.first().ok_or("fichier vide")?;
    let col = |want: &str| {
        head.iter()
            .position(|h| clean(h).eq_ignore_ascii_case(want))
    };
    let (Some(c_id), Some(c_name)) = (col("Product Id"), col("Product Name")) else {
        return Err("colonnes « Product Id » et « Product Name » introuvables".into());
    };
    let (c_mfr, c_part, c_own, c_kg, c_pkg) = (
        col("Manufacturer"),
        col("Part #"),
        col("Owned"),
        col("Weight (Kg)"),
        col("Is Package"),
    );
    let sha = hex(&Sha256::digest(bytes));
    let get = |r: &[String], c: Option<usize>| {
        c.and_then(|i| r.get(i))
            .map(|s| clean(s))
            .unwrap_or_default()
    };
    let (mut out, mut banners, mut nameless, mut bad_weight) = (Vec::new(), 0, 0, 0);
    for r in &rows[1..] {
        let name = get(r, Some(c_name));
        let pid = get(r, Some(c_id));
        if name.is_empty() || pid.is_empty() {
            nameless += 1;
            continue;
        }
        if name.contains("###") {
            banners += 1;
            continue;
        }
        let mfr = get(r, c_mfr);
        let mut warnings = Vec::new();
        let weight_g = match get(r, c_kg).parse::<f64>() {
            Ok(kg) if kg > 0.0 => {
                let g = kg_to_g(kg);
                if g.is_none() {
                    bad_weight += 1;
                    warnings.push(format!("poids {kg} kg inutilisable : laissé inconnu"));
                }
                g
            }
            _ => None, // 0 or empty means "not recorded", never a real zero weight
        };
        let mut props = BTreeMap::new();
        props.insert("department".to_string(), department_of(&name).to_string());
        props.insert("part_number".to_string(), get(r, c_part));
        props.insert("owned".to_string(), get(r, c_own));
        props.insert("is_package".to_string(), get(r, c_pkg));
        out.push(EquipmentType {
            id: type_id(&mfr, &name, &pid),
            source_kind: SOURCE_INVENTORY.into(),
            manufacturer: mfr,
            short_name: name.clone(),
            long_name: name.clone(),
            name,
            fixture_type_id: pid,
            weight_g,
            bodies: Vec::new(),
            modes: Vec::new(),
            raw_properties: vec![(PROP.to_string(), props)],
            warnings,
            source_sha256: sha.clone(),
        });
    }
    let mut notes = Vec::new();
    if banners > 0 {
        notes.push(format!("{banners} ligne(s) de titre de section ignorée(s)"));
    }
    if nameless > 0 {
        notes.push(format!(
            "{nameless} ligne(s) sans nom ou sans identifiant ignorée(s)"
        ));
    }
    if bad_weight > 0 {
        notes.push(format!(
            "{bad_weight} poids inutilisable(s) laissé(s) inconnu(s)"
        ));
    }
    Ok((out, notes))
}

fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

/// The department key stored on an inventory type, if it is one.
pub fn department_of_type(t: &EquipmentType) -> Option<String> {
    t.raw_properties
        .iter()
        .find(|(n, _)| n == PROP)
        .and_then(|(_, p)| p.get("department").cloned())
}
