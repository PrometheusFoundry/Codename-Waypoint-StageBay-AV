//! The unified show file in the app layer (ADR-0010): maps store records to
//! DTOs and exposes the operations the Production screens call. Each call
//! returns the whole new `ShowFileStateDto`. Errors are French.

use crate::AppError;
use crate::workspace::ProjectWorkspace;
use cablepath_app_dto::showfile::*;
use cablepath_project_store::{
    RecordFilter, SfDepartment, SfRecord, SfWrite, ShowInfo, StoreError,
};
use cablepath_showfile::perm::{Action, Effect, Grant, Role, Scope, Target};
use cablepath_showfile::{ProjectStatus, WriteError};

/// French text of a show file rule refusal (shown as is).
pub fn write_error_fr(e: &WriteError) -> String {
    use WriteError::*;
    match e {
        BadId(s) => format!("identifiant invalide : {s:?}"),
        BadKind(s) => format!("type invalide : {s:?} (minuscules, chiffres, _ et . seulement)"),
        BadSourceRef(s) => format!("référence invalide : {s:?} (attendu : module:id)"),
        ReservedKind(s) => format!("le type {s:?} est réservé à l'application"),
        PayloadNotObject => "le contenu doit être un objet JSON".into(),
        StaleBase { current, .. } => format!(
            "conflit : la fiche est déjà à la révision {current}. Rien n'a été écrit ; relisez-la avant de la modifier."
        ),
        NewRecordWithBase(_) => "une nouvelle fiche ne peut pas avoir de révision de base".into(),
        NotFound(id) => format!("fiche introuvable : {id}"),
        AlreadyDeleted(id) => format!("la fiche {id} est déjà supprimée"),
        UnknownDepartment(d) => format!("département inconnu : {d}"),
        BlankActor => "indiquez qui fait la modification".into(),
        BlankName => "un nom est requis".into(),
        MasterExists => "ce projet a déjà un fichier de production maître".into(),
        NoMaster => "créez d'abord le fichier de production maître".into(),
        DuplicateDepartment(k) => format!("le département {k:?} existe déjà"),
        BadDepartmentKey(k) => {
            format!("clé de département invalide : {k:?} (minuscules, chiffres et _)")
        }
        DuplicateModule(m) => format!("le module {m:?} est listé deux fois"),
        UnknownTemplate(k) => format!("modèle de département inconnu : {k}"),
        DepartmentArchived(d) => {
            format!("le département {d} est archivé : il ne peut pas recevoir de fiche")
        }
        NotPermitted(who, what, why) => {
            let action = match *what {
                "read" => "consulter ceci",
                "write" => "modifier ceci",
                "acknowledge" => "accuser réception de ce changement",
                _ => "gérer les départements, les règles et les droits",
            };
            let reason = match *why {
                "explicit_deny" => "un refus explicite s'applique ici",
                "role_lacks_action" => "son rôle ne le permet pas à cet endroit",
                _ => "aucun droit ne lui est accordé ici",
            };
            format!(
                "{who} ne peut pas {action} : {reason} (droits appliqués par l'application seulement)"
            )
        }
        BadGrant(m) => format!("droit invalide : {m}"),
    }
}

fn err(e: StoreError) -> AppError {
    AppError::from(e)
}

fn dept_dto(d: SfDepartment) -> DepartmentDto {
    DepartmentDto {
        id: d.id,
        key: d.key,
        name_fr: d.name_fr,
        name_en: d.name_en,
        lead: d.lead,
        status: d.status,
        archived: d.archived,
        modules: d.modules,
        revision: d.revision,
    }
}

fn dept_rec(d: &DepartmentDto) -> SfDepartment {
    SfDepartment {
        id: d.id.clone(),
        key: d.key.clone(),
        name_fr: d.name_fr.clone(),
        name_en: d.name_en.clone(),
        lead: d.lead.clone(),
        status: d.status.clone(),
        archived: d.archived,
        modules: d.modules.clone(),
        revision: d.revision,
    }
}

fn record_dto(r: SfRecord) -> ShowRecordDto {
    ShowRecordDto {
        id: r.id,
        kind: r.kind,
        owner_dept: r.owner_dept,
        source_ref: r.source_ref,
        revision: r.revision,
        payload: r.payload,
        deleted: r.deleted,
        updated_at: r.updated_at,
    }
}

