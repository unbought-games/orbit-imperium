use super::*;
use orbit_application::newspaper::next_press_time;

#[tokio::test]
async fn scheduler_rehearses_an_author_revision_and_prints_only_the_reviewed_order_once() {
    let n = Newsroom::new().await;
    let epoch: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
        .bind(n.u.0)
        .fetch_one(&n.db)
        .await
        .unwrap();
    let deadline = next_press_time(NOON);
    assert_eq!(deadline, 2 * DAY_MS + NOON_MS);
    assert_eq!(next_press_time(deadline), deadline + 3 * DAY_MS);
    assert_eq!(
        next_press_time(deadline + 3 * DAY_MS),
        deadline + 5 * DAY_MS
    );
    let start = deadline - 14_400_000;
    assert!(n.store.newsroom_tick(n.u, start).await.unwrap().is_none());
    let activation = json!({"epoch":epoch,"generation":Uuid::new_v4(),"first_deadline":deadline,"enabled":true,
        "publication":true,"art":false,"delivery":false,"intake":true,"contact_limit":2,
        "controls":{"charter":"house","editor":"editor","salvage":"vera","research":"research","community":"pip","diplomacy":"cass"}});
    n.store
        .configure_newsroom(n.u, activation, start)
        .await
        .unwrap();
    let tip = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Tip',$4,$5)",
    )
    .bind(tip)
    .bind(n.u.0)
    .bind(epoch)
    .bind(start)
    .bind(json!({"body":"The convoy came back empty."}))
    .execute(&n.db)
    .await
    .unwrap();
    let mut pip = Uuid::nil();
    let mut draft = Value::Null;
    let mut at = start;
    let mut revision = false;
    let mut signed = false;
    for _ in 0..45 {
        at += 1000;
        let Some(t) = n.store.newsroom_tick(n.u, at).await.unwrap() else {
            at = if at < deadline - 9_000_000 {
                deadline - 9_000_000
            } else if at < deadline - 7_200_000 {
                deadline - 7_200_000
            } else {
                at
            };
            continue;
        };
        let packet = n.store.press_handoff(&t, at).await.unwrap();
        match t.purpose.as_str() {
            "discover" => {
                if t.desk == "community" {
                    pip = t.staff
                }
                n.tool(
                    &t,
                    "research",
                    "dispatch",
                    json!({"question":"Trace the convoy"}),
                    at,
                )
                .await;
            }
            "research" => {
                assert_eq!(packet["assignment"], "Trace the convoy");
                assert!(packet.get("notebook").is_none());
                assert!(!orbit_storage_postgres::press_worker::permitted(
                    "research",
                    "propose_contact"
                ));
            }
            "pitch" => assert_eq!(packet["handoffs"].as_array().unwrap().len(), 2),
            "hear" => assert_eq!(packet["pitches"].as_object().unwrap().len(), 4),
            "assign" => {
                n.tool(&t,"commission","commission",json!({"staff":pip,"assignment":"What did the convoy bring home?","investigation":true}),at).await;
            }
            "investigate" | "contacts" => {}
            "write" => {
                assert!(n.store.newsroom_continuation(&t).await.unwrap().is_none());
                draft=n.tool(&t,"draft","file_story",json!({"section":"Dispatches","headline":"Home again","body":"The convoy came home.","sources":[{"kind":"Tip","id":tip}]}),at).await["filed"].clone();
            }
            "first_read" => {
                assert_eq!(packet["clean_copy"][0]["headline"], "Home again");
                assert!(packet.get("notebook").is_none());
                assert!(packet["clean_copy"][0].get("sources").is_none());
            }
            "proof" => {
                let copy = n.tool(&t, "read", "list_copy", json!({}), at).await;
                assert_eq!(copy[0]["revision"], if revision { 2 } else { 1 });
                n.tool(
                    &t,
                    "sign",
                    "select_for_edition",
                    json!({"articles":[draft]}),
                    at,
                )
                .await;
                if revision {
                    signed = true
                } else {
                    n.tool(
                        &t,
                        "return",
                        "return_copy",
                        json!({"id":draft,"assignment":"What was in the hold?"}),
                        at,
                    )
                    .await;
                }
            }
            "revise" => {
                assert_eq!(t.staff, pip);
                n.tool(
                    &t,
                    "rewrite",
                    "edit_copy",
                    json!({"id":draft,"revision":1,"body":"The convoy came home empty."}),
                    at,
                )
                .await;
                let approved: bool = sqlx::query_scalar(
                    "SELECT approval IS NOT NULL FROM press_production WHERE id=$1",
                )
                .bind(t.production)
                .fetch_one(&n.db)
                .await
                .unwrap();
                assert!(!approved);
                revision = true;
            }
            other => panic!("unexpected {other}"),
        }
        n.tool(
            &t,
            "save",
            "handoff",
            json!({"summary":"Check the convoy","evidence":"See tip"}),
            at,
        )
        .await;
        n.finish(&t).await;
        if signed {
            break;
        }
    }
    assert!(signed && revision);
    for _ in 0..2 {
        assert!(
            n.store
                .newsroom_tick(n.u, deadline)
                .await
                .unwrap()
                .is_none()
        )
    }
    let editions: Vec<Value> =
        sqlx::query_scalar("SELECT edition FROM press_editions WHERE universe=$1")
            .bind(n.u.0)
            .fetch_all(&n.db)
            .await
            .unwrap();
    assert_eq!(editions.len(), 1);
    assert_eq!(
        editions[0]["articles"][0]["body"],
        "The convoy came home empty."
    );
    assert!(!n.store.press_close_due(n.u, deadline).await.unwrap());
    assert!(
        n.store
            .newsroom_tick(n.u, deadline + 4 * DAY_MS)
            .await
            .unwrap()
            .is_none()
    );
    let messages: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM press_notices WHERE universe=$1 AND kind='Interview'",
    )
    .bind(n.u.0)
    .fetch_one(&n.db)
    .await
    .unwrap();
    assert_eq!(messages, 0);
}

