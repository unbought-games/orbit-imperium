use orbit_application::{Epoch, PublicFeed, ScenarioMode, StoreError, UniverseId, WorldScenario};
use orbit_engine::Coordinates;
use orbit_storage_postgres::{PgStore, PoolLimits, press_evidence::PressEvidenceQuery};
use serde_json::json;
use uuid::Uuid;

async fn setup() -> (PgStore, sqlx::PgPool, UniverseId, Epoch) {
    let url = std::env::var("TEST_DATABASE_URL").expect("use make _db-press_evidence");
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    store.set_test_time(1_790_000_000_000).await.unwrap();
    let universe = UniverseId(Uuid::new_v4());
    let doc: WorldScenario = serde_json::from_value(json!({
        "version": 1,
        "edits": [{"op":"add-bot","user":format!("press-{}", &universe.to_string()[..8]),"planet":"1:1:8"}]
    })).unwrap();
    store
        .apply_world_scenario(universe, &doc, ScenarioMode::Create, Uuid::new_v4())
        .await
        .unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let e = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
        .bind(universe.0)
        .fetch_one(&pool)
        .await
        .unwrap();
    (store.with_newspaper_enabled(true), pool, universe, Epoch(e))
}

#[tokio::test]
async fn public_field_history_survives_an_eight_second_disappearance_and_replay() {
    let (store, _, u, e) = setup().await;
    let coord = Coordinates {
        galaxy: 1,
        system: 1,
        position: 7,
    };
    let make_debris = |metal: i64| -> WorldScenario {
        serde_json::from_value(json!({"version":1,"edits":[{"op":"debris","planet":"1:1:7","resources":{"metal":metal}}]})).unwrap()
    };
    let at = 1_790_000_000_100;
    store.set_test_time(at).await.unwrap();
    let op = Uuid::new_v4();
    for _ in 0..2 {
        store
            .apply_world_scenario(u, &make_debris(300), ScenarioMode::Patch, op)
            .await
            .unwrap();
    }
    let q = PressEvidenceQuery {
        coordinates: Some(coord),
        ..Default::default()
    };
    let current = store
        .look_up_universe(
            u,
            e,
            &PressEvidenceQuery {
                kind: Some("debris".into()),
                ..q.clone()
            },
        )
        .await
        .unwrap();
    assert_eq!(current.results.len(), 1);
    assert_eq!(current.results[0].facts["field"]["metal"], "300");
    store.set_test_time(at + 8000).await.unwrap();
    store
        .apply_world_scenario(u, &make_debris(299), ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    store
        .apply_world_scenario(u, &make_debris(16), ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    assert!(
        store
            .look_up_universe(
                u,
                e,
                &PressEvidenceQuery {
                    kind: Some("debris".into()),
                    ..q.clone()
                }
            )
            .await
            .unwrap()
            .results
            .is_empty()
    );
    // Intermediate edits in one transaction never appeared in the public Galaxy.
    let mut transient = make_debris(5000);
    transient.edits.extend(make_debris(4).edits);
    store
        .apply_world_scenario(u, &transient, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let page = store.search_observations(u, e, &q).await.unwrap();
    assert_eq!(page.results.len(), 2);
    let (last, first) = (&page.results[0], &page.results[1]);
    assert_eq!(
        (&*first.kind, &*last.kind),
        ("debris_appeared", "debris_disappeared")
    );
    assert_eq!(last.observed_at - first.observed_at, 8000);
    assert!(last.facts["after"].is_null());
    assert_eq!(last.facts["before"], first.facts["after"]);
    assert!(last.facts.get("player").is_none());
    // Reporters use ordinary language and canonical locations in the newsroom.
    for search in [
        PressEvidenceQuery {
            kind: Some("Harvest".into()),
            ..q.clone()
        },
        PressEvidenceQuery {
            query: Some("salvage".into()),
            ..q.clone()
        },
        PressEvidenceQuery {
            query: Some("1:1:7".into()),
            ..q.clone()
        },
    ] {
        let matches = store.search_observations(u, e, &search).await.unwrap();
        assert_eq!(
            matches.results.iter().map(|row| row.id).collect::<Vec<_>>(),
            [last.id, first.id]
        );
    }
    let first_page = store
        .search_observations(
            u,
            e,
            &PressEvidenceQuery {
                limit: Some(1),
                ..q.clone()
            },
        )
        .await
        .unwrap();
    let second = store
        .search_observations(
            u,
            e,
            &PressEvidenceQuery {
                after: first_page.next,
                ..q.clone()
            },
        )
        .await
        .unwrap();
    assert_eq!(second.results[0].id, first.id);
    assert_eq!(
        store
            .search_observations(
                u,
                e,
                &PressEvidenceQuery {
                    id: Some(last.id),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .results[0]
            .facts,
        last.facts
    );
    assert!(matches!(
        store
            .search_observations(u, Epoch(Uuid::new_v4()), &q)
            .await,
        Err(StoreError::EpochChanged)
    ));
}

#[tokio::test]
async fn only_published_campaign_evidence_enters_the_worker_archive() {
    let (store, pool, u, e) = setup().await;
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let worker = PgStore::connect_with_limits(
        &url,
        PoolLimits {
            control: 2,
            reads: 0,
            worker: 1,
            admission: 0,
            refresh: 0,
        },
    )
    .await
    .unwrap()
    .with_newspaper_enabled(true);
    let q = PressEvidenceQuery {
        kind: Some("campaign_reveal".into()),
        ..Default::default()
    };
    assert!(
        !worker
            .look_up_universe(
                u,
                e,
                &PressEvidenceQuery {
                    kind: Some("universe".into()),
                    ..Default::default()
                }
            )
            .await
            .unwrap()
            .results
            .is_empty()
    );
    let at = 1_790_000_000_000;
    let winner: Uuid =
        sqlx::query_scalar("SELECT player FROM universe_memberships WHERE universe=$1 LIMIT 1")
            .bind(u.0)
            .fetch_one(&pool)
            .await
            .unwrap();
    let mut tx = pool.begin().await.unwrap();
    orbit_storage_postgres::record_campaign_result(
        &mut tx,
        u,
        e,
        Uuid::new_v4(),
        at,
        "Victory",
        &[orbit_engine::PlayerId(winner)],
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(
        worker
            .search_observations(u, e, &q)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    assert!(
        store
            .claim_publication(u, PublicFeed::Players)
            .await
            .unwrap()
            .is_none()
    );
    let t = PublicFeed::Players.next_boundary(at);
    store.set_test_time(t).await.unwrap();
    let publish = || async {
        let claim = store
            .claim_publication(u, PublicFeed::Players)
            .await
            .unwrap()
            .unwrap();
        let obs = store.sample_publication(&claim).await.unwrap();
        store.commit_publication(&claim, &obs).await.unwrap();
    };
    publish().await;
    assert!(
        worker
            .search_observations(u, e, &q)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    let mut tx = pool.begin().await.unwrap();
    orbit_storage_postgres::record_campaign_closure(&mut tx, u, e, t)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    store
        .set_test_time(PublicFeed::Players.next_boundary(t))
        .await
        .unwrap();
    publish().await;
    let rows = worker.search_observations(u, e, &q).await.unwrap().results;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].facts, json!({"closed_at":t,"outcome":"Victory"}));
    assert!(matches!(
        worker
            .with_newspaper_enabled(false)
            .search_observations(u, e, &q)
            .await,
        Err(StoreError::NotFound)
    ));
}

#[tokio::test]
async fn committed_completions_are_anonymous_and_public_standings_keep_their_baseline() {
    let (store, pool, u, e) = setup().await;
    let start = 1_790_000_000_000;
    assert!(
        store
            .claim_publication(u, PublicFeed::Players)
            .await
            .unwrap()
            .is_none()
    );
    let sample = PublicFeed::Players.next_boundary(start);
    store.set_test_time(sample).await.unwrap();
    async fn publish(store: &PgStore, u: UniverseId) {
        let claim = store
            .claim_publication(u, PublicFeed::Players)
            .await
            .unwrap()
            .unwrap();
        let observation = store.sample_publication(&claim).await.unwrap();
        store
            .commit_publication(&claim, &observation)
            .await
            .unwrap();
    }
    publish(&store, u).await;
    let doc: WorldScenario = serde_json::from_value(json!({"version":1,"edits":[
        {"op":"queue","planet":"1:1:8","ships":{"lightfighter":2},"arrives_in":"1s"},
        {"op":"queue","planet":"1:1:8","buildings":{"roboticsfactory":1},"arrives_in":"1s"}
    ]}))
    .unwrap();
    store
        .apply_world_scenario(u, &doc, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let firsts = PressEvidenceQuery {
        query: Some("First completion".into()),
        ..Default::default()
    };
    assert!(
        store
            .search_observations(u, e, &firsts)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    store.set_test_time(sample + 8000).await.unwrap();
    // An ordinary worker settles all due units before the next world edit.
    let noop: WorldScenario = serde_json::from_value(
        json!({"version":1,"edits":[{"op":"debris","planet":"1:1:4","resources":{"metal":1}}]}),
    )
    .unwrap();
    store
        .apply_world_scenario(u, &noop, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let results = store
        .search_observations(u, e, &firsts)
        .await
        .unwrap()
        .results;
    assert_eq!(results.len(), 2);
    assert!(results.iter().any(|r| r.facts["ship"] == "LightFighter"));
    assert!(
        results
            .iter()
            .any(|r| r.facts["building"] == "RoboticsFactory" && r.facts["level"] == 1)
    );
    assert!(
        results
            .iter()
            .all(|r| r.facts.get("player").is_none() && r.facts.get("coordinates").is_none())
    );
    store
        .set_test_time(PublicFeed::Players.next_boundary(sample))
        .await
        .unwrap();
    publish(&store, u).await;
    let query = PressEvidenceQuery {
        kind: Some("player_standing".into()),
        ..Default::default()
    };
    let standings = store
        .search_observations(u, e, &query)
        .await
        .unwrap()
        .results;
    assert_eq!(standings.len(), 1);
    assert_eq!(standings[0].facts["baseline_at"], sample);
    let points = |s: &serde_json::Value| s.as_str().unwrap().parse::<u64>().unwrap();
    assert!(points(&standings[0].facts["points"]) > points(&standings[0].facts["previous_points"]));
    let player = sqlx::query_scalar("SELECT player FROM universe_memberships WHERE universe=$1")
        .bind(u.0)
        .fetch_one(&pool)
        .await
        .unwrap();
    let homes = store
        .look_up_universe(
            u,
            e,
            &PressEvidenceQuery {
                player: Some(player),
                kind: Some("planet".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(homes.results.len(), 1);
    assert_eq!(homes.results[0].facts["coordinates"]["position"], 8);
    assert!(homes.results[0].facts.get("levels").is_none());
    assert!(homes.results[0].facts.get("resources").is_none());
    // Inactivity is a public age band, sampled from the same snapshot as the standings.
    store.set_test_time(start + 7 * 86_400_000).await.unwrap();
    assert!(store.capture_ranking_snapshot(u).await.unwrap());
    assert!(!store.capture_ranking_snapshot(u).await.unwrap());
    let inactive = store
        .search_observations(
            u,
            e,
            &PressEvidenceQuery {
                kind: Some("first_inactive".into()),
                ..Default::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(inactive.results.len(), 1);
    assert_eq!(inactive.results[0].facts["inactive_for_at_least_days"], 7);
    assert!(inactive.results[0].facts.get("player").is_none());
}

#[tokio::test]
async fn a_settled_raid_enters_only_the_completed_day_anonymous_battle_totals() {
    let (store, pool, u, e) = setup().await;
    let attacker:String=sqlx::query_scalar("SELECT a.name FROM accounts a JOIN universe_memberships m ON m.account=a.id WHERE m.universe=$1")
        .bind(u.0).fetch_one(&pool).await.unwrap();
    let defender = format!("other-{}", &u.to_string()[..8]);
    let setup:WorldScenario=serde_json::from_value(json!({"version":1,"edits":[
        {"op":"add-bot","user":defender,"planet":"1:2:8"},
        {"op":"alliance","user":attacker,"name":"First Side","text":"ABX"},
        {"op":"alliance","user":defender,"name":"Second Side","text":"DEF"},
        {"op":"set","user":attacker,"planet":"1:1:8","ships":{"lightfighter":10},"resources":{"deuterium":10000},"research":{"combustiondrive":6}},
        {"op":"set","user":defender,"planet":"1:2:8","resources":{"metal":10000}},
        {"op":"attack","from":"1:1:8","planet":"1:2:8","ships":{"lightfighter":10},"arrives_in":"1s"}
    ]})).unwrap();
    store
        .apply_world_scenario(u, &setup, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let start = 1_790_000_000_000;
    store.set_test_time(start + 1500).await.unwrap();
    let noop: WorldScenario = serde_json::from_value(
        json!({"version":1,"edits":[{"op":"debris","planet":"1:1:4","resources":{"metal":1}}]}),
    )
    .unwrap();
    store
        .apply_world_scenario(u, &noop, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let q = PressEvidenceQuery {
        kind: Some("combat_totals".into()),
        ..Default::default()
    };
    assert!(
        store
            .search_observations(u, e, &q)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    assert!(
        store
            .claim_publication(u, PublicFeed::Players)
            .await
            .unwrap()
            .is_none()
    );
    let end = PublicFeed::Planets.next_boundary(start);
    store.set_test_time(end).await.unwrap();
    let claim = store
        .claim_publication(u, PublicFeed::Players)
        .await
        .unwrap()
        .unwrap();
    let obs = store.sample_publication(&claim).await.unwrap();
    store.commit_publication(&claim, &obs).await.unwrap();
    let totals = store.search_observations(u, e, &q).await.unwrap();
    assert_eq!(totals.results.len(), 1);
    assert_eq!(
        totals.results[0].facts,
        json!({"from_ms":end-86_400_000,"until_ms":end,
        "battles":1,"successful_raids":1,"opposing_alliance_battles":1})
    );
}

#[tokio::test]
async fn public_reveal_citations_require_the_release_to_commit_and_are_retry_stable() {
    use orbit_storage_postgres::press_evidence::PublicCampaignReveal;
    let (store, pool, u, e) = setup().await;
    let id = Uuid::new_v4();
    let at = 1_790_000_000_000;
    let reveal = |ts, text| PublicCampaignReveal {
        publication: id,
        revealed_at: ts,
        title: "Signal",
        text,
    };
    let q = PressEvidenceQuery {
        kind: Some("campaign_reveal".into()),
        ..Default::default()
    };
    let mut tx = pool.begin().await.unwrap();
    assert!(matches!(
        store
            .record_public_campaign_reveal(&mut tx, u, e, reveal(at + 1, "Future"))
            .await,
        Err(StoreError::Conflict)
    ));
    store
        .record_public_campaign_reveal(&mut tx, u, e, reveal(at, "Signal received"))
        .await
        .unwrap();
    assert!(
        store
            .search_observations(u, e, &q)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    tx.rollback().await.unwrap();
    assert!(
        store
            .search_observations(u, e, &q)
            .await
            .unwrap()
            .results
            .is_empty()
    );
    for _ in 0..2 {
        let mut tx = pool.begin().await.unwrap();
        store
            .record_public_campaign_reveal(&mut tx, u, e, reveal(at, "Signal received"))
            .await
            .unwrap();
        tx.commit().await.unwrap();
    }
    let revealed = store.search_observations(u, e, &q).await.unwrap();
    assert_eq!(revealed.results.len(), 1);
    assert_eq!(
        revealed.results[0].facts,
        json!({"title":"Signal","text":"Signal received"})
    );
    let mut tx = pool.begin().await.unwrap();
    assert!(matches!(
        store
            .record_public_campaign_reveal(&mut tx, u, e, reveal(at, "Altered"))
            .await,
        Err(StoreError::Conflict)
    ));
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn frozen_release_only_expands_for_one_signed_battle_and_its_linked_flights() {
    let (store, pool, u, e) = setup().await;
    let deadline = 1_790_424_000_000_i64; // Saturday noon UTC
    let now = deadline - 4 * 3_600_000;
    let cutoff = deadline - 172_800_000;
    store.set_test_time(now).await.unwrap();
    let player: Uuid = sqlx::query_scalar("SELECT id FROM players WHERE universe=$1")
        .bind(u.0)
        .fetch_one(&pool)
        .await
        .unwrap();
    let coords = json!({"galaxy":1,"system":4,"position":9});
    let flight = Uuid::new_v4();
    sqlx::query("INSERT INTO mission_fleets(universe,id,owner,data) VALUES($1,$2,$3,$4)")
        .bind(u.0)
        .bind(flight)
        .bind(player)
        .bind(json!({"leg":"Returned","launched_at":cutoff,
            "intent":{"mission":"Attack","ships":[{"ship_type":"Cruiser","count":"12"}]},
            "destination_coordinates":coords,"due_at":now,"ships":[],"cargo":{"metal":"99"}}))
        .execute(&pool)
        .await
        .unwrap();
    let battle = cutoff + 1;
    for (at, kind, linked, target) in [
        (battle, "Combat", Some(flight), coords.clone()),
        (battle + 100, "Returned", Some(flight), json!(null)),
        (
            battle + 200,
            "Combat",
            None,
            json!({"galaxy":1,"system":4,"position":7}),
        ),
        (now + 100, "Combat", None, coords.clone()),
    ] {
        sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data)
            VALUES($1,gen_random_uuid(),gen_random_uuid(),$2,$3,$4)")
            .bind(u.0).bind(kind).bind(at).bind(json!({"fleet":linked,"payloads":{(player.to_string()):{
                "kind":kind,"target":target,"participants":[{"owner":player}],"return_at":now+500}}}))
            .execute(&pool).await.unwrap();
    }
    for (key, observed, recorded) in [("on time", cutoff, cutoff), ("late", cutoff, cutoff + 1)] {
        sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
            VALUES($1,$2,$3,'press_fixture','test',$4,$5,'{}')")
            .bind(u.0).bind(e.0).bind(key).bind(observed).bind(recorded).execute(&pool).await.unwrap();
    }
    store.configure_newsroom(u,json!({"epoch":e.0,"generation":Uuid::new_v4(),"first_deadline":deadline,
        "intake":true,"enabled":true,"delivery":false,"publication":false,"art":false,"contact_limit":2,
        "controls":{"charter":"test","research":"test","editor":"test","salvage":"test","community":"test","diplomacy":"test"}}),now)
        .await.unwrap();
    let turn = store.newsroom_tick(u, now).await.unwrap().unwrap();
    // A backdated row committed after open was never in the pinned wire.
    sqlx::query("INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
            VALUES($1,$2,'backdated','press_fixture','test',$3,$3,'{}')")
            .bind(u.0).bind(e.0).bind(cutoff).execute(&pool).await.unwrap();
    let wire = store
        .press_worker_tool(
            &turn,
            "public",
            "search_observations",
            &json!({"kind":"press_fixture"}),
            now,
        )
        .await
        .unwrap();
    assert_eq!(wire["results"].as_array().unwrap().len(), 1);
    assert_eq!(wire["sampled_at"], cutoff);
    assert!(
        store
            .press_worker_tool(&turn, "live", "look_up_universe", &json!({}), now)
            .await
            .is_err()
    );
    let query = json!({"sql":"SELECT kind, at_ms, facts->>'mission', facts->>'return_at', tip FROM events ORDER BY at_ms,kind",
        "kinds":["Launch","Combat","Returned","press_fixture"]});
    let before = store
        .press_worker_tool(&turn, "before", "query_history", &query, now)
        .await
        .unwrap();
    assert_eq!(
        before["recent_gaps_in_hourly_player_samples"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        before["query"]["rows"],
        json!([
            ["Launch", cutoff, "Attack", null, null],
            ["press_fixture", cutoff, null, null, null]
        ])
    );
    let mut tip = Uuid::nil();
    for (i, attribution) in ["Anonymous", "Signed"].into_iter().enumerate() {
        tip = Uuid::new_v4();
        let at = now + i as i64 + 1;
        store.set_test_time(at).await.unwrap();
        sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Tip',$4,$5)")
            .bind(tip).bind(u.0).bind(e.0).bind(at).bind(json!({"attribution":attribution,
                "author":if i==0 {json!(null)} else {json!({"player":player})},
                "attachment":{"observed_at":battle,"payload":{"kind":"Combat","target":coords}}}))
            .execute(&pool).await.unwrap();
        sqlx::query("INSERT INTO press_source_identities(source,account,player) VALUES($1,gen_random_uuid(),$2)")
            .bind(tip).bind(player).execute(&pool).await.unwrap();
        let result = store
            .press_worker_tool(&turn, attribution, "query_history", &query, at)
            .await
            .unwrap();
        if i == 0 {
            assert_eq!(result, before)
        } else {
            assert_eq!(
                result["query"]["rows"],
                json!([
                    ["Launch", cutoff, "Attack", null, null],
                    ["press_fixture", cutoff, null, null, null],
                    ["Combat", battle, null, null, tip],
                    ["Returned", battle + 100, null, null, tip]
                ])
            );
        }
    }
    // The first tool call remains pinned to the state before the signed tip.
    assert_eq!(
        store
            .press_worker_tool(&turn, "before", "query_history", &query, now + 2)
            .await
            .unwrap(),
        before
    );
    sqlx::query("UPDATE press_records SET revision=revision+1 WHERE id=$1")
        .bind(tip)
        .execute(&pool)
        .await
        .unwrap();
    let revoked = store
        .press_worker_tool(&turn, "revoked", "query_history", &query, now + 2)
        .await
        .unwrap();
    assert_eq!(revoked["query"]["rows"], before["query"]["rows"]);
}
