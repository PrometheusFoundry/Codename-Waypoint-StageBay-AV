//! Project rules the operator sets: percentage slack per cable type
//! (ADR-0003). Pure: no I/O, no clock. The approver and the date come from
//! the operator; a policy without both is kept but excluded by the engine.

use crate::AppError;
use cablepath_app_dto::{SlackPolicyDto, SlackPolicyInputDto};
use cablepath_domain::{Approval, Length, RoutingRule, RuleKind, SlackPolicy};
use std::collections::BTreeMap;

/// Slack policies by cable family (`None` = default policy).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SlackSettings {
    policies: BTreeMap<Option<String>, SlackPolicy>,
    /// Highest revision ever used per family, removed policies included, so
    /// a re-added policy never reuses a revision number (CRITIC DT-022 #1).
    marks: BTreeMap<Option<String>, u32>,
    /// The project's ceiling height (ADR-0017): the plan is 2D, so every
    /// cable adds it twice (up at one end, down at the other) as its own
    /// vertical rise line. `None`: nothing is added.
    ceiling: Option<Ceiling>,
}

/// The ceiling height rule as saved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Ceiling {
    pub height_um: i64,
    pub approval: Approval,
    pub revision: u32,
}

fn policy_id(family: Option<&str>) -> String {
    match family {
        None => "SLK-DEFAUT".to_string(),
        Some(f) => format!("SLK-{f}"),
    }
}

fn policy_name(family: Option<&str>) -> String {
    match family {
        None => "Mou (défaut)".to_string(),
        Some(f) => format!("Mou {f}"),
    }
}

impl SlackSettings {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ceiling(&self) -> Option<&Ceiling> {
        self.ceiling.as_ref()
    }

    pub fn set_ceiling(&mut self, ceiling: Option<Ceiling>) {
        self.ceiling = ceiling;
    }

    /// The vertical rise every traced cable is calculated with: twice the
    /// ceiling height, as a rule the engine adds only once it is approved
    /// (and warns about while it is not). Never present without a height.
    pub fn rise_rule(&self) -> Option<RoutingRule> {
        let c = self.ceiling.as_ref()?;
        Some(RoutingRule {
            id: "RISE-CEILING".into(),
            name: "Hauteur de plafond (aller et retour)".into(),
            kind: RuleKind::VerticalTransition,
            length: Length::from_um(c.height_um.saturating_mul(2)),
            approval: c.approval.clone(),
            revision: c.revision,
        })
    }

    /// The policy a route of `family` is calculated with: its family's own,
    /// else the default one, else none.
    pub fn for_family(&self, family: Option<&str>) -> Option<&SlackPolicy> {
        family
            .and_then(|f| self.policies.get(&Some(f.to_string())))
            .or_else(|| self.policies.get(&None))
    }

    /// Set a policy. Bounds are checked here so the operator gets the
    /// message at once; the engine checks them again. Each change of the
    /// same policy bumps its revision.
    pub fn set(&mut self, input: &SlackPolicyInputDto) -> Result<SlackPolicyDto, AppError> {
        let family = input
            .family
            .as_deref()
            .map(str::trim)
            .filter(|f| !f.is_empty());
        if input.percent_bp > 10_000 {
            return Err(AppError::Rules(
                "le mou ne peut pas dépasser 100 % du parcours".into(),
            ));
        }
        if input.min_um < 0 || input.max_um < 0 {
            return Err(AppError::Rules(
                "le minimum et le maximum de mou doivent être positifs".into(),
            ));
        }
        if input.min_um > input.max_um {
            return Err(AppError::Rules(
                "le minimum de mou est plus grand que le maximum".into(),
            ));
        }
        let by = input
            .approved_by
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let date = input
            .approved_date
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let approval = match (by, date) {
            (Some(by), Some(date)) => Approval::Approved {
                by: by.to_string(),
                date: date.to_string(),
            },
            _ => Approval::Pending,
        };
        let key = family.map(str::to_string);
        let revision = self
            .policies
            .get(&key)
            .map(|p| p.revision)
            .max(self.marks.get(&key).copied())
            .unwrap_or(0)
            + 1;
        self.marks.insert(key.clone(), revision);
        let policy = SlackPolicy {
            id: policy_id(family),
            name: policy_name(family),
            percent_bp: input.percent_bp,
            min: Length::from_um(input.min_um),
            max: Length::from_um(input.max_um),
            approval,
            revision,
        };
        let dto = to_dto(&key, &policy);
        self.policies.insert(key, policy);
        Ok(dto)
    }

    /// Remove a policy (routes then fall back to the default, or none).
    pub fn remove(&mut self, family: Option<&str>) {
        self.policies.remove(&family.map(str::to_string));
    }

    /// Is there a policy of its own for `family`?
    pub fn has(&self, family: &str) -> bool {
        self.policies.contains_key(&Some(family.to_string()))
    }

    /// Move the policy of cable type `old` to its new name `new` (the type
    /// was renamed): same rate, bounds and approval, next revision under
    /// the new name. Refused when `new` already has a policy of its own.
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), AppError> {
        let Some(mut policy) = self.policies.get(&Some(old.to_string())).cloned() else {
            return Ok(());
        };
        if old == new {
            return Ok(());
        }
        if self.has(new) {
            return Err(AppError::Rules(format!(
                "une règle de mou existe déjà pour « {new} » : supprimez-la ou celle de « {old} » avant de renommer"
            )));
        }
        let key = Some(new.to_string());
        let revision = self.marks.get(&key).copied().unwrap_or(0) + 1;
        self.marks.insert(key.clone(), revision);
        policy.id = policy_id(Some(new));
        policy.name = policy_name(Some(new));
        policy.revision = revision;
        self.policies.remove(&Some(old.to_string()));
        self.policies.insert(key, policy);
        Ok(())
    }

    /// Every policy, default first, then by family name.
    pub fn list(&self) -> Vec<SlackPolicyDto> {
        self.policies.iter().map(|(k, p)| to_dto(k, p)).collect()
    }

    /// Restore stored policies as they were saved (revision kept).
    pub fn restore(&mut self, family: Option<String>, policy: SlackPolicy) {
        let mark = self.marks.entry(family.clone()).or_default();
        *mark = (*mark).max(policy.revision);
        self.policies.insert(family, policy);
    }

    /// Restore the highest revision recorded for a family (from history).
    pub fn restore_mark(&mut self, family: Option<String>, revision: u32) {
        let mark = self.marks.entry(family).or_default();
        *mark = (*mark).max(revision);
    }

    pub fn iter(&self) -> impl Iterator<Item = (&Option<String>, &SlackPolicy)> {
        self.policies.iter()
    }
}

fn to_dto(family: &Option<String>, p: &SlackPolicy) -> SlackPolicyDto {
    let (approved_by, approved_date) = match &p.approval {
        Approval::Approved { by, date } => (Some(by.clone()), Some(date.clone())),
        Approval::Pending => (None, None),
    };
    SlackPolicyDto {
        family: family.clone(),
        id: p.id.clone(),
        percent_bp: p.percent_bp,
        min_um: p.min.um(),
        max_um: p.max.um(),
        approved_by,
        approved_date,
        revision: p.revision,
    }
}
