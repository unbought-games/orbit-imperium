use orbit_application::*;
use orbit_engine::*;
use orbit_storage_postgres::{MvpAccount, PgStore};
use serde_json::json;
use uuid::Uuid;
fn principal(b: Binding) -> Principal {
    Principal {
        account: b.account,
        player: b.player,
        universe: b.universe,
    }
}
fn request(b: Binding, action: ReportShareAction) -> ReportShareRequest {
    ReportShareRequest {
        context: QueryContext {
            binding: b,
            request_id: Uuid::new_v4(),
        },
        action,
    }
}
fn preference(binding: Binding, action: WorldAction) -> ForegroundAction {
    let envelope = |command_id, action| CommandEnvelopeV4 {
        protocol: 4,
        binding,
        command_id,
        command: CommandDto3::Progression(Command::World { action }),
    };
    let command_id = CommandId(Uuid::new_v4());
    ForegroundAction {
        gameplay: envelope(command_id, action),
        presence: envelope(
            CommandId(Uuid::new_v4()),
            WorldAction::RecordForegroundPresence {
                body: None,
                cause: PresenceCause::GameplayGesture,
                paired_command_id: Some(command_id),
            },
        ),
    }
}

async fn run_preference(game: &GameService<PgStore>, pair: ForegroundAction) -> ReceiptStatus {
    let actor = pair.gameplay.binding;
    let id = pair.gameplay.command_id;
    game.world_submit(principal(actor), pair).await.unwrap();
    game.step(actor.universe, WorkerId(Uuid::new_v4()))
        .await
        .unwrap();
    game.bound_receipt(principal(actor), actor, id)
        .await
        .unwrap()
        .status
}
// Wait for an actual database lock boundary, not an arbitrary sleep. The
// disposable database runs this binary serially, so no unrelated query matches.
async fn wait_for_lock(pool: &sqlx::PgPool, query: &str) {
    tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            let waiting: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_stat_activity WHERE datname=current_database() AND wait_event_type='Lock' AND query LIKE $1)")
                .bind(query).fetch_one(pool).await.unwrap();
            if waiting { break; }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
    }).await.expect("operation should reach the held database lock");
}
#[tokio::test]
async fn shares_are_explicit_recipient_scoped_revocable_historical_and_preserved_when_archived() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| MvpAccount {
        name: format!("report-share-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 1000, &accounts, &[23; 32])
        .await
        .unwrap();
    store.set_test_time(1000).await.unwrap();
    let game = GameService::new(store.clone());
    let mut bindings = Vec::new();
    for a in &accounts[..3] {
        let auth = SessionService::new(store.clone())
            .login(&a.name, &a.password, None)
            .await
            .unwrap();
        bindings.push(
            game.current_binding(auth.session.account, u, Uuid::new_v4())
                .await
                .unwrap()
                .binding,
        );
    }
    let (a, b, outsider) = (bindings[0], bindings[1], bindings[2]);
    let id = ReportId(Uuid::new_v4());
    let event = InputId(Uuid::new_v4());
    let limited = json!({"kind":"ContactLost","at":1000,"target":{"galaxy":1,"system":1,"position":2},"own_lost_ships":[{"ship_type":"SmallCargo","count":"2"}],"own_cargo_loss":{"metal":"100","crystal":"0","deuterium":"0"}});
    let full = json!({"kind":"Combat","at":1000,"target":{"galaxy":1,"system":1,"position":2},"participants":[{"owner":a.player,"origin":{"Fleet":Uuid::new_v4()},"side":"Attacker","units":[],"technology":[0,0,0]}],"outcome":"DefenderVictory","private":"SECRET"});
    let report = MissionReport {
        id,
        event,
        kind: "Combat".into(),
        at: 1000,
        fleet: None,
        rules_hash: Ruleset::mvp_fleets().unwrap().hash.clone(),
        payloads: std::collections::BTreeMap::from([(a.player, limited), (b.player, full)]),
    };
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,'Combat',1000,$4)").bind(u.0).bind(id.0).bind(event.0).bind(sqlx::types::Json(report)).execute(&pool).await.unwrap();
    for binding in [a, b] {
        sqlx::query("INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)").bind(id.0).bind(binding.player.0).execute(&pool).await.unwrap();
        sqlx::query("UPDATE mission_report_heads SET revision=1 WHERE recipient=$1")
            .bind(binding.player.0)
            .execute(&pool)
            .await
            .unwrap();
    }
    let create = serde_json::from_value::<ReportShareAction>(json!({"type":"Create"})).unwrap();
    assert!(
        game.report_share(principal(a), id, request(a, ReportShareAction::Status))
            .await
            .unwrap()
            .token
            .is_none()
    );
    assert!(matches!(
        game.shared_report(id.0).await,
        Err(ServiceError::NotFound)
    ));
    for action in [
        create.clone(),
        ReportShareAction::Status,
        ReportShareAction::Revoke,
    ] {
        assert!(matches!(
            game.report_share(principal(outsider), id, request(outsider, action.clone()))
                .await,
            Err(ServiceError::NotFound)
        ));
        assert!(matches!(
            game.report_share(principal(b), id, request(a, action))
                .await,
            Err(ServiceError::NotFound)
        ));
    }
    let before = store.world_report(a, id).await.unwrap();
    assert!(!before.facts.0.header.starred);
    assert!(!before.facts.0.header.shared);
    // Compute a report mutation before publication, then try to commit it
    // afterwards. The read and publication must coexist.
    let command_id = CommandId(Uuid::new_v4());
    let envelope = |id, action| CommandEnvelopeV4 {
        protocol: 4,
        binding: a,
        command_id: id,
        command: CommandDto3::Progression(Command::World { action }),
    };
    game.world_submit(
        principal(a),
        ForegroundAction {
            gameplay: envelope(command_id, WorldAction::MarkReportRead { report: id }),
            presence: envelope(
                CommandId(Uuid::new_v4()),
                WorldAction::RecordForegroundPresence {
                    body: None,
                    cause: PresenceCause::GameplayGesture,
                    paired_command_id: Some(command_id),
                },
            ),
        },
    )
    .await
    .unwrap();
    let claim = store
        .claim_next(u, WorkerId(Uuid::new_v4()))
        .await
        .unwrap()
        .unwrap();
    assert!(matches!(
        claim.input.payload,
        Input::Command(Command::World {
            action: WorldAction::MarkReportRead { .. }
        })
    ));
    let snapshot = store.load_claim(&claim).await.unwrap();
    let computed = transition(&snapshot.state, &claim.input, &snapshot.rules);
    assert!(matches!(computed, TransitionResult::Applied(_)));
    // Hold publication open and let a concurrent read command reach the recipient lock.
    let cursor = store.read_updates(a, None, 128).await.unwrap().items[0]
        .cursor
        .clone()
        .unwrap();
    let other_cursor = store.read_updates(b, None, 128).await.unwrap().items[0]
        .cursor
        .clone()
        .unwrap();
    let mut hold = pool.begin().await.unwrap();
    sqlx::query("SELECT revision FROM viewer_heads WHERE universe=$1 AND player=$2 FOR UPDATE")
        .bind(u.0)
        .bind(a.player.0)
        .fetch_one(&mut *hold)
        .await
        .unwrap();
    let publish_game = GameService::new(store.clone());
    let publish_action = create.clone();
    let publish = tokio::spawn(async move {
        publish_game
            .report_share(principal(a), id, request(a, publish_action))
            .await
            .unwrap()
    });
    wait_for_lock(
        &pool,
        "UPDATE viewer_heads SET revision=revision+1 WHERE universe=%",
    )
    .await;
    let commit_store = store.clone();
    let commit_claim = claim.clone();
    let commit = tokio::spawn(async move {
        commit_store
            .commit_claim(&commit_claim, computed)
            .await
            .unwrap()
    });
    wait_for_lock(&pool, "%mission_report_recipients%WHERE report=%").await;
    hold.rollback().await.unwrap();
    let published_status = publish.await.unwrap();
    let token = published_status.token.unwrap();
    assert!(!published_status.header.starred && published_status.header.shared);
    assert!(matches!(
        commit.await.unwrap(),
        CommitOutcome::Committed { .. }
    ));
    let durable: i64 = sqlx::query_scalar("SELECT count(*) FROM game_updates WHERE universe=$1 AND player=$2 AND kind='invalidate' AND minimum_revision=$3")
        .bind(u.0).bind(a.player.0).bind(published_status.viewer_revision.parse::<i64>().unwrap()).fetch_one(&pool).await.unwrap();
    assert_eq!(durable, 1);
    // Delivery coalesces two invalidations to the final committed revision.
    let published = store.world_report(a, id).await.unwrap();
    let updates = store.read_updates(a, Some(&cursor), 128).await.unwrap();
    assert!(updates.items.iter().any(|item| matches!(&item.event, StreamEvent::Invalidate { minimum_viewer_revision } if minimum_viewer_revision == &published.facts.2.to_string())));
    assert!(
        store
            .read_updates(b, Some(&other_cursor), 128)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert!(!published.facts.0.header.starred);
    assert!(published.facts.0.header.shared);
    assert!(published.facts.0.header.read);
    assert!(published.facts.2 > before.facts.2);
    let other = store.world_report(b, id).await.unwrap();
    assert!(!other.facts.0.header.starred);
    assert!(!other.facts.0.header.shared);
    let again = game
        .report_share(
            principal(a),
            id,
            request(
                a,
                ReportShareAction::Create {
                    options: Default::default(),
                },
            ),
        )
        .await
        .unwrap();
    assert_eq!(again.token, Some(token));
    assert!(again.options.unwrap().include_identity);
    let public = game.shared_report(token).await.unwrap();
    assert_eq!(public.report, id);
    assert_eq!(public.payload["kind"], "ContactLost");
    assert!(public.payload.get("participants").is_none());
    let other_token = game
        .report_share(principal(b), id, request(b, create.clone()))
        .await
        .unwrap()
        .token
        .unwrap();
    assert_ne!(other_token, token);
    sqlx::query("UPDATE accounts SET name='renamed-after-publication' WHERE id=$1")
        .bind(a.account.0)
        .execute(&pool)
        .await
        .unwrap();
    let public = game.shared_report(other_token).await.unwrap();
    assert!(public.player_names.values().any(|n| n == &accounts[0].name));
    assert!(!serde_json::to_string(&public).unwrap().contains("SECRET"));
    let revoke_cursor = store.read_updates(a, None, 128).await.unwrap().items[0]
        .cursor
        .clone()
        .unwrap();
    game.report_share(principal(a), id, request(a, ReportShareAction::Revoke))
        .await
        .unwrap();
    assert!(matches!(
        game.shared_report(token).await,
        Err(ServiceError::NotFound)
    ));
    assert!(game.shared_report(other_token).await.is_ok());
    let revoked = store.world_report(a, id).await.unwrap();
    assert!(!revoked.facts.0.header.starred);
    assert!(!revoked.facts.0.header.shared);
    assert!(revoked.facts.2 > published.facts.2);
    let updates = store
        .read_updates(a, Some(&revoke_cursor), 128)
        .await
        .unwrap();
    assert_eq!(updates.items.len(), 1);
    assert!(
        matches!(&updates.items[0].event, StreamEvent::Invalidate { minimum_viewer_revision } if minimum_viewer_revision == &revoked.facts.2.to_string())
    );
    let new_token = game
        .report_share(principal(a), id, request(a, create.clone()))
        .await
        .unwrap()
        .token
        .unwrap();
    assert_ne!(new_token, token);
    // A second recipient-owned report lets bulk commands exercise fact loading,
    // atomic protection and persistence for more than one report in one receipt.
    let second = ReportId(Uuid::new_v4());
    let second_event = InputId(Uuid::new_v4());
    let second_report = MissionReport {
        id: second,
        event: second_event,
        kind: "Combat".into(),
        at: 1000,
        fleet: None,
        rules_hash: Ruleset::mvp_fleets().unwrap().hash.clone(),
        payloads: std::collections::BTreeMap::from([(
            a.player,
            json!({"kind":"ContactLost","at":1000,"target":{"galaxy":1,"system":1,"position":2},"own_lost_ships":[],"own_cargo_loss":{"metal":"0","crystal":"0","deuterium":"0"}}),
        )]),
    };
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,'Combat',1000,$4)")
        .bind(u.0).bind(second.0).bind(second_event.0).bind(sqlx::types::Json(second_report)).execute(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(second.0)
    .bind(a.player.0)
    .execute(&pool)
    .await
    .unwrap();
    // Bulk reads use one durable receipt and persist only this recipient's rows.
    // Reject a mixed authorized/unauthorized selection without marking its valid
    // member; retries (including repeated command IDs) cannot change other flags.
    for (actor, reports, expected_error) in [
        (b, vec![id, second], Some(GameError::NotFound)),
        (
            a,
            vec![second, ReportId(Uuid::new_v4())],
            Some(GameError::NotFound),
        ),
        (a, vec![second, id, second], None),
        (a, vec![second, id], None),
    ] {
        let command_id = CommandId(Uuid::new_v4());
        let envelope = |id, action| CommandEnvelopeV4 {
            protocol: 4,
            binding: actor,
            command_id: id,
            command: CommandDto3::Progression(Command::World { action }),
        };
        let pair = ForegroundAction {
            gameplay: envelope(command_id, WorldAction::MarkReportsRead { reports }),
            presence: envelope(
                CommandId(Uuid::new_v4()),
                WorldAction::RecordForegroundPresence {
                    body: None,
                    cause: PresenceCause::GameplayGesture,
                    paired_command_id: Some(command_id),
                },
            ),
        };
        game.world_submit(principal(actor), pair.clone())
            .await
            .unwrap();
        for _ in 0..8 {
            game.step(u, WorkerId(Uuid::new_v4())).await.unwrap();
        }
        let receipt = game
            .bound_receipt(principal(actor), actor, command_id)
            .await
            .unwrap();
        if let Some(code) = expected_error.clone() {
            assert_eq!(receipt.status, ReceiptStatus::Rejected { code });
        } else {
            assert!(matches!(receipt.status, ReceiptStatus::Committed { .. }));
            game.world_submit(principal(actor), pair).await.unwrap();
            assert_eq!(
                serde_json::to_value(
                    game.bound_receipt(principal(actor), actor, command_id)
                        .await
                        .unwrap()
                )
                .unwrap(),
                serde_json::to_value(receipt).unwrap()
            );
        }
        assert_eq!(
            store
                .world_report(a, second)
                .await
                .unwrap()
                .facts
                .0
                .header
                .read,
            expected_error.is_none()
        );
        assert!(!store.world_report(b, id).await.unwrap().facts.0.header.read);
        let first = store.world_report(a, id).await.unwrap().facts.0.header;
        assert!(first.read && !first.starred && first.shared && !first.hidden);
    }
    // Stars protect against accidental archiving. Archiving/restoration preserve
    // active links, and neither action resurrects a previously revoked token.
    for (action, rejected, link_present) in [
        (
            WorldAction::SetReportStarred {
                report: id,
                starred: true,
            },
            false,
            true,
        ),
        (
            WorldAction::SetReportsHidden {
                reports: vec![second, id],
                hidden: true,
            },
            true,
            true,
        ),
        (
            WorldAction::SetReportHidden {
                report: id,
                hidden: true,
            },
            true,
            true,
        ),
        (
            WorldAction::SetReportStarred {
                report: id,
                starred: false,
            },
            false,
            true,
        ),
        (
            WorldAction::SetReportsHidden {
                reports: vec![second, id, second],
                hidden: true,
            },
            false,
            true,
        ),
        (
            WorldAction::SetReportsHidden {
                reports: vec![second, id],
                hidden: false,
            },
            false,
            true,
        ),
        (
            WorldAction::SetReportHidden {
                report: id,
                hidden: true,
            },
            false,
            true,
        ),
        (
            WorldAction::SetReportHidden {
                report: id,
                hidden: false,
            },
            false,
            true,
        ),
    ] {
        let command_id = CommandId(Uuid::new_v4());
        let envelope = |id, action| CommandEnvelopeV4 {
            protocol: 4,
            binding: a,
            command_id: id,
            command: CommandDto3::Progression(Command::World { action }),
        };
        let batch_hidden = match &action {
            WorldAction::SetReportsHidden { hidden, .. } => Some(*hidden),
            _ => None,
        };
        let pair = ForegroundAction {
            gameplay: envelope(command_id, action),
            presence: envelope(
                CommandId(Uuid::new_v4()),
                WorldAction::RecordForegroundPresence {
                    body: None,
                    cause: PresenceCause::GameplayGesture,
                    paired_command_id: Some(command_id),
                },
            ),
        };
        game.world_submit(principal(a), pair).await.unwrap();
        for _ in 0..8 {
            game.step(u, WorkerId(Uuid::new_v4())).await.unwrap();
        }
        let receipt = game
            .bound_receipt(principal(a), a, command_id)
            .await
            .unwrap();
        if rejected {
            assert_eq!(
                receipt.status,
                ReceiptStatus::Rejected {
                    code: GameError::InvalidInput
                }
            );
        } else {
            assert!(matches!(receipt.status, ReceiptStatus::Committed { .. }));
        }
        if let Some(hidden) = batch_hidden {
            let second_hidden: bool = sqlx::query_scalar(
                "SELECT hidden FROM mission_report_recipients WHERE report=$1 AND recipient=$2",
            )
            .bind(second.0)
            .bind(a.player.0)
            .fetch_one(&pool)
            .await
            .unwrap();
            assert_eq!(second_hidden, !rejected && hidden);
            assert!(
                !store
                    .world_report(b, id)
                    .await
                    .unwrap()
                    .facts
                    .0
                    .header
                    .hidden
            );
        }
        if link_present {
            assert!(game.shared_report(new_token).await.is_ok());
        } else {
            assert!(matches!(
                game.shared_report(new_token).await,
                Err(ServiceError::NotFound)
            ));
        }
        assert!(game.shared_report(other_token).await.is_ok());
        assert!(matches!(
            game.shared_report(token).await,
            Err(ServiceError::NotFound)
        ));
        let status = game
            .report_share(principal(a), id, request(a, ReportShareAction::Status))
            .await
            .unwrap();
        assert_eq!(status.token, Some(new_token));
        assert!(status.header.shared);
    }
    // An old archived recipient without a share stays unshared. Browse every
    // page, including archives, then revoke an active link while archived.
    sqlx::query(
        "UPDATE mission_report_recipients SET hidden=true WHERE report=ANY($1) AND recipient=$2",
    )
    .bind(vec![id.0, second.0])
    .bind(a.player.0)
    .execute(&pool)
    .await
    .unwrap();
    let mut query = ReportsQuery4 {
        context: QueryContext {
            binding: a,
            request_id: Uuid::new_v4(),
        },
        cursor: None,
        kind: None,
        limit: 1,
        include_hidden: true,
        filter: Default::default(),
    };
    let mut archived = Vec::new();
    loop {
        let page = game
            .reports4(principal(a), query.clone())
            .await
            .unwrap()
            .facts
            .data;
        archived.extend(
            page.items
                .iter()
                .filter(|header| header.hidden)
                .map(|header| header.id),
        );
        if !page.has_more {
            break;
        }
        query.cursor = page.next_cursor;
    }
    query.cursor = None;
    query.filter.shared_only = true;
    let shared_page = game.reports4(principal(a), query).await.unwrap().facts.data;
    assert_eq!(shared_page.items.len(), 1);
    assert_eq!(shared_page.items[0].id, id);
    assert!(!shared_page.has_more);
    assert!(archived.contains(&id));
    assert!(archived.contains(&second));
    let never_shared = game
        .report_share(principal(a), second, request(a, ReportShareAction::Status))
        .await
        .unwrap();
    assert_eq!(never_shared.token, None);
    game.report_share(principal(a), id, request(a, ReportShareAction::Revoke))
        .await
        .unwrap();
    assert!(matches!(
        game.shared_report(new_token).await,
        Err(ServiceError::NotFound)
    ));
    sqlx::query(
        "UPDATE mission_report_recipients SET hidden=false WHERE report=ANY($1) AND recipient=$2",
    )
    .bind(vec![id.0, second.0])
    .bind(a.player.0)
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        game.report_share(principal(a), id, request(a, ReportShareAction::Status))
            .await
            .unwrap()
            .token,
        None
    );
    assert_eq!(
        game.report_share(principal(a), second, request(a, ReportShareAction::Status))
            .await
            .unwrap()
            .token,
        None
    );
    // A link created between computation and commit must never be revoked by
    // an archive gesture made on an unshared report, even if already starred.
    let archive = |revoke_share| WorldAction::ArchiveReport {
        report: id,
        revoke_share,
    };
    let restore = || WorldAction::SetReportHidden {
        report: id,
        hidden: false,
    };
    assert!(matches!(
        run_preference(
            &game,
            preference(
                a,
                WorldAction::SetReportStarred {
                    report: id,
                    starred: true
                }
            )
        )
        .await,
        ReceiptStatus::Committed { .. }
    ));
    let unconfirmed = preference(a, archive(false));
    game.world_submit(principal(a), unconfirmed.clone())
        .await
        .unwrap();
    let claim = store
        .claim_next(u, WorkerId(Uuid::new_v4()))
        .await
        .unwrap()
        .unwrap();
    let before_share = store.load_claim(&claim).await.unwrap();
    let computed = transition(&before_share.state, &claim.input, &before_share.rules);
    assert!(matches!(computed, TransitionResult::Applied(_)));
    let link = game
        .report_share(principal(a), id, request(a, create.clone()))
        .await
        .unwrap()
        .token
        .unwrap();
    assert!(matches!(
        store.commit_claim(&claim, computed).await.unwrap(),
        CommitOutcome::Committed { .. }
    ));
    assert!(matches!(
        game.bound_receipt(principal(a), a, unconfirmed.gameplay.command_id)
            .await
            .unwrap()
            .status,
        ReceiptStatus::Committed { .. }
    ));
    assert!(
        store
            .world_report(a, id)
            .await
            .unwrap()
            .facts
            .0
            .header
            .hidden
    );
    assert!(game.shared_report(link).await.is_ok());

    assert_eq!(
        run_preference(&game, preference(outsider, archive(true))).await,
        ReceiptStatus::Rejected {
            code: GameError::NotFound
        }
    );
    let confirmed = preference(a, archive(true));
    assert!(matches!(
        run_preference(&game, confirmed.clone()).await,
        ReceiptStatus::Committed { .. }
    ));
    let header = store.world_report(a, id).await.unwrap().facts.0.header;
    assert!(header.hidden && header.starred && header.read && header.shared);
    assert!(game.shared_report(link).await.is_ok());
    assert!(game.shared_report(other_token).await.is_ok());
    assert!(matches!(
        run_preference(&game, preference(a, restore())).await,
        ReceiptStatus::Committed { .. }
    ));
    assert!(game.shared_report(link).await.is_ok());
    // A modern archive and a replay of the old command both preserve the token.
    assert!(matches!(
        run_preference(&game, preference(a, archive(false))).await,
        ReceiptStatus::Committed { .. }
    ));
    let header = store.world_report(a, id).await.unwrap().facts.0.header;
    assert!(header.hidden && header.starred && header.shared);
    assert!(matches!(
        run_preference(&game, preference(a, restore())).await,
        ReceiptStatus::Committed { .. }
    ));
    let replacement = game
        .report_share(principal(a), id, request(a, create.clone()))
        .await
        .unwrap()
        .token
        .unwrap();
    assert_eq!(replacement, link);
    assert!(matches!(
        run_preference(&game, confirmed).await,
        ReceiptStatus::Committed { .. }
    ));
    assert!(game.shared_report(replacement).await.is_ok());
    assert!(
        !store
            .world_report(a, id)
            .await
            .unwrap()
            .facts
            .0
            .header
            .hidden
    );

    // Retention cannot silently withdraw a share. Other recipients keep their
    // independent link and can explicitly revoke even after archiving.
    let blocked =
        sqlx::query("DELETE FROM mission_report_recipients WHERE report=$1 AND recipient=$2")
            .bind(id.0)
            .bind(b.player.0)
            .execute(&pool)
            .await
            .unwrap_err();
    assert_eq!(
        blocked.as_database_error().unwrap().code().as_deref(),
        Some("23503")
    );
    assert!(game.shared_report(other_token).await.is_ok());
    game.report_share(principal(b), id, request(b, ReportShareAction::Revoke))
        .await
        .unwrap();
    sqlx::query("DELETE FROM mission_report_recipients WHERE report=$1 AND recipient=$2")
        .bind(id.0)
        .bind(b.player.0)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        game.shared_report(other_token).await,
        Err(ServiceError::NotFound)
    ));
    assert!(
        game.report_share(principal(b), id, request(b, create))
            .await
            .is_err()
    );
    assert!(game.shared_report(replacement).await.is_ok());
    // Model a retained report after an epoch change. Private management still
    // checks the current binding, while its published URL keeps its identity.
    sqlx::query("UPDATE mission_report_shares SET epoch=$1 WHERE token=$2")
        .bind(Uuid::new_v4())
        .bind(replacement)
        .execute(&pool)
        .await
        .unwrap();
    assert!(game.shared_report(replacement).await.is_ok());
    let retained = game
        .report_share(principal(a), id, request(a, ReportShareAction::Status))
        .await
        .unwrap();
    assert_eq!(retained.token, Some(replacement));
    game.report_share(principal(a), id, request(a, ReportShareAction::Revoke))
        .await
        .unwrap();
    assert!(matches!(
        game.shared_report(replacement).await,
        Err(ServiceError::NotFound)
    ));
    sqlx::query("DELETE FROM mission_report_recipients WHERE report=$1")
        .bind(id.0)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("DELETE FROM mission_reports WHERE id=$1")
        .bind(id.0)
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
}
