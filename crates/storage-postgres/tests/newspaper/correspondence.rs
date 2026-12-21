use super::*;
use orbit_storage_postgres::press_worker::Turn;
use serde_json::Value;

const CLOSE: i64 = NOON + 2 * PRESS_DAY_MS;
const LIVE: i64 = CLOSE - 145 * 60_000;

struct Desk {
    press: Press,
    editor: Turn,
    vera: Turn,
    pip: Turn,
    story: Uuid,
}

impl Desk {
    async fn start(catch_up: bool) -> Self {
        let press = Press::new().await;
        let b = press.b;
        let story = press
            .desk(
                press.vera,
                DeskAction::OpenStory {
                    title: "The convoy".into(),
                    handoff: "Check the departure.".into(),
                },
            )
            .await
            .unwrap();
        let editor: Uuid = sqlx::query_scalar(
            "INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at)
            VALUES($1,$2,'editor','Vell','Edit',0) RETURNING id",
        )
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .fetch_one(&press.pool)
        .await
        .unwrap();
        let stale = if catch_up {
            // A restart while the old worker has pending output must expire the old claim.
            let old:Uuid=sqlx::query_scalar("INSERT INTO press_production(universe,epoch,deadline) VALUES($1,$2,$3) RETURNING id")
                .bind(b.universe.0).bind(b.epoch.0).bind(CLOSE).fetch_one(&press.pool).await.unwrap();
            let old_token:Uuid=sqlx::query_scalar("INSERT INTO press_turns(production,staff,purpose,cause,available_at,lease_token,lease_until,pending)
                VALUES($1,$2,'report','old',$3,gen_random_uuid(),clock_timestamp()+interval '4 minutes','[{\"name\":\"request_comment\"}]') RETURNING lease_token")
                .bind(old).bind(press.pip).bind(AT).fetch_one(&press.pool).await.unwrap();
            let stale = press.store.press_turn(old_token).await.unwrap();
            sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data)
        SELECT gen_random_uuid(),$1,$2,'Tip',$3,jsonb_build_object('author',jsonb_build_object('player',gen_random_uuid()),
            'attribution','Signed','body','A historic lead') FROM generate_series(1,300)")
        .bind(b.universe.0).bind(b.epoch.0).bind(AT).execute(&press.pool).await.unwrap();

            Some(stale)
        } else {
            None
        };
        let open = CLOSE - 240 * 60_000;
        press.store.set_test_time(open).await.unwrap();
        press.store.configure_newsroom(b.universe,json!({"epoch":b.epoch,"generation":Uuid::new_v4(),"first_deadline":CLOSE,
                "intake":true,"enabled":true,"delivery":false,"publication":false,"art":false,"contact_limit":2,
                "controls":{"charter":"test","research":"test","editor":"test","salvage":"test","community":"test","diplomacy":"test"}}),open)
                .await.unwrap();
        let opening = press
            .store
            .newsroom_tick(b.universe, open)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(opening.purpose, "discover");
        let next = press
            .store
            .newsroom_tick(b.universe, open)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(next.production, opening.production);
        if let Some(stale) = stale {
            assert!(matches!(
                press
                    .store
                    .press_worker_tool(
                        &stale,
                        "late",
                        "request_comment",
                        &json!({"player":b.player,"story":story,"question":"An old pending ask?"}),
                        open
                    )
                    .await,
                Err(StoreError::StaleClaim)
            ));
            let counts:(i64,i64,i64,i64)=sqlx::query_as("SELECT
              (SELECT count(*) FROM press_turns WHERE production=$1),
              (SELECT count(*) FROM press_notices WHERE universe=$2),
              (SELECT count(*) FROM press_contact_proposals WHERE production=$1),
              (SELECT count(DISTINCT data#>>'{author,player}') FROM press_records WHERE universe=$2 AND kind='Tip')")
              .bind(opening.production).bind(b.universe.0).fetch_one(&press.pool).await.unwrap();
            assert_eq!(counts, (4, 0, 0, 300));
        }
        // Advance to the review stage without invoking real model calls.
        let production = opening.production;
        sqlx::query("UPDATE press_production SET phase='contacts' WHERE id=$1")
            .bind(production)
            .execute(&press.pool)
            .await
            .unwrap();
        sqlx::query("UPDATE press_turns SET finished=true,lease_token=NULL,lease_until=NULL WHERE production=$1")
            .bind(production).execute(&press.pool).await.unwrap();
        let lease = async |staff: Uuid, purpose: &str| {
            let token:Uuid=sqlx::query_scalar("INSERT INTO press_turns(production,staff,purpose,cause,available_at,stage,lease_token,lease_until)
                VALUES($1,$2,$3,$2::uuid::text,$4,'reporting',gen_random_uuid(),clock_timestamp()+interval '4 minutes') RETURNING lease_token")
                .bind(production).bind(staff).bind(purpose).bind(LIVE)
                .fetch_one(&press.pool).await.unwrap();
            press.store.press_turn(token).await.unwrap()
        };
        let editor = lease(editor, "contacts").await;
        let vera = lease(press.vera, "investigate").await;
        let pip = lease(press.pip, "investigate").await;
        press.store.set_test_time(LIVE).await.unwrap();
        Self {
            press,
            editor,
            vera,
            pip,
            story,
        }
    }
    async fn delivery(&self, active: bool) {
        sqlx::query("UPDATE press_activation SET delivery=$1 WHERE universe=$2")
            .bind(active)
            .bind(self.press.b.universe.0)
            .execute(&self.press.pool)
            .await
            .unwrap();
    }
    async fn call(&self, turn: &Turn, name: &str, args: Value) -> Value {
        self.press
            .store
            .press_worker_tool(turn, &Uuid::new_v4().to_string(), name, &args, LIVE)
            .await
            .unwrap()
    }
    async fn review(&self) {
        self.call(&self.editor, "review_contacts", json!({})).await;
    }
    async fn select(&self, proposal: &Value) -> Value {
        self.call(
            &self.editor,
            "select_contact",
            json!({"proposal":proposal["proposal"]}),
        )
        .await
    }
    async fn note(
        &self,
        writer: &Turn,
        player: Uuid,
        body: &str,
        interview: Option<Uuid>,
    ) -> Value {
        self.call(
            writer,
            "propose_contact",
            json!({"player":player,"body":body,"interview":interview,"personal":true}),
        )
        .await
    }
    async fn counts(&self) -> (i64, i64, i64) {
        sqlx::query_as("SELECT
            (SELECT count(*) FROM press_contact_proposals WHERE production=$1 AND sent_at IS NOT NULL),
            (SELECT count(*) FROM press_notices WHERE universe=$2 AND kind='Interview' AND at_ms>=$3),
            (SELECT count(*) FROM press_records WHERE universe=$2 AND kind='Interview' AND at_ms>=$3)")
            .bind(self.editor.production).bind(self.editor.universe).bind(LIVE).fetch_one(&self.press.pool).await.unwrap()
    }
}

#[tokio::test]
async fn historical_leads_never_fan_out_and_all_desks_share_two_deliveries_across_restarts() {
    let d = Desk::start(true).await;
    let p = &d.press;
    let b = p.b;
    let players: Vec<Uuid> = sqlx::query_scalar(
        "SELECT player FROM universe_memberships WHERE universe=$1 ORDER BY account",
    )
    .bind(b.universe.0)
    .fetch_all(&p.pool)
    .await
    .unwrap();
    let [one, two, three, legacy, muted]: [Uuid; 5] = players.try_into().unwrap();
    let old = Uuid::new_v4();
    sqlx::query("INSERT INTO press_records(id,universe,epoch,kind,at_ms,data) VALUES($1,$2,$3,'Interview',$4,$5)")
        .bind(old).bind(b.universe.0).bind(b.epoch.0).bind(AT)
        .bind(json!({"player":legacy,"staff":p.pip,"byline":"Pip","deadline":NOON,"question":"A legacy request?"}))
        .execute(&p.pool).await.unwrap();
    sqlx::query("INSERT INTO press_notices(universe,epoch,player,subject,kind,at_ms) VALUES($1,$2,$3,$4,'Interview',$5)")
        .bind(b.universe.0).bind(b.epoch.0).bind(legacy).bind(old).bind(AT).execute(&p.pool).await.unwrap();
    sqlx::query("INSERT INTO press_mutes VALUES($1,$2,$3)")
        .bind(b.universe.0)
        .bind(b.epoch.0)
        .bind(muted)
        .execute(&p.pool)
        .await
        .unwrap();
    let note = "Thanks for the tip about the convoy.";
    assert_eq!(
        d.note(&d.pip, one, note, None).await["suppressed"],
        "delivery_closed"
    );
    assert!(
        p.desk(
            p.vera,
            DeskAction::Ask {
                story: d.story,
                player: b.player,
                byline: "Vera".into(),
                question: "An old pending ask?".into(),
                deadline: CLOSE
            }
        )
        .await
        .is_err()
    );
    assert_eq!(d.counts().await, (0, 0, 0));

    d.delivery(true).await;
    let expired = d
        .note(&d.pip, one, "This proposal must expire.", None)
        .await;
    d.review().await;
    d.delivery(false).await;
    d.delivery(true).await;
    assert_eq!(d.select(&expired).await["suppressed"], "activation_changed");

    let text = "An update from the convoy.";
    let pending = d.note(&d.pip, one, text, None).await;
    d.review().await;
    assert_eq!(d.note(&d.pip, one, text, None).await, pending);
    assert_eq!(
        d.note(&d.pip, one, text, Some(old)).await["suppressed"],
        "changed_intent"
    );
    assert_eq!(d.select(&pending).await["suppressed"], "changed_intent");
    assert_eq!(d.counts().await, (0, 0, 0));

    let prior = d.note(&d.pip, legacy, note, None).await;
    let opt_out = d.note(&d.pip, muted, note, None).await;
    let (first, collision, second, third) = tokio::join!(
        d.note(&d.pip, one, note, None),
        d.note(&d.vera, one, note, None),
        d.note(&d.pip, two, note, None),
        d.note(&d.vera, three, note, None)
    );
    sqlx::query("INSERT INTO press_contact_proposals(production,generation,staff,player,proposed_at,personal,body)
         SELECT p.id,p.generation,$2,gen_random_uuid(),$3,true,'A different lead' FROM press_production p CROSS JOIN generate_series(1,25)
         WHERE p.id=$1").bind(d.editor.production).bind(p.pip).bind(LIVE-1).execute(&p.pool).await.unwrap();
    let page = d.call(&d.editor, "review_contacts", json!({})).await;
    assert_eq!(page["proposals"].as_array().unwrap().len(), 25);
    let more = d
        .call(
            &d.editor,
            "review_contacts",
            json!({"after":page["next_after"]}),
        )
        .await;
    assert_eq!(more["proposals"].as_array().unwrap().len(), 6);
    assert!(more["next_after"].is_null());
    assert_eq!(d.select(&prior).await["suppressed"], "already_contacted");
    assert_eq!(d.select(&opt_out).await["suppressed"], "muted");
    assert_eq!(d.counts().await, (0, 0, 0));
    let (a, b) = tokio::join!(d.select(&first), d.select(&collision));
    assert_eq!(
        usize::from(a["delivered"] == true) + usize::from(b["delivered"] == true),
        1
    );
    let (c, e) = tokio::join!(d.select(&second), d.select(&third));
    assert_eq!(
        usize::from(c["delivered"] == true) + usize::from(e["delivered"] == true),
        1
    );
    assert_eq!(d.counts().await, (2, 2, 0));
    // Replace the claim, losing the prior worker's local acknowledgement.
    let token: Uuid = sqlx::query_scalar(
        "UPDATE press_turns SET lease_token=gen_random_uuid() WHERE id=$1 RETURNING lease_token",
    )
    .bind(d.editor.id)
    .fetch_one(&p.pool)
    .await
    .unwrap();
    let resumed = p.store.press_turn(token).await.unwrap();
    for (proposal, expected) in [(&first, &a), (&collision, &b), (&second, &c), (&third, &e)] {
        let receipt = d
            .call(
                &resumed,
                "select_contact",
                json!({"proposal":proposal["proposal"]}),
            )
            .await;
        assert_eq!(&receipt, expected);
    }
    assert_eq!(d.counts().await, (2, 2, 0));
    assert_eq!(p.inbox(p.b).await.notices.len(), 1);
}

#[tokio::test]
async fn only_a_substantive_answer_permits_one_follow_up_and_only_explicit_consent_permits_print() {
    let d = Desk::start(false).await;
    let p = &d.press;
    let b = p.b;
    d.delivery(true).await;
    let ask = d
        .call(
            &d.vera,
            "propose_contact",
            json!({"player":b.player,"story":d.story,"personal":false,
        "body":"I'm covering the convoy that left before the raid. What prompted the departure?"}),
        )
        .await;
    d.review().await;
    let receipt = d.select(&ask).await;
    let interview: Uuid = serde_json::from_value(receipt["interview"].clone()).unwrap();
    let follow = async |body: &str| {
        let proposal = d.note(&d.vera, b.player.0, body, Some(interview)).await;
        d.review().await;
        d.select(&proposal).await
    };
    assert_eq!(
        follow("An unanswered question.").await["suppressed"],
        "no_eligible_reply"
    );
    assert!(
        p.command(
            b,
            LIVE,
            PressAction::Reply {
                interview,
                body: "Implicit consent".into()
            }
        )
        .await
        .is_err()
    );
    assert!(
        p.command(p.other, LIVE, PressAction::Decline { interview })
            .await
            .is_err()
    );
    let answer = PressAction::Respond {
        interview,
        body: "Ask who sold the fuel.".into(),
        on_record: false,
    };
    assert!(p.command(p.other, LIVE, answer.clone()).await.is_err());
    p.store.set_test_time(LIVE + 1).await.unwrap();
    let private = p.command(b, LIVE + 1, answer).await.unwrap().id;
    assert!(
        p.store
            .press_record(b.universe, b.epoch, DeskKind::Reply, private)
            .await
            .is_err()
    );
    assert!(
        p.store
            .publish_press_edition(b.universe, b.epoch, CLOSE, draft(private))
            .await
            .is_err()
    );
    p.command(b, LIVE + 1, PressAction::Decline { interview })
        .await
        .unwrap();
    assert_eq!(
        follow("Skip this note.").await["suppressed"],
        "no_eligible_reply"
    );
    p.command(b, LIVE + 1, PressAction::MutePress { muted: true })
        .await
        .unwrap();
    let response = PressAction::Respond {
        interview,
        body: "Ask who sold the fuel.".into(),
        on_record: true,
    };
    p.store.set_test_time(LIVE + 2).await.unwrap();
    let public = p.command(b, LIVE + 2, response).await.unwrap().id;
    assert_eq!(follow("Still muted.").await["suppressed"], "muted");
    p.command(b, LIVE + 2, PressAction::MutePress { muted: false })
        .await
        .unwrap();
    p.store.set_test_time(LIVE + 3).await.unwrap();
    assert_eq!(
        follow("Thanks for the correction about the fuel.").await["delivered"],
        true
    );
    assert_eq!(d.counts().await, (2, 1, 1));
    let inbox = p.inbox(b).await;
    assert_eq!(inbox.notices.len(), 1);
    let NoticeContent::Interview {
        replies,
        declined,
        muted,
        ..
    } = &inbox.notices[0].content
    else {
        panic!()
    };
    assert!(!declined && !muted);
    assert_eq!(replies.len(), 3);
    assert!(replies[0].personal && !replies[0].from_writer);
    assert!(!replies[1].personal && !replies[1].from_writer);
    assert!(replies[2].personal && replies[2].from_writer);
    assert_eq!(replies[2].body, "Thanks for the correction about the fuel.");
    let mut copy = draft(public);
    copy.articles[0].author_id = Some(p.vera);
    let printed = p
        .store
        .publish_press_edition(b.universe, b.epoch, CLOSE, copy)
        .await
        .unwrap();
    let clipping = printed.articles[0].id;
    p.store.set_test_time(CLOSE + 1).await.unwrap();
    let view = p
        .store
        .press_query(PressQueryRequest {
            context: context(b),
            query: PressQuery::ArticleFeedback { clipping },
        })
        .await
        .unwrap();
    assert_eq!(view.can_message_author, Some(true));
    let thread = p
        .command(
            b,
            CLOSE + 1,
            PressAction::WriteToAuthor {
                clipping,
                body: "My private correction".into(),
            },
        )
        .await
        .unwrap()
        .id;
    let latest = p.inbox(b).await;
    assert!(latest.notices[0].read);
    assert!(
        matches!(latest.notices[0].content,NoticeContent::Interview{interview:id,personal:true,from_player:true,..} if id==thread)
    );
    assert!(
        p.store
            .press_record(b.universe, b.epoch, DeskKind::Interview, thread)
            .await
            .is_err()
    );

    sqlx::query("UPDATE press_private_mail SET at_ms=$2 WHERE id=$1")
        .bind(thread)
        .bind(CLOSE)
        .execute(&p.pool)
        .await
        .unwrap();
    // Between issues the note waits for its owner, not a wake of every desk.
    sqlx::query("UPDATE press_production SET published=true WHERE id=$1")
        .bind(d.editor.production)
        .execute(&p.pool)
        .await
        .unwrap();
    let at = next_press_time(CLOSE) - 145 * 60_000 - 10 * 60_000;
    p.store.set_test_time(at).await.unwrap();
    let opening = p
        .store
        .newsroom_tick(b.universe, at)
        .await
        .unwrap()
        .unwrap();
    sqlx::query("UPDATE press_production SET phase='contacts' WHERE id=$1")
        .bind(opening.production)
        .execute(&p.pool)
        .await
        .unwrap();
    sqlx::query("UPDATE press_turns SET finished=true,lease_token=NULL,lease_until=NULL WHERE production=$1")
        .bind(opening.production).execute(&p.pool).await.unwrap();
    let turn = p
        .store
        .newsroom_tick(b.universe, at + 1)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((turn.staff, turn.purpose.as_str()), (p.vera, "mail"));
    assert!(
        p.store
            .newsroom_tick(b.universe, at + 2)
            .await
            .unwrap()
            .is_none()
    );
    let pending:Uuid=sqlx::query_scalar("INSERT INTO press_rounds(production,turn_id,role,stage,provider,model,effort,checkpoint,reserved_micros)
        VALUES ($1,$2,'salvage','reporting','fake','test','high','{}',100) RETURNING id")
        .bind(turn.production).bind(turn.id).fetch_one(&p.pool).await.unwrap();
    sqlx::query(
        "UPDATE press_turns SET lease_until=clock_timestamp()-interval '1 second' WHERE id=$1",
    )
    .bind(turn.id)
    .execute(&p.pool)
    .await
    .unwrap();
    p.store.set_test_time(at + 3).await.unwrap();
    p.command(
        b,
        at + 3,
        PressAction::WriteToAuthor {
            clipping,
            body: "One more correction.".into(),
        },
    )
    .await
    .unwrap();
    let fresh = p
        .store
        .newsroom_tick(b.universe, at + 4)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((fresh.staff, fresh.purpose.as_str()), (p.vera, "mail"));
    assert_ne!(fresh.id, turn.id);
    p.store
        .settle_round(
            pending,
            &json!({"outcome":"complete","history":[],"output":[{"type":"message"}]}),
        )
        .await
        .unwrap();
    p.store
        .press_checkpoint(fresh.token, &json!([]), None, true)
        .await
        .unwrap();
    assert!(
        p.store
            .newsroom_tick(b.universe, at + 5)
            .await
            .unwrap()
            .is_none()
    );
    let retired: bool =
        sqlx::query_scalar("SELECT failures=3 AND pending IS NULL FROM press_turns WHERE id=$1")
            .bind(turn.id)
            .fetch_one(&p.pool)
            .await
            .unwrap();
    assert!(retired);
    // The current delivery owns the deadline and related story even if the
    // player started the conversation in an earlier issue.
    sqlx::query("UPDATE press_personal_threads SET deadline=$2,clipping=NULL WHERE id=$1")
        .bind(thread)
        .bind(CLOSE)
        .execute(&p.pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO press_contact_proposals(production,generation,staff,player,proposed_at,clipping,interview,personal,body,decision,sent_at,thread)
        SELECT id,generation,$2,$3,$4,$5,$6,false,'I am reporting on the convoy. What happened?', '{\"delivered\":true}', $4,$6 FROM press_production WHERE id=$1")
        .bind(fresh.production).bind(p.vera).bind(b.player.0).bind(at+4).bind(clipping).bind(thread)
        .execute(&p.pool).await.unwrap();
    let inbox = p.inbox(b).await;
    let updated=inbox.notices.iter().find(|item|matches!(item.content,NoticeContent::Interview{interview,..} if interview==thread)).unwrap();
    assert!(
        matches!(updated.content,NoticeContent::Interview{deadline,clipping:Some(story),..} if deadline==next_press_time(CLOSE) && story==clipping)
    );
}
