//! Export tests on SYNTHETIC data only. Golden values are hand-calculated.

use cablepath_app_core::{SyntheticProject, snapshot};
use cablepath_app_dto::{
    CalculationResultDto, ContributionDto, ContributionSourceDto, FindingDto, ProjectSnapshotDto,
    RouteSummary, SeverityDto, StockLineDto, StockSelectionDto, TakeoffSummaryDto,
    UnresolvedSegmentDto, ValidationDispositionDto, ValidationIssueDto,
};
use cablepath_export::{ExportError, ExportMeta, to_csv, to_pdf, to_xlsx};
use std::io::Read;

const HEADER: &str = "Câble,De,À,Type de câble,Connecteur,Parcours mesuré (ft-in),\
Longueur requise (ft-in),Stock choisi (ft-in),Parcours mesuré (µm),Longueur requise (µm),\
Stock choisi (µm),Révision catalogue,Statut,Segments non mesurés,Constats,Moteur,Notes,\
Longueur feuille (preuve seulement),Validation,Problèmes de validation";

fn meta() -> ExportMeta {
    ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        project_name: "Projet synthétique é".into(),
        generated_at: "2026-11-20T09:30:00Z".into(),
        synthetic: true,
        approved: false,
        length_format: cablepath_app_dto::units::measure::LengthFormat::FEET_INCHES_16,
        validation: Vec::new(),
    }
}

fn sample() -> ProjectSnapshotDto {
    snapshot(&SyntheticProject::new()).unwrap()
}

fn route(id: &str) -> RouteSummary {
    RouteSummary {
        route_id: id.into(),
        label: format!("SYNTHETIC {id}"),
        synthetic: true,
        from: None,
        to: None,
        cable_type: None,
        connector: None,
        notes: String::new(),
        traced: true,
        sheet_length: None,
        drawing: None,
        department: None,
        route_type: None,
        section: None,
    }
}

fn result(id: &str, resolved: bool) -> CalculationResultDto {
    CalculationResultDto {
        engine_version: "engine-test".into(),
        route_id: id.into(),
        contributions: Vec::new(),
        unresolved_segments: Vec::new(),
        measured_path_um: None,
        required_length_um: None,
        stock: StockSelectionDto::Unresolved,
        findings: Vec::new(),
        resolved,
    }
}

/// One unresolved route with hostile text, one resolved route.
fn hand_built() -> ProjectSnapshotDto {
    let mut r1 = route("=R-1");
    r1.from = Some("A, \"main\"".into());
    r1.to = Some("+B\nrack".into());
    r1.cable_type = Some("@cat6".into());
    r1.connector = Some("-RJ45".into());
    let mut u = result("=R-1", false);
    u.unresolved_segments.push(UnresolvedSegmentDto {
        segment_id: "S2".into(),
        source: "x.dxf#S2".into(),
        reason: "spline".into(),
    });
    u.findings.push(FindingDto {
        severity: SeverityDto::Error,
        code: "E1".into(),
        subject: "S2".into(),
        message: "segment non mesuré".into(),
    });
    u.findings.push(FindingDto {
        severity: SeverityDto::Warning,
        code: "W1".into(),
        subject: "R".into(),
        message: "avec, virgule".into(),
    });
    let r2 = route("R-2");
    let mut ok = result("R-2", true);
    ok.measured_path_um = Some(1_000_000);
    ok.required_length_um = Some(1_500_000);
    ok.stock = StockSelectionDto::Selected {
        length_um: 3_048_000,
        catalog_revision: "CAT-1".into(),
    };
    ok.contributions.push(ContributionDto {
        label: "S1".into(),
        source: ContributionSourceDto::Segment {
            segment_id: "S1".into(),
            source: "x.dxf#S1".into(),
        },
        length_um: 1_000_000,
    });
    ProjectSnapshotDto {
        routes: vec![r1, r2],
        results: vec![u, ok],
        summary: TakeoffSummaryDto {
            route_count: 2,
            resolved_count: 1,
            unresolved_route_ids: vec!["=R-1".into()],
            total_required_resolved_um: Some(1_500_000),
            stock: vec![StockLineDto {
                catalog_revision: "CAT-1".into(),
                length_um: 3_048_000,
                count: 1,
            }],
            margins: Vec::new(),
        },
    }
}

