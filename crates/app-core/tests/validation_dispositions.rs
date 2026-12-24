//! Reviewer acceptance of validation warnings (stage 12c, implementation
//! plan §7) and validation in the exports (spec §14), on SYNTHETIC files.

use cablepath_app_core::ProjectWorkspace;
use cablepath_app_core::validation::apply_dispositions;
use cablepath_app_dto::{
    ExportFormatDto, SeverityDto, ValidationDispositionDto, ValidationIssueDto, WorkspaceStateDto,
};
use std::path::{Path, PathBuf};

const DXF: &[u8] = include_bytes!("../../../fixtures/synthetic/dxf/synthetic-venue-mm-r2018.dxf");
const UNITLESS: &[u8] =
    include_bytes!("../../../fixtures/synthetic/dxf/synthetic-unitless-r2018.dxf");
const INVENTORY: &[u8] = include_bytes!("../../inventory/tests/fixtures/synthetic-inventory.csv");

fn tmp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "cpav-disp-{}-{}-{name}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn snap(ws: &ProjectWorkspace, tag: &str) -> String {
    ws.plan()
        .unwrap()
        .plan()
        .equipment
        .iter()
        .find(|b| b.tag.as_deref() == Some(tag))
        .unwrap_or_else(|| panic!("{tag}"))
        .snap_id()
}

/// 2 traced cables without a type (CABLE_TYPE_MISSING warnings), the
/// inventory applied.
fn build(root: &Path) -> (PathBuf, ProjectWorkspace) {
    let dir = root.join("originals");
    std::fs::create_dir_all(&dir).unwrap();
    let (dxf, csv) = (dir.join("venue.dxf"), dir.join("ProductList.csv"));
    std::fs::write(&dxf, DXF).unwrap();
    std::fs::write(&csv, INVENTORY).unwrap();
    let project = root.join("Disp.cablepath");
    let mut ws = ProjectWorkspace::create(&project).unwrap();
    ws.import_drawing(&dxf, true).unwrap();
    for to in ["SPK-L", "SPK-R"] {
        let picks = vec![snap(&ws, "RACK-01"), snap(&ws, to)];
        ws.trace(&picks).unwrap();
    }
    ws.preview_inventory(&csv).unwrap();
    ws.apply_inventory().unwrap();
    (project, ws)
}

fn issue<'a>(st: &'a WorkspaceStateDto, id: &str) -> &'a ValidationIssueDto {
    st.validation
        .iter()
        .find(|i| i.id == id)
        .unwrap_or_else(|| panic!("{id} in {:?}", st.validation))
}

const TYPE_C1: &str = "CABLE_TYPE_MISSING:C-001";

#[test]
fn a_warning_is_accepted_with_reviewer_and_reason_and_kept_with_history() {
    let root = tmp("accept");
    let (project, mut ws) = build(&root);
    let st = ws.state().unwrap();
    assert_eq!(issue(&st, TYPE_C1).severity, SeverityDto::Warning);
    assert!(!issue(&st, TYPE_C1).accepted());
    assert!(st.validation_history.is_empty());

    // Reviewer and reason are required; nothing is saved when refused.
    for (who, why, msg) in [
        ("  ", "raison", "nom du réviseur"),
        ("Revue A", " ", "la raison"),
    ] {
        let e = ws.accept_validation_issue(TYPE_C1, who, why).unwrap_err();
        assert!(e.to_string().contains(msg), "{e}");
    }
    assert!(ws.state().unwrap().validation_history.is_empty());

    let st = ws
        .accept_validation_issue(TYPE_C1, " Revue A ", " Type confirmé sur place ")
        .unwrap();
    let d = issue(&st, TYPE_C1).disposition.clone().unwrap();
    assert_eq!(
        (d.reviewer.as_str(), d.reason.as_str()),
        ("Revue A", "Type confirmé sur place")
    );
    assert_eq!(d.accepted_at.len(), 20, "{}", d.accepted_at); // 2026-12-01T04:00:00Z
    assert!(d.accepted_at.ends_with('Z'));
    // Only that warning: C-002 stays open.
    assert!(!issue(&st, "CABLE_TYPE_MISSING:C-002").accepted());
    assert_eq!(st.validation_history.len(), 1);
    let h = &st.validation_history[0];
    assert_eq!(
        (
            h.issue_id.as_str(),
            h.action.as_str(),
            h.reviewer.as_str(),
            h.code.as_str()
        ),
        (TYPE_C1, "accepted", "Revue A", "CABLE_TYPE_MISSING")
    );

    // Saved: reopened, the acceptance and its history are still there.
    drop(ws);
    let mut ws = ProjectWorkspace::open(&project).unwrap();
    let st = ws.state().unwrap();
    assert_eq!(issue(&st, TYPE_C1).disposition, Some(d.clone()));
    assert_eq!(st.validation_history.len(), 1);

    // Withdrawn: open again; history keeps both, the withdrawer named.
    assert!(ws.withdraw_validation_acceptance(TYPE_C1, "").is_err());
    let st = ws
        .withdraw_validation_acceptance(TYPE_C1, "Revue B")
        .unwrap();
    assert!(!issue(&st, TYPE_C1).accepted());
    let actions: Vec<(&str, &str)> = st
        .validation_history
        .iter()
        .map(|h| (h.action.as_str(), h.reviewer.as_str()))
        .collect();
    assert_eq!(
        actions,
        vec![("accepted", "Revue A"), ("withdrawn", "Revue B")]
    );
    assert_eq!(st.validation_history[1].reason, "Type confirmé sur place");
    let e = ws
        .withdraw_validation_acceptance(TYPE_C1, "Revue B")
        .unwrap_err();
    assert!(e.to_string().contains("aucune acceptation"), "{e}");
    assert_eq!(ws.state().unwrap().validation_history.len(), 2);
}

