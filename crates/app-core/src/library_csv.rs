//! Cable library as a CSV file (spec §8: import, export, company
//! templates). A template is just a library file kept outside the project
//! and imported into another one, so the same rules apply to both.
//!
//! Writing: UTF-8 with BOM, CRLF, RFC 4180 quoting; text cells that start
//! with `=`, `+`, `-`, `@`, TAB or CR get a leading `'` (formula-injection
//! guard). Lengths are written twice: `longueurs` in the project's display
//! format (for people) and `longueurs_um` exactly (for the round trip).
//!
//! Reading: the file is data, never instructions. Columns are found by
//! name (French or English, accents and case ignored). Lengths come from
//! `longueurs_um` when it is filled; if `longueurs` was edited so that it
//! no longer matches `longueurs_um`, the row is refused (we never pick one
//! of two conflicting values). Nothing is rounded or filled in.

use crate::library::ImportRow;
use cablepath_app_dto::CableTypeInputDto;
use cablepath_domain::measure::{MeasurementSettings, format_length};
use cablepath_project_store::CableTypeRecord;

/// Column headers, in file order.
pub const HEADERS: [&str; 15] = [
    "id",
    "nom",
    "categorie",
    "fabricant",
    "reference",
    "description",
    "connecteur",
    "couleur",
    "quantite_defaut",
    "notes",
    "source_longueurs",
    "longueurs",
    "longueurs_um",
    "archive",
    "revision",
];

/// Largest library file read (a library is small; this bounds memory).
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
const MAX_ROWS: usize = 5_000;

