//! Crawler-visible metadata consumes only the same redacted projection as the public API.
mod card;
mod printed;
use super::*;
use crate::location_card::escape;
use std::collections::BTreeSet;

struct Preview {
    title: String,
    description: String,
    card: Option<card::ReportCard>,
}
fn side(report: &SharedReport, side: &str) -> String {
    let mut seen = BTreeSet::new();
    let owners: Vec<_> = report.payload["participants"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|p| p["side"] == side)
        .filter_map(|p| p["owner"].as_str())
        .filter(|owner| seen.insert(*owner))
        .collect();
    let names: Vec<_> = owners
        .iter()
        .filter_map(|owner| {
            report.player_names.get(*owner).map(|name| {
                let name = name.chars().take(60).collect::<String>();
                if report.player_kinds.get(*owner) == Some(&PlayerKind::Bot) {
                    format!("{name} · Bot")
                } else {
                    name
                }
            })
        })
        .take(4)
        .collect();
    if names.is_empty() {
        return format!("{side}s");
    }
    let more = if seen.len() > names.len() {
        " and others"
    } else {
        ""
    };
    format!("{}{more}", names.join(", "))
}
impl Preview {
    fn from_report(report: &SharedReport) -> Self {
        let card = card::ReportCard::new(report);
        let title = match card.kind {
            "Combat report" => format!("{} vs {} · Combat report", card.heading, card.opponent),
            "Contact lost" => "Contact lost · Combat report".into(),
            _ => "Shared espionage report · Orbit Imperium".into(),
        };
        let description = match &card.coordinates {
            Some(at) => format!("{} · {at}. Shared report in Orbit Imperium.", card.outcome),
            None => format!("{}. Shared report in Orbit Imperium.", card.outcome),
        };
        Self {
            title,
            description,
            card: Some(card),
        }
    }
    fn unavailable() -> Self {
        Self {
            card: None,
            title: "Shared report unavailable · Orbit Imperium".into(),
            description: "This link may have been revoked or its report deleted.".into(),
        }
    }
    fn metadata(&self, url: &str) -> String {
        let title = escape(&self.title);
        let description = escape(&self.description);
        let url = escape(url);
        let image = if self.card.is_some() {
            format!(
                r#"<meta property="og:image" content="{url}/preview.png"><meta property="og:image:width" content="1200"><meta property="og:image:height" content="630"><meta property="og:image:type" content="image/png"><meta property="og:image:alt" content="{title}"><meta name="twitter:image" content="{url}/preview.png"><meta name="twitter:card" content="summary_large_image">"#
            )
        } else {
            String::new()
        };
        format!(
            r#"<title>{title}</title><meta name="description" content="{description}"><meta property="og:type" content="website"><meta property="og:site_name" content="Orbit Imperium"><meta property="og:title" content="{title}"><meta property="og:description" content="{description}"><meta property="og:url" content="{url}">{image}<link rel="stylesheet" href="/shared-report.css"><meta name="twitter:title" content="{title}"><meta name="twitter:description" content="{description}">"#
        )
    }
}
fn render(
    template: &str,
    preview: &Preview,
    url: &str,
    report: Option<&SharedReport>,
) -> Option<String> {
    let html = crate::invitation_card::InvitationCard::page_html(template, &preview.metadata(url))?;
    let (before, after) = html.split_once(r#"<div id="root"></div>"#)?;
    let body = printed::body(preview, report);
    let initial = serde_json::to_string(&report).ok()?.replace('<', r"\u003c");
    Some(format!(
        r#"{before}<div id="root">{body}</div><script type="application/json" id="printed-report">{initial}</script>{after}"#
    ))
}
fn response(status: StatusCode, body: String) -> Response {
    let mut response = (
        status,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "private, no-store"),
        ],
        body,
    )
        .into_response();
    response.headers_mut().insert(
        "x-robots-tag",
        "noindex, nofollow, noarchive".parse().unwrap(),
    );
    response
        .headers_mut()
        .insert("referrer-policy", "no-referrer".parse().unwrap());
    response
}
pub(super) async fn page<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    if let Ok(id) = uuid::Uuid::parse_str(&token)
        && let Err(error) = super::bots::public_report_access(&s, &headers, id).await
    {
        return error.into_response();
    }
    let result = match uuid::Uuid::parse_str(&token) {
        Ok(token) => s.game.shared_report(token).await,
        Err(_) => Err(ServiceError::NotFound),
    };
    let (status, preview, report) = match result {
        Ok(report) => (StatusCode::OK, Preview::from_report(&report), Some(report)),
        Err(ServiceError::NotFound) => (StatusCode::NOT_FOUND, Preview::unavailable(), None),
        Err(_) => {
            return response(
                StatusCode::SERVICE_UNAVAILABLE,
                "Shared report temporarily unavailable.".into(),
            );
        }
    };
    let template =
        match tokio::fs::read_to_string(std::path::Path::new(&s.config.assets).join("index.html"))
            .await
        {
            Ok(template) => template,
            Err(_) => {
                return response(
                    StatusCode::SERVICE_UNAVAILABLE,
                    "Shared report temporarily unavailable.".into(),
                );
            }
        };
    let url = format!(
        "{}/reports/shared/{token}",
        s.config.origin.trim_end_matches('/')
    );
    match render(&template, &preview, &url, report.as_ref()) {
        Some(html) => response(status, html),
        None => response(
            StatusCode::SERVICE_UNAVAILABLE,
            "Shared report temporarily unavailable.".into(),
        ),
    }
}

