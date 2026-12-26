//! Cable needs as CSV (ADR-0015): the totals per department, category and
//! cable type, and the list of cables with the evidence of each one. Measured
//! and provisional lengths stay in separate columns; no total adds them.

use crate::csv::{BOM, Cell, push_record};
use crate::texts::t;
use crate::{ExportError, ExportMeta, len_text};
use cablepath_app_dto::CableDepartmentDto;
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_app_dto::needs::{CableNeedsDto, NeedsStockDto, NeedsTotalsDto};

/// The department's name; its key when the project no longer lists it.
fn department<'a>(key: Option<&'a str>, all: &'a [CableDepartmentDto], l: ExportLang) -> &'a str {
    let Some(key) = key else {
        return t(l, "Sans département");
    };
    all.iter().find(|d| d.key == key).map_or(key, |d| match l {
        ExportLang::En => &d.name_en,
        ExportLang::Fr => &d.name_fr,
    })
}

/// The category's name, from the list itself.
fn category<'a>(key: &'a str, needs: &'a CableNeedsDto, l: ExportLang) -> &'a str {
    needs
        .departments
        .iter()
        .flat_map(|d| &d.categories)
        .find(|c| c.key == key)
        .map_or(key, |c| match l {
            ExportLang::En => &c.name_en,
            ExportLang::Fr => &c.name_fr,
        })
}

fn header(out: &mut String, names: &[String]) {
    let cells: Vec<Cell<'_>> = names.iter().map(|h| Cell::Raw(h)).collect();
    push_record(out, &cells);
}

const COUNTS: usize = 7;

fn count_names(l: ExportLang) -> [&'static str; COUNTS] {
    [
        t(l, "Câbles"),
        t(l, "Mesurés"),
        t(l, "Même parcours"),
        t(l, "Selon la feuille"),
        t(l, "Estimés (mur LED)"),
        t(l, "Dans une baie"),
        t(l, "Sans longueur"),
    ]
}

fn length_names(meta: &ExportMeta) -> [String; 4] {
    let u = meta.length_format.unit_label();
    let names = [
        t(meta.lang, "Longueur mesurée"),
        t(meta.lang, "Longueur provisoire"),
    ];
    let [m, p] = names;
    [
        format!("{m} ({u})"),
        format!("{p} ({u})"),
        format!("{m} (µm)"),
        format!("{p} (µm)"),
    ]
}

/// Counts, then lengths, in the order of [`count_names`] and [`length_names`].
fn numbers(n: &NeedsTotalsDto, meta: &ExportMeta) -> Vec<String> {
    let counts = [
        n.cables,
        n.measured,
        n.same_path,
        n.sheet,
        n.estimated,
        n.in_rack,
        n.no_length,
    ];
    let lengths = [n.measured_um, n.provisional_um];
    let text = lengths.map(|v| {
        v.map_or_else(
            || t(meta.lang, "non calculée").to_string(),
            |um| len_text(um, &meta.length_format),
        )
    });
    let um = lengths.map(|v| v.map(|n| n.to_string()).unwrap_or_default());
    counts
        .iter()
        .map(u32::to_string)
        .chain(text)
        .chain(um)
        .collect()
}

fn pieces(stock: &[NeedsStockDto], count: fn(&NeedsStockDto) -> u32, meta: &ExportMeta) -> String {
    let lines = stock.iter().filter(|s| count(s) > 0);
    let text = lines.map(|s| {
        let length = len_text(s.length_um, &meta.length_format);
        format!("{} × {length}", count(s))
    });
    text.collect::<Vec<_>>().join(" | ")
}

