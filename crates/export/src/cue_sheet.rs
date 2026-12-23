//! Printable cue sheet for the Cues page (ADR-0014, I MISS CUE's "PDF"): one
//! row per cue with room to write notes, plus the server list. Letter,
//! portrait, built-in fonts, no clock: the same input gives the same bytes.

use crate::pdf::{assemble, escape, fit};
use cablepath_app_dto::{CueDto, CueListDto, ServerDto};
use cablepath_showctl::servers::{Action, Item};

const W: i32 = 612;
const H: i32 = 792;
const M: i32 = 36;
const ROW: i32 = 30;
const HEAD: i32 = 26;

/// What the page header prints. `date` is passed in (no clock here).
pub struct CueSheetMeta {
    pub title: String,
    pub date: String,
    pub revision: String,
    pub french: bool,
}

fn pick(m: &CueSheetMeta, fr: &'static str, en: &'static str) -> &'static str {
    if m.french { fr } else { en }
}

/// `m:ss` (or `h:mm:ss`) for a length in ms; empty for zero.
pub fn clock(ms: i64) -> String {
    if ms <= 0 {
        return String::new();
    }
    let s = (ms + 500) / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn action_word(a: &Action, fr: bool) -> String {
    match a {
        Action::On => "ON".into(),
        Action::Off => "OFF".into(),
        Action::Pause => "PAUSE".into(),
        Action::Reset => (if fr { "D\u{e9}but" } else { "Reset" }).into(),
        Action::Value(v) => format!("= {v}"),
    }
}

fn server_name<'a>(servers: &'a [ServerDto], id: &str) -> &'a str {
    servers
        .iter()
        .find(|s| s.id == id)
        .map_or("?", |s| s.name.as_str())
}

fn items_text(items: &[Item], servers: &[ServerDto], fr: bool) -> String {
    items
        .iter()
        .map(|i| {
            format!(
                "{} {} {}",
                server_name(servers, &i.server),
                i.element.label,
                action_word(&i.action, fr)
            )
        })
        .collect::<Vec<_>>()
        .join("; ")
}

/// What the cue does, in one line.
pub fn summary(c: &CueDto, servers: &[ServerDto], fr: bool) -> String {
    use cablepath_app_dto::showcontrol as sc;
    match c.kind.as_str() {
        "memo" => (if fr { "M\u{e9}mo" } else { "Memo" }).into(),
        "wait" => (if fr { "Attente" } else { "Wait" }).into(),
        "light" => format!("{} @ {}", c.channels, clock(c.fade_ms)),
        "osc" => format!("OSC {} {}", c.osc_address, c.osc_args.join(" ")),
        "server" => sc::server_items(&c.payload)
            .map(|i| items_text(&i, servers, fr))
            .unwrap_or_else(|_| "?".into()),
        "goto" => format!(
            "GO TO {}",
            sc::goto_target(&c.payload).unwrap_or_else(|_| "?".into())
        ),
        "countdown" => match sc::countdown_to(&c.payload) {
            Ok(cablepath_showctl::cues::CountdownTo::After(ms)) => {
                format!(
                    "{} {}",
                    if fr {
                        "Compte \u{e0} rebours"
                    } else {
                        "Countdown"
                    },
                    clock(ms)
                )
            }
            Ok(cablepath_showctl::cues::CountdownTo::At(ms)) => format!(
                "{} {:02}:{:02}",
                if fr {
                    "Compte \u{e0} rebours jusqu\u{2019}\u{e0}"
                } else {
                    "Countdown until"
                },
                ms / 3_600_000,
                (ms / 60_000) % 60
            ),
            Err(_) => "?".into(),
        },
        k => k.into(),
    }
}

fn follow(c: &CueDto, fr: bool) -> &'static str {
    match (c.cont.as_str(), fr) {
        ("continue", true) => "Continuer",
        ("continue", false) => "Continue",
        ("follow", true) => "Suivre",
        ("follow", false) => "Follow",
        ("link", true) => "Cha\u{ee}ne",
        ("link", false) => "Link",
        _ => "",
    }
}