fn info_rec(i: &ShowInfoDto) -> Result<ShowInfo, AppError> {
    let status = ProjectStatus::from_code(&i.status)
        .ok_or_else(|| AppError::Rules(format!("statut de projet inconnu : {:?}", i.status)))?;
    Ok(ShowInfo {
        name: i.name.clone(),
        project_number: i.project_number.clone(),
        client: i.client.clone(),
        venue: i.venue.clone(),
        status,
    })
}

fn grant_rec(g: &GrantDto) -> Result<Grant, AppError> {
    let role = Role::from_code(&g.role)
        .ok_or_else(|| AppError::Rules(format!("rôle inconnu : {:?}", g.role)))?;
    let effect = match g.effect.as_str() {
        "allow" => Effect::Allow,
        "deny" => Effect::Deny,
        e => return Err(AppError::Rules(format!("effet inconnu : {e:?}"))),
    };
    let need = |v: &Option<String>, what: &str| {
        v.clone()
            .ok_or_else(|| AppError::Rules(format!("{what} requis pour cette portée")))
    };
    let scope = match g.scope.as_str() {
        "show" => Scope::Show,
        "department" => Scope::Department(need(&g.dept, "département")?),
        "module" => Scope::Module(need(&g.dept, "département")?, need(&g.kind, "module")?),
        "record" => Scope::Record(need(&g.record, "fiche")?),
        s => return Err(AppError::Rules(format!("portée inconnue : {s:?}"))),
    };
    Ok(Grant {
        person: g.person.clone(),
        role,
        scope,
        effect,
    })
}

fn grant_dto(r: cablepath_project_store::GrantRecord) -> GrantDto {
    let (scope, dept, kind, record) = match r.grant.scope {
        Scope::Show => ("show", None, None, None),
        Scope::Department(d) => ("department", Some(d), None, None),
        Scope::Module(d, k) => ("module", Some(d), Some(k), None),
        Scope::Record(x) => ("record", None, None, Some(x)),
    };
    GrantDto {
        id: r.id,
        person: r.grant.person,
        role: r.grant.role.code().to_string(),
        effect: match r.grant.effect {
            Effect::Allow => "allow".into(),
            Effect::Deny => "deny".into(),
        },
        scope: scope.into(),
        dept,
        kind,
        record,
        created_by: r.created_by,
        created_at: r.created_at,
        revoked_by: r.revoked_by,
        revoked_at: r.revoked_at,
    }
}

impl ProjectWorkspace {
    fn sf_need(&self, actor: &str, action: Action, t: &Target) -> Result<(), AppError> {
        self.store_ref().require(actor, action, t).map_err(err)
    }

    fn sf_manage(&self, actor: &str) -> Result<(), AppError> {
        self.sf_need(actor, Action::Manage, &Target::default())
    }

    /// Write permission on a record: checked against its current owner and
    /// kind when it exists, and against the requested ones.
    fn sf_need_write(
        &self,
        actor: &str,
        id: &str,
        kind: &str,
        owner: Option<&str>,
    ) -> Result<(), AppError> {
        let t = |dept: Option<&str>, kind: &str| Target {
            dept: dept.map(String::from),
            kind: Some(kind.to_string()),
            record: Some(id.to_string()),
        };
        if let Some(cur) = self.store_ref().get_record(id).map_err(err)? {
            self.sf_need(
                actor,
                Action::Write,
                &t(cur.owner_dept.as_deref(), &cur.kind),
            )?;
        }
        self.sf_need(actor, Action::Write, &t(owner, kind))
    }

    /// The screens' read of the show file for `person`: records the person
    /// may not read are left out. Counts in the summary still include them
    /// (that a record exists is not hidden; its content is).
    pub fn showfile_state_for(&self, person: &str) -> Result<ShowFileStateDto, AppError> {
        let mut st = self.showfile_state()?;
        let s = self.store_ref();
        let mut kept = Vec::with_capacity(st.records.len());
        for r in st.records {
            let t = Target {
                dept: r.owner_dept.clone(),
                kind: Some(r.kind.clone()),
                record: Some(r.id.clone()),
            };
            if s.can(person, Action::Read, &t).map_err(err)?.is_allowed() {
                kept.push(r);
            }
        }
        st.records = kept;
        Ok(st)
    }

    pub fn sf_permissions(&self) -> Result<PermissionsDto, AppError> {
        let s = self.store_ref();
        Ok(PermissionsDto {
            open: s.permissions_open().map_err(err)?,
            grants: s
                .list_grants(false)
                .map_err(err)?
                .into_iter()
                .map(grant_dto)
                .collect(),
            cryptographic: false,
        })
    }

