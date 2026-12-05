//! Descriptive catalog for Orbit player operations. A classification carries no authority.
//! Ownership, binding, protocol support and credential checks belong to the caller.
use serde::Serialize;

mod operations;
mod policy;
pub use policy::*;
pub mod routes;
pub use operations::*;
pub use routes::ROUTES;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Effect {
    Read,
    Write,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Permission {
    pub id: &'static str,
    pub effect: Effect,
}

const fn read(id: &'static str) -> Permission {
    Permission {
        id,
        effect: Effect::Read,
    }
}

const fn write(id: &'static str) -> Permission {
    Permission {
        id,
        effect: Effect::Write,
    }
}

/// Metadata for a route or a decoded operation. All listed permissions are required.
/// Projection means the current handler needs an empire-scoped response before delegation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Access {
    Requires(&'static [Permission]),
    Projection(&'static [Permission]),
    PublicOrPlayer(&'static [Permission]),
    AccountRequires(&'static [Permission]),
    PublicOrAccount,
    Public,
    FirstParty,
    Account,
    Service,
    Telemetry,
    Unsupported,
    Cases(&'static str),
    Each(&'static str),
}

impl Access {
    fn requirements(self) -> Option<(&'static str, &'static [Permission])> {
        match self {
            Self::Requires(p) => Some(("requires", p)),
            Self::PublicOrPlayer(p) => Some(("public_or_player", p)),
            Self::Projection(p) => Some(("projection", p)),
            Self::AccountRequires(p) => Some(("account_requires", p)),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Route {
    pub method: &'static str,
    pub path: &'static str,
    pub access: Access,
}

/// The same metadata used by typed classifiers, published under OpenAPI vendor extensions.
pub fn contract() -> serde_json::Value {
    use serde_json::json;
    use std::collections::BTreeMap;

    let mut effects = BTreeMap::new();
    let mut describe = |access| {
        let Some((kind, permissions)) = Access::requirements(access) else {
            return json!(access);
        };
        for permission in permissions {
            if let Some(previous) = effects.insert(permission.id, permission.effect) {
                assert_eq!(
                    previous, permission.effect,
                    "conflicting effects for {}",
                    permission.id
                );
            }
        }
        json!({(kind): permissions.iter().map(|p| p.id).collect::<Vec<_>>()})
    };
    let mut groups = BTreeMap::new();
    for &(name, cases) in GROUPS {
        let mut entries = BTreeMap::new();
        for &(label, access) in cases {
            assert!(
                entries.insert(label, describe(access)).is_none(),
                "duplicate {name}.{label}"
            );
        }
        assert!(groups.insert(name, entries).is_none());
    }
    let mut routes = BTreeMap::new();
    for route in ROUTES {
        let key = format!("{} {}", route.method, route.path);
        assert!(routes.insert(key, describe(route.access)).is_none());
    }
    json!({"effects":effects, "groups": groups, "routes": routes})
}
