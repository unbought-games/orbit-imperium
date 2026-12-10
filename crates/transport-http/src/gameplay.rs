use super::bound_api::{Discovery, ReceiptQuery, no_store_json, path_binding, principal};
use super::*;
use axum::extract::Query;
use axum::http::HeaderValue;

pub(super) async fn binding<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    q: Result<Query<Discovery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, false)
        .await?
        .authorize(UniverseId(id), operation::EMPIRE_BINDING)?;
    let Query(q) = q.map_err(|_| ServiceError::Malformed)?;
    Ok(no_store_json(
        s.game
            .current_binding(session.account, UniverseId(id), q.request_id)
            .await?,
    ))
}
pub(super) async fn overview<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(c): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::EMPIRE_OVERVIEW)?;
    let u = UniverseId(id);
    path_binding(u, c.binding)?;
    let actor = principal(&session, u)?;
    let response = match s
        .updates
        .member_protocol(session.account, u)
        .await
        .map_err(ServiceError::from)?
    {
        2 => snapshot_response(&h, s.game.bound_view(actor, c).await?),
        3 => snapshot_response(&h, s.game.progression_view(actor, c).await?),
        4 => {
            let mut view = s.game.world_view(actor, c).await?;
            if !chat::requested(&h) {
                view.facts
                    .progression
                    .capabilities
                    .retain(|entry| entry.capability != "LiveChat");
            }
            snapshot_response(&h, view)
        }
        _ => return Err(ServiceError::UnsupportedProtocol.into()),
    };
    Ok(response)
}
pub(super) async fn quotes<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<QuoteQuery3>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true).await?.authorize(
        UniverseId(id),
        permissions::quote::classify(&q.request.clone().domain()?),
    )?;
    let u = UniverseId(id);
    path_binding(u, q.context.binding)?;
    let actor = principal(&session, u)?;
    match s
        .updates
        .member_protocol(session.account, u)
        .await
        .map_err(ServiceError::from)?
    {
        2 => {
            let QuoteRequestDto3::Legacy(request) = q.request else {
                return Err(ServiceError::Malformed.into());
            };
            Ok(snapshot_response(
                &h,
                s.game.bound_quote(actor, q.context, request).await?,
            ))
        }
        3 | 4 => Ok(snapshot_response(
            &h,
            s.game
                .progression_quote(actor, q.context, q.request)
                .await?,
        )),
        _ => Err(ServiceError::UnsupportedProtocol.into()),
    }
}
#[derive(Deserialize)]
#[serde(untagged)]
pub(super) enum GameplayOrder {
    Foreground(Box<ForegroundAction>),
    Single(Box<CommandEnvelopeV3>),
}

pub(super) async fn commands<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(order): ApiJson<GameplayOrder>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let (command, command_id, protocol) = match &order {
        GameplayOrder::Foreground(pair) => (&pair.gameplay.command, pair.gameplay.command_id, 4),
        GameplayOrder::Single(envelope) => {
            (&envelope.command, envelope.command_id, envelope.protocol)
        }
    };
    super::request_observation::action(RequestAction::of_v3(command));
    super::request_observation::correlate(u, command_id);
    let verified = authenticate_gameplay(&s, &h, true).await?;
    let session = &verified.session;
    let actor = principal(session, u)?;
    s.game
        .require_protocol(session.account, u, protocol)
        .await?;
    let receipt = match order {
        GameplayOrder::Foreground(pair) => {
            path_binding(u, pair.gameplay.binding)?;
            verified.require(u, permissions::command::classify(&pair.gameplay.domain()?))?;
            require_fresh_auth(&s, &h, actor, &pair).await?;
            s.game.world_submit(actor, *pair).await?
        }
        GameplayOrder::Single(envelope) => {
            path_binding(u, envelope.binding)?;
            match protocol {
                2 => {
                    let CommandDto3::Legacy(command) = envelope.command else {
                        return Err(ServiceError::Malformed.into());
                    };
                    let envelope = CommandEnvelopeV2 {
                        protocol,
                        binding: envelope.binding,
                        command_id: envelope.command_id,
                        command,
                    };
                    verified.require(
                        u,
                        permissions::command::classify(&envelope.domain()?.command),
                    )?;
                    s.game.bound_submit(actor, envelope).await?
                }
                3 => {
                    verified.require(
                        u,
                        permissions::command::classify(&envelope.domain()?.command),
                    )?;
                    s.game.progression_submit(actor, *envelope).await?
                }
                _ => return Err(ServiceError::Malformed.into()),
            }
        }
    };
    if let Some(wake) = &s.config.wake {
        wake.notify_one();
    }
    Ok((StatusCode::ACCEPTED, no_store_json(receipt)).into_response())
}

