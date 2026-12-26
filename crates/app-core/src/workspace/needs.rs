//! Cable needs of the open project (ADR-0015): gathers the traces, the pull
//! sheet, the diagram, the signal flow, the racks and the LED wall, lets
//! `cablepath-needs` decide which cables they make, and sizes each one with
//! the calculation engine. Read-only: nothing is saved and the takeoff does
//! not change.

use super::*;
use cablepath_app_dto::needs::{CableNeedsDto, NeedsCableDto, NeedsFindingDto};
use cablepath_domain::{ENGINE_VERSION, Length, RouteSegment, SegmentStatus, SourceRef};
use cablepath_gear::Gear;
use cablepath_library::{Diagram, Family};
use cablepath_needs as needs;
use needs::{Category, DepartmentFrom, LengthKind};

/// A cable's length and pieces, and where they come from.
struct Size {
    kind: LengthKind,
    length: Option<Length>,
    pieces: Vec<Length>,
    catalog: Option<String>,
}

impl Size {
    fn none(kind: LengthKind) -> Self {
        Size {
            kind,
            length: None,
            pieces: Vec::new(),
            catalog: None,
        }
    }

    fn of(kind: LengthKind, r: &CalculationResult) -> Self {
        Size {
            kind,
            length: r.required_length,
            pieces: r.stock.pieces().to_vec(),
            catalog: r.stock.catalog_revision().map(str::to_string),
        }
    }
}

/// A saved document, or its empty value when the project has none.
fn doc<T: serde::de::DeserializeOwned + Default>(
    what: &str,
    json: Option<String>,
) -> Result<T, AppError> {
    json.map_or_else(
        || Ok(T::default()),
        |j| {
            serde_json::from_str(&j)
                .map_err(|e| AppError::Store(format!("{what} illisible (détail : {e})")))
        },
    )
}

/// The seeded department a diagram signal belongs to, when it says so.
fn signal_department(signal: &str) -> Option<String> {
    match Family::from_label(signal)?.diagram() {
        Diagram::Video | Diagram::Sync => Some("video".to_string()),
        Diagram::Audio => Some("audio".to_string()),
        Diagram::Power => Some("electrical".to_string()),
        Diagram::Network | Diagram::Usb | Diagram::Master => None,
    }
}

/// The LED wall planner's medium: type name, category, department.
fn led_medium(
    m: cablepath_ledwall::lengths::CableMedium,
) -> (&'static str, Category, &'static str) {
    use cablepath_ledwall::lengths::CableMedium as M;
    match m {
        M::Cat | M::Backfeed => ("Cat", Category::Network, "video"),
        M::Fiber | M::FiberBackup => ("Fibre", Category::Fibre, "video"),
        M::Trunk => ("Fibre trunk", Category::Fibre, "video"),
        M::Power => ("Power", Category::Power, "electrical"),
        M::Socapex => ("Socapex", Category::Socapex, "electrical"),
    }
}

fn department_from(d: DepartmentFrom) -> &'static str {
    match d {
        DepartmentFrom::Trace => "trace",
        DepartmentFrom::Sheet => "sheet",
        DepartmentFrom::Power => "power",
        DepartmentFrom::Devices => "devices",
        DepartmentFrom::Signal => "signal",
        DepartmentFrom::Category => "category",
        DepartmentFrom::LedWall => "led_wall",
        DepartmentFrom::Nothing => "none",
    }
}

fn finding_dto(f: &needs::Finding) -> NeedsFindingDto {
    use needs::Finding as F;
    let (cable_id, message) = match f {
        F::CountMismatch {
            from,
            to,
            category,
            diagram,
            sheet,
            traced,
            counted,
        } => (
            None,
            format!(
                "{from} → {to} ({}) : {diagram} sur le schéma, {sheet} sur la feuille, {traced} tracé(s) ; {counted} câble(s) compté(s)",
                category.names().0
            ),
        ),
        F::PossibleDouble {
            category,
            diagram,
            other,
        } => (
            None,
            format!(
                "{} : {diagram} câble(s) seulement sur le schéma ou le mur LED et {other} seulement tracé(s) ou sur la feuille ; vérifiez qu'ils ne sont pas les mêmes",
                category.names().0
            ),
        ),
        F::TypeConflict { id, used, diagram } => (
            Some(id.clone()),
            format!(
                "{id} : {} sur le câble, {} sur le schéma",
                used.names().0,
                diagram.names().0
            ),
        ),
        F::QuantityUnreadable { cable_id, text } => (
            Some(cable_id.clone()),
            format!("{cable_id} : quantité « {text} » illisible sur la feuille, 1 câble compté"),
        ),
    };
    NeedsFindingDto {
        code: f.code().to_string(),
        cable_id,
        message,
    }
}

