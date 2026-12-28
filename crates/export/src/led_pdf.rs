//! LED wall drawing set as one PDF (Tabloid landscape): system summary, per wall a data map, a power
//! map and a rear (build side) view, the cable schedule, the bill of materials and one pixel map per
//! processor. Every figure comes from the planner's engine; nothing is computed here. Same
//! hand-written writer as the cable PDF: built-in fonts, no clock, the same input gives the same bytes.

use crate::pdf::{assemble, escape, fit};
use cablepath_ledwall::analysis::Report;
use cablepath_ledwall::labels::{self, Lang};
use cablepath_ledwall::{Cell, LedProject, RigItem, Wall, schedule, text};

const W: i32 = 1224;
const H: i32 = 792;
const M: i32 = 36;
/// Height of the title block at the bottom of every sheet.
const TB: i32 = 54;

/// What the title block prints. `date` is passed in (no clock here).
pub struct LedPdfMeta {
    pub date: String,
    pub revision: String,
    pub lang: Lang,
}

/// The built-in fonts have no prime or double prime: feet and inches use the ASCII marks.
pub(crate) fn plain(s: &str) -> String {
    s.replace('\u{2032}', "'").replace('\u{2033}', "\"")
}

fn fr(m: &LedPdfMeta, a: &'static str, b: &'static str) -> &'static str {
    if m.lang == Lang::Fr { a } else { b }
}

/// HSL (degrees, percent) to a PDF `r g b` triple.
fn hsl(h: u32, s: f64, l: f64) -> String {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let hp = f64::from(h % 360) / 60.0;
    let x = c * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r, g, b) = match hp as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = l - c / 2.0;
    format!("{:.3} {:.3} {:.3}", r + m, g + m, b + m)
}

/// The same color rule as the Video & LED page's maps.
fn run_rgb(index: u32) -> String {
    hsl((index * 47) % 360, 0.55, 0.42)
}

#[derive(Default)]
struct Sheet {
    c: String,
}

impl Sheet {
    fn text(&mut self, bold: bool, size: i32, x: i32, y: i32, s: &str, rgb: &str) {
        self.c.push_str(&format!(
            "{rgb} rg BT /F{} {size} Tf {x} {y} Td ({}) Tj ET\n0 g\n",
            if bold { 2 } else { 1 },
            escape(s)
        ));
    }
    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, fill: Option<&str>, stroke: f64) {
        if let Some(f) = fill {
            self.c
                .push_str(&format!("{f} rg {x:.1} {y:.1} {w:.1} {h:.1} re f\n0 g\n"));
        }
        if stroke > 0.0 {
            self.c
                .push_str(&format!("{stroke} w {x:.1} {y:.1} {w:.1} {h:.1} re S\n"));
        }
    }
    fn line(&mut self, pts: &[(f64, f64)], rgb: &str, w: f64) {
        if pts.len() < 2 {
            return;
        }
        let mut s = format!("{rgb} RG {w} w {:.1} {:.1} m ", pts[0].0, pts[0].1);
        for p in &pts[1..] {
            s.push_str(&format!("{:.1} {:.1} l ", p.0, p.1));
        }
        s.push_str("S\n0 G\n");
        self.c.push_str(&s);
    }
}