fn text(c: &mut String, bold: bool, size: i32, x: i32, y: i32, s: &str) {
    c.push_str(&format!(
        "BT /F{} {size} Tf {x} {y} Td ({}) Tj ET\n",
        if bold { 2 } else { 1 },
        escape(s)
    ));
}

fn page_frame(m: &CueSheetMeta, n: usize, of: usize) -> String {
    let mut c = String::new();
    text(
        &mut c,
        true,
        14,
        M,
        H - M - 12,
        &fit(&m.title, true, 14, 380),
    );
    let right = format!(
        "{} - {} {} - {} {}/{}",
        m.date,
        pick(m, "r\u{e9}v.", "rev."),
        m.revision,
        pick(m, "page", "page"),
        n,
        of
    );
    text(
        &mut c,
        false,
        8,
        W - M - 200,
        H - M - 10,
        &fit(&right, false, 8, 200),
    );
    c
}

/// Columns: x, width, header.
fn columns(m: &CueSheetMeta) -> [(i32, i32, &'static str); 6] {
    [
        (M, 36, "#"),
        (M + 36, 120, pick(m, "Nom", "Name")),
        (M + 156, 190, pick(m, "Action", "Action")),
        (M + 346, 40, pick(m, "Pr\u{e9}", "Pre")),
        (M + 386, 50, pick(m, "Suite", "Next")),
        (M + 436, W - 2 * M - 436, "Notes"),
    ]
}

fn header_row(c: &mut String, m: &CueSheetMeta, y: i32) {
    for (x, w, h) in columns(m) {
        text(c, true, 8, x + 3, y + 8, &fit(h, true, 8, w - 6));
    }
    c.push_str(&format!("0.5 w {M} {y} m {} {y} l S\n", W - M));
}

/// The sheet as a PDF. An empty list still gives one page with the header.
pub fn cue_sheet_pdf(list: &CueListDto, m: &CueSheetMeta) -> Vec<u8> {
    let fr = m.french;
    let per_page = ((H - 2 * M - 40 - HEAD) / ROW).max(1) as usize;
    let servers_h = if list.servers.is_empty() {
        0
    } else {
        14 * (list.servers.len() as i32 + 1) + 8
    };
    let mut rows: Vec<&CueDto> = list.cues.iter().collect();
    let mut pages: Vec<String> = Vec::new();
    // The first page gives room to the server list.
    let first_cap = (((H - 2 * M - 40 - HEAD - servers_h) / ROW).max(1)) as usize;
    let mut cap = first_cap;
    loop {
        let take = cap.min(rows.len());
        let chunk: Vec<&CueDto> = rows.drain(..take).collect();
        let mut c = String::new();
        let mut top = H - M - 30;
        if pages.is_empty() && !list.servers.is_empty() {
            text(&mut c, true, 8, M, top - 8, pick(m, "Serveurs", "Servers"));
            top -= 14;
            for s in &list.servers {
                let line = format!(
                    "{}  -  {}  {}{}",
                    s.name,
                    s.kind,
                    s.host,
                    if s.port > 0 {
                        format!(":{}", s.port)
                    } else {
                        String::new()
                    }
                );
                text(
                    &mut c,
                    false,
                    8,
                    M + 6,
                    top - 8,
                    &fit(&line, false, 8, W - 2 * M - 12),
                );
                top -= 14;
            }
            top -= 8;
        }
        header_row(&mut c, m, top - HEAD + 8);
        let mut y = top - HEAD;
        for cue in chunk {
            y -= ROW;
            let cols = columns(m);
            let cells = [
                cue.number.clone(),
                cue.name.clone(),
                summary(cue, &list.servers, fr),
                clock(cue.pre_wait_ms),
                follow(cue, fr).to_string(),
                String::new(),
            ];
            for ((x, w, _), s) in cols.iter().zip(cells.iter()) {
                text(&mut c, false, 8, x + 3, y + 11, &fit(s, false, 8, w - 6));
            }
            if !cue.armed {
                text(
                    &mut c,
                    false,
                    6,
                    M + 3,
                    y + 3,
                    pick(m, "d\u{e9}sarm\u{e9}e", "disarmed"),
                );
            }
            c.push_str(&format!("0.25 w {M} {y} m {} {y} l S\n", W - M));
        }
        pages.push(c);
        if rows.is_empty() {
            break;
        }
        cap = per_page;
    }
    let of = pages.len();
    let pages: Vec<String> = pages
        .into_iter()
        .enumerate()
        .map(|(i, body)| page_frame(m, i + 1, of) + &body)
        .collect();
    assemble(&pages, W, H, &m.title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cablepath_app_dto::showcontrol::{goto_payload, server_payload};
    use cablepath_showctl::servers::{ElementKind, ElementRef};

    fn meta(french: bool) -> CueSheetMeta {
        CueSheetMeta {
            title: "Show A".into(),
            date: "2026-12-22".into(),
            revision: "B".into(),
            french,
        }
    }

    fn cue(id: i64, n: &str, kind: &str, payload: String) -> CueDto {
        CueDto {
            id,
            number: n.into(),
            name: format!("Cue {n}"),
            kind: kind.into(),
            payload,
            armed: true,
            cont: "none".into(),
            ..CueDto::default()
        }
    }

    fn list() -> CueListDto {
        let item = Item {
            server: "r".into(),
            element: ElementRef {
                kind: ElementKind::Clip,
                uuid: "1".into(),
                label: "Ocean".into(),
                parent: String::new(),
            },
            action: Action::On,
        };
        CueListDto {
            cues: vec![
                cue(1, "1", "memo", String::new()),
                cue(2, "2", "server", server_payload(&[item])),
                cue(3, "3", "goto", goto_payload("1")),
            ],
            servers: vec![ServerDto {
                id: "r".into(),
                kind: "resolume".into(),
                name: "Arena".into(),
                host: "192.168.1.20".into(),
                port: 8080,
                ..ServerDto::default()
            }],
            ..CueListDto::default()
        }
    }

    fn has(pdf: &[u8], s: &str) -> bool {
        pdf.windows(s.len()).any(|w| w == s.as_bytes())
    }

    #[test]
    fn sheet_lists_cues_actions_and_servers() {
        let pdf = cue_sheet_pdf(&list(), &meta(false));
        assert!(pdf.starts_with(b"%PDF-1.4"));
        for s in [
            "Show A",
            "Arena",
            "192.168.1.20:8080",
            "Arena Ocean ON",
            "GO TO 1",
            "Cue 2",
        ] {
            assert!(has(&pdf, s), "{s}");
        }
        assert!(has(&cue_sheet_pdf(&list(), &meta(true)), "Serveurs"));
    }

    #[test]
    fn same_input_same_bytes() {
        assert_eq!(
            cue_sheet_pdf(&list(), &meta(false)),
            cue_sheet_pdf(&list(), &meta(false))
        );
    }

    #[test]
    fn long_lists_run_over_pages_and_empty_lists_still_print() {
        let mut l = CueListDto::default();
        assert!(cue_sheet_pdf(&l, &meta(false)).starts_with(b"%PDF"));
        for i in 0..60 {
            l.cues.push(cue(i, &i.to_string(), "memo", String::new()));
        }
        let pdf = cue_sheet_pdf(&l, &meta(false));
        assert!(has(&pdf, "/Count 3") || has(&pdf, "/Count 4"), "paged");
        assert!(has(&pdf, "Cue 59"));
    }

    #[test]
    fn clock_formats() {
        assert_eq!(clock(0), "");
        assert_eq!(clock(5000), "0:05");
        assert_eq!(clock(125_000), "2:05");
        assert_eq!(clock(3_725_000), "1:02:05");
    }
}