impl ProjectWorkspace {
    /// Every cable the project needs, with totals per department, category
    /// and type. Measured and provisional lengths are never added together.
    pub fn cable_needs(&self) -> Result<CableNeedsDto, AppError> {
        let departments = self.store.cable_departments().map_err(store_err)?;
        let known: Vec<needs::Department> = departments
            .iter()
            .map(|d| needs::Department {
                key: d.key.clone(),
                name_fr: d.name_fr.clone(),
                name_en: d.name_en.clone(),
            })
            .collect();
        let (routes, results) = self.measured_lines()?;
        let (led, led_sizes) = self.led_cables()?;
        let inputs = needs::Inputs {
            traces: self.needs_traces(&routes, &results),
            sheet: self.needs_sheet(&known),
            links: self.needs_links(&known)?,
            led,
        };
        let plan = needs::plan(&inputs);

        let by_route: BTreeMap<&str, &CalculationResult> =
            results.iter().map(|r| (r.route_id.as_str(), r)).collect();
        let mut findings: Vec<NeedsFindingDto> = plan.findings.iter().map(finding_dto).collect();
        let mut unreadable = BTreeSet::new();
        let mut sized = Vec::new();
        let mut cables = Vec::new();
        for c in &plan.cables {
            let size = match c.led.as_ref().and_then(|k| led_sizes.get(k)) {
                Some(s) => Size {
                    kind: s.kind,
                    length: s.length,
                    pieces: s.pieces.clone(),
                    catalog: s.catalog.clone(),
                },
                None => self.size(c, &by_route, &mut unreadable),
            };
            let um = |l: &Length| l.um();
            sized.push(needs::SizedCable {
                department: c.department.clone(),
                category: c.category.clone(),
                cable_type: c.cable_type.clone(),
                kind: size.kind,
                length_um: size.length.as_ref().map(um),
                catalog: size.catalog.clone(),
                pieces: size.pieces.iter().map(um).collect(),
            });
            cables.push(NeedsCableDto {
                id: c.id.clone(),
                from: c.from.clone(),
                to: c.to.clone(),
                cable_type: c.cable_type.clone(),
                category: c.category.key(),
                department: c.department.clone(),
                department_from: department_from(c.department_from).to_string(),
                length_from: size.kind.code().to_string(),
                length_um: size.length.as_ref().map(um),
                pieces_um: size.pieces.iter().map(um).collect(),
                catalog_revision: size.catalog,
                route_id: c.trace.clone(),
                path_of: c.path_of.clone(),
                sheet_id: c.sheet.clone(),
                sheet_length: c.sheet_length.clone(),
                links: c.links.clone(),
                rack: c.rack.clone(),
                led: c.led.clone(),
            });
        }
        findings.extend(unreadable.into_iter().map(|(id, text)| NeedsFindingDto {
            code: "SHEET_LENGTH_UNREADABLE".to_string(),
            message: format!("{id} : longueur « {text} » illisible sur la feuille"),
            cable_id: Some(id),
        }));
        let order: Vec<String> = departments.into_iter().map(|d| d.key).collect();
        let total = needs::roll_up(&sized, &order);
        Ok(CableNeedsDto {
            rules_version: needs::NEEDS_RULES_VERSION.to_string(),
            engine_version: ENGINE_VERSION.to_string(),
            totals: (&total.totals).into(),
            departments: total.departments.iter().map(Into::into).collect(),
            cables,
            findings,
        })
    }

