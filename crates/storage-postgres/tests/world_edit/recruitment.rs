use super::*;

const FIRST: i64 = START + 86_400_000;
const SECOND: i64 = FIRST + 86_400_000;

async fn prepared(existing: bool) -> Captain {
    let mut c = opening_wave().await;
    c.store = c.store.with_newspaper_enabled(true);
    sqlx::query("UPDATE universe_policies_v2 SET bots='{\"version\":1,\"enabled\":true,\"max_active\":3,\"action_units_per_24h\":30}'")
        .execute(&c.pool).await.unwrap();
    if existing {
        c.store.apply_world_scenario(c.b.universe,&document(json!([
            {"op":"add-bot","user":"tug"},
            {"op":"give","all_planets":true,"user":"tug","ships":{"SmallCargo":2},"resources":{"deuterium":25000},"research":{"CombustionDrive":6,"ComputerTechnology":2}},
            {"op":"add-bot","user":"watch"},
            {"op":"give","all_planets":true,"user":"watch","ships":{"Cruiser":2},"resources":{"deuterium":25000},"research":{"ImpulseDrive":6,"ComputerTechnology":2}}
        ])),ScenarioMode::Patch,Uuid::new_v4()).await.unwrap();
    }
    c.store
        .advance_salvage(c.b.universe, c.b.epoch)
        .await
        .unwrap();
    c.drain().await;
    c
}

async fn tick(c: &Captain, at: i64) {
    c.at(at).await;
    let (u, e) = (c.b.universe, c.b.epoch);
    c.store.opening_rehearse(u.0, e.0, at).await.unwrap();
    for _ in 0..2 {
        c.store.advance_recruitment(u, e).await.unwrap();
        c.drain().await;
    }
}

async fn log(c: &Captain) -> Value {
    c.store
        .opening_salvage(c.b, SalvageAction::Briefing)
        .await
        .unwrap()
}