async fn require_fresh_auth<S: GameStore + IdentityStore>(
    s: &HttpState<S>,
    h: &HeaderMap,
    actor: Principal,
    e: &ForegroundAction,
) -> Result<(), Problem> {
    if e.requires_recent_authentication()? {
        let existing = s
            .game
            .bound_receipt(actor, e.gameplay.binding, e.gameplay.command_id)
            .await;
        let known = match existing {
            Ok(_) => true,
            Err(ServiceError::NotFound) => false,
            Err(ServiceError::CommandTime(CommandTimeError::HistoryExpired)) => {
                return Err(ServiceError::CommandTime(CommandTimeError::Expired).into());
            }
            Err(error) => return Err(error.into()),
        };
        if !known {
            let fresh = match native_auth::player_digest(s, h).await? {
                Some(digest) => s
                    .updates
                    .recent_authentication(&digest)
                    .await
                    .map_err(ServiceError::from)?,
                _ => false,
            };
            if !fresh {
                return Err(ServiceError::GameRejected(GameError::ReauthenticationRequired).into());
            }
        }
    }
    Ok(())
}
pub(super) async fn receipt<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((id, command)): Path<(uuid::Uuid, String)>,
    q: Result<Query<ReceiptQuery>, axum::extract::rejection::QueryRejection>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, false)
        .await?
        .authorize(UniverseId(id), operation::COMMANDS_RECEIPT)?;
    let Query(q) = q.map_err(|_| ServiceError::Malformed)?;
    let p = principal(&session, UniverseId(id))?;
    Ok(no_store_json(
        s.game
            .bound_receipt(
                p,
                Binding {
                    account: p.account,
                    player: p.player,
                    universe: p.universe,
                    epoch: q.epoch,
                },
                CommandId(command.parse().map_err(|_| ServiceError::Malformed)?),
            )
            .await?,
    ))
}

pub(super) async fn settings<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(c): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::UNIVERSE_SETTINGS)?;
    let u = UniverseId(id);
    path_binding(u, c.binding)?;
    let mut settings = s.game.bound_settings(principal(&session, u)?, c).await?;
    if !super::bootstrap::wants_debris_settings(&h) {
        settings.ship_debris = None;
    }
    Ok(no_store_json(settings))
}
pub(super) async fn options<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<QuoteQuery3>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true).await?.authorize(
        UniverseId(id),
        permissions::progression_options::classify(&q.request.clone().domain()?),
    )?;
    let u = UniverseId(id);
    path_binding(u, q.context.binding)?;
    Ok(super::snapshot_response(
        &h,
        s.game
            .progression_options(principal(&session, u)?, q.context, q.request)
            .await?,
    ))
}

pub(super) async fn query<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<WorldQuery>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), permissions::world_query::classify(&q.query))?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, q.context.binding)?;
    Ok(super::snapshot_response(
        &h,
        s.game.world_query(principal(&session, u)?, q).await?,
    ))
}
/// Earlier v4 clients validate previews with a closed field allowlist.
fn present_report_headers(
    request: &HeaderMap,
    headers: &mut [ReportHeader4],
    names: Option<&mut PublicPlayerNames>,
) {
    if request
        .get("x-orbit-report-preview")
        .is_some_and(|v| v == "1")
    {
        return;
    }
    let mut removed_sender = false;
    for header in headers.iter_mut() {
        if let Some(preview) = header
            .preview
            .as_mut()
            .and_then(serde_json::Value::as_object_mut)
            && preview.get("kind").and_then(serde_json::Value::as_str) == Some("SpyContact")
        {
            removed_sender |= preview.remove("sender").is_some();
        }
    }
    // A list names only players still identified by at least one visible preview.
    // Detail names belong to its full observation and are unchanged.
    if removed_sender && let Some(names) = names {
        let visible: std::collections::BTreeSet<_> = headers
            .iter()
            .filter_map(|header| header.preview.as_ref())
            .flat_map(report_profile_players)
            .collect();
        names.retain(|player, _| visible.contains(player));
    }
}

