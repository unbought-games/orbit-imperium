use orbit_application::player_permissions::{self as catalog, Access, Effect, Permission, ROUTES};
use orbit_application::{PressAction, ReportShareAction, SocialAction};
use orbit_engine::{BodyId, Building, Command, Mission, QuoteRequest, ReportId, WorldAction};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use uuid::Uuid;

fn route(method: &str, suffix: &str) -> Access {
    let path = format!("/v1/universes/{{universe}}/{suffix}");
    ROUTES
        .iter()
        .find(|r| r.method == method && r.path == path)
        .unwrap()
        .access
}

fn ids(access: Access) -> Vec<(&'static str, Effect)> {
    let Access::Requires(required) = access else {
        panic!("expected player permissions, got {access:?}");
    };
    required.iter().map(|p| (p.id, p.effect)).collect()
}

#[test]
fn existing_report_download_and_active_espionage_have_distinct_effects() {
    assert_eq!(
        ids(route("POST", "reports")),
        [("reports.list", Effect::Read)]
    );
    assert_eq!(
        ids(route("POST", "reports/{report}")),
        [("reports.detail", Effect::Read)]
    );
    assert_eq!(
        ids(catalog::mission::classify(&Mission::Espionage)),
        [("fleet.espionage", Effect::Write)]
    );
    let scan = WorldAction::ScanPlanet {
        source_moon: BodyId(Uuid::nil()),
        target_planet: BodyId(Uuid::nil()),
    };
    assert_eq!(
        ids(catalog::command::classify(&Command::World { action: scan })),
        [("phalanx.scan", Effect::Write)]
    );
    assert_eq!(route("POST", "commands"), route("POST", "machine/commands"));
}

#[test]
fn aliases_and_optional_side_effects_preserve_all_required_permissions() {
    let report = ReportId(Uuid::nil());
    assert_eq!(
        catalog::world_action::classify(&WorldAction::MarkReportRead { report }),
        route("POST", "reports/read")
    );
    assert_eq!(
        catalog::world_action::classify(&WorldAction::MarkReportsRead {
            reports: vec![report]
        }),
        route("POST", "reports/read")
    );
    for revoke_share in [false, true] {
        let access = catalog::world_action::classify(&WorldAction::ArchiveReport {
            report,
            revoke_share,
        });
        assert_eq!(ids(access), [("reports.set_hidden", Effect::Write)]);
    }
    assert_eq!(
        ids(catalog::report_share::classify(&ReportShareAction::Status)),
        [("reports.share_status", Effect::Read)]
    );
    assert_eq!(
        ids(catalog::report_share::classify(&ReportShareAction::Revoke)),
        [("reports.revoke_share", Effect::Write)]
    );
    let notice = Uuid::nil();
    assert_eq!(
        catalog::press_action::classify(&PressAction::ReadNotice { notice }),
        catalog::social_action::classify(&SocialAction::ReadPressNotice { notice })
    );
    let tip = PressAction::SubmitTip {
        body: String::new(),
        anonymous: false,
        context: None,
        report: Some(notice),
        share_appearance: true,
    };
    assert_eq!(
        ids(catalog::press_action::classify(&tip)),
        [
            ("press.submit_tip", Effect::Write),
            ("press.attach_report", Effect::Write),
            ("reports.detail", Effect::Read),
            ("press.share_appearance", Effect::Write),
        ]
    );
}

#[test]
fn a_bulk_request_includes_the_permissions_for_every_item() {
    let body = BodyId(Uuid::nil());
    let upgrade = QuoteRequest::Upgrade {
        body,
        building: Building::MetalMine,
    };
    let demolition = QuoteRequest::Demolition {
        body,
        building: Building::MetalMine,
    };
    assert_eq!(
        catalog::bulk_options(&[upgrade.clone(), demolition, upgrade]).unwrap(),
        [
            Permission {
                id: "construction.demolition_options",
                effect: Effect::Read
            },
            Permission {
                id: "construction.upgrade_options",
                effect: Effect::Read
            }
        ]
    );
    assert_eq!(catalog::bulk_options(&[]), None);
}

#[test]
fn published_contract_matches_all_route_and_variant_classifications() {
    let spec: Value =
        serde_json::from_str(include_str!("../../../contracts/openapi.json")).unwrap();
    let exported = catalog::contract();
    let published = &spec["x-player-permission-catalog"];
    assert_eq!(published["effects"], exported["effects"]);
    assert_eq!(published["groups"], exported["groups"]);
    let mut remaining = exported["routes"].as_object().unwrap().clone();
    for (path, item) in spec["paths"].as_object().unwrap() {
        for method in [
            "get", "post", "put", "patch", "delete", "options", "head", "trace",
        ] {
            if let Some(operation) = item.get(method) {
                let key = format!("{} {path}", method.to_uppercase());
                let expected = remaining
                    .remove(&key)
                    .unwrap_or_else(|| panic!("unclassified {key}"));
                assert_eq!(
                    operation.get("x-player-access"),
                    Some(&expected),
                    "{key}: run npm run contracts:permissions"
                );
            }
        }
    }
    assert_eq!(published["additionalRoutes"], json!(remaining));
    let group_names: BTreeSet<_> = catalog::GROUPS.iter().map(|(name, _)| *name).collect();
    for access in ROUTES.iter().map(|r| r.access).chain(
        catalog::GROUPS
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|(_, a)| *a)),
    ) {
        if let Access::Cases(name) | Access::Each(name) = access {
            assert!(group_names.contains(name), "missing classifier {name}");
        }
    }
}

#[path = "player_permissions/mounted.rs"]
mod mounted;

#[test]
fn programmatic_access_intersects_the_universe_policy_and_the_credential_grant() {
    use catalog::{AccessMode::*, CredentialKind, PermissionRules, PlayerAccessPolicy};
    let read = route("POST", "reports/{report}");
    let spy = catalog::mission::classify(&Mission::Espionage);
    let key = CredentialKind::Delegated(PermissionRules::new(ReadOnly));
    let writer = CredentialKind::Delegated(PermissionRules::new(ReadWrite));
    let mut policy = PlayerAccessPolicy::default();
    assert!(policy.authorize(&key, read).is_ok());
    assert!(policy.authorize(&writer, spy).is_err());
    assert!(policy.authorize(&CredentialKind::Machine, spy).is_ok());

    let mut rules = PermissionRules::new(ReadOnly);
    rules.overrides.insert("fleet.espionage".into(), true);
    rules.overrides.insert("commands.receipt".into(), false);
    policy.programmatic = Some(rules);
    assert!(policy.authorize(&writer, spy).is_ok());
    assert!(policy.authorize(&key, spy).is_err());
    assert!(policy.authorize(&writer, route("GET", "updates")).is_err());
    for access in [
        Access::Account,
        Access::FirstParty,
        Access::Service,
        Access::Cases("command"),
        catalog::routes::SHIP_APPEARANCE_ARTWORK,
        Access::AccountRequires(&[Permission {
            id: "insignia.equip",
            effect: Effect::Write,
        }]),
    ] {
        assert!(policy.authorize(&writer, access).is_err());
    }
    assert!(
        policy
            .authorize(&CredentialKind::Player, route("GET", "updates"))
            .is_ok()
    );
    assert!(policy.validate().is_ok());
    policy
        .programmatic
        .as_mut()
        .unwrap()
        .overrides
        .insert("fleet.typo".into(), true);
    assert!(policy.validate().is_err());
}
