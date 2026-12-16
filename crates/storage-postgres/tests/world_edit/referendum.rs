use super::*;
use ReserveChoice::*;
use ReserveRound::*;
const DAY: i64 = 86_400_000;

async fn electorate() -> (Captain, Binding) {
    let c = opening_wave().await;
    let b = c.b;
    c.store
        .apply_world_scenario(
            b.universe,
            &document(json!([
                {"op":"add-player","user":"scout","password":"fixture","planet":"1:41:8"},
                {"op":"add-bot","user":"machine","planet":"1:42:8"}
            ])),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    let scout = member(&c, "scout").await;
    assert!(log(&c, b).await.is_null());
    c.store
        .referendum_control(b.universe.0, b.epoch.0, "schedule", Some(START + DAY))
        .await
        .unwrap();
    tick(&c).await;
    assert!(log(&c, b).await.is_null());
    advance(&c, 1).await;
    (c, scout)
}
async fn member(c: &Captain, name: &str) -> Binding {
    let (account,player):(Uuid,Uuid)=sqlx::query_as("SELECT account,player FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE a.name=$1")
        .bind(name).fetch_one(&c.pool).await.unwrap();
    Binding {
        account: AccountId(account),
        player: PlayerId(player),
        ..c.b
    }
}
async fn tick(c: &Captain) {
    let store = c.store.clone();
    tokio::spawn(async move { store.advance_referendums().await })
        .await
        .unwrap()
        .unwrap();
}
async fn advance(c: &Captain, days: i64) {
    c.store
        .opening_rehearse(c.b.universe.0, c.b.epoch.0, START + days * DAY)
        .await
        .unwrap();
}
async fn log(c: &Captain, b: Binding) -> Value {
    c.store
        .opening_salvage(b, SalvageAction::Briefing)
        .await
        .unwrap()["referendum"]
        .clone()
}
async fn decide(
    c: &Captain,
    b: Binding,
    round: ReserveRound,
    choice: ReserveChoice,
) -> Result<Value, StoreError> {
    c.store
        .opening_salvage(b, SalvageAction::Referendum { round, choice })
        .await
        .map(|v| v["referendum"].clone())
}
async fn ships(c: &Captain, b: Binding, kind: &str) -> i64 {
    sqlx::query_scalar("SELECT coalesce(sum(count),0)::bigint FROM inventories WHERE owner=$1 AND item->>'kind'='Ship' AND item->>'id'=$2")
        .bind(b.player.0).bind(kind).fetch_one(&c.pool).await.unwrap()
}
#[tokio::test]
async fn referendum_private_defector_ballot_and_council_release_survive_restart() {
    let (c, other) = electorate().await;
    let b = c.b;
    sqlx::query(
        "INSERT INTO alliance_memberships(universe,epoch,player,alliance,joined_at,roles)
        SELECT universe,epoch,$1,alliance,$2,'[]' FROM s001_opening_bell",
    )
    .bind(b.player.0)
    .bind(START)
    .execute(&c.pool)
    .await
    .unwrap();
    sqlx::query("UPDATE universes SET global_chat_enabled=false")
        .execute(&c.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO player_blocks SELECT universe,epoch,$1,player,$2 FROM s001_opening_actors WHERE role='tern'")
        .bind(other.player.0).bind(START).execute(&c.pool).await.unwrap();
    tick(&c).await;
    sqlx::query("UPDATE universes SET global_chat_enabled=true")
        .execute(&c.pool)
        .await
        .unwrap();
    tick(&c).await;
    tick(&c).await;
    let letters: Vec<String> = sqlx::query_scalar("SELECT body FROM conversation_messages")
        .fetch_all(&c.pool)
        .await
        .unwrap();
    assert_eq!(letters.len(), 1);
    assert!(letters[0].contains(&format!("/b/{}/galaxy#salvage-log", c.home.0)));
    let lines: Vec<String> =
        sqlx::query_scalar("SELECT body FROM chat_messages WHERE room='global'")
            .fetch_all(&c.pool)
            .await
            .unwrap();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().any(|s| s.contains("20 Large Cargos")));
    assert!(
        decide(&c, member(&c, "machine").await, Mandate, Council)
            .await
            .is_err()
    );
    assert!(decide(&c, b, Claim, Escorts).await.is_err());
    let vote = decide(&c, b, Mandate, Council).await.unwrap();
    assert_eq!(vote["mine"]["mandate"], "council");
    assert_eq!(vote["shares"], 2);
    assert_eq!(vote["close"], START + 4 * DAY);
    assert!(log(&c, other).await["mine"]["mandate"].is_null());
    assert!(decide(&c, b, Mandate, Independent).await.is_err());
    sqlx::query("DELETE FROM alliance_memberships WHERE player=$1")
        .bind(b.player.0)
        .execute(&c.pool)
        .await
        .unwrap();
    advance(&c, 4).await;
    assert!(decide(&c, other, Mandate, Independent).await.is_err());
    assert_eq!(
        decide(&c, b, Mandate, Council).await.unwrap()["phase"],
        "resolution"
    );
    tick(&c).await;
    decide(&c, other, Resolution, Escorts).await.unwrap();
    advance(&c, 5).await;
    assert!(decide(&c, b, Resolution, Freight).await.is_err());
    tokio::join!(tick(&c), tick(&c));
    assert_eq!(ships(&c, b, "Cruiser").await, 4);
    assert_eq!(ships(&c, other, "Cruiser").await, 4);
    assert_eq!(log(&c, b).await["mine"]["coordinates"], "1:40:8");
    let sides: Vec<bool> =
        sqlx::query_scalar("SELECT sons FROM s001_reserve_events WHERE player=$1 ORDER BY at_ms")
            .bind(b.player.0)
            .fetch_all(&c.pool)
            .await
            .unwrap();
    assert_eq!(sides, [true, false]);
}

#[tokio::test]
async fn referendum_tie_late_claim_and_stop_preserve_exactly_one_delivery() {
    let (c, other) = electorate().await;
    let b = c.b;
    decide(&c, b, Mandate, Independent).await.unwrap();
    decide(&c, other, Mandate, Council).await.unwrap();
    advance(&c, 4).await;
    assert_eq!(log(&c, b).await["phase"], "claim");
    assert!(decide(&c, b, Resolution, Freight).await.is_err());
    let (left, right) = tokio::join!(decide(&c, b, Claim, Freight), decide(&c, b, Claim, Freight));
    left.unwrap();
    right.unwrap();
    assert!(decide(&c, b, Claim, Escorts).await.is_err());
    c.store
        .referendum_control(b.universe.0, b.epoch.0, "stop", None)
        .await
        .unwrap();
    tick(&c).await;
    assert_eq!(ships(&c, b, "LargeCargo").await, 0);
    c.store
        .referendum_control(b.universe.0, b.epoch.0, "resume", None)
        .await
        .unwrap();
    tick(&c).await;
    advance(&c, 12).await;
    assert_eq!(ships(&c, other, "LargeCargo").await, 0);
    decide(&c, other, Claim, Escorts).await.unwrap();
    tick(&c).await;
    assert_eq!(ships(&c, b, "LargeCargo").await, 10);
    assert_eq!(ships(&c, other, "Cruiser").await, 4);
    assert_eq!(log(&c, other).await["delivered"], 2);
}

#[tokio::test]
async fn referendum_blocked_until_deadline_leaves_empty_ballot_independent() {
    let (c, _) = electorate().await;
    let mut tx = c.pool.begin().await.unwrap();
    sqlx::query("SELECT * FROM s001_referendum FOR UPDATE")
        .execute(&mut *tx)
        .await
        .unwrap();
    let store = c.store.clone();
    let b = c.b;
    let request = tokio::spawn(async move {
        store
            .opening_salvage(
                b,
                SalvageAction::Referendum {
                    round: Mandate,
                    choice: Council,
                },
            )
            .await
    });
    // The lock holder retains a statistics snapshot. Observe its waiter
    // through a separate autocommit connection, as in the score race.
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    loop {
        let waiting:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM pg_stat_activity WHERE datname=current_database() AND $1=ANY(pg_blocking_pids(pid)))")
            .bind(pid).fetch_one(&c.pool).await.unwrap();
        if waiting {
            break;
        }
        assert!(
            !request.is_finished(),
            "the ballot never reached the election lock"
        );
        tokio::task::yield_now().await;
    }
    sqlx::query("UPDATE s001_opening SET rehearsal_ms=$1")
        .bind(START + 4 * DAY)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    assert!(matches!(request.await.unwrap(), Err(StoreError::Conflict)));
    let v = log(&c, b).await;
    assert_eq!(v["phase"], "claim");
    assert_eq!(v["council"], 0);
}

