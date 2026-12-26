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

/// What a summary row is about: level, department, category, cable type.
type Subject<'a> = [&'a str; 4];

fn summary_row(
    out: &mut String,
    [level, department, category, cable_type]: Subject<'_>,
    totals: &NeedsTotalsDto,
    stock: Option<&[NeedsStockDto]>,
    rules: &str,
    meta: &ExportMeta,
) {
    let counts = [
        totals.cables,
        totals.measured,
        totals.same_path,
        totals.sheet,
        totals.estimated,
        totals.in_rack,
        totals.no_length,
    ]
    .map(|n| n.to_string());
    let lengths = [totals.measured_um, totals.provisional_um];
    let text = lengths.map(|v| {
        v.map_or_else(
            || t(meta.lang, "non calculée").to_string(),
            |um| len_text(um, &meta.length_format),
        )
    });
    let um = lengths.map(|v| v.map(|n| n.to_string()).unwrap_or_default());
    let pieces = |count: fn(&NeedsStockDto) -> u32| {
        let lines = stock.unwrap_or_default().iter();
        lines
            .filter(|s| count(s) > 0)
            .map(|s| {
                let length = len_text(s.length_um, &meta.length_format);
                format!("{} × {length}", count(s))
            })
            .collect::<Vec<_>>()
            .join(" | ")
    };
    let (measured, provisional) = (pieces(|s| s.measured), pieces(|s| s.provisional));
    let without_stock = totals.without_stock.to_string();
    let mut cells = vec![
        Cell::Raw(level),
        Cell::Text(department),
        Cell::Text(category),
        Cell::Text(cable_type),
    ];
    cells.extend(counts.iter().map(|c| Cell::Raw(c)));
    cells.extend(text.iter().chain(&um).map(|c| Cell::Raw(c)));
    cells.extend([
        Cell::Raw(&measured),
        Cell::Raw(&provisional),
        Cell::Raw(&without_stock),
        Cell::Raw(""),
        Cell::Text(rules),
    ]);
    push_record(out, &cells);
}

/// One row per cable type, then the totals of its category, its department
/// and the project, then one row per point to check. The first column says
/// which, so one level can be filtered.
pub fn cable_needs_csv(
    needs: &CableNeedsDto,
    departments: &[CableDepartmentDto],
    meta: &ExportMeta,
) -> Result<Vec<u8>, ExportError> {
    crate::check_generated_at(&meta.generated_at)?;
    let l = meta.lang;
    let u = meta.length_format.unit_label();
    let mut out = String::from(BOM);
    let names = [
        t(l, "Ligne").to_string(),
        t(l, "Département").into(),
        t(l, "Catégorie").into(),
        t(l, "Type de câble").into(),
        t(l, "Câbles").into(),
        t(l, "Mesurés").into(),
        t(l, "Même parcours").into(),
        t(l, "Selon la feuille").into(),
        t(l, "Estimés (mur LED)").into(),
        t(l, "Dans une baie").into(),
        t(l, "Sans longueur").into(),
        format!("{} ({u})", t(l, "Longueur mesurée")),
        format!("{} ({u})", t(l, "Longueur provisoire")),
        format!("{} (µm)", t(l, "Longueur mesurée")),
        format!("{} (µm)", t(l, "Longueur provisoire")),
        t(l, "Pièces mesurées").into(),
        t(l, "Pièces provisoires").into(),
        t(l, "Sans pièce de stock").into(),
        t(l, "Notes").into(),
        t(l, "Règles").into(),
    ];
    header(&mut out, &names);
    let rules = &needs.rules_version;
    for d in &needs.departments {
        let dep = department(d.key.as_deref(), departments, l);
        for c in &d.categories {
            let cat = category(&c.key, needs, l);
            for ty in &c.types {
                let name = ty.cable_type.as_deref();
                let name = name.unwrap_or(t(l, "Type non choisi"));
                let subject = [t(l, "Type de câble"), dep, cat, name];
                summary_row(&mut out, subject, &ty.totals, Some(&ty.stock), rules, meta);
            }
            let subject = [t(l, "Total catégorie"), dep, cat, ""];
            summary_row(&mut out, subject, &c.totals, None, rules, meta);
        }
        let subject = [t(l, "Total département"), dep, "", ""];
        summary_row(&mut out, subject, &d.totals, None, rules, meta);
    }
    let subject = [t(l, "Total projet"), "", "", ""];
    summary_row(&mut out, subject, &needs.totals, None, rules, meta);
    for f in &needs.findings {
        let message = l.msg(&f.message);
        let mut cells: Vec<Cell<'_>> = names.iter().map(|_| Cell::Raw("")).collect();
        cells[0] = Cell::Raw(t(l, "À vérifier"));
        cells[names.len() - 2] = Cell::Text(&message);
        cells[names.len() - 1] = Cell::Text(rules);
        push_record(&mut out, &cells);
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