#[tokio::test]
async fn existing_neighbors_join_on_different_days_and_pay_for_both_flights() {
    let c = prepared(true).await;
    let (u, e) = (c.b.universe, c.b.epoch);
    for _ in 0..2 {
        c.store
            .schedule_recruitment(u, e, FIRST, SECOND)
            .await
            .unwrap();
    }
    assert!(
        c.store
            .schedule_recruitment(u, e, FIRST + 1, SECOND)
            .await
            .is_err()
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM s001_recruits WHERE NOT fallback")
            .fetch_one(&c.pool)
            .await
            .unwrap(),
        2
    );
    tick(&c, FIRST - 1).await;
    assert!(log(&c).await.get("recruitment").is_none());
    sqlx::query("UPDATE universes SET global_chat_enabled=false")
        .execute(&c.pool)
        .await
        .unwrap();
    tick(&c, FIRST).await;
    let story = &log(&c).await["recruitment"];
    assert_eq!(story["accessions"][0]["name"], "tug", "{story}");
    assert!(
        story["invitation"].is_null() && story["orders"].is_null() && story["address"].is_object()
    );
    let status = c.store.recruitment_status(u, e).await.unwrap();
    let fuel = &status["pilots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["duty"] == "fuel")
        .unwrap();
    assert!(fuel["announced_at"].is_null());
    assert_eq!(fuel["leg"], "Outbound", "{status}");
    c.at(fuel["arrival"].as_i64().unwrap()).await;
    let delivered:String=sqlx::query_scalar("SELECT t.data->'payloads'->(r.player::text)->'cargo'->>'deuterium' FROM s001_recruits r
        JOIN mission_reports t ON t.data->>'fleet'=r.fleet::text AND t.kind='Delivered' WHERE r.duty='fuel'").fetch_one(&c.pool).await.unwrap();
    assert_eq!(delivered, (2000 * SCALE).to_string());
    sqlx::query("UPDATE universes SET global_chat_enabled=true")
        .execute(&c.pool)
        .await
        .unwrap();
    tick(&c, SECOND).await;
    let status = c.store.recruitment_status(u, e).await.unwrap();
    let guard = status["pilots"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["duty"] == "guard")
        .unwrap();
    assert_eq!(guard["leg"], "Outbound", "{status}");
    c.store.stop_recruitment(u, e).await.unwrap();
    tick(&c, guard["arrival"].as_i64().unwrap()).await;
    let held:i64=sqlx::query_scalar("SELECT count(*) FROM s001_recruits r JOIN mission_fleets f ON f.id=r.fleet AND f.owner=r.player
        JOIN s001_salvage_stations st ON f.data->'intent'->'destination'->>'id'=st.body::text
        WHERE r.duty='guard' AND f.data->>'leg'='Holding'").fetch_one(&c.pool).await.unwrap();
    assert_eq!(held, 1);
    let news: Vec<String> = sqlx::query_scalar(
        "SELECT facts->>'text' FROM press_observations WHERE kind='campaign_reveal'",
    )
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(news.len(), 2);
    assert!(
        news.iter()
            .all(|n| n.contains("joined") && !n.contains("Hold") && !n.contains("fuel"))
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM chat_messages WHERE body LIKE '%has joined the Sons%'"
        )
        .fetch_one(&c.pool)
        .await
        .unwrap(),
        2
    );
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM s001_actions")
            .fetch_one(&c.pool)
            .await
            .unwrap(),
        0
    );
    assert_eq!(
        log(&c).await["recruitment"]["accessions"]
            .as_array()
            .unwrap()
            .len(),
        2
    );
}

#[tokio::test]
async fn sunday_salvage_invites_once_and_a_change_of_side_preserves_service() {
    let c = prepared(false).await;
    let b = c.b;
    let (u, e) = (b.universe, b.epoch);
    let data = c
        .store
        .opening_salvage(b, SalvageAction::ClaimRelief)
        .await
        .unwrap();
    let field: Uuid =
        sqlx::query_scalar("SELECT field FROM s001_salvage_fields WHERE tier='starter'")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let harvest = c
        .launch(
            Mission::Harvest,
            MissionDestination::Debris {
                field_identity: OperationId(field),
                coordinates: serde_json::from_value(data["field"].clone()).unwrap(),
            },
            &[(ShipType::Recycler, 1)],
        )
        .await;
    c.at(harvest.due_at + harvest.terms.duration_ms).await;
    c.store
        .schedule_recruitment(u, e, FIRST, SECOND)
        .await
        .unwrap();
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM s001_recruits WHERE fallback")
            .fetch_one(&c.pool)
            .await
            .unwrap(),
        2
    );
    tick(&c, FIRST).await;
    let story = &log(&c).await["recruitment"];
    assert_eq!(story["invitation"], "salvage", "{story}");
    let letters: Vec<String> = sqlx::query_scalar(
        "SELECT body FROM conversation_messages WHERE body LIKE '%follow the wreckage%'",
    )
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(letters.len(), 1);
    assert!(letters[0].contains("alliance/discover?alliance=") && !letters[0].contains("probe"));
    for _ in 0..2 {
        let declined = c
            .store
            .opening_salvage(b, SalvageAction::DeclineInvitation)
            .await
            .unwrap();
        assert_eq!(declined["recruitment"]["invitation"], "declined");
    }
    let alliance = serde_json::from_value(story["alliance"].clone()).unwrap();
    let request = |action, expected_revision| AllianceCommandRequest {
        context: QueryContext {
            binding: b,
            request_id: Uuid::new_v4(),
        },
        command_id: Uuid::new_v4(),
        action,
        expected_revision,
    };
    let joined = c
        .store
        .alliance_command(request(AllianceAction::Join { alliance }, None))
        .await
        .unwrap();
    assert!(log(&c).await["recruitment"]["orders"]["station"].is_object());
    let (vigil, recruiter): (Uuid, Uuid) =
        sqlx::query_as("SELECT vigil,recruiter FROM s001_opening_bell")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let paid = c
        .launch_intent(FleetIntent {
            origin: c.home,
            destination: MissionDestination::Body {
                id: BodyId(vigil),
                expected_kind: BodyKind::Planet,
                expected_owner: PlayerId(recruiter),
            },
            mission: Mission::Transport,
            ships: vec![ManifestStack {
                owner: b.player,
                ship_type: ShipType::SmallCargo,
                count: 1,
            }],
            cargo: Resources {
                deuterium: 100 * SCALE,
                ..Default::default()
            },
            speed_percent: 100,
            keel_defenses: false,
            hold_hours: None,
            cargo_fill: None,
            attack_group: None,
        })
        .await;
    assert!(log(&c).await["recruitment"]["service"].is_null());
    c.at(paid.due_at).await;
    let source = paid.id.0;
    let effect: Value = sqlx::query_scalar("SELECT effect FROM s001_actions WHERE source=$1")
        .bind(source)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(effect, json!({"quantity":100*SCALE,"outcome":"delivered"}));
    let record = || {
        sqlx::query_scalar::<_, bool>(
            "SELECT s001_record_action($1,$2,$3,$4,'recruitment.fuel',$5,$6,$7)",
        )
        .bind(u.0)
        .bind(e.0)
        .bind(source)
        .bind(b.player.0)
        .bind(paid.due_at)
        .bind(vigil)
        .bind(&effect)
    };
    c.at(paid.due_at + 1).await;
    c.store
        .alliance_command(request(AllianceAction::Leave { alliance }, joined.revision))
        .await
        .unwrap();
    assert!(!record().fetch_one(&c.pool).await.unwrap());
    assert_eq!(
        sqlx::query_scalar::<_, String>("SELECT side FROM s001_actions WHERE source=$1")
            .bind(source)
            .fetch_one(&c.pool)
            .await
            .unwrap(),
        "sons"
    );
    let after = log(&c).await;
    assert!(after["recruitment"]["orders"].is_null());
    assert_eq!(after["recruitment"]["service"]["side"], "sons");
    c.store.stop_recruitment(u, e).await.unwrap();
    tick(&c, SECOND).await;
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM s001_recruits WHERE duty='guard' AND joined_at IS NOT NULL"
        )
        .fetch_one(&c.pool)
        .await
        .unwrap(),
        0
    );
}

