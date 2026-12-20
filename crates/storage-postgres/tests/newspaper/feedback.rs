use super::*;

async fn vote(p: &Press, b: Binding, clipping: Uuid) -> Result<Option<ArticleVote>, StoreError> {
    Ok(p.store
        .press_query(PressQueryRequest {
            context: context(b),
            query: PressQuery::ArticleFeedback { clipping },
        })
        .await?
        .vote)
}

#[tokio::test]
async fn votes_are_personal_replaceable_and_idempotent_and_letters_keep_their_reported_provenance()
{
    let p = Press::new().await;
    let b = p.b;
    let edition = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![article("A cheaper run", None)],
            },
        )
        .await
        .unwrap();
    let clipping = edition.articles[0].id;
    let feedback = p
        .store
        .press_query(PressQueryRequest {
            context: context(b),
            query: PressQuery::ArticleFeedback { clipping },
        })
        .await
        .unwrap();
    assert_eq!(feedback.can_message_author, Some(false));
    let ballot = |vote| PressAction::SetArticleVote { clipping, vote };
    let up = request(b, AT, ballot(Some(ArticleVote::Up)));
    assert_eq!(feedback.vote, None);
    let (first, retry) = tokio::join!(
        p.store.press_command(up.clone()),
        p.store.press_command(up.clone())
    );
    assert_eq!(first.unwrap().id, clipping);
    assert_eq!(retry.unwrap().id, clipping);
    assert_eq!(vote(&p, p.other, clipping).await.unwrap(), None);
    assert_eq!(vote(&p, b, clipping).await.unwrap(), Some(ArticleVote::Up));
    p.command(b, AT, ballot(Some(ArticleVote::Down)))
        .await
        .unwrap();
    p.command(p.other, AT, ballot(Some(ArticleVote::Up)))
        .await
        .unwrap();
    p.store.press_command(up.clone()).await.unwrap();
    assert_eq!(
        vote(&p, b, clipping).await.unwrap(),
        Some(ArticleVote::Down)
    );
    assert_eq!(
        vote(&p, p.other, clipping).await.unwrap(),
        Some(ArticleVote::Up)
    );
    assert!(matches!(
        p.store
            .press_command(PressCommandRequest {
                action: ballot(None),
                ..up
            })
            .await,
        Err(StoreError::Conflict)
    ));
    p.command(b, AT, ballot(None)).await.unwrap();
    assert_eq!(vote(&p, b, clipping).await.unwrap(), None);
    assert_eq!(
        vote(&p, p.other, clipping).await.unwrap(),
        Some(ArticleVote::Up)
    );

    let letter = |anonymous, may_print, passage: &str| PressAction::WriteToEditor {
        clipping,
        anonymous,
        may_print,
        passage: Some(passage.into()),
        body: "Tell us what it cost the pilot.".into(),
    };
    let anon = request(b, AT, letter(true, false, "dispatch from the exchange"));
    let (first, second) = tokio::join!(
        p.store.press_command(anon.clone()),
        p.store.press_command(anon)
    );
    let anon = first.unwrap().id;
    assert_eq!(anon, second.unwrap().id);
    let signed = p
        .command(p.other, AT, letter(false, true, "A cheaper run"))
        .await
        .unwrap()
        .id;
    assert_ne!(anon, signed);
    assert!(matches!(
        p.command(b, AT, letter(true, true, "Words that were never printed"))
            .await,
        Err(StoreError::Conflict)
    ));
    let lines:Vec<(Uuid, Option<String>, String, bool, i64)>=sqlx::query_as(
        "SELECT id,author_name,passage,may_print,at_ms FROM press_reader_letters WHERE clipping=$1 ORDER BY may_print")
        .bind(clipping).fetch_all(&p.pool).await.unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(
        lines[0],
        (anon, None, "dispatch from the exchange".into(), false, NOON)
    );
    let name: String = sqlx::query_scalar("SELECT name FROM accounts WHERE id=$1")
        .bind(p.other.account.0)
        .fetch_one(&p.pool)
        .await
        .unwrap();
    assert_eq!(
        lines[1],
        (signed, Some(name), "A cheaper run".into(), true, NOON)
    );
    let private: (Uuid, Uuid) =
        sqlx::query_as("SELECT account,player FROM press_reader_letter_senders WHERE letter=$1")
            .bind(anon)
            .fetch_one(&p.pool)
            .await
            .unwrap();
    assert_eq!(private, (b.account.0, b.player.0));
    let dispute = request(
        b,
        AT,
        PressAction::Dispute {
            clipping,
            body: "The captain actually paid for two runs.".into(),
            anonymous: true,
            report: None,
            share_appearance: false,
        },
    );
    let (first, replay) = tokio::join!(
        p.store.press_command(dispute.clone()),
        p.store.press_command(dispute)
    );
    let id = first.unwrap().id;
    assert_eq!(id, replay.unwrap().id);
    let retained:(Uuid,Uuid,Uuid,Option<String>,bool)=sqlx::query_as(
        "SELECT l.id,l.dispute,s.player,l.author_name,l.may_print
         FROM press_reader_letters l JOIN press_reader_letter_senders s ON s.letter=l.id WHERE l.dispute=$1")
        .bind(id).fetch_one(&p.pool).await.unwrap();
    assert_eq!(retained, (id, id, b.player.0, None, false));
    let cases: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM press_records WHERE kind='Story' AND data->'sources' @> $1",
    )
    .bind(json!([{"kind":"Dispute","id":id}]))
    .fetch_one(&p.pool)
    .await
    .unwrap();
    assert_eq!(cases, 1);
    // Neither voting nor feedback modifies the immutable article or appends a public comment.
    assert_eq!(
        p.store
            .press_public(b.universe, PublicPressQuery::Clipping(clipping))
            .await
            .map(|v| serde_json::to_value(v).unwrap())
            .unwrap(),
        json!(edition.articles[0])
    );

    let unprinted = p
        .desk(
            p.vera,
            DeskAction::OpenStory {
                title: "Unfiled".into(),
                handoff: "Follow the receipt.".into(),
            },
        )
        .await
        .unwrap();
    let foreign = Press::new().await;
    for (scope, target) in [(foreign.b, clipping), (b, unprinted)] {
        assert!(matches!(
            vote(&p, scope, target).await,
            Err(StoreError::NotFound)
        ));
        for action in [
            PressAction::SetArticleVote {
                clipping: target,
                vote: Some(ArticleVote::Up),
            },
            PressAction::WriteToEditor {
                clipping: target,
                body: "Feedback.".into(),
                anonymous: true,
                passage: None,
                may_print: false,
            },
        ] {
            assert!(matches!(
                p.command(scope, AT, action).await,
                Err(StoreError::NotFound)
            ));
        }
    }
}