fn many(n: usize) -> ProjectSnapshotDto {
    let mut routes = Vec::new();
    let mut results = Vec::new();
    for i in 0..n {
        let id = format!("R-{i:03}");
        let mut r = route(&id);
        r.from = Some(format!("Rack {i}"));
        r.to = Some(format!("Projecteur {i}"));
        let mut c = result(&id, true);
        c.measured_path_um = Some(1_000_000 + i as i64);
        c.required_length_um = Some(2_000_000 + i as i64);
        c.stock = StockSelectionDto::Selected {
            length_um: 3_048_000,
            catalog_revision: "CAT-1".into(),
        };
        routes.push(r);
        results.push(c);
    }
    ProjectSnapshotDto {
        routes,
        results,
        summary: TakeoffSummaryDto {
            route_count: n as u32,
            resolved_count: n as u32,
            unresolved_route_ids: Vec::new(),
            total_required_resolved_um: Some(1),
            stock: vec![StockLineDto {
                catalog_revision: "CAT-1".into(),
                length_um: 3_048_000,
                count: n as u32,
            }],
            margins: Vec::new(),
        },
    }
}

fn csv_text(s: &ProjectSnapshotDto) -> String {
    String::from_utf8(to_csv(s, &meta()).unwrap()).unwrap()
}

// --- CSV ---

#[test]
fn csv_has_bom_crlf_and_the_exact_header() {
    let bytes = to_csv(&sample(), &meta()).unwrap();
    assert_eq!(&bytes[..3], &[0xEF, 0xBB, 0xBF]);
    let text = String::from_utf8(bytes).unwrap();
    let text = text.strip_prefix('\u{feff}').unwrap();
    assert!(text.starts_with(&format!("{HEADER}\r\n")));
    assert!(text.ends_with("\r\n"));
    // No bare LF: every LF is preceded by CR.
    assert!(!text.replace("\r\n", "").contains('\n'));
    // header + 3 routes
    assert_eq!(text.matches("\r\n").count(), 4);
}

#[test]
fn csv_golden_row_for_the_resolved_synthetic_route() {
    // R-001: 12.4 + 6 + 6 (vertical) + 1.5 (slack) = 25.9 m = 25 900 000 um.
    // 25.9 m = 1019.685 in = 16314.96/16 -> 16315/16 = 1019 11/16 in = 84' 11 11/16".
    // Stock 30 m = 1181.1024 in -> 18897.64 -> 18898/16 = 1181 1/8 in = 98' 5 1/8".
    // Measured path 18.4 m = 724.409 in -> 11590.55 -> 11591/16 = 724 7/16 in = 60' 4 7/16".
    let text = csv_text(&sample());
    let row = text.split("\r\n").nth(1).unwrap();
    assert!(row.starts_with("R-001,"), "{row}");
    assert!(
        row.contains("\"60' 4 7/16\"\"\",\"84' 11 11/16\"\"\",\"98' 5 1/8\"\"\""),
        "{row}"
    );
    assert!(
        row.contains(",18400000,25900000,30000000,CAT-2026-01,RÉSOLU,"),
        "{row}"
    );
}

#[test]
fn csv_unresolved_lengths_are_empty_never_zero() {
    let text = csv_text(&hand_built());
    let row = text.split("\r\n").nth(1).unwrap();
    // measured/required/stock ft-in and um: six empty cells, revision empty.
    assert!(row.contains(",,,,,,,NON RÉSOLU,S2,"), "{row}");
    assert!(!row.contains(",0,"), "{row}");
}

#[test]
fn csv_quotes_per_rfc_4180_and_joins_findings() {
    let text = csv_text(&hand_built());
    // from = A, "main"  -> quoted, quotes doubled. to has an LF -> quoted.
    assert!(text.contains("\"A, \"\"main\"\"\""), "{text}");
    assert!(text.contains("\"'+B\nrack\""), "{text}");
    assert!(
        text.contains("\"E1: segment non mesuré | W1: avec, virgule\""),
        "{text}"
    );
}

