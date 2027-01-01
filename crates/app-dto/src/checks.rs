//! Serde shapes of the equipment checks page: compatibility findings (with
//! the rack and port-level ones) and what depends on each device. Read-only.

use serde::{Deserialize, Serialize};

/// One finding of the compatibility rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckFindingDto {
    /// `error`, `warning`, `information` or `accepted`.
    pub severity: String,
    pub rule_id: String,
    pub rule_version: u32,
    /// Stable subject key, for example `patch:3`.
    pub subject: String,
    pub message: String,
    /// Reviewer and reason, when a finding was accepted.
    #[serde(default)]
    pub accepted_by: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

/// A device and everything downstream of it (patches, cables, racks): what
/// a change to the device puts under review.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DependencyDto {
    pub device_id: String,
    pub device_name: String,
    /// Plain labels, for example `Patch 3: A.out -> B.in`, `Cable C-12`, `Rack R1`.
    pub downstream: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChecksDto {
    pub ruleset: String,
    pub devices: usize,
    pub patches: usize,
    pub findings: Vec<CheckFindingDto>,
    pub dependencies: Vec<DependencyDto>,
}