#[tokio::test]
async fn losing_a_fight_without_salvage_invites_but_never_transfers_a_member() {
    let c = prepared(true).await;
    let b = c.b;
    let (u, e) = (b.universe, b.epoch);
    let request = |action| AllianceCommandRequest {
        context: QueryContext {
            binding: b,
            request_id: Uuid::new_v4(),
        },
        command_id: Uuid::new_v4(),
        action,
        expected_revision: None,
    };
    c.store
        .alliance_command(request(AllianceAction::Create {
            name: "Independent Captains".into(),
            tag: "FREE".into(),
        }))
        .await
        .unwrap();
    c.store
        .opening_salvage(b, SalvageAction::ClaimRelief)
        .await
        .unwrap();
    let (planet, owner, alliance): (Uuid, Uuid, Uuid) =
        sqlx::query_as("SELECT vigil,recruiter,alliance FROM s001_opening_bell")
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let flight = c
        .launch(
            Mission::Attack,
            MissionDestination::Body {
                id: BodyId(planet),
                expected_kind: BodyKind::Planet,
                expected_owner: PlayerId(owner),
            },
            &[(ShipType::SmallCargo, 1)],
        )
        .await;
    c.at(flight.due_at).await;
    c.store
        .schedule_recruitment(u, e, FIRST, SECOND)
        .await
        .unwrap();
    tick(&c, FIRST).await;
    let story = &log(&c).await["recruitment"];
    assert_eq!(story["invitation"], "battle", "{story}");
    assert_eq!(story["membership"], "other");
    assert!(story["orders"].is_null());
    assert!(
        c.store
            .alliance_command(request(AllianceAction::Join { alliance }))
            .await
            .is_err()
    );
    assert_eq!(log(&c).await["recruitment"]["membership"], "other");
}
