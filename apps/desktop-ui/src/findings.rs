use crate::i18n::tr;
use cablepath_app_dto::{FindingDto, SeverityDto};

fn rank(s: SeverityDto) -> u8 {
    match s {
        SeverityDto::Error => 0,
        SeverityDto::Warning => 1,
        SeverityDto::Info => 2,
    }
}

/// Error, then Warning, then Info; the core's order is kept within a severity.
pub fn sort_findings(findings: &[FindingDto]) -> Vec<FindingDto> {
    let mut v = findings.to_vec();
    v.sort_by_key(|f| rank(f.severity)); // stable
    v
}

pub fn severity_name(s: SeverityDto) -> &'static str {
    match s {
        SeverityDto::Error => "Error",
        SeverityDto::Warning => "Warning",
        SeverityDto::Info => "Info",
    }
}

/// French label shown in the Command Center.
pub fn severity_label(s: SeverityDto) -> &'static str {
    match s {
        SeverityDto::Error => tr("Erreur"),
        SeverityDto::Warning => tr("Avertissement"),
        SeverityDto::Info => tr("Info"),
    }
}