#[test]
fn only_current_warnings_can_be_accepted() {
    let root = tmp("refuse");
    let (_project, mut ws) = build(&root);
    // Unknown (or already corrected) issue.
    let e = ws
        .accept_validation_issue("CABLE_TYPE_MISSING:C-404", "Revue A", "r")
        .unwrap_err();
    assert!(e.to_string().contains("n'est plus signalé"), "{e}");
    // Info: nothing to accept.
    let st = ws.state().unwrap();
    let info = st
        .validation
        .iter()
        .find(|i| i.severity == SeverityDto::Info)
        .expect("an info issue")
        .id
        .clone();
    let e = ws
        .accept_validation_issue(&info, "Revue A", "r")
        .unwrap_err();
    assert!(e.to_string().contains("information"), "{e}");

    // Error: corrected, never accepted.
    let dir = root.join("u");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("unitless.dxf"), UNITLESS).unwrap();
    let mut u = ProjectWorkspace::create(&root.join("U.cablepath")).unwrap();
    u.import_drawing(&dir.join("unitless.dxf"), true).unwrap();
    let st = u.state().unwrap();
    let err = st
        .validation
        .iter()
        .find(|i| i.severity == SeverityDto::Error)
        .expect("an error")
        .id
        .clone();
    let e = u.accept_validation_issue(&err, "Revue A", "r").unwrap_err();
    assert!(e.to_string().contains("une erreur ne s'accepte pas"), "{e}");
    assert!(u.state().unwrap().validation_history.is_empty());
}

#[test]
fn a_corrected_warning_drops_its_acceptance_from_the_list_but_not_the_history() {
    let root = tmp("fixed");
    let (_project, mut ws) = build(&root);
    ws.accept_validation_issue(TYPE_C1, "Revue A", "temporaire")
        .unwrap();
    let st = ws
        .set_cable_type_many(&["C-001".to_string()], Some("XLR3"))
        .unwrap();
    assert!(!st.validation.iter().any(|i| i.id == TYPE_C1));
    assert_eq!(st.validation_history.len(), 1);
    // Clearing the type again brings the same warning back, still accepted
    // (same object, same message).
    let st = ws
        .set_cable_type_many(&["C-001".to_string()], None)
        .unwrap();
    assert!(issue(&st, TYPE_C1).accepted());
}

#[test]
fn an_acceptance_holds_only_for_the_message_it_was_given_for() {
    let mk = |sev: SeverityDto, msg: &str| ValidationIssueDto {
        id: "X:C-1".into(),
        severity: sev,
        code: "X".into(),
        object_kind: "route".into(),
        object_id: Some("C-1".into()),
        message: msg.into(),
        action: "a".into(),
        fix: "none".into(),
        disposition: None,
    };
    let d = ValidationDispositionDto {
        reviewer: "R".into(),
        reason: "ok".into(),
        accepted_at: "2026-12-01T00:00:00Z".into(),
    };
    let accepted = vec![("X:C-1".to_string(), "old".to_string(), d.clone())];
    let mut v = vec![mk(SeverityDto::Warning, "old")];
    apply_dispositions(&mut v, &accepted);
    assert_eq!(v[0].disposition, Some(d));
    let mut v = vec![mk(SeverityDto::Warning, "new")];
    apply_dispositions(&mut v, &accepted);
    assert!(v[0].disposition.is_none(), "changed warning is open again");
    let mut v = vec![mk(SeverityDto::Error, "old")];
    apply_dispositions(&mut v, &accepted);
    assert!(v[0].disposition.is_none(), "errors are never accepted");
}

#[test]
fn exports_carry_each_cables_validation_and_the_report() {
    let root = tmp("export");
    let (_project, mut ws) = build(&root);
    ws.set_export_lang(cablepath_app_dto::i18n_msg::ExportLang::Fr); // these checks read French file text
    ws.accept_validation_issue(TYPE_C1, "Revue A", "Type confirmé")
        .unwrap();
    let out = ws
        .export(ExportFormatDto::Csv, "2026-12-01T05:00:00Z")
        .unwrap();
    let text = String::from_utf8(std::fs::read(&out.path).unwrap()).unwrap();
    let rows: Vec<&str> = text.split("\r\n").collect();
    assert!(
        rows[0].ends_with(",Validation,Problèmes de validation"),
        "{}",
        rows[0]
    );
    let c1 = rows.iter().find(|r| r.starts_with("C-001,")).unwrap();
    let c2 = rows.iter().find(|r| r.starts_with("C-002,")).unwrap();
    assert!(c1.contains(",Accepté,\"CABLE_TYPE_MISSING: "), "{c1}");
    assert!(c1.contains("[accepté par Revue A : Type confirmé]"), "{c1}");
    assert!(c2.contains(",Avertissement,\"CABLE_TYPE_MISSING: "), "{c2}");
    // Lengths stay as the engine left them (no type: unresolved, empty).
    assert!(c1.contains("NON RÉSOLU"), "{c1}");

    let pdf = ws
        .export(ExportFormatDto::Pdf, "2026-12-01T05:00:01Z")
        .unwrap();
    let bytes = std::fs::read(&pdf.path).unwrap();
    assert!(String::from_utf8_lossy(&bytes).contains("(Rapport de validation)"));
}