pub(super) async fn reports<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ReportsQuery4>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::REPORTS_LIST)?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, q.context.binding)?;
    let mut snapshot = s.game.reports4(principal(&session, u)?, q).await?;
    let page = &mut snapshot.facts.data;
    present_report_headers(&h, &mut page.items, Some(&mut page.player_names));
    if h.get("x-orbit-report-arrivals").is_none_or(|v| v != "1") {
        page.arrivals = None;
    }
    Ok(super::snapshot_response(&h, snapshot))
}
pub(super) async fn report<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((id, report)): Path<(uuid::Uuid, uuid::Uuid)>,
    ApiJson(c): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::REPORTS_DETAIL)?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, c.binding)?;
    let mut snapshot = s
        .game
        .report4(principal(&session, u)?, c, ReportId(report))
        .await?;
    present_report_headers(
        &h,
        std::slice::from_mut(&mut snapshot.facts.data.header),
        None,
    );
    Ok(super::snapshot_response(&h, snapshot))
}

pub(super) async fn presence<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(e): ApiJson<CommandEnvelopeV4>,
) -> Result<Response, Problem> {
    super::request_observation::action(RequestAction::Presence);
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::PRESENCE_RECORD)?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, e.binding)?;
    let r = s.game.world_presence(principal(&session, u)?, e).await?;
    if let Some(wake) = &s.config.wake {
        wake.notify_one();
    }
    Ok((StatusCode::ACCEPTED, no_store_json(r)).into_response())
}

pub(super) async fn rankings<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(c): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::RANKINGS_VIEW)?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, c.binding)?;
    let mut result = s.game.rankings(principal(&session, u)?, c).await?;
    for a in &mut result.alliances {
        if let Some(identity) = &mut a.alliance.visual_identity {
            super::alliance_media::effective_identity(&s, a.alliance.id, identity).await;
        }
    }
    for p in &mut result.players {
        if let Some(a) = &mut p.alliance
            && let Some(identity) = &mut a.visual_identity
        {
            super::alliance_media::effective_identity(&s, a.id, identity).await;
        }
    }
    if h.get("x-orbit-alliance-presentation")
        .and_then(|v| v.to_str().ok())
        != Some("1")
    {
        for a in &mut result.alliances {
            a.alliance.visual_identity = None;
        }
        for p in &mut result.players {
            if let Some(a) = &mut p.alliance {
                a.visual_identity = None;
            }
        }
    }
    super::alliance_media::response(&s, &h, result)
}

pub(super) async fn report_share<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path((id, report)): Path<(uuid::Uuid, uuid::Uuid)>,
    ApiJson(q): ApiJson<ReportShareRequest>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true).await?.authorize(
        UniverseId(id),
        permissions::report_share::classify(&q.action),
    )?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, q.context.binding)?;
    Ok(no_store_json(
        s.game
            .report_share(principal(&session, u)?, ReportId(report), q)
            .await?,
    ))
}
pub(super) async fn mark_inbox_read<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<InboxReadRequest>,
) -> Result<Response, Problem> {
    let u = UniverseId(id);
    let session = authenticate_gameplay(&s, &h, true).await?;
    for target in &q.targets {
        session.require(u, permissions::inbox_read::classify(target))?;
    }
    s.game
        .require_protocol(session.session.account, u, 4)
        .await?;
    path_binding(u, q.context.binding)?;
    let mut result = s
        .game
        .mark_inbox_read(principal(&session.session, u)?, q)
        .await?;
    present_report_headers(&h, &mut result.items, None);
    Ok(no_store_json(result))
}

pub(super) async fn mark_reports_read<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ReportsReadRequest>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::REPORTS_MARK_READ)?;
    let u = UniverseId(id);
    s.game.require_protocol(session.account, u, 4).await?;
    path_binding(u, q.context.binding)?;
    let mut result = s.game.mark_reports_read(principal(&session, u)?, q).await?;
    present_report_headers(&h, &mut result.items, None);
    Ok(no_store_json(result))
}