/// A sheet with its frame and title block already drawn.
fn sheet(
    p: &LedProject,
    m: &LedPdfMeta,
    no: &str,
    title: &str,
    view: &str,
    n: usize,
    of: usize,
) -> Sheet {
    let mut s = Sheet::default();
    s.rect(
        f64::from(M),
        f64::from(M),
        f64::from(W - 2 * M),
        f64::from(H - 2 * M),
        None,
        1.0,
    );
    s.rect(
        f64::from(M),
        f64::from(M),
        f64::from(W - 2 * M),
        f64::from(TB),
        None,
        0.5,
    );
    let project = if p.name.is_empty() { "-" } else { &p.name };
    s.text(true, 14, M + 8, M + 34, &fit(title, true, 14, 520), "0 0 0");
    s.text(
        false,
        9,
        M + 8,
        M + 18,
        &fit(view, false, 9, 520),
        "0.3 0.3 0.3",
    );
    s.text(
        false,
        9,
        M + 8,
        M + 6,
        &fit(
            &format!("{} - {} - {}", project, p.client, p.venue),
            false,
            9,
            520,
        ),
        "0.3 0.3 0.3",
    );
    let who = if p.company.is_empty() {
        &p.designer
    } else {
        &p.company
    };
    let listed = !p.revisions.is_empty();
    s.text(
        false,
        9,
        640,
        M + 34,
        &fit(who, false, 9, if listed { 130 } else { 260 }),
        "0 0 0",
    );
    revisions(&mut s, p);
    s.text(
        false,
        9,
        640,
        M + 18,
        &format!("{} {}", fr(m, "Rév.", "Rev."), m.revision),
        "0 0 0",
    );
    s.text(false, 9, 640, M + 6, &m.date, "0 0 0");
    s.text(true, 16, W - M - 170, M + 28, no, "0 0 0");
    s.text(
        false,
        9,
        W - M - 170,
        M + 8,
        &format!("{} {n} / {of}", fr(m, "FEUILLE", "SHEET")),
        "0.3 0.3 0.3",
    );
    // The revisions table takes the disclaimer's place in the title block: it moves just above.
    let (dx, dy) = if listed {
        (M + 8, M + TB + 4)
    } else {
        (M + 560, M + 46)
    };
    s.text(
        false,
        7,
        dx,
        dy,
        fr(
            m,
            "Outil de planification : vérifier avec les fiches des fabricants.",
            "Planning tool: verify against the manufacturers' data sheets.",
        ),
        "0.45 0.45 0.45",
    );
    s
}

/// The latest five revisions, in the title block between the company and the sheet number.
fn revisions(s: &mut Sheet, p: &LedProject) {
    if p.revisions.is_empty() {
        return;
    }
    const X: i32 = 780;
    s.rect(
        f64::from(X - 6),
        f64::from(M),
        232.0,
        f64::from(TB),
        None,
        0.5,
    );
    s.text(true, 7, X, M + 45, "REVISIONS", "0 0 0");
    let latest = &p.revisions[p.revisions.len().saturating_sub(5)..];
    let mut y = M + 36;
    for r in latest {
        for (dx, w, v) in [
            (0, 22, &r.rev),
            (24, 50, &r.date),
            (76, 122, &r.description),
            (200, 24, &r.by),
        ] {
            s.text(false, 7, X + dx, y, &fit(v, false, 7, w), "0 0 0");
        }
        y -= 8;
    }
}

/// The hardware to tag on a wall, in the same order (and so the same letters) as the screen map.
fn rigging(wall: &Wall) -> Vec<&RigItem> {
    wall.rig.iter().filter(|i| i.quantity(wall) > 0).collect()
}

fn letter(i: usize) -> String {
    char::from(b'A' + (i % 26) as u8).to_string()
}

/// Height the rigging schedule needs under the grid.
fn schedule_height(items: usize) -> f64 {
    if items == 0 {
        0.0
    } else {
        40.0 + 11.0 * items as f64
    }
}