    /// Write the needs as CSV: `summary` (totals, stock pieces and what to
    /// check) or `cables` (one row per cable, with its evidence). Refused
    /// when the project needs no cable; never replaces a file.
    pub fn export_cable_needs(
        &self,
        kind: &str,
        generated_at: &str,
    ) -> Result<ExportResultDto, AppError> {
        let (name, write): (_, fn(&_, &[_], &_) -> _) = match kind {
            "summary" => ("besoins-cables", cablepath_export::cable_needs_csv),
            "cables" => (
                "besoins-cables-detail",
                cablepath_export::cable_needs_cables_csv,
            ),
            _ => {
                return Err(AppError::Export(format!(
                    "liste de besoins inconnue : {kind}"
                )));
            }
        };
        let needs = self.cable_needs()?;
        if needs.cables.is_empty() {
            return Err(AppError::Export(
                "besoins en câbles vides : aucun câble dans ce projet".into(),
            ));
        }
        let meta = ExportMeta {
            project_name: self.name(),
            generated_at: generated_at.to_string(),
            synthetic: false,
            approved: false,
            length_format: *self.measurement.display(),
            lang: self.export_lang,
            validation: Vec::new(),
        };
        let bytes = write(&needs, &self.department_dtos()?, &meta)
            .map_err(|e| AppError::Export(format!("export impossible : {e:?}")))?;
        let path = self.write_export(name, "csv", generated_at, &bytes)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: bytes.len() as u64,
            route_count: needs.totals.cables,
            unresolved_count: needs.totals.no_length,
        })
    }

    /// Length and pieces of a cable: its own trace, the trace it follows,
    /// the sheet's cell, else none (ADR-0015 §3). `unreadable` collects the
    /// sheet cells that give no exact length.
    fn size(
        &self,
        c: &needs::Cable,
        by_route: &BTreeMap<&str, &CalculationResult>,
        unreadable: &mut BTreeSet<(String, String)>,
    ) -> Size {
        let own = c.trace.as_deref().and_then(|t| by_route.get(t));
        if let Some(r) = own.filter(|r| r.required_length.is_some()) {
            return Size::of(LengthKind::Measured, r);
        }
        let family = c.cable_type.as_deref();
        let catalog = family.and_then(|f| {
            crate::library::catalog(self.library.types(), self.inventory.applied(), f)
        });
        // One known length, sized by the engine like any other cable.
        let sized = |kind, length: Length, source: String, slack| {
            let route = Route {
                id: c.id.clone(),
                segments: vec![RouteSegment {
                    id: "S1".to_string(),
                    source: SourceRef(source),
                    status: SegmentStatus::Measured(length),
                }],
            };
            let r = crate::calculate_traced(&route, slack, catalog.as_ref());
            r.required_length.is_some().then(|| Size::of(kind, &r))
        };
        if let Some(path) = &c.path_of
            && let Some(length) = by_route.get(path.as_str()).and_then(|r| r.measured_path)
            && let Some(s) = sized(
                LengthKind::SamePath,
                length,
                format!("path of {path}"),
                self.slack.for_family(family),
            )
        {
            return s;
        }
        if let (Some(id), Some(text)) = (&c.sheet, &c.sheet_length) {
            let read = self.measurement.parse(text).ok();
            let exact = read.filter(|p| p.exact && p.length.um() > 0);
            // The sheet states a cable, not a path: no slack is added.
            match exact.and_then(|p| {
                sized(
                    LengthKind::Sheet,
                    p.length,
                    format!("pull sheet {id}"),
                    None,
                )
            }) {
                Some(s) => return s,
                None => {
                    unreadable.insert((id.clone(), text.clone()));
                }
            }
        }
        Size::none(if c.rack.is_some() {
            LengthKind::InRack
        } else {
            LengthKind::Missing
        })
    }

    fn needs_traces(
        &self,
        routes: &[RouteSummary],
        results: &[CalculationResult],
    ) -> Vec<needs::Trace> {
        let mut out: Vec<needs::Trace> = routes
            .iter()
            .zip(results)
            .map(|(r, c)| needs::Trace {
                route_id: r.route_id.clone(),
                from: r.from.clone(),
                to: r.to.clone(),
                cable_type: r.cable_type.clone(),
                connector: r.connector.clone(),
                department: r.department.clone(),
                measured_um: c.measured_path.map(Length::um),
            })
            .collect();
        // Saved, but not measured now: still a cable, with no length.
        out.extend(self.unmeasured().map(|(r, _)| needs::Trace {
            route_id: r.route_id.clone(),
            cable_type: r.cable_type.clone(),
            department: r.department.clone(),
            ..Default::default()
        }));
        out
    }

    fn needs_sheet(&self, known: &[needs::Department]) -> Vec<needs::SheetLine> {
        self.effective_planned()
            .into_iter()
            .map(|p| needs::SheetLine {
                routes: self
                    .links
                    .iter()
                    .filter(|l| l.cable_id == p.cable_id)
                    .map(|l| l.route_id.clone())
                    .collect(),
                // The library's or inventory's own spelling, when it has one.
                cable_type: crate::library::assignable(
                    self.library.types(),
                    self.inventory.applied(),
                    &p.cable_type,
                )
                .unwrap_or(p.cable_type),
                department: needs::department_key(&p.system, known),
                cable_id: p.cable_id,
                from: p.from,
                to: p.to,
                quantity: p.quantity_raw,
                length: p.length_raw,
            })
            .collect()
    }

    /// Diagram patches, then signal flow links.
    fn needs_links(&self, known: &[needs::Department]) -> Result<Vec<needs::DesignLink>, AppError> {
        let gear: Gear = doc("équipement", self.store.load_gear().map_err(store_err)?)?;
        let racks: cablepath_rack::Racks =
            doc("baies", self.store.load_racks().map_err(store_err)?)?;
        let mut rack_of: BTreeMap<&str, usize> = BTreeMap::new();
        for (at, r) in racks.racks.iter().enumerate() {
            for p in &r.placements {
                if let cablepath_rack::Content::Device(d) = &p.content {
                    rack_of.insert(d, at);
                }
            }
        }
        let names = |id: &str, name: &str| vec![id.to_string(), name.to_string()];
        let mut out = Vec::new();
        for (n, p) in gear.patches.iter().enumerate() {
            let (Some(a), Some(b)) = (gear.item(&p.from.item), gear.item(&p.to.item)) else {
                continue;
            };
            let port = a.port(&p.from.port).or_else(|| b.port(&p.to.port));
            let Some((_, port)) = port else { continue };
            let rack = rack_of
                .get(a.id.as_str())
                .filter(|r| rack_of.get(b.id.as_str()) == Some(r));
            out.push(needs::DesignLink {
                label: format!("P{}", n + 1),
                number: p.cable.clone(),
                from: names(&a.id, &a.name),
                to: names(&b.id, &b.name),
                connector: port.connector.clone(),
                signal: port.signal.clone(),
                from_department: needs::department_key(&a.group, known),
                to_department: needs::department_key(&b.group, known),
                signal_department: signal_department(&port.signal),
                rack: rack.map(|&r| racks.racks[r].name.clone()),
            });
        }
        let flow = self.store.load_signal_flow().map_err(store_err)?;
        let device = |id: &str| {
            let name = flow.devices.iter().find(|(d, _)| d == id);
            names(id, name.map_or("", |(_, n)| n))
        };
        for (n, (cable, from, to, signal)) in flow.links.iter().enumerate() {
            out.push(needs::DesignLink {
                label: format!("F{}", n + 1),
                number: cable.clone(),
                from: device(from),
                to: device(to),
                signal: signal.clone(),
                signal_department: signal_department(signal),
                ..Default::default()
            });
        }
        Ok(out)
    }

    /// The LED wall schedule's cables, and their planner lengths by key.
    fn led_cables(&self) -> Result<(Vec<needs::LedCable>, BTreeMap<String, Size>), AppError> {
        let Some(json) = self.store.load_led_project().map_err(store_err)? else {
            return Ok(Default::default());
        };
        let p: cablepath_ledwall::LedProject = doc("projet mur LED", Some(json))?;
        let report = cablepath_ledwall::analyze(&p);
        let walls: Vec<usize> = (0..p.walls.len()).collect();
        let mut cables = Vec::new();
        let mut sizes = BTreeMap::new();
        for l in cablepath_ledwall::schedule::cables(&p, &report, &walls) {
            let (name, category, department) = led_medium(l.medium);
            let length = l.estimate.as_ref().map(|e| e.total).or(l.length);
            sizes.insert(
                l.key.clone(),
                Size {
                    kind: match length {
                        Some(_) => LengthKind::Estimated,
                        None => LengthKind::Missing,
                    },
                    length,
                    pieces: l.length.into_iter().collect(),
                    catalog: l.length.map(|_| "LED".to_string()),
                },
            );
            cables.push(needs::LedCable {
                key: l.key,
                from: format!("{} {}", l.wall, l.from),
                to: l.to,
                cable_type: name.to_string(),
                category,
                department: department.to_string(),
            });
        }
        Ok((cables, sizes))
    }
}
