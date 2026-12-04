//! Universe policy and credential grants are independent ceilings on player authority.
use super::{Access, Effect, GROUPS, Permission, ROUTES};
use crate::ServiceError;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::LazyLock;

static PERMISSION_IDS: LazyLock<BTreeSet<&'static str>> = LazyLock::new(|| {
    ROUTES
        .iter()
        .map(|route| route.access)
        .chain(
            GROUPS
                .iter()
                .flat_map(|(_, cases)| cases.iter().map(|(_, access)| *access)),
        )
        .filter_map(Access::requirements)
        .flat_map(|(_, permissions)| permissions.iter().map(|p| p.id))
        .collect()
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessMode {
    Disabled,
    ReadOnly,
    ReadWrite,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PermissionRules {
    pub mode: AccessMode,
    #[serde(default)]
    pub overrides: BTreeMap<String, bool>,
}
impl PermissionRules {
    pub fn new(mode: AccessMode) -> Self {
        Self {
            mode,
            overrides: BTreeMap::new(),
        }
    }

    fn permits(&self, permission: Permission) -> bool {
        self.overrides
            .get(permission.id)
            .copied()
            .unwrap_or(match self.mode {
                AccessMode::Disabled => false,
                AccessMode::ReadOnly => permission.effect == Effect::Read,
                AccessMode::ReadWrite => true,
            })
    }

    fn validate(&self) -> Result<(), String> {
        for id in self.overrides.keys() {
            if !PERMISSION_IDS.contains(id.as_str()) {
                return Err(format!("unknown player permission {id}"));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PlayerAccessPolicy {
    pub player: Option<PermissionRules>,
    pub programmatic: Option<PermissionRules>,
}

/// Assigned by the verifier. First-party native sessions are interactive even over HTTP Bearer.
#[derive(Clone, Debug)]
pub enum CredentialKind {
    Player,
    Machine,
    Delegated(PermissionRules),
}

impl PlayerAccessPolicy {
    pub fn validate(&self) -> Result<(), String> {
        for rules in self.player.iter().chain(&self.programmatic) {
            rules.validate()?;
        }
        Ok(())
    }

    pub fn authorize(&self, kind: &CredentialKind, access: Access) -> Result<(), ServiceError> {
        let permissions = match access {
            Access::Requires(p) | Access::PublicOrPlayer(p) => p,
            Access::Projection(p) | Access::AccountRequires(p)
                if matches!(kind, CredentialKind::Player) =>
            {
                p
            }
            Access::Account if matches!(kind, CredentialKind::Player) => return Ok(()),
            Access::Unsupported => return Err(ServiceError::Malformed),
            _ => return Err(ServiceError::Forbidden),
        };
        self.require_permissions(kind, permissions)
    }

    pub fn require_permissions(
        &self,
        kind: &CredentialKind,
        permissions: &[Permission],
    ) -> Result<(), ServiceError> {
        let rules = match kind {
            CredentialKind::Player => &self.player,
            CredentialKind::Machine | CredentialKind::Delegated(_) => &self.programmatic,
        };
        if permissions.is_empty() {
            return Err(ServiceError::Forbidden);
        }
        for &p in permissions {
            let default = !matches!(kind, CredentialKind::Delegated(_)) || p.effect == Effect::Read;
            if !rules.as_ref().map_or(default, |r| r.permits(p))
                || matches!(kind, CredentialKind::Delegated(grant) if !grant.permits(p))
            {
                return Err(ServiceError::Forbidden);
            }
        }
        Ok(())
    }
}