#[tokio::test]
async fn uncapped_opening_still_meters_calls_then_serializes_the_last_allowance() {
    let n = Newsroom::new().await;
    let epoch: Uuid = sqlx::query_scalar("SELECT epoch FROM universes WHERE id=$1")
        .bind(n.u.0)
        .fetch_one(&n.db)
        .await
        .unwrap();
    let deadline = next_press_time(4_100_000_000_000);
    let start = deadline - 14_400_000;
    let mut activation = json!({"epoch":epoch,"generation":Uuid::new_v4(),"first_deadline":deadline,"enabled":true,
        "publication":false,"art":false,"delivery":false,"intake":true,"contact_limit":2,"uncapped_first":true,
        "controls":{"charter":"house","editor":"editor","salvage":"vera","research":"research","community":"pip","diplomacy":"cass"}});
    n.store
        .configure_newsroom(n.u, activation.clone(), start)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE press_activation SET issue_micros=1500000,review_micros=0 WHERE universe=$1",
    )
    .bind(n.u.0)
    .execute(&n.db)
    .await
    .unwrap();
    let request = json!({"prompt":"test"});
    let model = "gpt-6.3-astra";
    let one = n.store.newsroom_tick(n.u, start).await.unwrap().unwrap();
    let two = n.store.newsroom_tick(n.u, start).await.unwrap().unwrap();
    let r1 = n.store.reserve_round(&one, model, &request).await.unwrap();
    let r2 = n.store.reserve_round(&two, model, &request).await.unwrap();
    for id in [r1, r2] {
        n.store
            .settle_round(
                id,
                &json!({"outcome":"complete","usage":{"input_tokens":100,"output_tokens":10}}),
            )
            .await
            .unwrap();
        assert!(
            n.store
                .settle_round(id, &json!({"outcome":"complete"}))
                .await
                .is_err()
        );
    }
    assert_eq!(
        n.store.newsroom_status(n.u).await.unwrap()["latest"]["estimated_micros"],
        2400
    );
    let next = next_press_time(deadline) - 14_400_000;
    // A missed close is recorded once with no backlog.
    assert!(n.store.newsroom_tick(n.u, next).await.unwrap().is_none());
    let t1 = n.store.newsroom_tick(n.u, next).await.unwrap().unwrap();
    let t2 = n.store.newsroom_tick(n.u, next).await.unwrap().unwrap();
    let (a, b) = tokio::join!(
        n.store.reserve_round(&t1, model, &request),
        n.store.reserve_round(&t2, model, &request)
    );
    assert_ne!(a.is_ok(), b.is_ok());
    let winner = a.or(b).unwrap();
    n.store
        .settle_round(winner, &json!({"outcome":"quota"}))
        .await
        .unwrap();
    assert_eq!(
        n.store.newsroom_status(n.u).await.unwrap()["activation"]["paused"],
        "quota"
    );
    assert!(n.store.newsroom_tick(n.u, next).await.unwrap().is_none());
    activation["enabled"] = json!(false);
    n.store
        .configure_newsroom(n.u, activation, next)
        .await
        .unwrap();
    assert!(n.store.renew_round(t1.token).await.is_err());
    assert!(n.store.newsroom_tick(n.u, next).await.unwrap().is_none());
}
