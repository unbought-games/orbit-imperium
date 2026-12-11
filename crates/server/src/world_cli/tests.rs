use super::*;
fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}
#[test]
fn coordinates_and_user_are_explicit() {
    let c = parse(&args("set ships 1:50:8 CRUISER=100 --user alice")).unwrap();
    let Action::Apply { document, .. } = c.action else {
        panic!()
    };
    assert_eq!(document.edits[0].ships["cruiser"], 100);
    assert_eq!(document.edits[0].user.as_deref(), Some("alice"));
    assert!(parse(&args("set ships home cruiser=100")).is_err());
    assert!(parse(&args("set ships 1:50:8 cruiser=1 Cruiser=2")).is_err());
}
#[test]
fn all_planets_research_and_help() {
    assert!(parse(&args("set ships --user bob --all-planets cruiser=5")).is_ok());
    assert!(parse(&args("set research bob astrophysics=15")).is_ok());
    assert!(matches!(
        parse(&args("--help")).unwrap().action,
        Action::Help
    ));
    assert!(parse(&args("show --unknown foo")).is_err());
}

#[test]
fn timed_ban_and_lift_accept_only_their_own_options() {
    let cli = parse(&args(
        "ban vega --category harassment --reason misconduct --duration 1d --operator-notes reviewed --force-vacation --planet 1:50:8 metal_mine=20",
    ))
    .unwrap();
    let Action::Apply { document, .. } = cli.action else {
        panic!()
    };
    let edit = &document.edits[0];
    assert_eq!(edit.user.as_deref(), Some("vega"));
    assert_eq!(edit.duration.as_deref(), Some("1d"));
    assert_eq!(edit.reason.as_deref(), Some("misconduct"));
    assert_eq!(edit.operator_notes.as_deref(), Some("reviewed"));
    assert_eq!(edit.category, Some(orbit_engine::BanCategory::Harassment));
    assert!(edit.force_vacation);
    assert_eq!(edit.planet.as_deref(), Some("1:50:8"));
    assert_eq!(edit.production["metal_mine"], 20);
    assert!(
        parse(&args(
            "ban vega --category harassment --reason misconduct --duration 12h"
        ))
        .is_ok()
    );
    assert!(parse(&args("unban vega")).is_ok());
    for invalid in [
        "ban vega",
        "ban vega --duration 1d --reason misconduct",
        "ban vega --category unknown --duration 1d --reason misconduct",
        "unban vega --category bashing",
        "ban vega --duration 1h",
        "unban vega --operator-notes invalid",
        "ban vega --category harassment --reason misconduct --duration 0h",
        "ban vega --category harassment --reason misconduct --duration 1h metal_mine=20",
        "ban vega --category harassment --reason misconduct --duration 1h --planet 1:50:8",
        "unban vega --category harassment --reason misconduct --duration 1h",
        "unban vega --force-vacation",
        "unban vega --vacation false",
        "ban vega --category harassment --reason misconduct --duration 1h --vacation false",
    ] {
        assert!(parse(&args(invalid)).is_err(), "{invalid}");
    }
}