pub(super) async fn shared_report<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    Path(token): Path<uuid::Uuid>,
    h: HeaderMap,
) -> Result<Response, Problem> {
    super::bots::public_report_access(&s, &h, token).await?;
    let mut response = no_store_json(s.game.shared_report(token).await?);
    response.headers_mut().insert(
        "x-robots-tag",
        HeaderValue::from_static("noindex, nofollow, noarchive"),
    );
    response
        .headers_mut()
        .insert("referrer-policy", HeaderValue::from_static("no-referrer"));
    Ok(response)
}

pub(super) async fn catalog<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(c): ApiJson<QueryContext>,
) -> Result<Response, Problem> {
    let session = authenticate_gameplay(&s, &h, true)
        .await?
        .authorize(UniverseId(id), operation::UNIVERSE_CATALOG)?;
    let u = UniverseId(id);
    path_binding(u, c.binding)?;
    s.game.require_protocol(session.account, u, 4).await?;
    Ok(no_store_json(
        s.game.bound_catalog(principal(&session, u)?, c).await?,
    ))
}

pub(super) async fn options_batch<S: GameStore + IdentityStore>(
    State(s): State<Arc<HttpState<S>>>,
    h: HeaderMap,
    Path(id): Path<uuid::Uuid>,
    ApiJson(q): ApiJson<ProgressionOptionsBatchQuery>,
) -> Result<Response, Problem> {
    let verified = authenticate_gameplay(&s, &h, true).await?;
    let u = UniverseId(id);
    let requests = progression_batch_requests(q.requests.clone())?;
    let required = permissions::bulk_options(&requests).ok_or(ServiceError::Malformed)?;
    verified
        .policy(u)?
        .require_permissions(&verified.kind, &required)?;
    let session = verified.session;
    path_binding(u, q.context.binding)?;
    Ok(super::snapshot_response(
        &h,
        s.game
            .progression_options_batch(principal(&session, u)?, q)
            .await?,
    ))
}

#[cfg(test)]
mod report_preview_tests {
    use super::*;
    use serde_json::{Value, json};

    fn header(preview: Value) -> ReportHeader4 {
        serde_json::from_value(json!({
            "id":uuid::Uuid::from_u128(3), "kind":preview["kind"],
            "observed_at":0, "read":false, "hidden":false, "preview":preview,
        }))
        .unwrap()
    }

    #[test]
    fn only_negotiated_headers_include_spy_senders_and_legacy_lists_keep_other_visible_names() {
        let (spy, opponent) = (
            PlayerId(uuid::Uuid::from_u128(1)),
            PlayerId(uuid::Uuid::from_u128(2)),
        );
        let page = [
            header(json!({"kind":"SpyContact","sender":spy,"detected":true})),
            header(json!({"kind":"SpyContact","sender":opponent,"detected":false})),
            header(json!({"kind":"Combat","participants":[{"owner":opponent,"side":"Attacker"}]})),
        ];
        let names = PublicPlayerNames::from([(spy, "Scout".into()), (opponent, "Opponent".into())]);
        for version in [None, Some("0"), Some("1")] {
            let mut h = HeaderMap::new();
            if let Some(value) = version {
                h.insert("x-orbit-report-preview", HeaderValue::from_static(value));
            }
            let mut actual = page.clone();
            let mut visible_names = names.clone();
            present_report_headers(&h, &mut actual, Some(&mut visible_names));
            if version == Some("1") {
                assert_eq!(actual[0].preview, page[0].preview);
                assert_eq!(actual[1].preview, page[1].preview);
                assert_eq!(visible_names, names);
            } else {
                assert_eq!(
                    actual[0].preview,
                    Some(json!({"kind":"SpyContact","detected":true}))
                );
                assert_eq!(
                    actual[1].preview,
                    Some(json!({"kind":"SpyContact","detected":false}))
                );
                assert_eq!(
                    visible_names,
                    PublicPlayerNames::from([(opponent, "Opponent".into())])
                );
            }
            assert_eq!(actual[2].preview, page[2].preview);
        }
    }
}