#[test]
fn csv_guards_formula_injection_on_text_cells_only() {
    let text = csv_text(&hand_built());
    let row = text.split("\r\n").nth(1).unwrap();
    assert!(row.starts_with("'=R-1,"), "{row}");
    assert!(text.contains(",'@cat6,'-RJ45,"), "{text}");
    // Computed numbers are never prefixed.
    let ok = text.split("\r\n").nth(2).unwrap();
    assert!(ok.contains(",1000000,1500000,3048000,"), "{ok}");
    assert!(!ok.contains(",'") && !ok.starts_with('\''), "{ok}");
    // TAB and CR leading characters.
    let mut s = hand_built();
    s.routes[1].from = Some("\tx".into());
    s.routes[1].to = Some("\rx".into());
    let t = csv_text(&s);
    assert!(t.contains("'\tx"), "{t:?}");
    assert!(t.contains("\"'\rx\""), "{t:?}");
}

#[test]
fn csv_guards_formula_behind_leading_blanks() {
    let mut s = hand_built();
    s.routes[1].from = Some("  =1+1".into());
    s.routes[1].to = Some("\n@x".into());
    let t = csv_text(&s);
    assert!(t.contains("'  =1+1"), "{t:?}");
    assert!(t.contains("\"'\n@x\""), "{t:?}");
}

#[test]
fn rejects_mismatched_snapshots_and_bad_dates() {
    let mut s = sample();
    s.results.pop();
    assert!(matches!(
        to_csv(&s, &meta()),
        Err(ExportError::SnapshotMismatch(_))
    ));
    let mut s = sample();
    s.results[0].route_id = "OTHER".into();
    assert!(matches!(
        to_pdf(&s, &meta()),
        Err(ExportError::SnapshotMismatch(_))
    ));
    let mut m = meta();
    m.generated_at = "yesterday".into();
    assert!(matches!(
        to_xlsx(&sample(), &m),
        Err(ExportError::InvalidGeneratedAt(_))
    ));
}

// --- determinism ---

#[test]
fn all_three_formats_are_byte_deterministic() {
    for s in [sample(), hand_built(), many(40)] {
        assert_eq!(to_csv(&s, &meta()).unwrap(), to_csv(&s, &meta()).unwrap());
        assert_eq!(to_xlsx(&s, &meta()).unwrap(), to_xlsx(&s, &meta()).unwrap());
        assert_eq!(to_pdf(&s, &meta()).unwrap(), to_pdf(&s, &meta()).unwrap());
    }
}

// --- XLSX ---

fn zip_entry(bytes: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    let mut f = z.by_name(name).unwrap();
    let mut s = String::new();
    f.read_to_string(&mut s).unwrap();
    s
}

#[test]
fn xlsx_is_a_zip_with_the_six_sheets_in_order() {
    let bytes = to_xlsx(&sample(), &meta()).unwrap();
    assert_eq!(&bytes[..2], b"PK");
    let wb = zip_entry(&bytes, "xl/workbook.xml");
    let names = [
        "Liste de câbles",
        "Détail des parcours",
        "Validation",
        "Constats du moteur",
        "Stock",
        "Info",
    ];
    let mut at = 0;
    for n in names {
        let found = wb[at..]
            .find(&format!("name=\"{n}\""))
            .unwrap_or_else(|| panic!("{n} in {wb}"));
        at += found;
    }
    // Frozen header and autofilter on sheet 1.
    let s1 = zip_entry(&bytes, "xl/worksheets/sheet1.xml");
    assert!(s1.contains("state=\"frozen\""));
    assert!(s1.contains("<autoFilter ref=\"A1:T4\""), "{s1}");
    // Creation time comes from meta, not the clock.
    let core = zip_entry(&bytes, "docProps/core.xml");
    assert!(core.contains("2026-11-20T09:30:00Z"), "{core}");
}

#[test]
fn xlsx_lengths_are_numbers_and_unresolved_cells_are_absent() {
    let bytes = to_xlsx(&hand_built(), &meta()).unwrap();
    let s1 = zip_entry(&bytes, "xl/worksheets/sheet1.xml");
    // R-2 row (row 3): required 1 500 000 as a number in column J.
    assert!(s1.contains("<c r=\"J3\"><v>1500000</v></c>"), "{s1}");
    // Unresolved R-1 row (row 2): no measured/required/stock number cells.
    assert!(!s1.contains("r=\"I2\"") && !s1.contains("r=\"J2\"") && !s1.contains("r=\"K2\""));
    // A leading '=' is stored as text, never as a formula.
    assert!(!s1.contains("<f>"));
}

