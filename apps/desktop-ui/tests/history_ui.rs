//! Activity timeline, record history (compare and restore) and production
//! package views (SSR, synthetic data).
use cablepath_app_dto::showfile::*;
use cablepath_desktop_ui::history_ui::*;
use leptos::prelude::*;

fn ev(kind: &str, subject: &str) -> ActivityEventDto {
    ActivityEventDto {
        at: "2027-01-01 10:00:00".into(),
        kind: kind.into(),
        actor: "dee".into(),
        dept: Some("dept-audio".into()),
        subject: subject.into(),
        detail: "rev 2".into(),
    }
}

fn activity(events: Vec<ActivityEventDto>) -> String {
    let events = RwSignal::new(events);
    view! {
        <ActivityView events=events.into() checkouts=Signal::derive(|| Vec::<CheckoutDto>::new()) departments=vec![("dept-audio".to_string(), "Audio".to_string())]
            kind=RwSignal::new(String::new()) dept=RwSignal::new(String::new()) actor=RwSignal::new(String::new())
            error=Signal::derive(|| None::<String>) on_reload=Callback::new(|_| {}) on_history=Callback::new(|_| {}) />
    }
    .to_html()
}

#[test]
fn the_timeline_lists_events_and_opens_the_history_only_of_records() {
    let h = activity(vec![ev("revision", "amp-1"), ev("grant", "vic")]);
    assert_eq!(h.matches("activity-row").count(), 2, "{h}");
    // the record subject is a button, the person of a grant is plain text
    assert_eq!(h.matches("activity-history").count(), 1, "{h}");
    assert!(h.contains("amp-1") && h.contains("vic"));
    assert!(h.contains("activity-kind") && h.contains("activity-dept"));
    assert!(h.contains("Audio"));
}

#[test]
fn an_empty_timeline_says_so() {
    let h = activity(vec![]);
    assert!(h.contains("activity-empty"), "{h}");
    assert!(!h.contains("activity-row"));
}

fn revs() -> Vec<RevisionDto> {
    (1..=3)
        .map(|n| RevisionDto {
            revision: n,
            at: format!("2027-01-0{n}"),
            actor: "dee".into(),
            note: format!("note {n}"),
            deleted: false,
        })
        .collect()
}

fn history(
    picked: Option<i64>,
    diff: Vec<FieldDiffDto>,
    preview: Option<RevertPreviewDto>,
    err: Option<&str>,
) -> String {
    history_held(picked, diff, preview, err, None, "")
}

fn history_held(
    picked: Option<i64>,
    diff: Vec<FieldDiffDto>,
    preview: Option<RevertPreviewDto>,
    err: Option<&str>,
    holder: Option<&str>,
    me: &str,
) -> String {
    let holder = holder.map(|p| CheckoutDto {
        record_id: "amp-1".into(),
        person: p.into(),
        at: "2027-01-02".into(),
        note: "patch".into(),
    });
    let me = me.to_string();
    let revisions = RwSignal::new(revs());
    let picked = RwSignal::new(picked);
    let diff = RwSignal::new(diff);
    let preview = RwSignal::new(preview);
    view! {
        <HistoryView record_id="amp-1".to_string() revisions=revisions.into() picked=picked diff=diff.into()
            preview=preview.into() note=RwSignal::new(String::new())
            checkout=Signal::derive(move || holder.clone()) person=Signal::derive(move || me.clone())
            on_check_out=Callback::new(|_| {}) on_check_in=Callback::new(|_| {}) on_take_over=Callback::new(|_| {})
            error=Signal::derive({ let e = err.map(String::from); move || e.clone() })
            message=Signal::derive(|| None::<String>)
            on_pick=Callback::new(|_| {}) on_restore=Callback::new(|_| {}) on_close=Callback::new(|_| {}) />
    }
    .to_html()
}

fn preview(allowed: bool) -> RevertPreviewDto {
    RevertPreviewDto {
        record_id: "amp-1".into(),
        current_revision: 3,
        target_revision: 1,
        new_revision: 4,
        label: "Version 4, restored from version 1".into(),
        diffs: vec![],
        departments: vec!["dept-video".into()],
        impact_lines: vec!["rule-1 (dept-video)".into()],
        allowed,
        denied_reason: (!allowed).then(|| "vic ne peut pas modifier ceci".to_string()),
    }
}

#[test]
fn every_version_is_listed_newest_first_and_only_older_ones_can_be_compared() {
    let h = history(None, vec![], None, None);
    assert_eq!(h.matches("history-row").count(), 3, "{h}");
    assert_eq!(h.matches("history-pick").count(), 2, "{h}");
    assert!(h.find("Version 3").unwrap() < h.find("Version 1").unwrap());
    assert!(!h.contains("history-preview"));
}

