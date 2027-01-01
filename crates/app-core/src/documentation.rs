//! Documentation set of slice D (ADR-0014): racks, IP list and gear list as one PDF, and
//! their index records in the unified show file. Both only read the authoritative documents
//! (rack planner, IP plan, gear list, equipment) and never copy their data into new truth:
//! the show file records are small indexes pointing back with `source_ref`.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::ExportResultDto;
use cablepath_app_dto::i18n_msg::ExportLang;
use cablepath_export::docs_pdf::{DocTable, DocsMeta, documentation_pdf};
use cablepath_gear::Gear;
use cablepath_gearlist::{GearList, gear_list_rows};
use cablepath_ipplan::{IpPlan, Severity as IpSeverity, sorted};
use cablepath_project_store::{RecordFilter, SfWrite};
use cablepath_showfile::docstamp::{DocState, revision_label};

/// Stamp key of the racks, IP and gear documentation set.
const DOC_SET: &str = "documentation";
use cablepath_rack::{Content, Face, Racks, Severity as RackSeverity};

fn s(french: bool, fr: &str, en: &str) -> String {
    (if french { fr } else { en }).to_string()
}

fn face_word(f: Face, french: bool) -> String {
    match (f, french) {
        (Face::Front, true) => "Avant",
        (Face::Front, false) => "Front",
        (Face::Rear, true) => "Arri\u{e8}re",
        (Face::Rear, false) => "Rear",
        (Face::Both, true) => "Pleine profondeur",
        (Face::Both, false) => "Full depth",
    }
    .to_string()
}

/// The tables of the documentation set, in a fixed order. A document that is empty gives no
/// table; findings are never left out.
pub fn doc_tables(
    gear: &Gear,
    racks: &Racks,
    ip: &IpPlan,
    list: &GearList,
    french: bool,
) -> Vec<DocTable> {
    let mut out = Vec::new();
    for r in &racks.racks {
        let mut rows: Vec<Vec<String>> = r
            .placements
            .iter()
            .map(|p| {
                let name = match &p.content {
                    Content::Device(d) => gear
                        .item(d)
                        .map_or_else(|| format!("{d} ?"), |i| i.name.clone()),
                    Content::Accessory(t) => t.clone(),
                };
                let width = if p.parts > 1 {
                    format!("{}/{}", p.slot + 1, p.parts)
                } else {
                    String::new()
                };
                vec![
                    format!("U{}-U{}", p.ru, p.top()),
                    name,
                    face_word(p.face, french),
                    width,
                ]
            })
            .collect();
        rows.sort_by(|a, b| a[0].cmp(&b[0]));
        out.push(DocTable {
            title: match r.on.as_deref().and_then(|u| racks.rack(u)) {
                Some(u) => format!(
                    "{} - {} U ({} {})",
                    r.name,
                    r.units,
                    s(french, "pos\u{e9}e sur", "stacked on"),
                    u.name
                ),
                None => format!("{} - {} U", r.name, r.units),
            },
            header: vec![
                s(french, "Unit\u{e9}s", "Units"),
                s(french, "Appareil", "Device"),
                s(french, "Face", "Face"),
                s(french, "Largeur", "Width"),
            ],
            rows,
        });
    }
    let findings: Vec<Vec<String>> = racks
        .check(gear)
        .into_iter()
        .map(|f| {
            vec![
                match f.severity {
                    RackSeverity::Error => s(french, "Erreur", "Error"),
                    RackSeverity::Warning => s(french, "Avertissement", "Warning"),
                },
                f.rack,
                f.message,
            ]
        })
        .collect();
    if !findings.is_empty() {
        out.push(DocTable {
            title: s(french, "Constats des baies", "Rack findings"),
            header: vec![
                s(french, "Gravit\u{e9}", "Severity"),
                s(french, "Baie", "Rack"),
                s(french, "Message", "Message"),
            ],
            rows: findings,
        });
    }
    let rows: Vec<Vec<String>> = sorted(ip.list(gear))
        .into_iter()
        .map(|r| {
            let net = ip
                .network(&r.network)
                .map(|n| match n.vlan {
                    Some(v) => format!("{} (VLAN {v})", n.name),
                    None => n.name.clone(),
                })
                .unwrap_or_default();
            vec![r.ip, r.name, r.label, net, r.note]
        })
        .collect();
    if !rows.is_empty() {
        out.push(DocTable {
            title: s(french, "Liste IP", "IP list"),
            header: vec![
                s(french, "Adresse", "Address"),
                s(french, "Appareil", "Device"),
                s(french, "Interface", "Interface"),
                s(french, "R\u{e9}seau", "Network"),
                "Note".into(),
            ],
            rows,
        });
    }
    let findings: Vec<Vec<String>> = ip
        .check(gear)
        .into_iter()
        .map(|f| {
            vec![
                match f.severity {
                    IpSeverity::Error => s(french, "Erreur", "Error"),
                    IpSeverity::Warning => s(french, "Avertissement", "Warning"),
                },
                f.message,
                f.accepted
                    .map(|j| format!("{}: {j}", s(french, "Accept\u{e9}", "Accepted")))
                    .unwrap_or_default(),
            ]
        })
        .collect();
    if !findings.is_empty() {
        out.push(DocTable {
            title: s(french, "Constats de la liste IP", "IP list findings"),
            header: vec![
                s(french, "Gravit\u{e9}", "Severity"),
                s(french, "Message", "Message"),
                s(french, "Justification", "Justification"),
            ],
            rows: findings,
        });
    }
    let rows = gear_list_rows(&list.merged(gear), french);
    if !rows.is_empty() {
        out.push(DocTable {
            title: s(french, "Liste de mat\u{e9}riel", "Gear list"),
            header: vec![
                "Section".into(),
                s(french, "D\u{e9}signation", "Item"),
                s(french, "Quantit\u{e9}", "Quantity"),
                s(french, "Caisse", "Case"),
                "Note".into(),
            ],
            rows,
        });
    }
    let findings: Vec<Vec<String>> = list
        .check(gear)
        .into_iter()
        .map(|f| {
            vec![
                match f.severity {
                    cablepath_gearlist::Severity::Error => s(french, "Erreur", "Error"),
                    cablepath_gearlist::Severity::Warning => s(french, "Avertissement", "Warning"),
                },
                f.message,
            ]
        })
        .collect();
    if !findings.is_empty() {
        out.push(DocTable {
            title: s(
                french,
                "Constats de la liste de mat\u{e9}riel",
                "Gear list findings",
            ),
            header: vec![
                s(french, "Gravit\u{e9}", "Severity"),
                s(french, "Message", "Message"),
            ],
            rows: findings,
        });
    }
    out
}