#[test]
fn xlsx_stock_and_validation_sheets_carry_their_rows() {
    let bytes = to_xlsx(&hand_built(), &meta()).unwrap();
    let ss = zip_entry(&bytes, "xl/sharedStrings.xml");
    for needle in [
        "CAT-1",
        "10' 0\"",
        "W1",
        "Avertissement",
        "BROUILLON",
        "SYNTHÉTIQUE",
        "engine-test",
    ] {
        assert!(ss.contains(needle), "{needle} missing in {ss}");
    }
}

// --- PDF ---

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn count(hay: &[u8], needle: &[u8]) -> usize {
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).rposition(|w| w == needle)
}

/// Check the xref table and return the page count.
fn check_pdf_structure(pdf: &[u8]) -> usize {
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(pdf.ends_with(b"%%EOF"));
    let sx = rfind(pdf, b"startxref\n").unwrap() + "startxref\n".len();
    let end = pdf[sx..].iter().position(|b| *b == b'\n').unwrap();
    let xref: usize = std::str::from_utf8(&pdf[sx..sx + end])
        .unwrap()
        .parse()
        .unwrap();
    assert!(pdf[xref..].starts_with(b"xref\n0 "));
    let head_end = xref + pdf[xref..].iter().position(|b| *b == b'\n').unwrap() + 1;
    let line_end = head_end + pdf[head_end..].iter().position(|b| *b == b'\n').unwrap();
    let n: usize = std::str::from_utf8(&pdf[head_end..line_end])
        .unwrap()
        .split(' ')
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let mut p = line_end + 1;
    assert_eq!(&pdf[p..p + 20], b"0000000000 65535 f \n");
    p += 20;
    for obj in 1..n {
        let e = &pdf[p..p + 20];
        assert_eq!(&e[10..], b" 00000 n \n");
        let off: usize = std::str::from_utf8(&e[..10]).unwrap().parse().unwrap();
        assert!(
            pdf[off..].starts_with(format!("{obj} 0 obj\n").as_bytes()),
            "object {obj} at {off}"
        );
        p += 20;
    }
    assert!(pdf[p..].starts_with(b"trailer\n"));
    // /Length of every stream is exact.
    let mut at = 0;
    while let Some(i) = find(&pdf[at..], b"/Length ") {
        let s = at + i + 8;
        let e = s + pdf[s..].iter().position(|b| *b == b' ').unwrap();
        let len: usize = std::str::from_utf8(&pdf[s..e]).unwrap().parse().unwrap();
        let st = s + find(&pdf[s..], b"stream\n").unwrap() + 7;
        assert_eq!(&pdf[st + len..st + len + 9], b"endstream");
        at = st + len;
    }
    let pages = count(pdf, b"/Type /Page ");
    let declared = format!("/Count {pages} ");
    assert!(find(pdf, declared.as_bytes()).is_some());
    pages
}

#[test]
fn pdf_structure_and_labels() {
    let pdf = to_pdf(&sample(), &meta()).unwrap();
    let pages = check_pdf_structure(&pdf);
    assert_eq!(pages, 1);
    assert!(find(&pdf, b"/MediaBox [0 0 792 612]").is_some());
    assert!(find(&pdf, b"/WinAnsiEncoding").is_some());
    assert!(find(&pdf, b"(Page 1 / 1)").is_some());
    assert!(find(&pdf, b"(BROUILLON)").is_some());
    // SYNTH\311TIQUE: E acute is WinAnsi 0xC9 = octal 311.
    assert!(find(&pdf, b"(SYNTH\\311TIQUE)").is_some());
    assert!(find(&pdf, b"(R-001)").is_some());
    assert!(find(&pdf, b"(84' 11 11/16\")").is_some());
    assert!(find(&pdf, b"CreationDate").is_none());
}

#[test]
fn pdf_encodes_accents_and_replaces_unsupported_characters() {
    let mut m = meta();
    m.approved = true;
    m.synthetic = false;
    m.project_name = "Café à l’Été (a\\b) ☃".into();
    let pdf = to_pdf(&sample(), &m).unwrap();
    // C a f \351 ' ' \340 ' ' l \222 \311 t \351 ; parens and backslash escaped;
    // the snowman has no WinAnsi code and becomes '?'.
    assert!(
        find(&pdf, b"(Caf\\351 \\340 l\\222\\311t\\351 \\(a\\\\b\\) ?)").is_some(),
        "{}",
        String::from_utf8_lossy(&pdf)
    );
    assert!(find(&pdf, b"(APPROUV\\311)").is_some());
    assert!(find(&pdf, b"SYNTH").is_none());
    assert!(
        pdf.iter().all(|b| *b < 0x80 || *b >= 0xC0),
        "only the header comment may be non-ASCII"
    );
}