/// The lettered schedule of the tags drawn on the build sheet.
fn rig_schedule(s: &mut Sheet, wall: &Wall, m: &LedPdfMeta) {
    let items = rigging(wall);
    if items.is_empty() {
        return;
    }
    let mut y = M + TB + 6 + schedule_height(items.len()) as i32 - 10;
    let x = M + 24;
    s.text(
        true,
        9,
        x,
        y,
        fr(m, "QUINCAILLERIE DE SUSPENSION", "RIGGING HARDWARE"),
        "0 0 0",
    );
    y -= 12;
    for (dx, head) in [
        (0, fr(m, "REP.", "TAG")),
        (40, fr(m, "ARTICLE", "ITEM")),
        (300, fr(m, "QTÉ", "QTY")),
        (350, fr(m, "COLONNES", "COLUMNS")),
    ] {
        s.text(true, 8, x + dx, y, head, "0 0 0");
    }
    for (i, it) in items.iter().enumerate() {
        y -= 11;
        let name = if it.per_point > 1 {
            format!("{} (x{})", it.name, it.per_point)
        } else {
            it.name.clone()
        };
        let columns: Vec<String> = it
            .attach_columns(wall)
            .iter()
            .map(|c| format!("C{}", c + 1))
            .collect();
        for (dx, w, v) in [
            (0, 34, letter(i)),
            (40, 254, name),
            (300, 44, it.quantity(wall).to_string()),
            (350, 700, columns.join(", ")),
        ] {
            s.text(false, 8, x + dx, y, &fit(&v, false, 8, w), "0 0 0");
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum View {
    Data,
    Power,
    Rear,
}

/// One wall's panel grid in the drawing area. `mirror` flips left and right (rear view).
fn draw_wall(s: &mut Sheet, p: &LedProject, rep: &Report, wi: usize, view: View) {
    let wall = &p.walls[wi];
    let (cols, rows) = (f64::from(wall.cols.max(1)), f64::from(wall.rows.max(1)));
    let below = if view == View::Rear {
        schedule_height(rigging(wall).len())
    } else {
        0.0
    };
    let (ax, ay) = (f64::from(M + 24), f64::from(M + TB + 40) + below);
    let (aw, ah) = (
        f64::from(W - 2 * M - 48),
        f64::from(H - 2 * M - TB - 110) - below,
    );
    let cell = (aw / cols).min(ah / rows);
    let (ox, oy) = (ax + (aw - cell * cols) / 2.0, ay + (ah - cell * rows) / 2.0);
    let mirror = view == View::Rear;
    let pos = |c: Cell| -> (f64, f64) {
        let ci = if mirror { wall.cols - 1 - c.c } else { c.c };
        (
            ox + f64::from(ci) * cell,
            oy + (rows - 1.0 - f64::from(c.r)) * cell,
        )
    };
    let Some(r) = rep.walls.get(&wi) else { return };
    // Who owns each cell: data run (or circuit) index.
    let mut owner: std::collections::BTreeMap<Cell, (u32, String)> = Default::default();
    let mut paths: Vec<(u32, Vec<Cell>)> = Vec::new();
    if view == View::Power {
        for (i, pr) in r.power_runs.iter().enumerate() {
            for c in &pr.cells {
                owner.insert(*c, (i as u32, pr.label.clone()));
            }
            for leg in &pr.legs {
                paths.push((i as u32, leg.clone()));
            }
        }
    } else {
        for d in &r.data_runs {
            for c in &d.cells {
                owner.insert(*c, (d.port_index, d.label.clone()));
            }
            paths.push((d.port_index, d.cells.clone()));
        }
    }
    for rr in 0..wall.rows {
        for cc in 0..wall.cols {
            let c = Cell::new(cc, rr);
            let (x, y) = pos(c);
            match owner.get(&c) {
                Some((idx, _)) => s.rect(x, y, cell, cell, Some(&run_rgb(*idx)), 0.5),
                None => s.rect(x, y, cell, cell, Some("0.85 0.85 0.85"), 0.25),
            }
            if cell >= 20.0 && owner.contains_key(&c) {
                let label = format!("{}.{}", cc + 1, rr + 1);
                s.text(false, 6, x as i32 + 2, y as i32 + 3, &label, "1 1 1");
            }
        }
    }
    // The chain of each run, panel to panel, with the run's label on its first panel.
    for (_, cells) in &paths {
        let pts: Vec<(f64, f64)> = cells
            .iter()
            .map(|c| {
                let (x, y) = pos(*c);
                (x + cell / 2.0, y + cell / 2.0)
            })
            .collect();
        s.line(&pts, "1 1 1", 1.0);
    }
    let size = ((cell * 0.28) as i32).clamp(6, 12);
    let mut seen = std::collections::BTreeSet::new();
    for (idx, cells) in &paths {
        if let Some(first) = cells.first()
            && let Some((_, label)) = owner.get(first)
            && seen.insert((*idx, label.clone()))
        {
            let (x, y) = pos(*first);
            s.text(
                true,
                size,
                x as i32 + 2,
                (y + cell - f64::from(size) - 2.0) as i32,
                &fit(label, true, size, cell as i32 - 3),
                "1 1 1",
            );
        }
    }
    if view == View::Rear {
        rig_tags(s, wall, cell, pos);
    }
}

/// A lettered tag on each attach column: along the top row of a flown wall (hang points), along
/// the bottom row of a ground stack (base positions).
fn rig_tags(s: &mut Sheet, wall: &Wall, cell: f64, pos: impl Fn(Cell) -> (f64, f64)) {
    let items = rigging(wall);
    let row = if wall.flown {
        wall.rows.saturating_sub(1)
    } else {
        0
    };
    let (w, h) = (11.0, 10.0);
    for (i, it) in items.iter().enumerate() {
        let dx = (i as f64 - (items.len() as f64 - 1.0) / 2.0) * (w + 2.0);
        for c in it.attach_columns(wall) {
            let (x, y) = pos(Cell::new(c, row));
            let cx = x + cell / 2.0 + dx;
            let cy = if wall.flown { y + cell - 7.0 } else { y + 7.0 };
            s.rect(
                cx - w / 2.0,
                cy - h / 2.0,
                w,
                h,
                Some("0.122 0.271 0.565"),
                0.5,
            );
            s.text(
                true,
                7,
                (cx - 2.5) as i32,
                (cy - 2.5) as i32,
                &letter(i),
                "1 1 1",
            );
        }
    }
}

fn summary(
    p: &LedProject,
    rep: &Report,
    m: &LedPdfMeta,
    no: usize,
    of: usize,
    index: &[(String, String)],
) -> Sheet {
    let mut s = sheet(
        p,
        m,
        "LED-001",
        fr(m, "Sommaire du système", "System summary"),
        fr(m, "Sommaire", "Summary"),
        no,
        of,
    );
    let t = &rep.totals;
    let kg = (t.grams as f64 / 100.0).round() / 10.0;
    let rows = [
        (fr(m, "Murs", "Walls"), p.walls.len().to_string()),
        (fr(m, "Panneaux", "Panels"), t.panels.to_string()),
        (
            fr(m, "Pixels", "Pixels"),
            format!("{:.2} MP", t.pixels as f64 / 1e6),
        ),
        (
            fr(m, "Circuits de données", "Data runs"),
            t.data_runs.to_string(),
        ),
        (
            fr(m, "Circuits d'alimentation", "Power circuits"),
            t.circuits.to_string(),
        ),
        (fr(m, "Poids", "Weight"), format!("{kg:.1} kg")),
        (
            fr(m, "Puissance max", "Power max"),
            format!("{:.2} kW", t.w_max as f64 / 1000.0),
        ),
        (
            fr(m, "Puissance typique", "Power typical"),
            format!("{:.2} kW", t.w_avg as f64 / 1000.0),
        ),
        (
            fr(m, "Chaleur (typ.)", "Heat (typ.)"),
            format!("{} BTU/h", t.btu_per_hour()),
        ),
    ];
    let mut y = H - M - 40;
    for (k, v) in rows {
        s.text(true, 11, M + 20, y, k, "0 0 0");
        s.text(false, 11, M + 220, y, &v, "0 0 0");
        y -= 18;
    }
    y -= 14;
    s.text(true, 12, M + 20, y, fr(m, "Feuilles", "Sheets"), "0 0 0");
    y -= 16;
    for (no, title) in index {
        if y < M + TB + 20 {
            break;
        }
        s.text(
            false,
            9,
            M + 20,
            y,
            &format!("{no}  {}", fit(title, false, 9, 520)),
            "0 0 0",
        );
        y -= 12;
    }
    s
}

fn table_sheets(
    p: &LedProject,
    m: &LedPdfMeta,
    first_no: &str,
    title: &str,
    cols: &[(&str, i32)],
    rows: &[Vec<String>],
) -> Vec<Sheet> {
    let per = ((H - 2 * M - TB - 70) / 12) as usize;
    let chunks: Vec<&[Vec<String>]> = if rows.is_empty() {
        vec![&[]]
    } else {
        rows.chunks(per).collect()
    };
    let mut out = Vec::new();
    for (i, ch) in chunks.iter().enumerate() {
        let no = if i == 0 {
            first_no.to_string()
        } else {
            format!("{first_no}-{}", i + 1)
        };
        let mut s = sheet(p, m, &no, title, title, 0, 0);
        let mut x = M + 12;
        let top = H - M - 30;
        for (name, w) in cols {
            s.text(true, 8, x, top, &fit(name, true, 8, w - 6), "0 0 0");
            x += w;
        }
        s.line(
            &[
                (f64::from(M + 10), f64::from(top - 4)),
                (f64::from(W - M - 10), f64::from(top - 4)),
            ],
            "0 0 0",
            0.8,
        );
        let mut y = top - 16;
        for r in *ch {
            let mut x = M + 12;
            for (i, (_, w)) in cols.iter().enumerate() {
                s.text(
                    false,
                    8,
                    x,
                    y,
                    &fit(&plain(&r[i]), false, 8, w - 6),
                    "0 0 0",
                );
                x += w;
            }
            y -= 12;
        }
        out.push(s);
    }
    out
}

/// The whole drawing set. `None` when the project has no wall.
pub fn led_drawing_set_pdf(p: &LedProject, rep: &Report, m: &LedPdfMeta) -> Option<Vec<u8>> {
    if p.walls.is_empty() {
        return None;
    }
    let mut sheets: Vec<(String, String, Sheet)> = Vec::new(); // (no, title, sheet)
    let mut n = 1;
    for (wi, w) in p.walls.iter().enumerate() {
        let wn = wi + 1;
        for (view, code, label_fr, label_en, view_fr, view_en) in [
            (
                View::Data,
                1,
                "Données",
                "Data",
                "CÔTÉ PUBLIC",
                "AUDIENCE SIDE",
            ),
            (
                View::Power,
                2,
                "Alimentation",
                "Power",
                "CÔTÉ PUBLIC",
                "AUDIENCE SIDE",
            ),
            (
                View::Rear,
                3,
                "Structure et montage",
                "Structure & build",
                "ARRIÈRE (CÔTÉ MONTAGE)",
                "REAR (BUILD SIDE)",
            ),
        ] {
            n += 1;
            let no = format!("LED-{code}{wn:02}");
            let title = format!("{} - {}", w.name, fr(m, label_fr, label_en));
            let mut s = sheet(p, m, &no, &title, fr(m, view_fr, view_en), 0, 0);
            draw_wall(&mut s, p, rep, wi, view);
            if view == View::Rear {
                rig_schedule(&mut s, &p.walls[wi], m);
            }
            sheets.push((no, title, s));
        }
    }
    let units = p.settings.units;
    let _ = units;
    // Cable schedule.
    let all: Vec<usize> = (0..p.walls.len()).collect();
    let lines = schedule::cables(p, rep, &all);
    let cols = [
        (fr(m, "MUR", "WALL"), 150),
        (fr(m, "CIRCUIT", "RUN"), 90),
        (fr(m, "TYPE", "TYPE"), 130),
        (fr(m, "DE", "FROM"), 150),
        (fr(m, "À", "TO"), 120),
        (fr(m, "PNX", "PNL"), 50),
        (fr(m, "LONGUEUR", "LENGTH"), 90),
        (fr(m, "NOTE", "NOTE"), 360),
    ];
    let rows: Vec<Vec<String>> = lines
        .iter()
        .map(|l| {
            vec![
                l.wall.clone(),
                l.run.clone(),
                labels::medium_name(l.medium, m.lang).to_string(),
                l.from.clone(),
                l.to.clone(),
                l.panels.to_string(),
                l.length.map_or(String::new(), |v| {
                    labels::length_text(v.um(), p.settings.units)
                }),
                labels::note_text(&l.note, m.lang),
            ]
        })
        .collect();
    for (i, s) in table_sheets(
        p,
        m,
        "LED-401",
        fr(m, "Liste de câbles", "Cable schedule"),
        &cols,
        &rows,
    )
    .into_iter()
    .enumerate()
    {
        n += 1;
        sheets.push((
            format!(
                "LED-401{}",
                if i == 0 {
                    String::new()
                } else {
                    format!("-{}", i + 1)
                }
            ),
            fr(m, "Liste de câbles", "Cable schedule").to_string(),
            s,
        ));
    }
    // Bill of materials.
    let bom = schedule::bom(p, rep, &all, 5);
    let cols = [
        (fr(m, "CATÉGORIE", "CATEGORY"), 160),
        (fr(m, "ARTICLE", "ITEM"), 520),
        (fr(m, "QTÉ", "QTY"), 80),
        (fr(m, "RECHANGE", "SPARES"), 90),
        (fr(m, "TOTAL", "TOTAL"), 80),
    ];
    let rows: Vec<Vec<String>> = bom
        .iter()
        .map(|b| {
            vec![
                text::category_name(b.category, m.lang).to_string(),
                text::bom_text(&b.item, m.lang),
                b.qty.to_string(),
                b.spares.to_string(),
                b.total().to_string(),
            ]
        })
        .collect();
    for s in table_sheets(
        p,
        m,
        "LED-501",
        fr(m, "Nomenclature", "Bill of materials"),
        &cols,
        &rows,
    ) {
        n += 1;
        sheets.push((
            "LED-501".into(),
            fr(m, "Nomenclature", "Bill of materials").to_string(),
            s,
        ));
    }
    // Pixel map per processor: the input canvas with each wall's window.
    for (pi, pr) in p.processors.iter().enumerate() {
        let Some(r) = rep.processors.get(&pr.id) else {
            continue;
        };
        n += 1;
        let no = format!("LED-6{:02}", pi + 1);
        let title = format!("{} - {}", pr.name, fr(m, "Carte de pixels", "Pixel map"));
        let mut s = sheet(
            p,
            m,
            &no,
            &title,
            &format!(
                "{} {}x{}",
                fr(m, "TOILE D'ENTRÉE", "INPUT CANVAS"),
                pr.input_w,
                pr.input_h
            ),
            0,
            0,
        );
        let (ax, ay) = (f64::from(M + 24), f64::from(M + TB + 30));
        let (aw, ah) = (f64::from(W - 2 * M - 48), f64::from(H - 2 * M - TB - 80));
        let k = (aw / f64::from(pr.input_w.max(1))).min(ah / f64::from(pr.input_h.max(1)));
        s.rect(
            ax,
            ay,
            f64::from(pr.input_w) * k,
            f64::from(pr.input_h) * k,
            Some("0.1 0.1 0.1"),
            1.0,
        );
        for sl in &r.slots {
            let (x, y) = (
                ax + sl.x as f64 * k,
                ay + (f64::from(pr.input_h) - sl.y as f64 - sl.h as f64) * k,
            );
            s.rect(
                x,
                y,
                sl.w as f64 * k,
                sl.h as f64 * k,
                Some(&run_rgb(sl.wall as u32 * 3)),
                0.8,
            );
            let label = format!("{} {}x{} @ {},{}", sl.tag, sl.w, sl.h, sl.x, sl.y);
            s.text(
                true,
                9,
                x as i32 + 4,
                (y + sl.h as f64 * k - 12.0) as i32,
                &fit(&label, true, 9, (sl.w as f64 * k) as i32 - 6),
                "1 1 1",
            );
        }
        sheets.push((no, title, s));
    }
    let _ = n;
    // Numbering, then the summary first.
    let index: Vec<(String, String)> = sheets
        .iter()
        .map(|(a, b, _)| (a.clone(), b.clone()))
        .collect();
    let of = sheets.len() + 1;
    let mut pages = vec![summary(p, rep, m, 1, of, &index).c];
    for (i, (_, _, s)) in sheets.into_iter().enumerate() {
        // The sheet number was left at 0 / 0 when drawn: patch it in.
        pages.push(s.c.replace(
            &format!("{} 0 / 0", fr(m, "FEUILLE", "SHEET")),
            &format!("{} {} / {of}", fr(m, "FEUILLE", "SHEET"), i + 2),
        ));
    }
    Some(assemble(&pages, W, H, &format!("{} - LED", p.name)))
}