/// Three blocks with a blank line between them, each with its own header: one
/// row per cable type with the pieces to pull, where adding up a column counts
/// each cable once; the totals per category, department and project, which must
/// not be added to it nor to each other; what to check, when there is something.
pub fn cable_needs_csv(
    needs: &CableNeedsDto,
    departments: &[CableDepartmentDto],
    meta: &ExportMeta,
) -> Result<Vec<u8>, ExportError> {
    crate::check_generated_at(&meta.generated_at)?;
    let l = meta.lang;
    let mut out = String::from(BOM);
    let shared: Vec<String> = count_names(l)
        .map(String::from)
        .into_iter()
        .chain(length_names(meta))
        .collect();

    let mut names: Vec<String> = [
        t(l, "Département"),
        t(l, "Catégorie"),
        t(l, "Type de câble"),
    ]
    .map(String::from)
    .to_vec();
    names.extend(shared.iter().cloned());
    names.extend(
        [
            t(l, "Pièces mesurées"),
            t(l, "Pièces provisoires"),
            t(l, "Sans pièce de stock"),
            t(l, "Règles"),
        ]
        .map(String::from),
    );
    header(&mut out, &names);
    for d in &needs.departments {
        for c in &d.categories {
            for ty in &c.types {
                let numbers = numbers(&ty.totals, meta);
                let measured = pieces(&ty.stock, |s| s.measured, meta);
                let provisional = pieces(&ty.stock, |s| s.provisional, meta);
                let n = &ty.totals;
                let without = (n.without_stock + n.in_rack + n.no_length).to_string();
                let name = ty.cable_type.as_deref();
                let mut cells = vec![
                    Cell::Text(department(d.key.as_deref(), departments, l)),
                    Cell::Text(category(&c.key, needs, l)),
                    Cell::Text(name.unwrap_or(t(l, "Type non choisi"))),
                ];
                cells.extend(numbers.iter().map(|n| Cell::Raw(n)));
                cells.extend([
                    Cell::Raw(&measured),
                    Cell::Raw(&provisional),
                    Cell::Raw(&without),
                    Cell::Text(&needs.rules_version),
                ]);
                push_record(&mut out, &cells);
            }
        }
    }

    push_record(&mut out, &[]);
    let mut names: Vec<String> = [t(l, "Total"), t(l, "Département"), t(l, "Catégorie")]
        .map(String::from)
        .to_vec();
    names.extend(shared);
    header(&mut out, &names);
    let mut total = |subject: [&str; 3], n: &NeedsTotalsDto| {
        let numbers = numbers(n, meta);
        let mut cells = Vec::from(subject.map(Cell::Text));
        cells.extend(numbers.iter().map(|n| Cell::Raw(n)));
        push_record(&mut out, &cells);
    };
    for d in &needs.departments {
        let dep = department(d.key.as_deref(), departments, l);
        for c in &d.categories {
            let cat = category(&c.key, needs, l);
            total([t(l, "Catégorie"), dep, cat], &c.totals);
        }
        total([t(l, "Département"), dep, ""], &d.totals);
    }
    total([t(l, "Projet"), "", ""], &needs.totals);

    if !needs.findings.is_empty() {
        push_record(&mut out, &[]);
        push_record(
            &mut out,
            &[Cell::Raw(t(l, "À vérifier")), Cell::Raw(t(l, "Code"))],
        );
        for f in &needs.findings {
            let message = l.msg(&f.message);
            push_record(&mut out, &[Cell::Text(&message), Cell::Text(&f.code)]);
        }
    }
    Ok(out.into_bytes())
}

fn department_from(code: &str, l: ExportLang) -> &'static str {
    match code {
        "trace" => t(l, "Parcours tracé"),
        "sheet" => t(l, "Feuille de tirage"),
        "power" => t(l, "Câble d'alimentation"),
        "devices" => t(l, "Appareils du schéma"),
        "signal" => t(l, "Signal"),
        "category" => t(l, "Catégorie"),
        "led_wall" => t(l, "Mur LED"),
        _ => "",
    }
}

