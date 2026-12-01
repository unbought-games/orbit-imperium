use super::*;
use serde_json::Value;

#[tokio::test]
async fn late_reader_mail_survives_the_clock_and_requires_a_check_on_the_edited_proof() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url)
        .await
        .unwrap()
        .with_newspaper_enabled(true);
    store.migrate().await.unwrap();
    let db = sqlx::PgPool::connect(&url).await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| orbit_storage_postgres::MvpAccount {
        name: format!("reader-feedback-{u}-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 0, &accounts, &[48; 32])
        .await
        .unwrap();
    let noon = NOON_MS + DAY_MS;
    let morning = noon - 3_600_000;
    store.press_schedule(u, morning).await.unwrap();
    let (epoch, reporter): (Uuid, Uuid) =
        sqlx::query_as("SELECT epoch,id FROM press_staff WHERE universe=$1 AND desk='salvage'")
            .bind(u.0)
            .fetch_one(&db)
            .await
            .unwrap();
    let clipping = Uuid::new_v4();
    let player = Uuid::new_v4();
    sqlx::query("INSERT INTO press_records (id,universe,epoch,kind,at_ms,data,credited_staff) VALUES($1,$2,$3,'Clipping',$4,$5,$6)")
        .bind(clipping).bind(u.0).bind(epoch).bind(morning-1)
        .bind(json!({"article":{"headline":"The first cruiser","byline":"Vera Wake","body":"The ledger logged a ship."}})).bind(reporter).execute(&db).await.unwrap();
    sqlx::query("INSERT INTO press_article_votes(universe,epoch,clipping,player,vote,at_ms) VALUES($1,$2,$3,$4,'Down',$5)")
        .bind(u.0).bind(epoch).bind(clipping).bind(player).bind(morning).execute(&db).await.unwrap();
    store.press_schedule(u, morning).await.unwrap();
    let brief = store.press_claim(u, morning).await.unwrap().unwrap();
    assert_eq!(brief.purpose, "brief");
    let handoff = store.press_handoff(&brief, morning).await.unwrap();
    assert_eq!(handoff["reader_response"]["article_votes"][0]["down"], 1);
    assert!(!handoff.to_string().contains(&player.to_string()));
    store.press_worker_tool(&brief,"assign","set_brief",&json!({"brief":"Cover the cruiser.","assignments":{"salvage":"Check the ships.","community":"Check the ads.","diplomacy":"Check the alliance."}}),morning).await.unwrap();
    store
        .press_checkpoint(brief.token, &json!([]), None, true)
        .await
        .unwrap();
    let mut filed = Vec::new();
    let mut salvage = Value::Null;
    for _ in 0..3 {
        let t = store.press_claim(u, morning).await.unwrap().unwrap();
        let draft = json!({"section":t.desk,"headline":format!("{} checks the news", t.byline),"body":"A cruiser appeared.","sources":[{"kind":"Clipping","id":clipping}],"quotes":[]});
        let id = store
            .press_worker_tool(&t, "file", "file_story", &draft, morning)
            .await
            .unwrap()["filed"]
            .clone();
        if t.desk == "salvage" {
            salvage = id.clone();
        }
        filed.push(id);
        store
            .press_checkpoint(t.token, &json!([]), None, true)
            .await
            .unwrap();
    }
    let mut mail = Vec::new();
    for (i, body) in [
        "Tell me what the ship can do.",
        "Check those numbers.",
        "Good joke.",
        "I hate this.",
        "An older unresolved letter.",
    ]
    .iter()
    .enumerate()
    {
        let letter:Uuid=sqlx::query_scalar("INSERT INTO press_reader_letters(universe,epoch,clipping,body,may_print,at_ms) VALUES($1,$2,$3,$4,$5,$6) RETURNING id")
            .bind(u.0).bind(epoch).bind(clipping).bind(body).bind(i==2).bind(morning+1+i as i64).fetch_one(&db).await.unwrap();
        mail.push(letter);
    }
    let proof_time = noon - 60_000;
    store.press_schedule(u, proof_time).await.unwrap();
    let intake = store.press_claim(u, proof_time).await.unwrap().unwrap();
    assert_eq!(intake.purpose, "feedback");
    let h = store.press_handoff(&intake, proof_time).await.unwrap();
    let batch = h["reader_response"]["letters"].as_array().unwrap();
    assert_eq!(batch.len(), 4);
    assert_eq!(batch[0]["id"], json!(mail[0]));
    assert_eq!(batch[3]["id"], json!(mail[3]));
    assert!(batch[0]["signed_by"].is_null());
    assert!(store.press_claim(u, proof_time).await.unwrap().is_none());
    let instruction = "Lead with the matchup that matters for the pilot.";
    let review = json!({"decisions":[
        {"letter":mail[0],"disposition":"desk","instruction":instruction,"reason":"Readers could not see the stakes."},
        {"letter":mail[1],"disposition":"investigate","reason":"Verify the stated quantity."},
        {"letter":mail[2],"disposition":"file","reason":"One reader enjoyed the gag."},
        {"letter":mail[3],"disposition":"file","reason":"An opinion without a specific objection."}
    ]});
    let receipt = store
        .press_worker_tool(
            &intake,
            "review",
            "review_reader_letters",
            &review,
            proof_time,
        )
        .await
        .unwrap();
    assert_eq!(
        store
            .press_worker_tool(
                &intake,
                "review",
                "review_reader_letters",
                &review,
                proof_time
            )
            .await
            .unwrap(),
        receipt
    );
    let lesson = receipt["recorded"][0]["lesson"].clone();
    let dispute = receipt["recorded"][1]["dispute"].as_str().unwrap();
    let fact_claim: String =
        sqlx::query_scalar("SELECT data->>'body' FROM press_records WHERE id=$1")
            .bind(Uuid::parse_str(dispute).unwrap())
            .fetch_one(&db)
            .await
            .unwrap();
    assert!(!fact_claim.contains("Check those numbers"));
    store
        .press_checkpoint(intake.token, &json!([]), None, true)
        .await
        .unwrap();
    store.press_schedule(u, proof_time).await.unwrap();
    // The late factual referral wakes a reporter; it is a lead, not a printed correction.
    let mut t = store.press_claim(u, proof_time).await.unwrap().unwrap();
    if t.purpose == "followup" {
        store
            .press_finish_unfiled(&t, &json!([]), proof_time)
            .await
            .unwrap();
        store.press_schedule(u, proof_time).await.unwrap();
        t = store.press_claim(u, proof_time).await.unwrap().unwrap();
    }
    assert_eq!(t.purpose, "edit");
    let proof = store
        .press_worker_tool(&t, "proof", "list_copy", &json!({}), proof_time)
        .await
        .unwrap();
    let row = proof
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == salvage)
        .unwrap();
    assert_eq!(row["standing_guidance"][0]["instruction"], instruction);
    let origin = store
        .press_worker_tool(
            &t,
            "read-origin",
            "read_reader_response",
            &json!({"letter":mail[0]}),
            proof_time,
        )
        .await
        .unwrap();
    assert_eq!(origin["decision"]["lesson"], lesson);
    assert_eq!(origin["body"], "Tell me what the ship can do.");
    assert!(origin["signed_by"].is_null());
    assert!(matches!(
        store
            .press_worker_tool(
                &t,
                "unchecked",
                "select_for_edition",
                &json!({"articles":filed}),
                proof_time
            )
            .await,
        Err(StoreError::PressFiling(_))
    ));
    let edited=store.press_worker_tool(&t,"polish","edit_copy",&json!({"id":salvage,"revision":1,"body":"Cruisers can chew through a light fighter screen."}),proof_time).await.unwrap();
    assert_eq!(edited["revision"], 2);
    let mut selection = json!({"articles":filed,"checks":[{"copy":salvage,"lessons":[lesson],"revision":1,"assessment":"Opening names the light fighters at risk."}]});
    assert!(matches!(
        store
            .press_worker_tool(&t, "stale", "select_for_edition", &selection, proof_time)
            .await,
        Err(StoreError::PressFiling(_))
    ));
    selection["checks"][0]["revision"] = json!(2);
    store
        .press_worker_tool(&t, "checked", "select_for_edition", &selection, proof_time)
        .await
        .unwrap();
    store
        .press_checkpoint(t.token, &json!([]), None, true)
        .await
        .unwrap();
    store.press_schedule(u, noon).await.unwrap();
    let publish = store.press_claim(u, noon).await.unwrap().unwrap();
    store.press_print(&publish, noon).await.unwrap();

    // Removing completed run transcripts cannot reopen processed mail or erase
    // the durable proof. The next day's handoffs below use only retained state.
    sqlx::query("DELETE FROM press_turns WHERE production=$1")
        .bind(publish.production)
        .execute(&db)
        .await
        .unwrap();
    let assessment: String = sqlx::query_scalar(
        "SELECT assessment FROM press_feedback_proofs WHERE turn_id=$1 AND revision=2 AND deadline=$2",
    ).bind(t.id).bind(noon).fetch_one(&db).await.unwrap();
    assert_eq!(assessment, "Opening names the light fighters at risk.");

    let next = noon + DAY_MS - 3_600_000;
    store.press_schedule(u, next).await.unwrap();
    let pending = store.press_claim(u, next).await.unwrap().unwrap();
    assert_eq!(pending.purpose, "feedback");
    let h = store.press_handoff(&pending, next).await.unwrap();
    assert_eq!(h["reader_response"]["letters"][0]["id"], json!(mail[4]));
    assert_eq!(h["reader_response"]["letters"].as_array().unwrap().len(), 1);
    assert_eq!(
        h["reader_response"]["standing_guidance"][0]["instruction"],
        instruction
    );
    // Only a successful editorial decision acknowledges a letter.
    store
        .press_finish_unfiled(&pending, &json!([]), next)
        .await
        .unwrap();
    let written: i64 =
        sqlx::query_scalar("SELECT count(*) FROM press_feedback_decisions WHERE letter=$1")
            .bind(mail[4])
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(written, 0);
    let meeting = store.press_claim(u, next).await.unwrap().unwrap();
    store
        .press_finish_unfiled(&meeting, &json!([]), next)
        .await
        .unwrap();
    for _ in 0..3 {
        let writer = store.press_claim(u, next).await.unwrap().unwrap();
        let h = store.press_handoff(&writer, next).await.unwrap();
        if writer.desk == "salvage" {
            assert_eq!(
                h["reader_response"]["standing_guidance"][0]["instruction"],
                instruction
            );
            let responses = store
                .press_worker_tool(
                    &writer,
                    "letters",
                    "read_reader_response",
                    &json!({"clipping":clipping}),
                    next,
                )
                .await
                .unwrap();
            assert_eq!(responses["letters"].as_array().unwrap().len(), 1);
            assert_eq!(responses["letters"][0]["id"], json!(mail[2]));
            assert!(matches!(
                store
                    .press_worker_tool(
                        &writer,
                        "private-source",
                        "read_reader_response",
                        &json!({"letter":mail[0]}),
                        next
                    )
                    .await,
                Err(StoreError::NotFound)
            ));
            let draft = json!({"section":"Salvage","headline":"No proof yet","body":"A ship was logged.","sources":[{"kind":"Clipping","id":clipping}],"quotes":[]});
            store
                .press_worker_tool(&writer, "file", "file_story", &draft, next)
                .await
                .unwrap();
            store
                .press_checkpoint(writer.token, &json!([]), None, true)
                .await
                .unwrap();
            continue;
        } else {
            assert_eq!(h["reader_response"]["standing_guidance"], json!([]));
        }
        store
            .press_finish_unfiled(&writer, &json!([]), next)
            .await
            .unwrap();
    }

    // Failed meeting intake rolls forward to proof. Replacing a memo is an
    // explicit decision, and the archived version remains available to agents.
    let next_noon = noon + DAY_MS;
    store.press_schedule(u, next_noon).await.unwrap();
    let late = store.press_claim(u, next_noon).await.unwrap().unwrap();
    assert_eq!(late.purpose, "feedback");
    let mut replacement = json!({"decisions":[{"letter":mail[4],"disposition":"desk","reason":"Add a second check to the same beat.","instruction":"Lead with the matchup and explain which defense it changes."}]});
    let submit = store
        .press_worker_tool(
            &late,
            "blind-replace",
            "review_reader_letters",
            &replacement,
            next_noon,
        )
        .await;
    assert!(matches!(submit, Err(StoreError::PressFiling(_))));
    replacement["decisions"][0]["lesson"] = lesson.clone();
    store
        .press_worker_tool(
            &late,
            "replace",
            "review_reader_letters",
            &replacement,
            next_noon,
        )
        .await
        .unwrap();
    let versions = store
        .press_worker_tool(
            &late,
            "versions",
            "read_guidance_history",
            &json!({"scope":"salvage"}),
            next_noon,
        )
        .await
        .unwrap();
    assert_eq!(versions["versions"].as_array().unwrap().len(), 2);
    assert_eq!(versions["versions"][1]["id"], lesson);
    assert_eq!(versions["versions"][1]["instruction"], instruction);
    assert_eq!(versions["versions"][1]["active"], false);
    store
        .press_checkpoint(late.token, &json!([]), None, true)
        .await
        .unwrap();
    assert!(store.press_emergency_print(u, next_noon).await.unwrap());
    let printed:i64=sqlx::query_scalar("SELECT count(*) FROM press_editions e CROSS JOIN LATERAL jsonb_array_elements(e.edition->'articles') a WHERE e.universe=$1 AND e.closes_at=$2 AND a->>'headline'='No proof yet'")
        .bind(u.0).bind(next_noon).fetch_one(&db).await.unwrap();
    assert_eq!(printed, 0);
}
