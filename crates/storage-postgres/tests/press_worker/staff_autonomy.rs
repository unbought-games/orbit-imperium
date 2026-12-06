use super::*;

#[tokio::test]
async fn editor_can_replace_a_stalled_writer_with_a_fresh_commission_and_reporters_can_return_next_issue()
 {
    let n = Newsroom::new().await;
    let editor = n.claim(OPEN).await;
    let _pip = n.claim(OPEN).await;
    let _cass = n.claim(OPEN).await;
    let former = n.claim(OPEN).await;
    let change = n.tool(&editor, "replacement", "dismiss_staff", json!({
        "staff":former.staff,"reason":"No copy arrived.","replacement_byline":"B. North",
        "replacement_persona":"Find out what pilots risk.","assignment":"Interview the convoy crews."
    }),OPEN).await;
    let replacement = n.claim(OPEN).await;
    assert_eq!(change["successor"], json!(replacement.staff));
    assert_eq!(replacement.assignment, "Interview the convoy crews.");
    assert!(matches!(
        n.store
            .press_worker_tool(&former, "stale", "file_story", &json!({}), OPEN)
            .await,
        Err(StoreError::StaleClaim)
    ));

    let hired = n.tool(&editor,"hire","hire_staff",json!({
        "desk":"freight","byline":"T. Ash","persona":"Cover trade.","assignment":"Find the convoy's buyer."
    }),OPEN).await;
    let reporter = n.claim(OPEN).await;
    assert_eq!(hired["staff"], json!(reporter.staff));
    assert_eq!(reporter.desk, "freight");
    let work = n
        .tool(
            &editor,
            "audit",
            "read_staff_work",
            json!({"staff":reporter.staff}),
            OPEN,
        )
        .await;
    assert_eq!(
        work["assignments"][0]["assignment"],
        "Find the convoy's buyer."
    );
    assert!(matches!(
        n.store
            .press_worker_tool(&reporter, "hack", "hire_staff", &json!({}), OPEN)
            .await,
        Err(StoreError::Conflict)
    ));

    let chosen = NOON + 60_000;
    let wake = n
        .tool(
            &reporter,
            "return",
            "schedule_wake",
            json!({"at_ms":chosen,"assignment":"Meet the buyer when the convoy returns."}),
            OPEN,
        )
        .await;
    n.finish(&reporter).await;
    assert_eq!(wake["available_at"], chosen);
    assert!(
        n.store
            .press_claim_for(n.u, chosen - 1, Some(NOON + DAY_MS))
            .await
            .unwrap()
            .is_none()
    );
    let returning = n
        .store
        .press_claim_for(n.u, chosen, Some(NOON + DAY_MS))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(returning.staff, reporter.staff);
    assert_eq!(
        returning.assignment,
        "Meet the buyer when the convoy returns."
    );
}