#[tokio::test]
async fn referendum_empty_resolution_defaults_to_freight_for_absent_captains() {
    let (c, other) = electorate().await;
    decide(&c, c.b, Mandate, Council).await.unwrap();
    advance(&c, 6).await;
    sqlx::query("UPDATE universes SET global_chat_enabled=false")
        .execute(&c.pool)
        .await
        .unwrap();
    tick(&c).await;
    tick(&c).await;
    assert_eq!(ships(&c, other, "LargeCargo").await, 10);
    assert_eq!(log(&c, other).await["mine"]["delivered"], "freight");
}

#[tokio::test]
async fn referendum_tied_resolution_is_binding_even_on_a_dissenting_captain() {
    let (c, other) = electorate().await;
    decide(&c, c.b, Mandate, Council).await.unwrap();
    advance(&c, 4).await;
    decide(&c, c.b, Resolution, Freight).await.unwrap();
    decide(&c, other, Resolution, Escorts).await.unwrap();
    advance(&c, 5).await;
    assert!(decide(&c, other, Claim, Escorts).await.is_err());
    tick(&c).await;
    assert_eq!(ships(&c, other, "LargeCargo").await, 10);
    assert_eq!(ships(&c, other, "Cruiser").await, 0);
    let mine = &log(&c, other).await["mine"];
    assert_eq!(mine["resolution"], "escorts");
    assert_eq!(mine["delivered"], "freight");
}

#[tokio::test]
async fn independent_majority_keeps_an_abstainers_claim_across_worker_restart() {
    let (c, other) = electorate().await;
    let b = c.b;
    let vote = decide(&c, b, Mandate, Independent).await.unwrap();
    let replay = decide(&c, b, Mandate, Independent).await.unwrap();
    assert_eq!(vote, replay);
    assert_eq!(vote["independent"], 1);
    assert_eq!(vote["urgent"], false);
    c.store
        .opening_rehearse(b.universe.0, b.epoch.0, START + 4 * DAY - DAY / 4)
        .await
        .unwrap();
    assert_eq!(log(&c, other).await["urgent"], true);
    advance(&c, 4).await;
    assert_eq!(log(&c, other).await["phase"], "claim");
    decide(&c, other, Claim, Freight).await.unwrap();
    assert_eq!(ships(&c, other, "LargeCargo").await, 0);
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    for _ in 0..2 {
        let worker = PgStore::connect(&url).await.unwrap();
        tokio::spawn(async move { worker.advance_referendums().await })
            .await
            .unwrap()
            .unwrap();
    }
    assert_eq!(ships(&c, other, "LargeCargo").await, 10);
    assert_eq!(ships(&c, b, "LargeCargo").await, 0);
    assert_eq!(log(&c, b).await["delivered"], 1);
}
