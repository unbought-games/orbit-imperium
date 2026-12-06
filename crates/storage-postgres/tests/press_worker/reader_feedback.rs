use super::*;

#[tokio::test]
async fn late_feedback_informs_the_editor_without_exposing_private_mail_or_blocking_the_proof() {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let pip = n.claim(OPEN).await;
    let clipping = Uuid::new_v4();
    let letter = Uuid::new_v4();
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data,credited_staff) VALUES($1,$2,$3,'Clipping',$4,$5,$6)")
        .bind(clipping).bind(n.u.0).bind(editor.epoch).bind(OPEN-1).bind(json!({"article":{"headline":"Cruiser launches","byline":pip.byline}}))
        .bind(pip.staff).execute(&n.db).await.unwrap();
    sqlx::query("INSERT INTO press_reader_letters(id,universe,epoch,clipping,body,may_print,at_ms) VALUES($1,$2,$3,$4,$5,false,$6)")
        .bind(letter).bind(n.u.0).bind(editor.epoch).bind(clipping).bind("Give me concrete player stakes.").bind(OPEN+1)
        .execute(&n.db).await.unwrap();
    assert!(matches!(
        n.store
            .press_worker_tool(
                &pip,
                "private",
                "read_reader_response",
                &json!({"letter":letter}),
                OPEN + 2
            )
            .await,
        Err(StoreError::NotFound)
    ));
    let input = json!({"decisions":[{"letter":letter,"disposition":"paper","reason":"Keep the paper relevant.","instruction":"Lead on a concrete consequence."}]});
    let disposition = n
        .tool(
            &editor,
            "promote",
            "review_reader_letters",
            input.clone(),
            OPEN + 2,
        )
        .await;
    assert_eq!(
        n.tool(&editor, "promote", "review_reader_letters", input, OPEN + 2)
            .await,
        disposition
    );
    let handoff = n.store.press_handoff(&pip, OPEN + 2).await.unwrap();
    assert_eq!(
        handoff["reader_response"]["standing_guidance"][0]["instruction"],
        "Lead on a concrete consequence."
    );
    assert!(
        !handoff
            .to_string()
            .contains("Give me concrete player stakes.")
    );
    let r=n.tool(&pip,"story","file_story",json!({"headline":"Cruisers on patrol","section":"Local","body":"The launch added firepower."}),OPEN+2).await;
    n.tool(
        &editor,
        "accept",
        "select_for_edition",
        json!({"articles":[r["filed"]]}),
        OPEN + 2,
    )
    .await;
    assert!(n.store.press_close_due(n.u, NOON).await.unwrap());
    let headline: String =
        sqlx::query_scalar("SELECT edition->>'headline' FROM press_editions WHERE universe=$1")
            .bind(n.u.0)
            .fetch_one(&n.db)
            .await
            .unwrap();
    assert_eq!(headline, "Cruisers on patrol");
    let checks: i64 =
        sqlx::query_scalar("SELECT count(*) FROM press_feedback_proofs WHERE turn_id=$1")
            .bind(editor.id)
            .fetch_one(&n.db)
            .await
            .unwrap();
    assert_eq!(checks, 0);
}
