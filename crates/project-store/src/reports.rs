//! Consolidated reports (ADR-0010 phase 7).
//!
//! Read-only: every table is built from the authoritative rows through the
//! existing store methods, so a report can never disagree with the show
//! file. The Master report covers the whole show; a department report covers
//! what one department owns, what it must still acknowledge and what it
//! depends on. Rendering (CSV, XLSX, PDF) lives outside the store.

use crate::showfile::RecordFilter;
use crate::{ProjectStore, StoreError};
use cablepath_showfile::WriteError;
use cablepath_showfile::report::{Lang, Report, Table, payload_summary};
use std::collections::HashMap;

impl ProjectStore {
    fn dept_names(&self, lang: Lang) -> Result<HashMap<String, String>, StoreError> {
        Ok(self
            .list_departments()?
            .into_iter()
            .map(|d| {
                let n = match lang {
                    Lang::Fr => d.name_fr,
                    Lang::En => d.name_en,
                };
                (d.id, n)
            })
            .collect())
    }

    fn owner_map(&self) -> Result<HashMap<String, Option<String>>, StoreError> {
        Ok(self
            .list_records(&RecordFilter {
                kind: None,
                owner_dept: None,
                include_deleted: true,
            })?
            .into_iter()
            .map(|r| (r.id, r.owner_dept))
            .collect())
    }

    /// The whole show: departments, every live record, dependencies, open
    /// changes, conflicts and what still needs a recheck.
    pub fn master_report(&self, lang: Lang, generated_at: &str) -> Result<Report, StoreError> {
        let (info, _) = self.show_info()?.ok_or(WriteError::NoMaster)?;
        let names = self.dept_names(lang)?;
        let owners = self.owner_map()?;
        let who = |o: &Option<String>| -> String {
            match o {
                None => lang.pick("Maître", "Master").to_string(),
                Some(id) => names.get(id).cloned().unwrap_or_else(|| id.clone()),
            }
        };
        let who_rec = |id: &str| -> String {
            owners
                .get(id)
                .map(&who)
                .unwrap_or_else(|| lang.pick("(inconnu)", "(unknown)").to_string())
        };
        let mut tables = Vec::new();

        let mut t = Table::new(
            lang.pick("Spectacle", "Show"),
            &[
                lang.pick("Nom", "Name"),
                lang.pick("Numéro", "Number"),
                lang.pick("Client", "Client"),
                lang.pick("Lieu", "Venue"),
                lang.pick("État", "Status"),
            ],
        );
        t.push(vec![
            info.name.clone(),
            info.project_number.clone(),
            info.client.clone(),
            info.venue.clone(),
            info.status.code().to_string(),
        ]);
        tables.push(t);

        let summary = self.master_summary()?;
        let live_of = |o: &Option<String>| {
            summary
                .by_department
                .iter()
                .find(|(d, _)| d == o)
                .map(|x| x.1)
                .unwrap_or(0)
        };
        let coord = self.coordination_summary()?;
        let open_of = |d: &str| {
            coord
                .by_department
                .iter()
                .find(|(x, _)| x == d)
                .map(|x| x.1)
                .unwrap_or(0)
        };
        let mut t = Table::new(
            lang.pick(
                "Départements et état de préparation",
                "Departments and readiness",
            ),
            &[
                lang.pick("Département", "Department"),
                lang.pick("Responsable", "Lead"),
                lang.pick("État", "Status"),
                lang.pick("Archivé", "Archived"),
                lang.pick("Enregistrements", "Records"),
                lang.pick("Avis ouverts", "Open notices"),
            ],
        );
        t.push(vec![
            who(&None),
            String::new(),
            String::new(),
            String::new(),
            live_of(&None).to_string(),
            "0".into(),
        ]);
        for d in self.list_departments()? {
            let some = Some(d.id.clone());
            t.push(vec![
                names.get(&d.id).cloned().unwrap_or_default(),
                d.lead.clone(),
                d.status.clone(),
                yn(lang, d.archived),
                live_of(&some).to_string(),
                open_of(&d.id).to_string(),
            ]);
        }
        tables.push(t);

        tables.push(self.records_table(lang, None, &who)?);
        tables.push(self.deps_table(lang, &who_rec)?);
        tables.push(self.rules_table(lang, &names)?);
        tables.push(self.shared_table(lang, &who)?);
        tables.push(self.changes_table(lang, None, &names, &who)?);
        tables.push(self.conflicts_table(lang, None, &names)?);
        tables.push(self.recheck_table(lang)?);

        Ok(Report {
            title: lang
                .pick("Rapport maître du spectacle", "Show master report")
                .into(),
            scope: format!("{} · {}", info.name, lang.pick("Maître", "Master")),
            generated_at: generated_at.to_string(),
            tables,
        })
    }