pub(super) async fn image<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(token): Path<String>,
    headers: HeaderMap,
) -> Response {
    let Ok(token) = uuid::Uuid::parse_str(&token) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if let Err(error) = super::bots::public_report_access(&s, &headers, token).await {
        return error.into_response();
    }
    let report = match s.game.shared_report(token).await {
        Ok(report) => report,
        Err(ServiceError::NotFound) => return StatusCode::NOT_FOUND.into_response(),
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let card = card::ReportCard::new(&report);
    let assets = s.config.assets.clone();
    let Ok(permit) = crate::location_preview::RENDERS.clone().try_acquire_owned() else {
        return (
            StatusCode::SERVICE_UNAVAILABLE,
            [(header::RETRY_AFTER, "2")],
        )
            .into_response();
    };
    match tokio::task::spawn_blocking(move || {
        let _permit = permit;
        card.render(&assets)
    })
    .await
    {
        Ok(Ok(bytes)) => (
            [
                (header::CONTENT_TYPE, "image/png"),
                (header::CACHE_CONTROL, "private, no-store"),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            bytes,
        )
            .into_response(),
        _ => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orbit_engine::{PlayerId, ReportId};
    use serde_json::json;
    #[test]
    fn metadata_uses_redacted_participants_and_outcomes_and_escapes_names() {
        let attacker = PlayerId(uuid::Uuid::from_u128(1));
        let defender = PlayerId(uuid::Uuid::from_u128(2));
        for outcome in ["AttackerVictory", "DefenderVictory", "Draw"] {
            for identity in [false, true] {
                let source = json!({"kind":"Combat","outcome":outcome,"target":{"galaxy":9,"system":8,"position":7},"target_name":"PRIVATE PLANET","participants":[{"owner":attacker,"side":"Attacker"},{"owner":attacker,"side":"Attacker"},{"owner":defender,"side":"Defender"}]});
                let shared = project_shared_report(
                    ReportId::default(),
                    1,
                    &source,
                    &PublicPlayerNames::from([
                        (attacker, "Alice <\"&>".into()),
                        (defender, "Bob".into()),
                    ]),
                    ReportShareOptions {
                        include_identity: identity,
                        include_coordinates: false,
                    },
                )
                .unwrap();
                let preview = Preview::from_report(&shared);
                let html = render(
                    include_str!("../../../apps/web/index.html"),
                    &preview,
                    "https://game.test/reports/shared/token",
                    Some(&shared),
                )
                .unwrap();
                assert!(!html.contains("Build planets"));
                assert_eq!(html.contains("PRIVATE PLANET"), identity);
                assert!(!html.contains(&attacker.to_string()));
                assert!(!html.contains("[9:8:7]"));
                assert!(html.contains("anonymous"));
                assert_eq!(html.matches("<title>").count(), 1);
                assert_eq!(html.matches("name=\"description\"").count(), 1);
                if identity {
                    assert!(html.contains("Alice &lt;&quot;&amp;&gt; vs Bob"));
                    assert!(!preview.title.contains("Alice <\"&>, Alice"));
                } else {
                    assert!(!html.contains("Alice"));
                    assert!(!html.contains("Bob"));
                    assert!(html.contains("Player 1 vs Player 2"));
                }
                assert!(html.contains(match outcome {
                    "AttackerVictory" => "Attacker victory",
                    "DefenderVictory" => "Defender victory",
                    _ => "Draw",
                }));
            }
        }
    }
    #[test]
    fn printed_combat_distinguishes_fleet_and_garrison_origins_from_their_owners() {
        let report = project_shared_report(
            ReportId::default(),
            1,
            &json!({
                "kind":"Combat", "participants":[
                    {"owner":"alice","origin":{"Fleet":"alpha"},"side":"Attacker"},
                    {"owner":"bob","origin":{"Stationed":"home"},"side":"Defender"}
                ]
            }),
            &Default::default(),
            Default::default(),
        )
        .unwrap();
        let html = printed::body(&Preview::from_report(&report), Some(&report));
        assert!(html.contains("<dt>Origin</dt><dd>Fleet "));
        assert!(html.contains("<dt>Origin</dt><dd>Garrison "));
        assert!(html.contains("<dt>Owner</dt><dd>Player "));
        assert!(!html.contains("participant-"));
    }
    #[test]
    fn printed_espionage_observation_is_readable_and_escapes_script_boundaries() {
        let mut source: serde_json::Value = serde_json::from_str(include_str!(
            "../../../contracts/fixtures/espionage-expanded.json"
        ))
        .unwrap();
        source["target"]["name"] = json!("</script><script>alert(1)</script>");
        source["resources"]["value"]["metal"] = json!("9007199254740991999");
        source["research"] = json!({"visibility":"Unknown","value":{"SECRET":2}});
        let report = project_shared_report(
            ReportId::default(),
            1000,
            &source,
            &Default::default(),
            ReportShareOptions {
                include_identity: true,
                include_coordinates: true,
            },
        )
        .unwrap();
        let preview = Preview::from_report(&report);
        let html = render(
            include_str!("../../../apps/web/index.html"),
            &preview,
            "https://game.test/reports/shared/abc",
            Some(&report),
        )
        .unwrap();
        let (printed, initial) = html.split_once("</main>").unwrap();
        for visible in [
            "[1:1:9]",
            "9007199254740.991999",
            "<h2>Research</h2>Unknown",
            "Metal Mine",
            "&lt;/script&gt;",
            "Player 1",
            "summary_large_image",
            "https://game.test/reports/shared/abc/preview.png",
        ] {
            assert!(printed.contains(visible), "Missing {visible}");
        }
        assert!(initial.contains(r"\u003c/script>"));
        assert!(!html.contains("SECRET"));
        assert!(!html.contains("<script>alert(1)"));
    }
    #[test]
    fn group_previews_bound_names_and_acknowledge_additional_participants() {
        let source = json!({"kind":"Combat","outcome":"Draw","participants": (1..=6).map(|n| json!({"owner":PlayerId(uuid::Uuid::from_u128(n)),"side":"Attacker"})).collect::<Vec<_>>()});
        let shared = project_shared_report(
            ReportId::default(),
            1,
            &source,
            &Default::default(),
            Default::default(),
        )
        .unwrap();
        let title = Preview::from_report(&shared).title;
        assert!(title.contains("Player 1, Player 2, Player 3, Player 4 and others"));
        assert!(!title.contains("Player 5"));
        assert!(title.contains("vs Defenders"));
    }
    #[test]
    fn contact_lost_and_unavailable_never_infer_hidden_outcomes() {
        let shared = project_shared_report(ReportId::default(), 1, &json!({"kind":"ContactLost","outcome":"DefenderVictory","participants":[{"owner":"SECRET"}]}), &Default::default(), Default::default()).unwrap();
        let preview = Preview::from_report(&shared).metadata("https://game.test");
        assert!(preview.contains("outcome is unknown"));
        assert!(!preview.contains("Defender victory"));
        assert!(!preview.contains("SECRET"));
        let unavailable = render(
            include_str!("../../../apps/web/index.html"),
            &Preview::unavailable(),
            "https://game.test",
            None,
        )
        .unwrap();
        assert!(!unavailable.contains("Build planets"));
        assert!(unavailable.contains("Shared report unavailable"));
    }
}