#[test]
fn pdf_paginates_120_routes_with_repeated_header() {
    let pdf = to_pdf(&many(120), &meta()).unwrap();
    let pages = check_pdf_structure(&pdf);
    // 120 rows at 14 pt in the ~480 pt table body: at least 4 pages.
    assert!(pages >= 4, "pages = {pages}");
    for i in 1..=pages {
        let label = format!("(Page {i} / {pages})");
        assert!(find(&pdf, label.as_bytes()).is_some(), "{label}");
    }
    // Table header and page header on every page.
    assert_eq!(count(&pdf, b"(Statut)"), count(&pdf, b"(BROUILLON)"));
    assert!(count(&pdf, b"(Statut)") >= pages);
    // Every route appears exactly once.
    for i in 0..120 {
        let cell = format!("(R-{i:03})");
        assert_eq!(count(&pdf, cell.as_bytes()), 1, "{cell}");
    }
}

#[test]
fn pdf_truncates_long_text_and_never_prints_zero_for_unresolved() {
    let mut s = hand_built();
    s.routes[1].from = Some("W".repeat(80));
    let pdf = to_pdf(&s, &meta()).unwrap();
    check_pdf_structure(&pdf);
    assert!(find(&pdf, "W".repeat(80).as_bytes()).is_none());
    assert!(find(&pdf, b"WWW...)").is_some());
    assert!(find(&pdf, b"(NON R\\311SOLU)").is_some());
    assert!(find(&pdf, b"(0' 0\")").is_none());
    // Unresolved route listed in the summary.
    assert!(find(&pdf, b"(=R-1)").is_some());
}

#[test]
fn joined_cables_list_every_piece_and_the_um_cell_is_the_sum() {
    // 100' + 50' joined (ADR-0003): 30 480 000 + 15 240 000 um.
    let mut r = result("C-009", true);
    r.measured_path_um = Some(40_000_000);
    r.required_length_um = Some(40_000_000);
    r.stock = StockSelectionDto::Joined {
        lengths_um: vec![30_480_000, 15_240_000],
        catalog_revision: "INV-X/XLR3".into(),
    };
    let snap = ProjectSnapshotDto {
        routes: vec![route("C-009")],
        results: vec![r],
        summary: TakeoffSummaryDto {
            route_count: 1,
            resolved_count: 1,
            unresolved_route_ids: Vec::new(),
            total_required_resolved_um: Some(40_000_000),
            stock: Vec::new(),
            margins: Vec::new(),
        },
    };
    let text = csv_text(&snap);
    let row = text.split("\r\n").nth(1).unwrap();
    assert!(row.contains("\"100' 0\"\" + 50' 0\"\"\""), "{row}");
    assert!(row.contains(",45720000,INV-X/XLR3,"), "{row}");
    assert!(to_xlsx(&snap, &meta()).is_ok());
    assert!(to_pdf(&snap, &meta()).is_ok());
}

// --- Project length format (spec 7A) ---

fn metric_meta() -> ExportMeta {
    use cablepath_app_dto::units::measure::LengthFormat;
    ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        length_format: LengthFormat::METRES_MM,
        validation: Vec::new(),
        ..meta()
    }
}