fn length_from(code: &str, l: ExportLang) -> &'static str {
    match code {
        "measured" => t(l, "Mesurée"),
        "same_path" => t(l, "Même parcours"),
        "sheet" => t(l, "Feuille de tirage (provisoire)"),
        "estimated" => t(l, "Estimation du mur LED (provisoire)"),
        "in_rack" => t(l, "Dans une baie"),
        _ => t(l, "Sans longueur"),
    }
}

/// One row per cable, with where its department and its length come from.
pub fn cable_needs_cables_csv(
    needs: &CableNeedsDto,
    departments: &[CableDepartmentDto],
    meta: &ExportMeta,
) -> Result<Vec<u8>, ExportError> {
    crate::check_generated_at(&meta.generated_at)?;
    let l = meta.lang;
    let fmt = &meta.length_format;
    let mut out = String::from(BOM);
    let names = [
        t(l, "Câble").to_string(),
        t(l, "De").into(),
        t(l, "À").into(),
        t(l, "Département").into(),
        t(l, "Département selon").into(),
        t(l, "Catégorie").into(),
        t(l, "Type de câble").into(),
        t(l, "Longueur selon").into(),
        format!("{} ({})", t(l, "Longueur requise"), fmt.unit_label()),
        t(l, "Longueur requise (µm)").into(),
        t(l, "Stock choisi").into(),
        t(l, "Révision catalogue").into(),
        t(l, "Parcours tracé").into(),
        t(l, "Même parcours que").into(),
        t(l, "Ligne de feuille").into(),
        t(l, "Longueur sur la feuille").into(),
        t(l, "Liens du schéma").into(),
        t(l, "Baie").into(),
        t(l, "Mur LED").into(),
        t(l, "Constats").into(),
        t(l, "Règles").into(),
        t(l, "Moteur").into(),
    ];
    header(&mut out, &names);
    for c in &needs.cables {
        let length = c.length_um.map(|um| len_text(um, fmt)).unwrap_or_default();
        let um = c.length_um.map(|n| n.to_string()).unwrap_or_default();
        let pieces: Vec<String> = c.pieces_um.iter().map(|&p| len_text(p, fmt)).collect();
        let pieces = pieces.join(" + ");
        let links = c.links.join(" | ");
        // A finding names a cable of this list or a sheet line.
        let findings: Vec<String> = needs
            .findings
            .iter()
            .filter(|f| {
                f.cable_id.is_some()
                    && (f.cable_id.as_ref() == Some(&c.id) || f.cable_id == c.sheet_id)
            })
            .map(|f| l.msg(&f.message))
            .collect();
        let findings = findings.join(" | ");
        let text = |v: &Option<String>| v.clone().unwrap_or_default();
        let (from, to, cable_type) = (text(&c.from), text(&c.to), text(&c.cable_type));
        let (revision, route, path) = (
            text(&c.catalog_revision),
            text(&c.route_id),
            text(&c.path_of),
        );
        let (sheet, sheet_length) = (text(&c.sheet_id), text(&c.sheet_length));
        let (rack, led) = (text(&c.rack), text(&c.led));
        push_record(
            &mut out,
            &[
                Cell::Text(&c.id),
                Cell::Text(&from),
                Cell::Text(&to),
                Cell::Text(department(c.department.as_deref(), departments, l)),
                Cell::Raw(department_from(&c.department_from, l)),
                Cell::Text(category(&c.category, needs, l)),
                Cell::Text(&cable_type),
                Cell::Raw(length_from(&c.length_from, l)),
                Cell::Raw(&length),
                Cell::Raw(&um),
                Cell::Raw(&pieces),
                Cell::Text(&revision),
                Cell::Text(&route),
                Cell::Text(&path),
                Cell::Text(&sheet),
                Cell::Text(&sheet_length),
                Cell::Text(&links),
                Cell::Text(&rack),
                Cell::Text(&led),
                Cell::Text(&findings),
                Cell::Text(&needs.rules_version),
                Cell::Text(&needs.engine_version),
            ],
        );
    }
    Ok(out.into_bytes())
}
