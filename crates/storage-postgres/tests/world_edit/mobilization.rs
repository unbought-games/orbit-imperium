use super::*;

async fn log(c: &Captain) -> Value {
    c.store
        .opening_salvage(c.b, SalvageAction::Briefing)
        .await
        .unwrap()["mobilization"]
        .clone()
}
async fn control(c: &Captain, verb: &str) -> Value {
    let schedule = verb == "schedule";
    c.store
        .mobilization_control(
            c.b.universe.0,
            c.b.epoch.0,
            verb,
            schedule.then_some(START),
            schedule.then_some(10),
        )
        .await
        .unwrap()
}
async fn patch(c: &Captain, edits: Value) {
    c.store
        .apply_world_scenario(
            c.b.universe,
            &document(edits),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
}
fn install(y: &Value) -> SalvageAction {
    SalvageAction::Mobilize {
        planet: serde_json::from_value(y["planet"].clone()).unwrap(),
        quote: serde_json::from_value(y["quote"].clone()).unwrap(),
    }
}

#[tokio::test]
async fn mobilization_human_son_gets_one_first_level_and_one_starter_order() {
    let c = opening_wave().await;
    patch(&c,json!([{"op":"add-bot","user":"machine","planet":"1:42:8"},{"op":"add-player","user":"scout","password":"fixture","planet":"1:41:8"}])).await;
    sqlx::query(
        "INSERT INTO alliance_memberships(universe,epoch,player,alliance,joined_at,roles)
        SELECT universe,epoch,$1,alliance,$2,'[]' FROM s001_opening_bell",
    )
    .bind(c.b.player.0)
    .bind(START)
    .execute(&c.pool)
    .await
    .unwrap();
    assert!(log(&c).await.is_null());
    assert_eq!(control(&c, "schedule").await["humans"], 2);
    let before = log(&c).await;
    let yard = &before["yards"][0];
    assert_eq!(yard["ready"], true, "{yard}");
    assert_eq!(yard["level"], 0);
    assert_eq!(yard["aid"]["crystal"], 2000);
    let action = install(yard);
    let other: Uuid = sqlx::query_scalar(
        "SELECT id FROM bodies WHERE system=41 AND owner<>$1 AND kind='Planet' LIMIT 1",
    )
    .bind(c.b.player.0)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    let mut wrong = yard.clone();
    wrong["planet"] = json!(other);
    assert!(c.store.opening_salvage(c.b, install(&wrong)).await.is_err());
    control(&c, "stop").await;
    assert!(c.store.opening_salvage(c.b, action).await.is_err());
    control(&c, "resume").await;
    let (a, b) = tokio::join!(
        c.store.opening_salvage(c.b, action),
        c.store.opening_salvage(c.b, action)
    );
    assert_ne!(a.is_ok(), b.is_ok(), "{a:?} {b:?}");
    let after = log(&c).await;
    assert_eq!(after["yards"][0]["level"], 1);
    assert_eq!(
        after["yards"][0]["jobs"][0]["before"],
        yard["jobs"][0]["after"]
    );
    assert_eq!(after["yards"][0]["jobs"][0]["short"]["crystal"], 0);
    assert_eq!(after["receipt"]["yard"], *yard);
    assert!(
        c.store
            .opening_salvage(c.b, install(&after["yards"][0]))
            .await
            .is_err()
    );
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT sons FROM s001_nanites")
            .fetch_one(&c.pool)
            .await
            .unwrap()
    );
    // The aid makes a paid order possible. The crew never orders a ship.
    assert_eq!(yard["jobs"][0]["item"], "SmallCargo");
    assert_eq!(after["yards"][0]["freight"], 0);
    let snap = c.store.bound_world(c.b).await.unwrap().facts.0;
    let item = ManufacturedItem::Ship(ShipType::SmallCargo);
    let paid = quote(
        &snap.state,
        Actor::Player(c.b.player),
        &QuoteRequest::Manufacture {
            body: c.home,
            item,
            quantity: 1,
        },
        snap.at,
        &snap.rules,
    )
    .unwrap();
    assert_eq!(yard["jobs"][0]["after"], paid.duration);
    c.submit(Command::StartManufacture {
        body: c.home,
        item,
        quantity: 1,
        expected_terms_hash: paid.terms_hash,
    })
    .await;
    c.at(snap.at + paid.duration).await;
    assert_eq!(log(&c).await["yards"][0]["freight"], 5000);
}