fn guard(s: &str) -> String {
    if matches!(s.chars().next(), Some('=' | '+' | '-' | '@' | '\t' | '\r')) {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn unguard(s: &str) -> &str {
    match s.strip_prefix('\'') {
        Some(rest) if matches!(rest.chars().next(), Some('=' | '+' | '-' | '@')) => rest,
        _ => s,
    }
}

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\r', '\n', ';']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// The display text of a type's lengths: what `longueurs` holds.
pub fn lengths_display(lengths_um: &[i64], settings: &MeasurementSettings) -> String {
    lengths_um
        .iter()
        .map(|&u| format_length(u, settings.display()).text)
        .collect::<Vec<_>>()
        .join("; ")
}

/// The library as CSV text (all types, archived ones included).
pub fn to_csv(types: &[CableTypeRecord], settings: &MeasurementSettings) -> String {
    let mut out = String::from("\u{feff}");
    out.push_str(&HEADERS.join(","));
    out.push_str("\r\n");
    for t in types {
        let um = t
            .lengths_um
            .iter()
            .map(i64::to_string)
            .collect::<Vec<_>>()
            .join(";");
        let text = [
            t.type_id.as_str(),
            &t.name,
            &t.category,
            &t.manufacturer,
            &t.part_number,
            &t.description,
            &t.connector,
            &t.color,
        ]
        .iter()
        .map(|s| quote(&guard(s)))
        .collect::<Vec<_>>();
        let cells = [
            text.join(","),
            t.default_quantity.to_string(),
            quote(&guard(&t.notes)),
            t.stock.code().to_string(),
            quote(&lengths_display(&t.lengths_um, settings)),
            quote(&um),
            if t.archived { "oui" } else { "non" }.to_string(),
            t.revision.to_string(),
        ];
        out.push_str(&cells.join(","));
        out.push_str("\r\n");
    }
    out
}

const ALIASES: [(&str, &[&str]); 14] = [
    ("id", &["id", "type id", "identifiant"]),
    ("nom", &["nom", "name", "type", "type de cable"]),
    ("categorie", &["categorie", "category"]),
    ("fabricant", &["fabricant", "manufacturer", "marque"]),
    ("reference", &["reference", "ref", "part number", "part"]),
    ("description", &["description"]),
    ("connecteur", &["connecteur", "connector"]),
    ("couleur", &["couleur", "color", "colour"]),
    (
        "quantite_defaut",
        &[
            "quantite defaut",
            "quantite par defaut",
            "quantite",
            "default quantity",
            "qty",
        ],
    ),
    ("notes", &["notes", "note", "remarques"]),
    (
        "source_longueurs",
        &[
            "source longueurs",
            "source des longueurs",
            "source",
            "stock",
        ],
    ),
    (
        "longueurs",
        &[
            "longueurs",
            "longueurs standard",
            "lengths",
            "standard lengths",
        ],
    ),
    ("longueurs_um", &["longueurs um", "lengths um"]),
    ("archive", &["archive", "archived"]),
];

/// The readable rows of a library file and the problems of the others
/// (`ligne N : ...`). `Err` when the file as a whole cannot be read.
pub fn parse(
    bytes: &[u8],
    settings: &MeasurementSettings,
) -> Result<(Vec<ImportRow>, Vec<String>), Vec<String>> {
    if bytes.len() > MAX_BYTES {
        return Err(vec![format!(
            "fichier trop gros ({} octets, limite {MAX_BYTES})",
            bytes.len()
        )]);
    }
    let records = cablepath_pullsheet::read_table(bytes).map_err(|e| vec![e.to_string()])?;
    let mut records = records.into_iter();
    let Some((_, header)) = records.next() else {
        return Err(vec!["fichier vide : aucune ligne d'en-tête".into()]);
    };
    let headers: Vec<String> = header
        .iter()
        .map(|h| cablepath_pullsheet::normalize(h))
        .collect();
    let col = |key: &str| {
        ALIASES
            .iter()
            .find(|(k, _)| *k == key)
            .and_then(|(_, names)| headers.iter().position(|h| names.contains(&h.as_str())))
    };
    let Some(name_col) = col("nom") else {
        return Err(vec![
            "colonne « nom » introuvable (nom, name ou type de câble)".into(),
        ]);
    };
    let cols: Vec<(&str, Option<usize>)> = ALIASES.iter().map(|(k, _)| (*k, col(k))).collect();
    let mut rows = Vec::new();
    let mut errors = Vec::new();
    for (line, cells) in records {
        if rows.len() + errors.len() >= MAX_ROWS {
            return Err(vec![format!("trop de lignes (limite {MAX_ROWS})")]);
        }
        let line = line as u32;
        let get = |key: &str| -> String {
            cols.iter()
                .find(|(k, _)| *k == key)
                .and_then(|(_, i)| *i)
                .and_then(|i| cells.get(i))
                .map(|c| unguard(c).trim().to_string())
                .unwrap_or_default()
        };
        if cells.get(name_col).is_none_or(|c| c.trim().is_empty()) {
            errors.push(format!("ligne {line} : nom vide"));
            continue;
        }
        match row(line, &get, settings) {
            Ok(r) => rows.push(r),
            Err(e) => errors.push(format!("ligne {line} : {e}")),
        }
    }
    if rows.is_empty() && errors.is_empty() {
        return Err(vec!["aucun type de câble dans le fichier".into()]);
    }
    Ok((rows, errors))
}

fn row(
    line: u32,
    get: &dyn Fn(&str) -> String,
    settings: &MeasurementSettings,
) -> Result<ImportRow, String> {
    let stock = match get("source_longueurs").to_lowercase().as_str() {
        "" | "own" | "propres" | "propre" => "own",
        "inventory" | "inventaire" => "inventory",
        other => {
            return Err(format!(
                "source des longueurs « {other} » : attendu propres ou inventaire"
            ));
        }
    };
    let qty = get("quantite_defaut");
    let default_quantity = if qty.is_empty() {
        1
    } else {
        qty.parse::<u32>()
            .map_err(|_| format!("quantité par défaut « {qty} » : nombre entier attendu"))?
    };
    let archived = match get("archive").to_lowercase().as_str() {
        "" => None,
        "oui" | "yes" | "true" | "1" | "vrai" => Some(true),
        "non" | "no" | "false" | "0" | "faux" => Some(false),
        other => return Err(format!("archivé « {other} » : attendu oui ou non")),
    };
    let text = get("longueurs");
    let um_text = get("longueurs_um");
    let lengths_um = if um_text.is_empty() || stock == "inventory" {
        None
    } else {
        let um = um_text
            .split([';', ',', ' '])
            .filter(|p| !p.is_empty())
            .map(|p| {
                p.parse::<i64>()
                    .map_err(|_| format!("longueurs_um « {p} » : entier de micromètres attendu"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        // `longueurs` edited by hand no longer says the same thing: refuse
        // rather than pick one.
        if !text.is_empty()
            && normalize_list(&text) != normalize_list(&lengths_display(&um, settings))
        {
            return Err(
                "« longueurs » ne correspond plus à « longueurs_um » : videz longueurs_um pour utiliser le texte, ou corrigez-la"
                    .into(),
            );
        }
        Some(um)
    };
    Ok(ImportRow {
        line,
        input: CableTypeInputDto {
            name: get("nom"),
            category: get("categorie"),
            manufacturer: get("fabricant"),
            part_number: get("reference"),
            description: get("description"),
            connector: get("connecteur"),
            color: get("couleur"),
            default_quantity,
            notes: get("notes"),
            stock: stock.into(),
            lengths: text,
        },
        lengths_um,
        archived,
    })
}

/// A lengths text compared loosely (spaces and separators ignored).
fn normalize_list(s: &str) -> Vec<String> {
    s.split([';', '\n'])
        .map(|p| p.split_whitespace().collect::<String>())
        .filter(|p| !p.is_empty())
        .collect()
}

/// Sort `ligne N : ...` messages by line (stable; others first).
pub fn sort_by_line(errors: &mut [String]) {
    let line = |e: &String| {
        e.strip_prefix("ligne ")
            .and_then(|r| r.split(' ').next())
            .and_then(|n| n.parse::<u32>().ok())
            .unwrap_or(0)
    };
    errors.sort_by_key(line);
}