fn doc<T: serde::de::DeserializeOwned + Default>(j: Option<String>) -> T {
    j.and_then(|j| serde_json::from_str(&j).ok())
        .unwrap_or_default()
}

/// Id safe for the show file (`A-Z a-z 0-9 _ . : -`), prefixed by what it indexes.
fn rec_id(prefix: &str, id: &str) -> String {
    let safe: String = id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "_.:-".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{prefix}-{safe}")
}

/// Index records to publish: (id, kind, source_ref, payload JSON).
pub fn index_records(
    gear: &Gear,
    racks: &Racks,
    ip: &IpPlan,
    list: &GearList,
) -> Vec<(String, String, String, String)> {
    let mut out = Vec::new();
    for r in &racks.racks {
        let devices = r
            .placements
            .iter()
            .filter(|p| matches!(p.content, Content::Device(_)))
            .count();
        out.push((
            rec_id("doc-rack", &r.id),
            "rack".to_string(),
            format!("racks:{}", r.id),
            serde_json::json!({"name": r.name, "units": r.units, "devices": devices, "used_units": r.used_units()}).to_string(),
        ));
    }
    for n in &ip.networks {
        let addresses = ip.list(gear).iter().filter(|r| r.network == n.id).count();
        out.push((
            rec_id("doc-ipnet", &n.id),
            "ip_network".to_string(),
            format!("ip_plan:{}", n.id),
            serde_json::json!({"name": n.name, "cidr": n.cidr, "vlan": n.vlan, "addresses": addresses}).to_string(),
        ));
    }
    for c in &list.cases {
        out.push((
            rec_id("doc-case", &c.id),
            "gear_case".to_string(),
            format!("gear_list:{}", c.id),
            serde_json::json!({"name": c.name, "kind": c.kind, "lines": c.lines.len(), "weight_g": c.weight_g}).to_string(),
        ));
    }
    out
}

const KINDS: [&str; 3] = ["rack", "ip_network", "gear_case"];

/// What a publish did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublishReport {
    pub added: usize,
    pub updated: usize,
    pub unchanged: usize,
    pub removed: usize,
}

impl ProjectWorkspace {
    fn doc_inputs(&self) -> Result<(Gear, Racks, IpPlan, GearList), AppError> {
        let st = |e: cablepath_project_store::StoreError| AppError::Export(e.to_string());
        Ok((
            doc(self.store_ref().load_gear().map_err(st)?),
            doc(self.store_ref().load_racks().map_err(st)?),
            doc(self.store_ref().load_ip_plan().map_err(st)?),
            doc(self.store_ref().load_gear_list().map_err(st)?),
        ))
    }