#[test]
fn exports_use_the_project_format_and_keep_exact_micrometres() {
    // CSV: headers name the unit, display cells use the project format,
    // the µm cells are unchanged.
    let text = String::from_utf8(to_csv(&sample(), &metric_meta()).unwrap()).unwrap();
    let mut lines = text.split("\r\n");
    let header = lines.next().unwrap();
    assert!(
        header.contains(
            "Parcours mesuré (m),Longueur requise (m),Stock choisi (m),Parcours mesuré (µm)"
        ),
        "{header}"
    );
    let row = lines.next().unwrap();
    assert!(
        row.contains(",18.400 m,25.900 m,30.000 m,18400000,25900000,30000000,"),
        "{row}"
    );
    // XLSX: same headers, and the Info sheet states the format and rounding.
    let bytes = to_xlsx(&sample(), &metric_meta()).unwrap();
    let ss = zip_entry(&bytes, "xl/sharedStrings.xml");
    assert!(ss.contains("Longueur requise (m)"), "{ss}");
    assert!(ss.contains("25.900 m"), "{ss}");
    assert!(
        ss.contains(
            "m à 3 décimale(s), arrondi supérieur (jamais plus court) ; valeurs exactes en µm"
        ),
        "{ss}"
    );
    // PDF: column header and value in metres.
    let pdf = to_pdf(&sample(), &metric_meta()).unwrap();
    assert!(find(&pdf, b"(Requise \\(m\\))").is_some());
    assert!(find(&pdf, b"(25.900 m)").is_some());
    // The default (imperial) Info sheet states its format too.
    let info = zip_entry(
        &to_xlsx(&sample(), &meta()).unwrap(),
        "xl/sharedStrings.xml",
    );
    assert!(
        info.contains("ft-in au 1/16 po, arrondi supérieur"),
        "{info}"
    );
}

// --- Validation (spec §12, §14) ---

fn v_issue(
    sev: SeverityDto,
    code: &str,
    object: Option<&str>,
    accepted: bool,
) -> ValidationIssueDto {
    ValidationIssueDto {
        id: format!("{code}:{}", object.unwrap_or("project")),
        severity: sev,
        code: code.into(),
        object_kind: if object.is_some() { "route" } else { "project" }.into(),
        object_id: object.map(str::to_string),
        message: format!("{code} message"),
        action: format!("{code} correction"),
        fix: "none".into(),
        disposition: accepted.then(|| ValidationDispositionDto {
            reviewer: "Revue A".into(),
            reason: "Type confirmé sur place".into(),
            accepted_at: "2026-12-01T04:00:00Z".into(),
        }),
    }
}

fn validated_meta(ids: &[String]) -> ExportMeta {
    ExportMeta {
        lang: cablepath_app_dto::i18n_msg::ExportLang::Fr,
        validation: vec![
            v_issue(
                SeverityDto::Error,
                "MEASUREMENT_INVALID",
                Some(&ids[1]),
                false,
            ),
            v_issue(
                SeverityDto::Warning,
                "CABLE_TYPE_MISSING",
                Some(&ids[0]),
                true,
            ),
            v_issue(
                SeverityDto::Warning,
                "ROUTE_ENDPOINT_MISSING",
                Some(&ids[1]),
                false,
            ),
            v_issue(SeverityDto::Info, "DRAWING_MISSING", None, false),
        ],
        ..meta()
    }
}

#[test]
fn csv_has_a_validation_status_per_cable() {
    let snap = sample();
    let ids: Vec<String> = snap.routes.iter().map(|r| r.route_id.clone()).collect();
    assert!(ids.len() >= 3);
    let text = String::from_utf8(to_csv(&snap, &validated_meta(&ids)).unwrap()).unwrap();
    let rows: Vec<&str> = text.split("\r\n").collect();
    // Accepted warning only: "Accepté", with who and why.
    assert!(
        rows[1].ends_with(",Accepté,CABLE_TYPE_MISSING: CABLE_TYPE_MISSING message [accepté par Revue A : Type confirmé sur place]"),
        "{}",
        rows[1]
    );
    // An open error wins over an open warning; both listed.
    assert!(
        rows[2].ends_with(",Erreur,MEASUREMENT_INVALID: MEASUREMENT_INVALID message | ROUTE_ENDPOINT_MISSING: ROUTE_ENDPOINT_MISSING message"),
        "{}",
        rows[2]
    );
    // No issue: OK, empty list. A project-level issue is on no cable.
    assert!(rows[3].ends_with(",OK,"), "{}", rows[3]);
    // Without validation every cable is OK.
    let plain = csv_text(&snap);
    assert!(plain.split("\r\n").nth(1).unwrap().ends_with(",OK,"));
}