    /// One department: its records, what it must acknowledge, its
    /// dependencies in both directions and its open conflicts.
    pub fn department_report(
        &self,
        dept_id: &str,
        lang: Lang,
        generated_at: &str,
    ) -> Result<Report, StoreError> {
        let (info, _) = self.show_info()?.ok_or(WriteError::NoMaster)?;
        let dept = self
            .get_department(dept_id)?
            .ok_or_else(|| WriteError::UnknownDepartment(dept_id.to_string()))?;
        let names = self.dept_names(lang)?;
        let owners = self.owner_map()?;
        let who = |o: &Option<String>| -> String {
            match o {
                None => lang.pick("Maître", "Master").to_string(),
                Some(id) => names.get(id).cloned().unwrap_or_else(|| id.clone()),
            }
        };
        let mine = |id: &str| {
            owners
                .get(id)
                .is_some_and(|o| o.as_deref() == Some(dept_id))
        };
        let who_rec = |id: &str| -> String {
            owners
                .get(id)
                .map(&who)
                .unwrap_or_else(|| lang.pick("(inconnu)", "(unknown)").to_string())
        };
        let mut tables = vec![self.records_table(lang, Some(dept_id), &who)?];

        // Dependencies that touch this department, either way.
        let mut deps = self.deps_table(lang, &who_rec)?;
        let from_ix = 0;
        let to_ix = 2;
        deps.rows.retain(|r| {
            // Rows carry record ids in cols 0 and 2; owner names follow.
            mine(&r[from_ix]) || mine(&r[to_ix])
        });
        tables.push(deps);
        tables.push(self.changes_table(lang, Some(dept_id), &names, &who)?);
        tables.push(self.conflicts_table(lang, Some(dept_id), &names)?);

        Ok(Report {
            title: lang
                .pick("Rapport de département", "Department report")
                .into(),
            scope: format!(
                "{} · {}",
                info.name,
                match lang {
                    Lang::Fr => &dept.name_fr,
                    Lang::En => &dept.name_en,
                }
            ),
            generated_at: generated_at.to_string(),
            tables,
        })
    }

    fn records_table(
        &self,
        lang: Lang,
        dept: Option<&str>,
        who: &dyn Fn(&Option<String>) -> String,
    ) -> Result<Table, StoreError> {
        let mut t = Table::new(
            lang.pick("Enregistrements", "Records"),
            &[
                lang.pick("Département", "Department"),
                lang.pick("Type", "Kind"),
                "ID",
                lang.pick("Nom", "Name"),
                lang.pick("Détails", "Details"),
                "Rév.",
                lang.pick("Source", "Source"),
                lang.pick("Modifié", "Updated"),
            ],
        );
        let mut recs = self.list_records(&RecordFilter {
            kind: None,
            owner_dept: dept.map(Some),
            include_deleted: false,
        })?;
        recs.sort_by(|a, b| (&a.owner_dept, &a.kind, &a.id).cmp(&(&b.owner_dept, &b.kind, &b.id)));
        for r in recs {
            let (label, details) = payload_summary(&r.payload, 160);
            t.push(vec![
                who(&r.owner_dept),
                r.kind,
                r.id,
                label,
                details,
                r.revision.to_string(),
                r.source_ref.unwrap_or_default(),
                r.updated_at,
            ]);
        }
        Ok(t)
    }

    fn deps_table(
        &self,
        lang: Lang,
        who_rec: &dyn Fn(&str) -> String,
    ) -> Result<Table, StoreError> {
        let mut t = Table::new(
            lang.pick("Dépendances", "Dependencies"),
            &[
                lang.pick("De", "From"),
                lang.pick("Dép. source", "From dept"),
                lang.pick("Vers", "To"),
                lang.pick("Dép. cible", "To dept"),
                lang.pick("Rôle", "Role"),
                lang.pick("État", "State"),
            ],
        );
        let broken: Vec<(i64, String)> = self
            .unresolved_refs()?
            .into_iter()
            .map(|u| (u.ref_id, u.why))
            .collect();
        for r in self.list_refs(None)? {
            let state = broken
                .iter()
                .find(|(id, _)| *id == r.id)
                .map(|(_, why)| why.clone())
                .unwrap_or_else(|| lang.pick("ok", "ok").to_string());
            t.push(vec![
                r.from_record.clone(),
                who_rec(&r.from_record),
                r.to_record.clone(),
                who_rec(&r.to_record),
                r.role,
                state,
            ]);
        }
        Ok(t)
    }