#[tokio::test]
async fn publishing_a_reader_letter_checks_permission_scope_and_exact_words_and_privately_notifies_the_sender()
 {
    let p = Press::new().await;
    let b = p.b;
    let letter_issue = |source: Option<Uuid>, body: &str| EditionDraft {
        masthead: "The Record".into(),
        figures: vec![],
        articles: vec![ArticleDraft {
            body: body.into(),
            sources: source
                .into_iter()
                .map(|id| SourceRef {
                    kind: "ReaderLetter".into(),
                    id,
                })
                .collect(),
            ..article("Readers write", None)
        }],
    };
    let edition = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            letter_issue(None, "Our opening dispatch."),
        )
        .await
        .unwrap();
    let clipping = edition.articles[0].id;
    let letter = |may_print| PressAction::WriteToEditor {
        clipping,
        body: "That hull changed my plans.".into(),
        anonymous: true,
        passage: None,
        may_print,
    };
    let private = p.command(b, AT, letter(false)).await.unwrap().id;
    let printable = p.command(b, AT, letter(true)).await.unwrap().id;
    let next = NOON + PRESS_DAY_MS;
    let quote = "An anonymous reader wrote “That hull changed my plans.”";
    for (id, prose) in [(private, quote), (printable, "“I hid all my ships.”")] {
        assert!(
            p.store
                .publish_press_edition(b.universe, b.epoch, next, letter_issue(Some(id), prose))
                .await
                .is_err()
        );
    }
    let foreign = Press::new().await;
    assert!(matches!(
        p.store
            .publish_press_edition(
                foreign.b.universe,
                foreign.b.epoch,
                next,
                letter_issue(Some(printable), quote)
            )
            .await,
        Err(StoreError::NotFound)
    ));
    let printed = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            next,
            letter_issue(Some(printable), quote),
        )
        .await
        .unwrap();
    let answer = &printed.articles[0];
    assert_eq!(answer.body, quote);
    let public = serde_json::to_string(&printed).unwrap();
    assert!(
        !public.contains(&b.player.to_string())
            && !public.contains(&b.account.to_string())
            && !public.contains(&printable.to_string())
    );
    let was_notified = |view: PressView| {
        view.notices.into_iter().any(
            |n| matches!(n.content,NoticeContent::Clipping{clipping,..} if clipping==answer.id),
        )
    };
    assert!(was_notified(p.inbox(b).await));
    assert!(!was_notified(p.inbox(p.other).await));
}

