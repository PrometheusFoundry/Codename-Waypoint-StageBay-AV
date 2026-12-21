//! Words for the planner's findings, in French or English. The analysis returns structured
//! `FindingKind` values and never prose; this is the one place they become sentences, so the UI,
//! exports and tests agree. Numbers are printed as given (pixels with thousands spaces).

use crate::LedProject;
use crate::analysis::{Finding, FindingKind, Level};
use crate::labels::Lang;

fn n(v: u64) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(ch);
    }
    out
}

pub fn level_name(l: Level, lang: Lang) -> &'static str {
    match (l, lang) {
        (Level::Error, Lang::Fr) => "Erreur",
        (Level::Error, Lang::En) => "Error",
        (Level::Warning, Lang::Fr) => "Avertissement",
        (Level::Warning, Lang::En) => "Warning",
        (Level::Info, Lang::Fr) => "Info",
        (Level::Info, Lang::En) => "Info",
    }
}

/// One sentence for a finding, prefixed with the wall name when it belongs to one.
pub fn finding_text(f: &Finding, p: &LedProject, lang: Lang) -> String {
    let fr = lang == Lang::Fr;
    let body = match &f.kind {
        FindingKind::NoPanelType => {
            if fr {
                "Le type de panneau du mur n\u{2019}existe pas.".to_string()
            } else {
                "The wall\u{2019}s panel type does not exist.".to_string()
            }
        }
        FindingKind::PanelExceedsPort => {
            if fr {
                "Un seul panneau contient plus de pixels qu\u{2019}un port n\u{2019}en transporte."
                    .to_string()
            } else {
                "One panel holds more pixels than a port carries.".to_string()
            }
        }
        FindingKind::RunTooLong { run, count, max } => {
            if fr {
                format!(
                    "Le circuit de donn\u{e9}es {} compte {count} panneaux ; {max} au plus.",
                    run + 1
                )
            } else {
                format!("Data run {} has {count} panels; {max} at most.", run + 1)
            }
        }
        FindingKind::Unconnected { count } => {
            if fr {
                format!("{count} panneau(x) actif(s) ne sont dans aucun circuit.")
            } else {
                format!("{count} enabled panel(s) are in no run.")
            }
        }
        FindingKind::Duplicated { count } => {
            if fr {
                format!("{count} panneau(x) sont dans plus d\u{2019}un circuit.")
            } else {
                format!("{count} panel(s) are in more than one run.")
            }
        }
        FindingKind::PowerLegTooLong { count, max } => {
            if fr {
                format!(
                    "Une branche d\u{2019}alimentation compte {count} panneaux ; {max} au plus."
                )
            } else {
                format!("A power leg has {count} panels; {max} at most.")
            }
        }
        FindingKind::NotAssigned { section } => match (section, fr) {
            (Some(s), true) => format!("La section {s} n\u{2019}a pas de processeur."),
            (Some(s), false) => format!("Section {s} has no processor."),
            (None, true) => "Le mur n\u{2019}a pas de processeur.".to_string(),
            (None, false) => "The wall has no processor.".to_string(),
        },
        FindingKind::RunCrossesSection { run, section } => {
            if fr {
                format!("Le circuit {} passe dans la section {section}.", run + 1)
            } else {
                format!("Run {} continues into section {section}.", run + 1)
            }
        }
        FindingKind::FiberPortsExceeded { needed, carried } => {
            if fr {
                format!("{needed} ports utilis\u{e9}s ; les sorties optiques en portent {carried}.")
            } else {
                format!("{needed} ports in use; the optical outputs carry {carried}.")
            }
        }
        FindingKind::SourceOutputMissing { server, output } => {
            if fr {
                format!(
                    "Le serveur {server} n\u{2019}a pas de sortie {}.",
                    output + 1
                )
            } else {
                format!("Server {server} has no output {}.", output + 1)
            }
        }
        FindingKind::InputExceedsOutput {
            server,
            output,
            in_w,
            in_h,
            out_w,
            out_h,
        } => {
            if fr {
                format!(
                    "L\u{2019}entr\u{e9}e {in_w}\u{d7}{in_h} d\u{e9}passe la sortie {} du serveur {server} ({out_w}\u{d7}{out_h}).",
                    output + 1
                )
            } else {
                format!(
                    "Input {in_w}\u{d7}{in_h} exceeds server {server} output {} ({out_w}\u{d7}{out_h}).",
                    output + 1
                )
            }
        }
        FindingKind::RefreshMismatch {
            server,
            output,
            output_mhz,
            project_mhz,
        } => {
            let hz = |m: &u32| format!("{:.3}", f64::from(*m) / 1000.0);
            if fr {
                format!(
                    "La sortie {} du serveur {server} est \u{e0} {} Hz ; le projet est \u{e0} {} Hz.",
                    output + 1,
                    hz(output_mhz),
                    hz(project_mhz)
                )
            } else {
                format!(
                    "Server {server} output {} runs at {} Hz; the project is at {} Hz.",
                    output + 1,
                    hz(output_mhz),
                    hz(project_mhz)
                )
            }
        }
        FindingKind::OutputFeedsSeveral {
            server,
            output,
            count,
        } => {
            if fr {
                format!(
                    "La sortie {} du serveur {server} alimente {count} processeurs : un r\u{e9}partiteur est requis.",
                    output + 1
                )
            } else {
                format!(
                    "Server {server} output {} feeds {count} processors: a splitter is needed.",
                    output + 1
                )
            }
        }
        FindingKind::MosaicTooSmall {
            server,
            cols,
            rows,
            outputs,
        } => {
            if fr {
                format!(
                    "La mosa\u{ef}que {cols}\u{d7}{rows} du serveur {server} est trop petite pour {outputs} sorties."
                )
            } else {
                format!(
                    "Server {server} mosaic {cols}\u{d7}{rows} is too small for {outputs} outputs."
                )
            }
        }
        FindingKind::NoInput => {
            if fr {
                "Aucune entr\u{e9}e assign\u{e9}e au processeur.".to_string()
            } else {
                "No input is assigned to the processor.".to_string()
            }
        }
        FindingKind::PortOverCapacity {
            port,
            pixels,
            capacity,
        } => {
            if fr {
                format!(
                    "Le port {port} porte {} px ; sa capacit\u{e9} est {} px.",
                    n(*pixels),
                    n(*capacity)
                )
            } else {
                format!(
                    "Port {port} carries {} px; its capacity is {} px.",
                    n(*pixels),
                    n(*capacity)
                )
            }
        }
        FindingKind::PortShared { port, runs } => {
            if fr {
                format!("Le port {port} est partag\u{e9} par {runs} circuits.")
            } else {
                format!("Port {port} is shared by {runs} runs.")
            }
        }
        FindingKind::NeedsMorePorts {
            needed,
            available,
            add_distro,
        } => match (add_distro, fr) {
            (Some(d), true) => format!(
                "{needed} ports requis, {available} disponibles : ajoutez le r\u{e9}partiteur {d}."
            ),
            (Some(d), false) => {
                format!("{needed} ports needed, {available} available: add distro {d}.")
            }
            (None, true) => format!("{needed} ports requis, {available} disponibles."),
            (None, false) => format!("{needed} ports needed, {available} available."),
        },
        FindingKind::ExceedsModelPorts { needed, max } => {
            if fr {
                format!("{needed} ports requis ; ce mod\u{e8}le en a {max} au plus.")
            } else {
                format!("{needed} ports needed; this model has {max} at most.")
            }
        }
        FindingKind::PixelLoad { used, max } => {
            if fr {
                format!("{} px utilis\u{e9}s sur {} px.", n(*used), n(*max))
            } else {
                format!("{} px used of {} px.", n(*used), n(*max))
            }
        }
        FindingKind::InputExceedsModel { w, h, max_w, max_h } => {
            if fr {
                format!(
                    "L\u{2019}entr\u{e9}e {w}\u{d7}{h} d\u{e9}passe le maximum du mod\u{e8}le ({max_w}\u{d7}{max_h})."
                )
            } else {
                format!("Input {w}\u{d7}{h} exceeds the model maximum ({max_w}\u{d7}{max_h}).")
            }
        }
        FindingKind::CanvasOutside {
            w,
            h,
            x,
            y,
            input_w,
            input_h,
        } => {
            if fr {
                format!(
                    "Le mur {w}\u{d7}{h} \u{e0} ({x}, {y}) sort de la toile {input_w}\u{d7}{input_h}."
                )
            } else {
                format!(
                    "The {w}\u{d7}{h} wall at ({x}, {y}) falls outside the {input_w}\u{d7}{input_h} canvas."
                )
            }
        }
        FindingKind::CanvasOverlap { other_wall } => {
            let name = p.walls.get(*other_wall).map_or("?", |w| w.name.as_str());
            if fr {
                format!(
                    "Partage des pixels de la toile avec \u{ab}\u{a0}{name}\u{a0}\u{bb} (contenu en miroir)."
                )
            } else {
                format!("Shares canvas pixels with \u{201c}{name}\u{201d} (mirrored content).")
            }
        }
        FindingKind::CircuitOverload {
            label,
            milliamps,
            limit_milliamps,
        } => {
            let a = |m: &u64| format!("{:.1}", *m as f64 / 1000.0);
            if fr {
                format!(
                    "Le circuit {label} tire {} A ; la limite est {} A.",
                    a(milliamps),
                    a(limit_milliamps)
                )
            } else {
                format!(
                    "Circuit {label} draws {} A; the limit is {} A.",
                    a(milliamps),
                    a(limit_milliamps)
                )
            }
        }
    };
    match f.wall.and_then(|w| p.walls.get(w)) {
        Some(w) => format!("{} \u{b7} {body}", w.name),
        None => body,
    }
}

