//! Equipment checks for the screen: compatibility findings (rack and
//! port-level ones included) and what depends on each device. Read-only: it
//! computes from the stored gear and racks and writes nothing. Reviewed
//! exceptions are not stored yet, so none are applied; nothing is hidden.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::checks::*;
use cablepath_compat::{RULESET_VERSION, Severity};
use cablepath_depgraph::Node;

fn severity_code(s: Severity) -> &'static str {
    match s {
        Severity::Error => "error",
        Severity::Warning => "warning",
        Severity::Information => "information",
        Severity::Accepted => "accepted",
    }
}

impl ProjectWorkspace {
    pub fn equipment_checks(&self) -> Result<ChecksDto, AppError> {
        let gear = self.stored_gear()?;
        let racks = self.stored_racks()?;
        let mut findings: Vec<CheckFindingDto> =
            cablepath_compat::evaluate_racks(&gear, &racks, &[])
                .into_iter()
                .map(|f| CheckFindingDto {
                    severity: severity_code(f.severity).into(),
                    rule_id: f.rule_id.into(),
                    rule_version: f.rule_version,
                    subject: f.subject,
                    message: f.message,
                    accepted_by: f.accepted_by.as_ref().map(|e| e.reviewer.clone()),
                    reason: f.accepted_by.map(|e| e.reason),
                })
                .collect();
        // worst first, then by rule and subject (stable for a report)
        let rank = |s: &str| match s {
            "error" => 0,
            "warning" => 1,
            "information" => 2,
            _ => 3,
        };
        findings.sort_by(|a, b| {
            rank(&a.severity)
                .cmp(&rank(&b.severity))
                .then_with(|| a.rule_id.cmp(&b.rule_id))
                .then_with(|| a.subject.cmp(&b.subject))
        });

        let label = |n: &Node| -> String {
            match n {
                Node::Device(d) => format!("Device {d}"),
                Node::Patch(i) => match gear.patches.get(*i) {
                    Some(p) => format!(
                        "Patch {}: {}.{} -> {}.{}",
                        i + 1,
                        p.from.item,
                        p.from.port,
                        p.to.item,
                        p.to.port
                    ),
                    None => format!("Patch {}", i + 1),
                },
                Node::Cable(c) => format!("Cable {c}"),
                Node::Rack(r) => format!("Rack {r}"),
            }
        };
        let mut dependencies = Vec::new();
        for it in &gear.items {
            let hits = cablepath_depgraph::impact(&gear, &racks, std::slice::from_ref(&it.id));
            if hits.is_empty() {
                continue;
            }
            dependencies.push(DependencyDto {
                device_id: it.id.clone(),
                device_name: it.name.clone(),
                downstream: hits.iter().map(|h| label(&h.node)).collect(),
            });
        }
        Ok(ChecksDto {
            ruleset: RULESET_VERSION.into(),
            devices: gear.items.len(),
            patches: gear.patches.len(),
            findings,
            dependencies,
        })
    }
}
