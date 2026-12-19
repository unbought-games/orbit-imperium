#[path = "newspaper/authors.rs"]
mod authors;
#[path = "newspaper/correspondence.rs"]
mod correspondence;
#[path = "newspaper/feedback.rs"]
mod feedback;
#[path = "newspaper/press_mail.rs"]
mod press_mail;
#[path = "newspaper/sections.rs"]
mod sections;
use orbit_application::*;
use orbit_storage_postgres::{MvpAccount, PgStore};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const AT: i64 = 43_199_000;
const NOON: i64 = 43_200_000;

struct Press {
    store: PgStore,
    pool: PgPool,
    b: Binding,
    other: Binding,
    vera: Uuid,
    pip: Uuid,
}
impl Press {
    async fn new() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").expect("use make _db-newspaper");
        let store = PgStore::connect(&url)
            .await
            .unwrap()
            .with_newspaper_enabled(true);
        store.migrate().await.unwrap();
        let u = UniverseId(Uuid::new_v4());
        let accounts = std::array::from_fn(|i| MvpAccount {
            name: format!("press-{u}-{i}"),
            password: Uuid::new_v4().to_string(),
        });
        store
            .bootstrap_mvp_fleets(u, AT, &accounts, &[81; 32])
            .await
            .unwrap();
        store.set_test_time(AT).await.unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let rows:Vec<(Uuid,Uuid,Uuid)>=sqlx::query_as("SELECT m.account,m.player,u.epoch FROM universe_memberships m JOIN universes u ON u.id=m.universe WHERE m.universe=$1 ORDER BY m.account LIMIT 2").bind(u.0).fetch_all(&pool).await.unwrap();
        let bind = |(a, p, e)| Binding {
            account: AccountId(a),
            player: PlayerId(p),
            epoch: Epoch(e),
            universe: u,
        };
        let b = bind(rows[0]);
        let other = bind(rows[1]);
        let staff:Vec<Uuid>=sqlx::query_scalar("INSERT INTO press_staff(universe,epoch,desk,byline,persona,hired_at) VALUES($1,$2,'salvage','Vera','Report',0),($1,$2,'community','Pip','Ask',0) RETURNING id").bind(u.0).bind(b.epoch.0).fetch_all(&pool).await.unwrap();
        Self {
            store,
            pool,
            b,
            other,
            vera: staff[0],
            pip: staff[1],
        }
    }
    async fn command(
        &self,
        b: Binding,
        at: i64,
        action: PressAction,
    ) -> Result<PressReceipt, StoreError> {
        self.store.press_command(request(b, at, action)).await
    }
    async fn desk(&self, staff: Uuid, action: DeskAction) -> Result<Uuid, StoreError> {
        self.store
            .press_desk(self.b.universe, self.b.epoch, staff, Uuid::new_v4(), action)
            .await
    }
    async fn inbox(&self, b: Binding) -> PressView {
        self.store
            .press_query(PressQueryRequest {
                context: context(b),
                query: PressQuery::Inbox { before: None },
            })
            .await
            .unwrap()
    }
}
fn context(binding: Binding) -> QueryContext {
    QueryContext {
        binding,
        request_id: Uuid::new_v4(),
    }
}
fn request(b: Binding, at: i64, action: PressAction) -> PressCommandRequest {
    PressCommandRequest {
        context: context(b),
        command_id: command_id_at(at),
        action,
    }
}
fn draft(reply: Uuid) -> EditionDraft {
    EditionDraft {
        masthead: "The Record".into(),
        figures: vec![],
        articles: vec![ArticleDraft {
            author_id: None,
            byline: "Vera".into(),
            section: "Salvage".into(),
            headline: "A player answers".into(),
            dek: "".into(),
            body: "“Ask who sold the fuel.”".into(),
            image: None,
            corrects: None,
            sources: vec![],
            quotes: vec![QuotedReply {
                reply,
                text: "Ask who sold the fuel.".into(),
            }],
        }],
    }
}
#[tokio::test]
async fn anonymous_tip_freezes_only_recipient_projection_and_discloses_no_automatic_source_metadata()
 {
    let p = Press::new().await;
    let b = p.b;
    let id = Uuid::new_v4();
    let target = json!({"galaxy":1,"system":8,"position":3});
    let data = json!({"payloads":{b.player.to_string():{"kind":"ContactLost","target":target,"own_cargo_loss":{"metal":"25"}},p.other.player.to_string():{"kind":"Combat","outcome":"AttackerVictory","target":target,"private":"OTHER RECIPIENT"}}});
    sqlx::query("INSERT INTO mission_reports(universe,id,event,kind,at_ms,data) VALUES($1,$2,$3,'Combat',$4,$5)").bind(b.universe.0).bind(id).bind(Uuid::new_v4()).bind(AT).bind(data).execute(&p.pool).await.unwrap();
    sqlx::query(
        "INSERT INTO mission_report_recipients(report,recipient,created_revision) VALUES($1,$2,1)",
    )
    .bind(id)
    .bind(b.player.0)
    .execute(&p.pool)
    .await
    .unwrap();
    let q = request(
        b,
        AT,
        PressAction::SubmitTip {
            share_appearance: false,
            body: "  Look at the cargo.  ".into(),
            anonymous: true,
            context: Some(b.player.to_string()),
            report: Some(id),
        },
    );
    let forbidden = request(
        b,
        AT,
        PressAction::SubmitTip {
            body: "Keep my identity private".into(),
            report: Some(id),
            context: None,
            anonymous: true,
            share_appearance: true,
        },
    );
    assert!(matches!(
        p.store.press_command(forbidden).await,
        Err(StoreError::Conflict)
    ));
    let (first, retry) = tokio::join!(
        p.store.press_command(q.clone()),
        p.store.press_command(q.clone())
    );
    let source = first.unwrap().id;
    assert_eq!(source, retry.unwrap().id);
    let other = PressCommandRequest {
        context: context(p.other),
        command_id: command_id_at(AT),
        ..q.clone()
    };
    assert!(matches!(
        p.store.press_command(other).await,
        Err(StoreError::NotFound)
    ));
    let changed = PressCommandRequest {
        action: PressAction::SubmitTip {
            share_appearance: false,
            body: "Changed".into(),
            anonymous: false,
            context: None,
            report: None,
        },
        ..q
    };
    assert!(matches!(
        p.store.press_command(changed).await,
        Err(StoreError::Conflict)
    ));
    let preview = p
        .store
        .press_query(PressQueryRequest {
            context: context(b),
            query: PressQuery::PreviewReport {
                report: id,
                anonymous: true,
            },
        })
        .await
        .unwrap()
        .attachment
        .unwrap();
    sqlx::query("DELETE FROM mission_report_recipients WHERE report=$1")
        .bind(id)
        .execute(&p.pool)
        .await
        .unwrap();
    let record = p
        .store
        .press_record(b.universe, b.epoch, DeskKind::Tip, source)
        .await
        .unwrap();
    let data = &record.data;
    assert_eq!(data["attachment"], json!(preview));
    assert_eq!(data["body"], "  Look at the cargo.  ");
    assert_eq!(data["attachment"]["payload"]["kind"], "ContactLost");
    let safe = data.to_string();
    for secret in [
        b.account.to_string(),
        b.player.to_string(),
        id.to_string(),
        "AttackerVictory".into(),
        "OTHER RECIPIENT".into(),
        "coordinates".into(),
    ] {
        assert!(!safe.contains(&secret), "{safe}")
    }
    let stored: Uuid =
        sqlx::query_scalar("SELECT player FROM press_source_identities WHERE source=$1")
            .bind(source)
            .fetch_one(&p.pool)
            .await
            .unwrap();
    assert_eq!(stored, b.player.0);
}
#[tokio::test]
async fn collaborative_story_revisions_and_author_owned_notes_preserve_source_material() {
    let p = Press::new().await;
    let story = p
        .desk(
            p.vera,
            DeskAction::OpenStory {
                title: "Salvage".into(),
                handoff: "Ask the pilot.".into(),
            },
        )
        .await
        .unwrap();
    let change = DeskAction::ReviseStory {
        story,
        revision: 1,
        title: "Fuel".into(),
        handoff: "The fuel was sold.".into(),
        closed: true,
        sources: vec![],
    };
    p.desk(p.pip, change.clone()).await.unwrap();
    assert!(matches!(
        p.desk(p.vera, change).await,
        Err(StoreError::Conflict)
    ));
    let note = p
        .desk(
            p.pip,
            DeskAction::WriteNote {
                story: Some(story),
                body: "Unverified rumor".into(),
                sources: vec![],
            },
        )
        .await
        .unwrap();
    let edit = DeskAction::EditNote {
        note,
        revision: 1,
        body: "Checked the timestamp".into(),
        sources: vec![],
    };
    assert!(matches!(
        p.desk(p.vera, edit.clone()).await,
        Err(StoreError::NotFound)
    ));
    p.desk(p.pip, edit).await.unwrap();
    let found = p
        .store
        .press_search(
            p.b.universe,
            p.b.epoch,
            DeskSearch {
                text: Some("timestamp".into()),
                kind: Some(DeskKind::Note),
                since: None,
                until: None,
                limit: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].id, note);
    p.desk(p.pip, DeskAction::DeleteNote { note, revision: 2 })
        .await
        .unwrap();
    assert!(matches!(
        p.store
            .press_record(p.b.universe, p.b.epoch, DeskKind::Note, note)
            .await,
        Err(StoreError::NotFound)
    ));
    assert_eq!(
        p.store
            .press_record(p.b.universe, p.b.epoch, DeskKind::Story, story)
            .await
            .unwrap()
            .data["closed"],
        true
    );
}
#[tokio::test]
async fn one_edition_one_ad_and_one_notice_survive_replay_while_late_replies_and_disputes_are_new_records()
 {
    let p = Press::new().await;
    let b = p.b;
    let story = p
        .desk(
            p.vera,
            DeskAction::OpenStory {
                title: "Fuel".into(),
                handoff: "Ask for comment.".into(),
            },
        )
        .await
        .unwrap();
    let ask = DeskAction::Ask {
        story,
        player: b.player,
        byline: "Vera".into(),
        question: "Who sold it?".into(),
        deadline: AT + 500,
    };
    // A local worker may issue tomorrow's question while the player API still
    // uses the host clock. Rewind only that clock after issuing the question.
    let question_at = AT + 250;
    p.store.set_test_time(question_at).await.unwrap();
    let operation = Uuid::new_v4();
    let interview = p
        .store
        .press_desk(b.universe, b.epoch, p.vera, operation, ask.clone())
        .await
        .unwrap();
    assert_eq!(
        interview,
        p.store
            .press_desk(b.universe, b.epoch, p.vera, operation, ask)
            .await
            .unwrap()
    );
    p.store.set_test_time(AT).await.unwrap();
    assert_eq!(p.inbox(b).await.unread, 1);
    assert!(p.inbox(p.other).await.notices.is_empty());
    let answer = PressAction::Reply {
        interview,
        body: "Ask who sold the fuel.".into(),
    };
    assert!(matches!(
        p.command(p.other, AT, answer.clone()).await,
        Err(StoreError::NotFound)
    ));
    let reply = p.command(b, AT, answer).await.unwrap().id;
    let inbox = p.inbox(b).await;
    let NoticeContent::Interview { replies, .. } = &inbox.notices[0].content else {
        panic!("expected the interview in the player inbox");
    };
    assert_eq!(replies[0].sent_at, question_at);

    for kind in [AdKind::Classified, AdKind::Display] {
        p.command(
            b,
            AT,
            PressAction::PlaceAd {
                closes_at: NOON,
                kind,
                headline: "Moonshots".into(),
                body: "Message me.".into(),
                artwork: None,
                clipping: None,
            },
        )
        .await
        .unwrap();
    }
    let d = draft(reply);
    let mut invalid = d.clone();
    invalid.articles[0].quotes[0].text = "Fake quotation".into();
    assert!(matches!(
        p.store
            .publish_press_edition(b.universe, b.epoch, NOON, invalid)
            .await,
        Err(StoreError::Conflict)
    ));
    let (a, z) = tokio::join!(
        p.store
            .publish_press_edition(b.universe, b.epoch, NOON, d.clone()),
        p.store
            .publish_press_edition(b.universe, b.epoch, NOON, d.clone())
    );
    let edition = a.unwrap();
    assert_eq!(edition.summary.id, z.unwrap().summary.id);
    assert_eq!(edition.ads.len(), 1);
    assert_eq!(edition.ads[0].author, b.player);
    assert_eq!(edition.ads[0].kind, AdKind::Display);
    let clip = edition.articles[0].id;
    assert_eq!(p.inbox(b).await.unread, 2);
    assert_eq!(p.inbox(p.other).await.unread, 1);
    let dispute = p
        .command(
            b,
            AT,
            PressAction::Dispute {
                share_appearance: false,
                clipping: clip,
                body: "Wrong tanker.".into(),
                anonymous: true,
                report: None,
            },
        )
        .await
        .unwrap();
    let dispute_record = p
        .store
        .press_record(b.universe, b.epoch, DeskKind::Dispute, dispute.id)
        .await
        .unwrap();
    assert_eq!(dispute_record.at, NOON);
    let cases = p
        .store
        .press_search(
            b.universe,
            b.epoch,
            DeskSearch {
                text: Some(dispute.id.to_string()),
                kind: Some(DeskKind::Story),
                since: None,
                until: None,
                limit: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(cases.len(), 1);
    assert_eq!(cases[0].at, NOON);

    p.store.set_test_time(NOON).await.unwrap();
    let late = p
        .command(
            b,
            NOON,
            PressAction::Reply {
                interview,
                body: "It was a different tanker.".into(),
            },
        )
        .await
        .unwrap();
    let late_record = p
        .store
        .press_record(b.universe, b.epoch, DeskKind::Reply, late.id)
        .await
        .unwrap();
    assert_eq!(late_record.at, NOON);
    assert_ne!(late.id, dispute.id);
    let public = p
        .store
        .press_public(b.universe, PublicPressQuery::Clipping(clip))
        .await
        .unwrap();
    let printed = json!(public);
    assert_eq!(printed["body"], "“Ask who sold the fuel.”");
    assert!(!printed.to_string().contains(&reply.to_string()));
    assert!(!printed.to_string().contains("Wrong tanker"));
    let mut correction = d;
    correction.articles[0].corrects = Some(clip);
    correction.articles[0].headline = "Correction".into();
    let follow = p
        .store
        .publish_press_edition(b.universe, b.epoch, NOON + PRESS_DAY_MS, correction)
        .await
        .unwrap();
    assert_eq!(follow.articles[0].corrects, Some(clip));
    assert!(follow.ads.is_empty());
    let still = json!(
        p.store
            .press_public(b.universe, PublicPressQuery::Clipping(clip))
            .await
            .unwrap()
    );
    assert_eq!(still, printed);
}

#[tokio::test]
async fn only_the_published_alliance_artwork_can_enter_the_desk_or_a_placement() {
    let fixture = Press::new().await;
    let b = fixture.b;
    let alliance = Uuid::new_v4();
    let public = Uuid::new_v4();
    let private = Uuid::new_v4();
    sqlx::query("INSERT INTO alliances(universe,epoch,id,name,tag,leader,recruitment,public_text,revision,roles,posts,audit) VALUES($1,$2,$3,'Press Guild','NEWS',$4,'Open','',1,'[]','[]','[]')")
        .bind(b.universe.0).bind(b.epoch.0).bind(alliance).bind(b.player.0).execute(&fixture.pool).await.unwrap();
    sqlx::query("INSERT INTO alliance_memberships(universe,epoch,player,alliance,joined_at,roles) VALUES($1,$2,$3,$4,0,'[]')")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).bind(alliance).execute(&fixture.pool).await.unwrap();
    for id in [public, private] {
        sqlx::query("INSERT INTO alliance_media(id,universe,epoch,alliance,uploader,filename,declared_bytes,created_at,expires_at,state) VALUES($1,$2,$3,$4,$5,'crest.png',100,0,0,'ready')")
            .bind(id).bind(b.universe.0).bind(b.epoch.0).bind(alliance).bind(b.player.0).execute(&fixture.pool).await.unwrap();
    }
    let crest = json!({"crest":{"kind":"upload","media_id":public}});
    let hall = json!({"background":{"media_id":private,"x":50,"y":50,"alt":"Private clubhouse"}});
    sqlx::query("INSERT INTO alliance_presentation(alliance,schema_version,identity,hall,active_template) VALUES($1,1,$2,$3,'flagship')")
        .bind(alliance).bind(crest).bind(hall).execute(&fixture.pool).await.unwrap();
    let path = |id| format!("/v1/universes/{}/alliance-media/{id}", b.universe);
    let mut anonymous_tip = None;
    for anonymous in [false, true] {
        let receipt = fixture
            .command(
                b,
                AT,
                PressAction::SubmitTip {
                    share_appearance: false,
                    body: "From the guild.".into(),
                    anonymous,
                    context: None,
                    report: None,
                },
            )
            .await
            .unwrap();
        let tip = fixture
            .store
            .press_record(b.universe, b.epoch, DeskKind::Tip, receipt.id)
            .await
            .unwrap();
        if anonymous {
            assert!(tip.data["author"].is_null());
            anonymous_tip = Some(tip.id);
        } else {
            assert_eq!(tip.data["author"]["alliance_art"], path(public));
        }
        assert!(!tip.data.to_string().contains(&private.to_string()));
    }
    let ad = |artwork| PressAction::PlaceAd {
        closes_at: NOON,
        kind: AdKind::Display,
        headline: "Guild call".into(),
        body: "Join today.".into(),
        artwork: Some(artwork),
        clipping: None,
    };
    assert!(matches!(
        fixture.command(b, AT, ad(path(private))).await,
        Err(StoreError::NotFound)
    ));
    fixture.command(b, AT, ad(path(public))).await.unwrap();
    // When the alliance removes its public crest before publication, the paper can
    // still print the ad copy and the article without embedding the withdrawn image.
    sqlx::query("UPDATE alliance_presentation SET identity='{}' WHERE alliance=$1")
        .bind(alliance)
        .execute(&fixture.pool)
        .await
        .unwrap();
    let mut article = draft(Uuid::nil());
    article.articles[0].body = "A reader writes, “From the guild.”".into();
    article.articles[0].sources = vec![SourceRef {
        kind: "Tip".into(),
        id: anonymous_tip.unwrap(),
    }];
    article.articles[0].quotes.clear();
    article.articles[0].image = Some(PressImage {
        src: path(public),
        alt: "Guild crest".into(),
        caption: "From the public profile.".into(),
    });
    let mut invented = article.clone();
    invented.articles[0].body = "A reader writes, “From the navy.”".into();
    assert!(matches!(
        fixture
            .store
            .publish_press_edition(b.universe, b.epoch, NOON, invented)
            .await,
        Err(StoreError::Conflict)
    ));
    let edition = fixture
        .store
        .publish_press_edition(b.universe, b.epoch, NOON, article)
        .await
        .unwrap();
    assert!(edition.articles[0].image.is_none());
    assert_eq!(edition.ads.len(), 1);
    assert!(edition.ads[0].artwork.is_none());
    assert!(
        !json!(edition.articles[0])
            .to_string()
            .contains(&b.player.to_string())
    );
}

fn article(headline: &str, corrects: Option<Uuid>) -> ArticleDraft {
    ArticleDraft {
        author_id: None,
        byline: "Pip".into(),
        section: "Reporting".into(),
        headline: headline.into(),
        dek: String::new(),
        body: "A dispatch from the exchange.".into(),
        image: None,
        corrects,
        sources: vec![],
        quotes: vec![],
    }
}
fn public_api(store: PgStore) -> axum::Router {
    orbit_transport_http::router(
        store,
        orbit_transport_http::HttpConfig {
            account_url: None,
            origin: "https://game.test".into(),
            assets: concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/web").into(),
            login_per_minute: 30,
            signup: None,
            signup_per_minute: 5,
            legacy_signup_enabled: false,
            wake: None,
            observer: None,
        },
    )
}
async fn public_get(app: &axum::Router, path: &str) -> (axum::http::StatusCode, serde_json::Value) {
    use axum::{body::Body, http::Request};
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let response = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    (
        response.status(),
        serde_json::from_slice(&response.into_body().collect().await.unwrap().to_bytes()).unwrap(),
    )
}

#[tokio::test]
async fn public_corrections_list_only_published_direct_followups_without_changing_original_copy() {
    use axum::http::StatusCode;
    let press = Press::new().await;
    let b = press.b;
    let app = public_api(press.store.clone());
    let edition = |articles| EditionDraft {
        masthead: "The Record".into(),
        articles,
        figures: vec![],
    };
    let first = press
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON,
            edition(vec![article("Fuel changes hands", None)]),
        )
        .await
        .unwrap();
    let original = first.articles[0].id;
    let base = format!("/v1/public/universes/{}/newspaper", b.universe);
    let article_url = format!("{base}/clippings/{original}");
    let edition_url = format!("{base}/editions/{}", first.summary.id);
    let list_url = format!("{article_url}/corrections");
    let initial_article = public_get(&app, &article_url).await;
    let initial_edition = public_get(&app, &edition_url).await;
    assert_eq!(initial_article.0, StatusCode::OK);
    assert_eq!(initial_edition.0, StatusCode::OK);
    let dispute = press
        .command(
            b,
            AT,
            PressAction::Dispute {
                share_appearance: false,
                clipping: original,
                body: "The fuel was crystal.".into(),
                anonymous: true,
                report: None,
            },
        )
        .await
        .unwrap();
    assert_eq!(
        public_get(&app, &list_url).await,
        (StatusCode::OK, json!([]))
    );
    assert_eq!(
        public_get(
            &app,
            &format!("{base}/clippings/{}/corrections", dispute.id)
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    let second = press
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON + PRESS_DAY_MS,
            edition(vec![
                article("The cargo was crystal", Some(original)),
                article("News from the docks", None),
            ]),
        )
        .await
        .unwrap();
    let correction = second.articles[0].id;
    let third = press
        .store
        .publish_press_edition(
            b.universe,
            b.epoch,
            NOON + 2 * PRESS_DAY_MS,
            edition(vec![
                article("Buyer identification corrected", Some(original)),
                article("A follow-up to the correction", Some(correction)),
            ]),
        )
        .await
        .unwrap();
    assert_eq!(
        public_get(&app, &list_url).await,
        (
            StatusCode::OK,
            json!([
                {"id":third.articles[0].id,"headline":"Buyer identification corrected"},
                {"id":correction,"headline":"The cargo was crystal"}
            ])
        )
    );
    assert_eq!(public_get(&app, &article_url).await, initial_article);
    assert_eq!(public_get(&app, &edition_url).await, initial_edition);
    let elsewhere = list_url.replace(&b.universe.to_string(), &Uuid::new_v4().to_string());
    assert_eq!(public_get(&app, &elsewhere).await.0, StatusCode::NOT_FOUND);
    assert_eq!(
        public_get(
            &public_api(press.store.with_newspaper_enabled(false)),
            &list_url
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
}

#[tokio::test]
async fn controlled_editions_remain_marked_in_the_archive_when_the_calendar_catches_up() {
    let press = Press::new().await;
    let b = press.b;
    press
        .store
        .schedule_press_edition(b.universe, NOON, true)
        .await
        .unwrap();
    press.store.press_schedule(b.universe, NOON).await.unwrap();
    let draft = EditionDraft {
        masthead: "The Record".into(),
        articles: vec![article("A clock rehearsal", None)],
        figures: vec![],
    };
    let printed = press
        .store
        .publish_press_edition(b.universe, b.epoch, NOON, draft)
        .await
        .unwrap();
    assert!(printed.summary.rehearsal);
    press
        .store
        .set_test_time(NOON + PRESS_DAY_MS)
        .await
        .unwrap();
    let PublicPressView::Editions(page) = press
        .store
        .press_public(
            b.universe,
            PublicPressQuery::Editions {
                before: None,
                limit: 10,
            },
        )
        .await
        .unwrap()
    else {
        panic!("archive expected")
    };
    assert!(page.editions[0].rehearsal);
    let PublicPressView::Edition(issue) = press
        .store
        .press_public(b.universe, PublicPressQuery::Edition(printed.summary.id))
        .await
        .unwrap()
    else {
        panic!("edition expected")
    };
    assert!(issue.summary.rehearsal);
}