/// Name of a bill-of-materials item.
pub fn bom_text(item: &crate::schedule::BomItem, lang: Lang) -> String {
    use crate::schedule::BomItem as B;
    let fr = lang == Lang::Fr;
    match item {
        B::Panel { mfr, name } => format!("{mfr} {name}"),
        B::Rigging(s) | B::Processor(s) | B::Distro(s) | B::Converter(s) => s.clone(),
        B::TrunkFiber => if fr {
            "Fibre de jonction"
        } else {
            "Trunk fiber"
        }
        .into(),
        B::FiberMain => if fr { "Fibre principale" } else { "Main fiber" }.into(),
        B::FiberBackup => if fr {
            "Fibre de secours"
        } else {
            "Backup fiber"
        }
        .into(),
        B::CatMain => if fr {
            "C\u{e2}ble Cat principal"
        } else {
            "Cat cable, main"
        }
        .into(),
        B::CatBackfeed => if fr {
            "C\u{e2}ble Cat de retour"
        } else {
            "Cat cable, backfeed"
        }
        .into(),
        B::DataJumper => if fr {
            "Cavalier de donn\u{e9}es"
        } else {
            "Data jumper"
        }
        .into(),
        B::SocapexMulticable => if fr {
            "Multicable Socapex"
        } else {
            "Socapex multicable"
        }
        .into(),
        B::SocapexBreakout => if fr {
            "Breakout Socapex"
        } else {
            "Socapex breakout"
        }
        .into(),
        B::PowerHomeRun { breaker_amps } => {
            if fr {
                format!("Alimentation (retour) {breaker_amps} A")
            } else {
                format!("Power home run, {breaker_amps} A")
            }
        }
        B::Fer(legs) => {
            if fr {
                format!("Fer \u{e0} {legs} branches")
            } else {
                format!("{legs}-way fer")
            }
        }
        B::PowerJumper => if fr {
            "Cavalier d\u{2019}alimentation"
        } else {
            "Power jumper"
        }
        .into(),
        B::VideoOutput => if fr {
            "Sortie vid\u{e9}o"
        } else {
            "Video output"
        }
        .into(),
    }
}

pub fn category_name(c: crate::schedule::BomCategory, lang: Lang) -> &'static str {
    use crate::schedule::BomCategory as C;
    match (c, lang) {
        (C::Led, _) => "LED",
        (C::Rigging, Lang::Fr) => "Rigging",
        (C::Rigging, Lang::En) => "Rigging",
        (C::Processing, Lang::Fr) => "Traitement",
        (C::Processing, Lang::En) => "Processing",
        (C::Data, Lang::Fr) => "Donn\u{e9}es",
        (C::Data, Lang::En) => "Data",
        (C::Power, Lang::Fr) => "Alimentation",
        (C::Power, Lang::En) => "Power",
        (C::Video, Lang::Fr) => "Vid\u{e9}o",
        (C::Video, Lang::En) => "Video",
    }
}
