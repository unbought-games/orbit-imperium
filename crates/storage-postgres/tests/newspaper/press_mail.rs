use super::*;

async fn mail(press: &Press, b: Binding, query: SocialQuery) -> Result<SocialView, StoreError> {
    press
        .store
        .social_query(SocialQueryRequest {
            context: context(b),
            query,
        })
        .await
}
async fn act(
    press: &Press,
    b: Binding,
    action: SocialAction,
) -> Result<SocialCommandResult, StoreError> {
    press
        .store
        .social_command(SocialCommandRequest {
            context: context(b),
            command_id: command_id_at(AT),
            action,
        })
        .await
}
fn page(cursor: Option<Uuid>, archived: bool, unread_only: bool) -> SocialQuery {
    SocialQuery::PressNotices {
        cursor,
        limit: 1,
        archived,
        unread_only,
    }
}
#[tokio::test]
async fn unified_press_mail_shares_private_read_and_archive_state_with_the_interview_and_never_double_counts()
 {
    let p = Press::new().await;
    let b = p.b;
    let story = p
        .desk(
            p.vera,
            DeskAction::OpenStory {
                title: "Fuel".into(),
                handoff: "Ask the pilot.".into(),
            },
        )
        .await
        .unwrap();
    let interview = p
        .desk(
            p.vera,
            DeskAction::Ask {
                story,
                player: b.player,
                byline: "Vera".into(),
                question: "Which tanker?".into(),
                deadline: NOON,
            },
        )
        .await
        .unwrap();
    let older = mail(&p, b, page(None, false, false))
        .await
        .unwrap()
        .press_notices
        .remove(0);
    let reply = p
        .command(
            b,
            AT,
            PressAction::Reply {
                interview,
                body: "Ask who sold the fuel.".into(),
            },
        )
        .await
        .unwrap();
    let edition = p
        .store
        .publish_press_edition(b.universe, b.epoch, NOON, draft(reply.id))
        .await
        .unwrap();
    let count = || SocialQuery::UnreadSummary {
        include_press: true,
    };
    assert_eq!(
        mail(&p, b, count())
            .await
            .unwrap()
            .unread_counts
            .unwrap()
            .press,
        Some(2)
    );
    assert_eq!(
        mail(
            &p,
            b,
            SocialQuery::UnreadSummary {
                include_press: false
            }
        )
        .await
        .unwrap()
        .unread_counts
        .unwrap()
        .press,
        None
    );
    let latest = mail(&p, b, page(None, false, true)).await.unwrap();
    assert_eq!(latest.press_notices.len(), 1);
    assert!(
        matches!(latest.press_notices[0].content,NoticeContent::Edition{edition:id,..} if id==edition.summary.id)
    );
    let next = mail(&p, b, page(latest.next_cursor, false, true))
        .await
        .unwrap();
    let mention = next.press_notices[0].id;
    assert!(
        matches!(next.press_notices[0].content,NoticeContent::Clipping{clipping,..} if clipping==edition.articles[0].id)
    );
    assert!(next.next_cursor.is_none());
    assert!(matches!(
        act(
            &p,
            p.other,
            SocialAction::HidePressNotice { notice: mention }
        )
        .await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        mail(&p, p.other, page(Some(mention), false, false)).await,
        Err(StoreError::InvalidCursor)
    ));
    act(&p, b, SocialAction::HidePressNotice { notice: mention })
        .await
        .unwrap();
    assert_eq!(
        mail(&p, b, count())
            .await
            .unwrap()
            .unread_counts
            .unwrap()
            .press,
        Some(1)
    );
    assert_eq!(p.inbox(b).await.unread, 1);
    assert!(p.inbox(b).await.notices.iter().all(|n| n.id != mention));
    let archive = mail(&p, b, page(None, true, false)).await.unwrap();
    assert_eq!(archive.press_notices[0].id, mention);
    assert!(!archive.press_notices[0].read);
    act(&p, b, SocialAction::ReadPressNotice { notice: mention })
        .await
        .unwrap();
    act(&p, b, SocialAction::RestorePressNotice { notice: mention })
        .await
        .unwrap();
    assert_eq!(
        mail(&p, b, count())
            .await
            .unwrap()
            .unread_counts
            .unwrap()
            .press,
        Some(1)
    );
    assert!(
        mail(&p, b, page(None, true, false))
            .await
            .unwrap()
            .press_notices
            .is_empty()
    );
    assert!(
        p.inbox(b)
            .await
            .notices
            .iter()
            .find(|n| n.id == mention)
            .unwrap()
            .read
    );
    let conversation = p
        .inbox(b)
        .await
        .notices
        .into_iter()
        .find(|n| n.id == older.id)
        .unwrap();
    let NoticeContent::Interview { replies, .. } = conversation.content else {
        panic!("expected interview")
    };
    assert_eq!(replies.len(), 1);
    assert_eq!(replies[0].body, "Ask who sold the fuel.");
    let disabled = p.store.clone().with_newspaper_enabled(false);
    assert!(matches!(
        disabled
            .social_query(SocialQueryRequest {
                context: context(b),
                query: page(None, false, false)
            })
            .await,
        Err(StoreError::NotFound)
    ));
    assert_eq!(
        disabled
            .social_query(SocialQueryRequest {
                context: context(b),
                query: count()
            })
            .await
            .unwrap()
            .unread_counts
            .unwrap()
            .press,
        Some(0)
    );
}