#[tokio::test]
async fn printed_names_follow_edition_time_visibility_and_letters_quote_visible_text() {
    let p = Press::new().await;
    let b = p.b;
    for (account, at, name) in [
        (b.account, AT, "Pilot"),
        // The simulated deadline is still a second away when the issue prints.
        (b.account, AT + 1, "Renamed"),
        (p.other.account, AT + 2, "Pilot"),
    ] {
        sqlx::query("INSERT INTO orbit_name_history(account,observed_at,name) VALUES($1,$2,$3)")
            .bind(account.0)
            .bind(at)
            .bind(name)
            .execute(&p.pool)
            .await
            .unwrap();
    }
    let mut story = article("**Cargo**", None);
    story.body = "The `Pilot` returned *empty*. `Renamed` did not fly.".into();
    let edition = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![story],
            },
        )
        .await
        .unwrap();
    let clipping = edition.articles[0].id;
    let public = || async {
        let PublicPressView::Clipping(article) = p
            .store
            .press_public(b.universe, PublicPressQuery::Clipping(clipping))
            .await
            .unwrap()
        else {
            panic!()
        };
        article.mentions
    };
    assert!(public().await.is_empty());
    let read = p
        .store
        .press_query(PressQueryRequest {
            context: context(p.other),
            query: PressQuery::ArticleFeedback { clipping },
        })
        .await
        .unwrap();
    assert_eq!(read.mentions.len(), 1);
    assert_eq!(read.mentions[0].player, b.player);
    assert_eq!(read.mentions[0].name, "Pilot");
    sqlx::query("UPDATE empire_profiles SET public=true WHERE player=$1")
        .bind(b.player.0)
        .execute(&p.pool)
        .await
        .unwrap();
    assert_eq!(public().await[0].player, b.player);
    sqlx::query("INSERT INTO orbit_name_history(account,observed_at,name) VALUES($1,$2,'Pilot')")
        .bind(p.other.account.0)
        .bind(AT)
        .execute(&p.pool)
        .await
        .unwrap();
    assert!(public().await.is_empty());
    p.command(
        b,
        AT,
        PressAction::WriteToEditor {
            clipping,
            anonymous: true,
            passage: Some("The Pilot returned empty.".into()),
            may_print: false,
            body: "I noticed this.".into(),
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn archived_clipping_uses_only_the_active_production_to_identify_a_rehearsal() {
    let p = Press::new().await;
    let b = p.b;
    let mut story = article("A printed dispatch", None);
    story.body = "`Pilot` returned.".into();
    let edition = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![story],
            },
        )
        .await
        .unwrap();
    let clipping = edition.articles[0].id;
    // Simulate a legacy clipping with no observed print time.
    sqlx::query("UPDATE press_records SET data=data-'name_cutoff' WHERE id=$1")
        .bind(clipping)
        .execute(&p.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO orbit_name_history(account,observed_at,name) VALUES($1,$2,'Pilot')")
        .bind(b.account.0)
        .bind(AT)
        .execute(&p.pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO press_production(universe,epoch,deadline,rehearsal) VALUES($1,$2,$3,true)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(NOON)
    .execute(&p.pool)
    .await
    .unwrap();
    let read = || async {
        p.store
            .press_query(PressQueryRequest {
                context: context(p.other),
                query: PressQuery::ArticleFeedback { clipping },
            })
            .await
            .unwrap()
            .mentions
    };
    assert!(read().await.is_empty());
    sqlx::query(
        "UPDATE press_production SET missed=true,superseded=true WHERE universe=$1 AND deadline=$2",
    )
    .bind(b.universe.0)
    .bind(NOON)
    .execute(&p.pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO press_production(universe,epoch,deadline,published) VALUES($1,$2,$3,true)",
    )
    .bind(b.universe.0)
    .bind(b.epoch.0)
    .bind(NOON)
    .execute(&p.pool)
    .await
    .unwrap();
    assert_eq!(read().await[0].player, b.player);
}

#[tokio::test]
async fn every_named_pilot_is_linkable_and_numbered_headlines_can_be_quoted() {
    let p = Press::new().await;
    let b = p.b;
    sqlx::query("WITH pilots AS (
        INSERT INTO accounts(id,name,password_hash)
        SELECT gen_random_uuid(), $1::text || i::text, 'unused' FROM generate_series(1,51) i
        RETURNING id, name
    ), profiles AS (
        INSERT INTO orbit_profiles(account) SELECT id FROM pilots RETURNING id, account
    ), names AS (
        INSERT INTO orbit_name_history(account,observed_at,name)
        SELECT id,$2,'Pilot ' || substr(name,37) FROM pilots RETURNING account,name
    )
    INSERT INTO empire_profiles(player,profile,universe,epoch,universe_name,recorded_name,joined_at,public)
    SELECT gen_random_uuid(), p.id,$3,$4,'Test',n.name,$2,true FROM profiles p JOIN names n USING(account)")
        .bind(b.universe.0.to_string()).bind(AT).bind(b.universe.0).bind(b.epoch.0)
        .execute(&p.pool).await.unwrap();
    let mut story = article("10. **Ships**\\\nfrom `Pilot 1`", None);
    story.body = (1..=51)
        .map(|i| format!("`Pilot {i}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let printed = p
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            EditionDraft {
                masthead: "The Record".into(),
                figures: vec![],
                articles: vec![story],
            },
        )
        .await
        .unwrap();
    let clipping = printed.articles[0].id;
    let PublicPressView::Clipping(clip) = p
        .store
        .press_public(b.universe, PublicPressQuery::Clipping(clipping))
        .await
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(clip.mentions.len(), 51);
    p.command(
        b,
        AT,
        PressAction::WriteToEditor {
            clipping,
            anonymous: true,
            may_print: false,
            passage: Some("10. Ships from Pilot 1".into()),
            body: "Follow up".into(),
        },
    )
    .await
    .unwrap();
}