#[test]
fn xlsx_validation_sheet_lists_every_issue_with_its_disposition() {
    let snap = sample();
    let ids: Vec<String> = snap.routes.iter().map(|r| r.route_id.clone()).collect();
    let bytes = to_xlsx(&snap, &validated_meta(&ids)).unwrap();
    let ss = zip_entry(&bytes, "xl/sharedStrings.xml");
    for s in [
        "Sévérité",
        "Disposition",
        "MEASUREMENT_INVALID correction",
        "À corriger",
        "Accepté par Revue A le 2026-12-01T04:00:00Z : Type confirmé sur place",
        "Ouvert",
        "Projet",
        "1 erreur(s) · 2 avertissement(s) dont 1 accepté(s) · 1 info(s)",
    ] {
        assert!(ss.contains(s), "{s} in shared strings");
    }
    // Sheet 3 is the project's validation: header + 4 issues.
    let s3 = zip_entry(&bytes, "xl/worksheets/sheet3.xml");
    assert!(s3.contains("<autoFilter ref=\"A1:F5\""), "{s3}");
    // Deterministic.
    assert_eq!(bytes, to_xlsx(&snap, &validated_meta(&ids)).unwrap());
    // Clean project: the sheet says so.
    let clean = zip_entry(&to_xlsx(&snap, &meta()).unwrap(), "xl/sharedStrings.xml");
    assert!(clean.contains("Aucun problème de validation."));
}

#[test]
fn pdf_has_a_validation_report() {
    let snap = sample();
    let ids: Vec<String> = snap.routes.iter().map(|r| r.route_id.clone()).collect();
    let pdf = to_pdf(&snap, &validated_meta(&ids)).unwrap();
    check_pdf_structure(&pdf);
    let text = String::from_utf8_lossy(&pdf);
    assert!(text.contains("(Rapport de validation)"));
    assert!(text.contains("(MEASUREMENT_INVALID)"));
    assert!(text.contains("(Validation)"));
    assert_eq!(pdf, to_pdf(&snap, &validated_meta(&ids)).unwrap());
    let clean = String::from_utf8_lossy(&to_pdf(&snap, &meta()).unwrap()).into_owned();
    assert!(clean.contains("(Rapport de validation)"));
}

#[test]
fn json_is_versioned_exact_and_deterministic() {
    let snap = sample();
    let a = cablepath_export::to_json(&snap, &meta()).unwrap();
    let b = cablepath_export::to_json(&snap, &meta()).unwrap();
    assert_eq!(a, b);
    let v: serde_json::Value = serde_json::from_slice(&a).unwrap();
    assert_eq!(v["schema"], "stagebay.takeoff");
    assert_eq!(v["schema_version"], 1);
    assert_eq!(v["status"], "draft");
    assert_eq!(v["length_unit"], "micrometre");
    assert_eq!(v["cables"].as_array().unwrap().len(), snap.routes.len());
    assert_eq!(v["results"].as_array().unwrap().len(), snap.results.len());
    // exact micrometres, and unresolved stays null (never 0)
    for (i, r) in snap.results.iter().enumerate() {
        match r.required_length_um {
            Some(um) => assert_eq!(v["results"][i]["required_length_um"], um),
            None => assert!(v["results"][i]["required_length_um"].is_null()),
        }
    }
    // no absolute paths
    let text = String::from_utf8(a).unwrap();
    assert!(!text.contains(":\\") && !text.contains("/home/"));
    // refuses a mismatched snapshot like the other formats
    let mut bad = sample();
    bad.results.pop();
    assert!(cablepath_export::to_json(&bad, &meta()).is_err());
}

#[test]
fn five_lengths_add_up_for_resolved_cables_and_stay_empty_otherwise() {
    let snap = sample();
    let mut resolved = 0;
    for r in &snap.results {
        let f = cablepath_export::five_lengths(r);
        if r.resolved {
            resolved += 1;
            assert_eq!(f.measured_um, r.measured_path_um);
            assert_eq!(f.required_um, r.required_length_um);
            assert_eq!(
                f.measured_um.unwrap() + f.allowance_um.unwrap() + f.slack_um.unwrap(),
                f.required_um.unwrap(),
                "{}",
                r.route_id
            );
        } else {
            assert_eq!(f, Default::default(), "unresolved stays empty, never 0");
        }
    }
    assert!(resolved > 0);
    // JSON carries them and the XLSX has the extra sheet last.
    let v: serde_json::Value =
        serde_json::from_slice(&cablepath_export::to_json(&snap, &meta()).unwrap()).unwrap();
    assert_eq!(
        v["five_lengths"].as_array().unwrap().len(),
        snap.results.len()
    );
    let bytes = to_xlsx(&snap, &meta()).unwrap();
    let wb = zip_entry(&bytes, "xl/workbook.xml");
    assert!(wb.contains("name=\"Cinq longueurs\""), "{wb}");
}