    /// Text the documentation is built from, independent of language and date,
    /// so the same data always gives the same stamp.
    fn doc_source_text(&self) -> Result<String, AppError> {
        let (gear, racks, ip, list) = self.doc_inputs()?;
        let mut out = String::new();
        for t in doc_tables(&gear, &racks, &ip, &list, false) {
            out.push_str(&t.title);
            out.push('\n');
            out.push_str(&t.header.join("\t"));
            out.push('\n');
            for r in &t.rows {
                out.push_str(&r.join("\t"));
                out.push('\n');
            }
            out.push('\u{1e}');
        }
        Ok(out)
    }

    /// Is the documentation PDF up to date with the project data right now?
    pub fn documentation_state(&self) -> Result<DocState, AppError> {
        let src = self.doc_source_text()?;
        self.store_ref()
            .doc_staleness(DOC_SET, &src)
            .map_err(|e| AppError::Export(e.to_string()))
    }

    /// The documentation set as one PDF in the project's exports folder. Its
    /// revision letter moves only when the source data changed since the last
    /// export.
    pub fn export_documentation(
        &mut self,
        generated_at: &str,
    ) -> Result<ExportResultDto, AppError> {
        let french = matches!(self.export_lang(), ExportLang::Fr);
        let (gear, racks, ip, list) = self.doc_inputs()?;
        let tables = doc_tables(&gear, &racks, &ip, &list, french);
        if tables.is_empty() {
            return Err(AppError::Export(
                "rien \u{e0} exporter : aucune baie, adresse IP ou liste de mat\u{e9}riel".into(),
            ));
        }
        let src = self.doc_source_text()?;
        let stamp = self
            .store_mut()
            .record_doc_generation(DOC_SET, &src, generated_at, "", 0)
            .map_err(|e| AppError::Export(e.to_string()))?;
        let meta = DocsMeta {
            title: self.name().to_string(),
            date: generated_at.chars().take(10).collect(),
            revision: revision_label(stamp.revision),
            french,
        };
        let pdf = documentation_pdf(&tables, &meta);
        let path = self.write_export("documentation", "pdf", generated_at, &pdf)?;
        Ok(ExportResultDto {
            path: path.to_string_lossy().into_owned(),
            size_bytes: pdf.len() as u64,
            route_count: tables.len() as u32,
            unresolved_count: 0,
        })
    }

    /// Publish the racks, IP networks and gear list cases as index records of the show file
    /// (kinds `rack`, `ip_network`, `gear_case`, `source_ref` back to the document). Unchanged
    /// records get no new revision; records of these kinds whose source is gone are
    /// tombstoned (history kept). Needs a Master Show File.
    pub fn sf_publish_documentation(
        &mut self,
        owner_dept: Option<&str>,
        actor: &str,
    ) -> Result<PublishReport, AppError> {
        if !self.showfile_state()?.has_master {
            return Err(AppError::Rules(
                "Cr\u{e9}ez d\u{2019}abord le fichier show ma\u{ee}tre (page Production).".into(),
            ));
        }
        let (gear, racks, ip, list) = self.doc_inputs()?;
        let wanted = index_records(&gear, &racks, &ip, &list);
        let mut rep = PublishReport::default();
        for (id, kind, source_ref, payload) in &wanted {
            self.sf_need_write(actor, id, kind, owner_dept)?;
            let cur = self.store_ref().get_record(id).map_err(sf_err)?;
            let base = match &cur {
                Some(c)
                    if !c.deleted
                        && c.payload == *payload
                        && c.owner_dept.as_deref() == owner_dept =>
                {
                    rep.unchanged += 1;
                    continue;
                }
                Some(c) if !c.deleted => {
                    rep.updated += 1;
                    Some(c.revision)
                }
                Some(c) => {
                    rep.added += 1;
                    Some(c.revision)
                }
                None => {
                    rep.added += 1;
                    None
                }
            };
            self.store_mut()
                .put_record(&SfWrite {
                    id,
                    kind,
                    owner_dept,
                    source_ref: Some(source_ref),
                    payload,
                    base_revision: base,
                    actor,
                    note: "documentation",
                })
                .map_err(sf_err)?;
        }
        let keep: std::collections::BTreeSet<&str> = wanted.iter().map(|w| w.0.as_str()).collect();
        for kind in KINDS {
            let live = self
                .store_ref()
                .list_records(&RecordFilter {
                    kind: Some(kind),
                    owner_dept: None,
                    include_deleted: false,
                })
                .map_err(sf_err)?;
            for r in live
                .into_iter()
                .filter(|r| !keep.contains(r.id.as_str()) && r.id.starts_with("doc-"))
            {
                self.sf_need_write(actor, &r.id, &r.kind, r.owner_dept.as_deref())?;
                self.store_mut()
                    .delete_record(&r.id, r.revision, actor, "documentation")
                    .map_err(sf_err)?;
                rep.removed += 1;
            }
        }
        Ok(rep)
    }
}

fn sf_err(e: cablepath_project_store::StoreError) -> AppError {
    AppError::from(e)
}