    pub fn sf_add_grant(&mut self, g: &GrantDto, actor: &str) -> Result<PermissionsDto, AppError> {
        let rec = grant_rec(g)?;
        self.store_mut().add_grant(&rec, actor).map_err(err)?;
        self.sf_permissions()
    }

    pub fn sf_revoke_grant(&mut self, id: i64, actor: &str) -> Result<PermissionsDto, AppError> {
        self.store_mut().revoke_grant(id, actor).map_err(err)?;
        self.sf_permissions()
    }

    /// Everything the Production screens read. Deleted records are not listed;
    /// their history stays in the store.
    pub fn showfile_state(&self) -> Result<ShowFileStateDto, AppError> {
        let s = self.store_ref();
        let info = s
            .show_info()
            .map_err(err)?
            .map(|(i, revision)| ShowInfoDto {
                name: i.name,
                project_number: i.project_number,
                client: i.client,
                venue: i.venue,
                status: i.status.code().to_string(),
                revision,
            });
        let sum = s.master_summary().map_err(err)?;
        let count = |v: Vec<(Option<String>, i64)>| {
            v.into_iter()
                .map(|(key, count)| CountDto { key, count })
                .collect()
        };
        Ok(ShowFileStateDto {
            has_master: info.is_some(),
            info,
            departments: s
                .list_departments()
                .map_err(err)?
                .into_iter()
                .map(dept_dto)
                .collect(),
            records: s
                .list_records(&RecordFilter::default())
                .map_err(err)?
                .into_iter()
                .map(record_dto)
                .collect(),
            summary: MasterSummaryDto {
                live_records: sum.live_records,
                deleted_records: sum.deleted_records,
                by_department: count(sum.by_department),
                by_kind: count(sum.by_kind.into_iter().map(|(k, n)| (Some(k), n)).collect()),
            },
            templates: cablepath_showfile::templates()
                .iter()
                .map(|t| DeptTemplateDto {
                    key: t.key.into(),
                    name_fr: t.name_fr.into(),
                    name_en: t.name_en.into(),
                    modules: t.modules.iter().map(|m| m.to_string()).collect(),
                })
                .collect(),
        })
    }

    pub fn sf_create_master(
        &mut self,
        info: &ShowInfoDto,
        actor: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        let rec = info_rec(info)?;
        self.store_mut().create_master(&rec, actor).map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_update_info(
        &mut self,
        info: &ShowInfoDto,
        actor: &str,
        note: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        let rec = info_rec(info)?;
        self.sf_manage(actor)?;
        self.store_mut()
            .update_show_info(&rec, info.revision, actor, note)
            .map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_add_department(
        &mut self,
        d: &DepartmentDto,
        actor: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        self.sf_manage(actor)?;
        self.store_mut()
            .add_department(&dept_rec(d), actor)
            .map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_seed_templates(
        &mut self,
        keys: &[String],
        actor: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        self.sf_manage(actor)?;
        self.store_mut().seed_templates(&keys, actor).map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_update_department(
        &mut self,
        d: &DepartmentDto,
        actor: &str,
        note: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        self.sf_manage(actor)?;
        self.store_mut()
            .update_department(&dept_rec(d), d.revision, actor, note)
            .map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_set_department_archived(
        &mut self,
        id: &str,
        archived: bool,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        self.sf_manage(actor)?;
        self.store_mut()
            .set_department_archived(id, archived, base_revision, actor, note)
            .map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_put_record(
        &mut self,
        w: &ShowRecordWriteDto,
        actor: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        self.sf_need_write(actor, &w.id, &w.kind, w.owner_dept.as_deref())?;
        self.store_mut()
            .put_record(&SfWrite {
                id: &w.id,
                kind: &w.kind,
                owner_dept: w.owner_dept.as_deref(),
                source_ref: w.source_ref.as_deref(),
                payload: &w.payload,
                base_revision: w.base_revision,
                actor,
                note: &w.note,
            })
            .map_err(err)?;
        self.showfile_state()
    }

    pub fn sf_delete_record(
        &mut self,
        id: &str,
        base_revision: i64,
        actor: &str,
        note: &str,
    ) -> Result<ShowFileStateDto, AppError> {
        if let Some(cur) = self.store_ref().get_record(id).map_err(err)? {
            self.sf_need_write(actor, id, &cur.kind, cur.owner_dept.as_deref())?;
        }
        self.store_mut()
            .delete_record(id, base_revision, actor, note)
            .map_err(err)?;
        self.showfile_state()
    }
}