#[tokio::test]
async fn mobilization_paid_batch_blocks_even_a_previously_valid_quote() {
    let c = opening_wave().await;
    control(&c, "schedule").await;
    let stale = install(&log(&c).await["yards"][0]);
    patch(
        &c,
        json!([{"op":"queue","planet":"1:40:8","ships":{"smallcargo":2},"arrives_in":"2m"}]),
    )
    .await;
    let batch: Value = sqlx::query_scalar("SELECT data FROM manufacturing_batches WHERE body=$1")
        .bind(c.home.0)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    let busy = log(&c).await;
    assert_eq!(busy["yards"][0]["ready"], false);
    assert_eq!(busy["yards"][0]["until"], batch["final_due_at"]);
    assert!(c.store.opening_salvage(c.b, stale).await.is_err());
    assert!(log(&c).await["receipt"].is_null());
    let retained: Value =
        sqlx::query_scalar("SELECT data FROM manufacturing_batches WHERE body=$1")
            .bind(c.home.0)
            .fetch_one(&c.pool)
            .await
            .unwrap();
    assert_eq!(batch, retained);
}

async fn order(c: &Captain, a: Uuid, rebuild: bool, at: i64) -> Option<i64> {
    sqlx::query_scalar("SELECT s001_order_supply($1,$2,$3,$4,$5,$6,20,$7)")
        .bind(c.b.universe.0)
        .bind(c.b.epoch.0)
        .bind(a)
        .bind(c.b.player.0)
        .bind(c.home.0)
        .bind(rebuild)
        .bind(at)
        .fetch_one(&c.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn mobilization_two_finite_waves_reprice_stock_at_release_and_replay_once() {
    let c = opening_wave().await;
    control(&c, "schedule").await;
    let preview = c
        .store
        .mobilization_control(c.b.universe.0, c.b.epoch.0, "status", None, Some(10))
        .await
        .unwrap();
    assert_eq!(preview["maximum_per_wave"]["crystal"], 20000);
    assert_eq!(preview["ready_accounts"], 1);
    assert_eq!(preview["ready_cost_ceiling"]["crystal"], 502000);
    let first = Uuid::new_v4();
    let due = order(&c, first, false, START).await.unwrap();
    assert_eq!(due % 3600000, 0);
    assert!((3600000..7200000).contains(&(due - START)));
    assert_eq!(order(&c, first, false, START + 1).await, Some(due));
    assert_eq!(order(&c, Uuid::new_v4(), false, START).await, None);
    assert_eq!(order(&c, Uuid::new_v4(), true, START).await, None);
    patch(
        &c,
        json!([{"op":"give","planet":"1:40:8","user":"captain","resources":{"crystal":500}}]),
    )
    .await;
    control(&c, "advance").await;
    assert!(log(&c).await["supplies"][0]["cargo"].is_null());
    control(&c, "stop").await;
    assert_eq!(order(&c, first, false, due).await, Some(due));
    assert_eq!(order(&c, first, true, due).await, None);
    c.store
        .opening_rehearse(c.b.universe.0, c.b.epoch.0, due)
        .await
        .unwrap();
    control(&c, "advance").await;
    assert!(log(&c).await["supplies"][0]["at"].is_null());
    control(&c, "resume").await;
    for _ in 0..2 {
        control(&c, "advance").await;
    }
    let landed = log(&c).await;
    assert_eq!(landed["supplies"][0]["cargo"]["crystal"], 19500);
    let retry = order(&c, Uuid::new_v4(), true, due).await.unwrap();
    assert_eq!(order(&c, Uuid::new_v4(), true, due).await, None);
    c.store
        .opening_rehearse(c.b.universe.0, c.b.epoch.0, retry)
        .await
        .unwrap();
    control(&c, "advance").await;
    assert_eq!(log(&c).await["supplies"][1]["cargo"]["crystal"], 0);
    let end = 1_799_006_400_000;
    assert_eq!(order(&c, first, false, end).await, Some(due));
    assert_eq!(order(&c, Uuid::new_v4(), false, end).await, None);
    assert_eq!(log(&c).await["supplies"].as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn mobilization_requotes_an_existing_factory_and_never_overfills_the_last_field() {
    let c = opening_wave().await;
    control(&c, "schedule").await;
    let stale = install(&log(&c).await["yards"][0]);
    patch(
        &c,
        json!([{"op":"give","user":"captain","planet":"1:40:8",
        "buildings":{"NaniteFactory":1},"ships":{"SmallCargo":1}}]),
    )
    .await;
    assert!(c.store.opening_salvage(c.b, stale).await.is_err());
    sqlx::query("UPDATE bodies SET fields=(SELECT sum(level) FROM building_levels WHERE body=$1) WHERE id=$1")
        .bind(c.home.0).execute(&c.pool).await.unwrap();
    let full = log(&c).await;
    assert_eq!(full["yards"][0]["fields"], 0);
    assert!(
        c.store
            .opening_salvage(c.b, install(&full["yards"][0]))
            .await
            .is_err()
    );
    sqlx::query("UPDATE bodies SET fields=fields+1 WHERE id=$1")
        .bind(c.home.0)
        .execute(&c.pool)
        .await
        .unwrap();
    let yard = log(&c).await["yards"][0].clone();
    assert_eq!(yard["level"], 1);
    assert_eq!(yard["aid"]["metal"], 0);
    assert_eq!(yard["freight"], 5000);
    let before: i64 = sqlx::query_scalar("SELECT current_score_micro FROM players WHERE id=$1")
        .bind(c.b.player.0)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    c.store.opening_salvage(c.b, install(&yard)).await.unwrap();
    let after: i64 = sqlx::query_scalar("SELECT current_score_micro FROM players WHERE id=$1")
        .bind(c.b.player.0)
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(after - before, 3_200_000 * SCALE);
    let y = log(&c).await["yards"][0].clone();
    assert_eq!(y["level"], 2);
    assert_eq!(y["fields"], 0);
}

#[tokio::test]
async fn mobilization_production_window_preserves_earlier_starts_and_holds() {
    let (store, pool) = fresh().await;
    // Use the designated universe on the disposable database to take the real scope guard.
    let u = Uuid::from_u128(0xd0cc49155e594b1ba223df1e2048ef18);
    store
        .create_universe(&UniverseCreate {
            universe: UniverseId(u),
            immutable: UniverseImmutable {
                galaxies: 1,
                systems_per_galaxy: 100,
                ..Default::default()
            },
            policy: UniversePolicy::default(),
        })
        .await
        .unwrap();
    let e: Uuid =
        sqlx::query_scalar("UPDATE universes SET development=false WHERE id=$1 RETURNING epoch")
            .bind(u)
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("INSERT INTO s001_opening VALUES ($1,$2,1,2,3,4,NULL)")
        .bind(u)
        .bind(e)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO s001_salvage VALUES ($1,$2,5)")
        .bind(u)
        .bind(e)
        .execute(&pool)
        .await
        .unwrap();
    let schedule = |ms, k| store.mobilization_control(u, e, "schedule", Some(ms), Some(k));
    let first = 1_797_638_400_000;
    let launch = 1_799_006_400_000;
    for invalid in [first - 1, launch, launch + 1] {
        let error = schedule(invalid, 10).await.unwrap_err();
        assert!(error.to_string().contains("start must be"), "{error}");
    }
    for at in [first, 1_797_724_800_000, 1_798_000_000_000, launch - 1] {
        assert_eq!(schedule(at, 10).await.unwrap()["schedule"]["start_ms"], at);
        let held = store
            .mobilization_control(u, e, "stop", None, None)
            .await
            .unwrap();
        assert_eq!(held["schedule"]["stopped"], true);
        assert_eq!(
            schedule(at, 10).await.unwrap()["schedule"],
            held["schedule"]
        );
        assert!(schedule(at, 11).await.is_err());
        assert!(schedule(at + 1, 10).await.is_err());
        sqlx::query("DELETE FROM s001_mobilization WHERE universe=$1")
            .bind(u)
            .execute(&pool)
            .await
            .unwrap();
    }
}