    fn rules_table(
        &self,
        lang: Lang,
        names: &HashMap<String, String>,
    ) -> Result<Table, StoreError> {
        let n = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
        let mut t = Table::new(
            lang.pick("Règles de dépendance", "Dependency rules"),
            &[
                "ID",
                lang.pick("Dép. source", "From dept"),
                lang.pick("Type", "Kind"),
                lang.pick("Champ", "Field"),
                lang.pick("Dép. touché", "Affected dept"),
                lang.pick("Actif", "Active"),
                "Note",
            ],
        );
        for r in self.list_rules()? {
            let r = r.rule;
            t.push(vec![
                r.id,
                n(&r.from_dept),
                r.from_kind,
                r.field
                    .unwrap_or_else(|| lang.pick("(tout)", "(any)").into()),
                n(&r.to_dept),
                yn(lang, r.active),
                r.note,
            ]);
        }
        Ok(t)
    }

    fn shared_table(
        &self,
        lang: Lang,
        who: &dyn Fn(&Option<String>) -> String,
    ) -> Result<Table, StoreError> {
        let mut t = Table::new(
            lang.pick("Ressources partagées", "Shared resources"),
            &[
                lang.pick("Enregistrement", "Record"),
                lang.pick("Propriétaire", "Owner"),
                lang.pick("Utilisé par", "Used by"),
            ],
        );
        for s in self.shared_resources()? {
            let used = s
                .used_by
                .iter()
                .map(|(id, d, role)| format!("{id} ({}, {role})", who(d)))
                .collect::<Vec<_>>()
                .join("; ");
            t.push(vec![s.record_id, who(&s.owner_dept), used]);
        }
        Ok(t)
    }

    fn changes_table(
        &self,
        lang: Lang,
        dept: Option<&str>,
        names: &HashMap<String, String>,
        who: &dyn Fn(&Option<String>) -> String,
    ) -> Result<Table, StoreError> {
        let n = |id: &str| names.get(id).cloned().unwrap_or_else(|| id.to_string());
        let mut t = Table::new(
            lang.pick("Journal des changements", "Change log"),
            &[
                "#",
                lang.pick("Enregistrement", "Record"),
                "Rév.",
                lang.pick("Origine", "Origin"),
                lang.pick("Champs", "Fields"),
                lang.pick("Par", "By"),
                lang.pick("Date", "Date"),
                lang.pick("Département avisé", "Notified dept"),
                lang.pick("Statut", "Status"),
                lang.pick("Fermé par", "Closed by"),
                "Note",
            ],
        );
        for c in self.list_changes(dept, false)? {
            let fields = if c.whole_record {
                lang.pick("(enregistrement entier)", "(whole record)")
                    .to_string()
            } else {
                c.changed_fields.join(", ")
            };
            for nt in c
                .notifications
                .iter()
                .filter(|nt| dept.is_none_or(|d| nt.dept_id == d))
            {
                t.push(vec![
                    c.id.to_string(),
                    c.record_id.clone(),
                    c.revision.to_string(),
                    who(&c.owner_dept),
                    fields.clone(),
                    c.changed_by.clone(),
                    c.created_at.clone(),
                    n(&nt.dept_id),
                    nt.status.clone(),
                    nt.ack_by.clone().unwrap_or_default(),
                    nt.ack_note.clone(),
                ]);
            }
        }
        Ok(t)
    }

    fn conflicts_table(
        &self,
        lang: Lang,
        dept: Option<&str>,
        names: &HashMap<String, String>,
    ) -> Result<Table, StoreError> {
        let mut t = Table::new(
            lang.pick("Conflits de synchronisation ouverts", "Open sync conflicts"),
            &[
                "#",
                lang.pick("Enregistrement", "Record"),
                lang.pick("Département", "Department"),
                lang.pick("Raison", "Reason"),
                lang.pick("Rév. locale", "Local rev."),
                lang.pick("Reçu", "Received"),
            ],
        );
        for c in self.list_conflicts(true)? {
            if dept.is_some_and(|d| c.dept_id != d) {
                continue;
            }
            t.push(vec![
                c.id.to_string(),
                c.record_id,
                names.get(&c.dept_id).cloned().unwrap_or(c.dept_id),
                c.reason,
                c.local_revision.map(|r| r.to_string()).unwrap_or_default(),
                c.created_at,
            ]);
        }
        Ok(t)
    }

    fn recheck_table(&self, lang: Lang) -> Result<Table, StoreError> {
        let mut t = Table::new(
            lang.pick("Calques à revérifier", "Layers to recheck"),
            &[lang.pick("Plan", "Plan"), lang.pick("Calque", "Layer")],
        );
        let plans = self.list_records(&RecordFilter {
            kind: Some("drawing_plan"),
            owner_dept: None,
            include_deleted: false,
        })?;
        for p in plans {
            for l in self.layers_needing_recheck(&p.id)? {
                t.push(vec![p.id.clone(), l]);
            }
        }
        Ok(t)
    }
}

fn yn(lang: Lang, b: bool) -> String {
    if b {
        lang.pick("oui", "yes")
    } else {
        lang.pick("non", "no")
    }
    .to_string()
}