#[test]
fn the_diff_and_the_affected_departments_show_before_a_restore_can_be_confirmed() {
    let d = vec![FieldDiffDto {
        field: "gain".into(),
        from: Some("1".into()),
        to: Some("3".into()),
    }];
    let h = history(Some(1), d, Some(preview(true)), None);
    assert!(h.contains("history-diff") && h.contains("gain"), "{h}");
    assert!(
        h.contains("history-depts") && h.contains("dept-video"),
        "{h}"
    );
    assert!(h.contains("history-impact"));
    assert!(h.contains("Version 4, restored from version 1"));
    assert!(h.contains("history-restore"));
    assert!(!h.contains("history-denied"));
    // a confirmation step sits between the click and the restore
    assert!(!h.contains("history-confirm"));
}

#[test]
fn a_refused_person_sees_the_reason_and_the_restore_button_is_disabled() {
    let h = history(Some(1), vec![], Some(preview(false)), None);
    assert!(
        h.contains("history-denied") && h.contains("vic ne peut pas modifier ceci"),
        "{h}"
    );
    let btn = &h[h.find("history-restore").unwrap()..];
    assert!(btn[..btn.find('>').unwrap()].contains("disabled"), "{h}");
}

#[test]
fn an_error_is_shown_as_is() {
    let h = history(None, vec![], None, Some("droit refusé"));
    assert!(
        h.contains("history-error") && h.contains("droit refusé"),
        "{h}"
    );
}

fn package(r: Option<PackageReportDto>, busy: bool) -> String {
    package_with(r, busy, vec![])
}

fn package_with(r: Option<PackageReportDto>, busy: bool, docs: Vec<DocStateDto>) -> String {
    let r = RwSignal::new(r);
    let docs = RwSignal::new(docs);
    view! {
        <PackageView report=r.into() docs=docs.into() busy=Signal::derive(move || busy) error=Signal::derive(|| None::<String>)
            on_produce=Callback::new(|_| {}) />
    }
    .to_html()
}

#[test]
fn the_package_lists_files_with_hashes_and_the_documents_it_could_not_make() {
    let r = PackageReportDto {
        folder: "exports/package-20270101".into(),
        revision: "A".into(),
        included: vec![PackageFileDto {
            document: "racks".into(),
            file: "racks.csv".into(),
            bytes: 2048,
            sha256: "0123456789abcdef0123".into(),
        }],
        skipped: vec![PackageSkipDto {
            document: "cue-sheet".into(),
            reason: "aucune cue".into(),
        }],
    };
    let h = package(Some(r), false);
    assert!(
        h.contains("package-file") && h.contains("racks.csv") && h.contains("2.0 Ko"),
        "{h}"
    );
    assert!(
        h.contains("0123456789ab") && !h.contains("0123456789abc"),
        "{h}"
    );
    assert!(h.contains("package-skipped") && h.contains("aucune cue"));
    assert!(h.contains("package-folder"));
}

#[test]
fn before_the_first_run_only_the_button_shows_and_a_busy_run_disables_it() {
    let h = package(None, false);
    assert!(
        h.contains("package-produce") && !h.contains("package-result"),
        "{h}"
    );
    let h = package(None, true);
    let btn = &h[h.find("package-produce").unwrap()..];
    assert!(btn[..btn.find('>').unwrap()].contains("disabled"), "{h}");
}

#[test]
fn sizes_read_plainly() {
    assert_eq!(size_text(812), "812 o");
    assert_eq!(size_text(4300), "4.2 Ko");
    assert_eq!(size_text(1_363_149), "1.3 Mo");
}

#[test]
fn a_stale_document_is_flagged_and_a_current_one_is_not() {
    let d = |state: &str, rev: Option<&str>| DocStateDto {
        document: "documentation".into(),
        state: state.into(),
        revision: rev.map(String::from),
    };
    let h = package_with(None, false, vec![d("stale", Some("B"))]);
    assert!(h.contains("data-state=\"stale\""), "{h}");
    assert!(
        h.contains("donn\u{e9}es ont chang\u{e9}") || h.contains("données ont changé"),
        "{h}"
    );
    let h = package_with(None, false, vec![d("current", Some("A"))]);
    assert!(
        h.contains("data-state=\"current\"") && !h.contains("ont chang"),
        "{h}"
    );
    let h = package_with(None, false, vec![d("never", None)]);
    assert!(h.contains("Jamais"), "{h}");
}

#[test]
fn a_free_record_can_be_claimed_my_own_can_be_returned_and_a_colleagues_needs_a_reason() {
    let h = history_held(None, vec![], None, None, None, "dee");
    assert!(
        h.contains("checkout-out") && !h.contains("checkout-in"),
        "{h}"
    );
    let h = history_held(None, vec![], None, None, Some("dee"), "dee");
    assert!(
        h.contains("checkout-mine") && h.contains("checkout-in"),
        "{h}"
    );
    let h = history_held(None, vec![], None, None, Some("amy"), "dee");
    assert!(h.contains("checkout-other") && h.contains("amy"), "{h}");
    let btn = &h[h.find("checkout-take").unwrap()..];
    assert!(
        btn[..btn.find('>').unwrap()].contains("disabled"),
        "no reason yet: {h}"
    );
    assert!(h.contains("checkout-reason"));
}
