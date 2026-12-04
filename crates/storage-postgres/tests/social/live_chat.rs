use super::*;

fn context(f: &Fixture, p: usize) -> QueryContext {
    QueryContext {
        binding: f.bindings[p],
        request_id: Uuid::new_v4(),
    }
}
fn command(f: &Fixture, p: usize, action: ChatAction) -> ChatCommandRequest {
    ChatCommandRequest {
        context: context(f, p),
        command_id: Uuid::new_v4(),
        action,
    }
}
async fn history(f: &Fixture, p: usize, room: ChatRoom) -> Result<ChatView, StoreError> {
    f.store
        .chat_query(ChatQueryRequest {
            context: context(f, p),
            query: ChatQuery::History { room },
        })
        .await
}
async fn send(f: &Fixture, p: usize, room: ChatRoom, body: &str) {
    f.store
        .chat_command(command(
            f,
            p,
            ChatAction::Send {
                room,
                body: body.into(),
            },
        ))
        .await
        .unwrap();
}
async fn acknowledge(f: &Fixture, p: usize, room: ChatRoom, message: &ChatMessage) {
    f.store
        .chat_command(command(
            f,
            p,
            ChatAction::Read {
                room,
                through: message.sequence.clone(),
            },
        ))
        .await
        .unwrap();
}
#[tokio::test]
async fn alliance_visibility_begins_at_each_join_even_during_the_same_millisecond() {
    let f = Fixture::new().await;
    let alliance = f.create(0, "Astra Alliance", "AST").await;
    let room = ChatRoom::Alliance { alliance };
    f.update(0, alliance, AllianceRecruitment::Open).await;
    send(&f, 0, room, "Before join").await;
    assert!(matches!(
        history(&f, 1, room).await,
        Err(StoreError::NotFound)
    ));
    f.command(1, AllianceAction::Join { alliance }, None).await;
    assert!(history(&f, 1, room).await.unwrap().messages.is_empty());
    send(&f, 0, room, "Flight plan").await;
    let inbox = history(&f, 1, room).await.unwrap();
    assert_eq!(inbox.messages.len(), 1);
    assert_eq!(inbox.messages[0].body, "Flight plan");
    assert_eq!(inbox.rooms[0].unread, 1);
    let revision = f.detail(1, alliance).await.revision;
    f.command(1, AllianceAction::Leave { alliance }, Some(revision))
        .await;
    assert!(matches!(
        history(&f, 1, room).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        f.store
            .chat_command(command(
                &f,
                1,
                ChatAction::Send {
                    room,
                    body: "stale draft".into()
                }
            ))
            .await,
        Err(StoreError::NotFound)
    ));
    send(&f, 0, room, "During absence").await;
    f.command(1, AllianceAction::Join { alliance }, None).await;
    assert!(history(&f, 1, room).await.unwrap().messages.is_empty());
    assert_eq!(history(&f, 0, room).await.unwrap().messages.len(), 3);
}

#[tokio::test]
async fn direct_retries_and_read_watermarks_are_private_and_monotonic() {
    let f = Fixture::new().await;
    let outgoing = ChatRoom::Direct {
        player: f.bindings[1].player,
    };
    let incoming = ChatRoom::Direct {
        player: f.bindings[0].player,
    };
    let q = command(
        &f,
        0,
        ChatAction::Send {
            room: outgoing,
            body: "debris at 1:20:4".into(),
        },
    );
    let (first, retry) = tokio::join!(
        f.store.chat_command(q.clone()),
        f.store.chat_command(q.clone())
    );
    assert_eq!(first.unwrap().command_id, retry.unwrap().command_id);
    let mut reused = q;
    reused.action = ChatAction::Send {
        room: outgoing,
        body: "different intent".into(),
    };
    assert!(matches!(
        f.store.chat_command(reused).await,
        Err(StoreError::Conflict)
    ));
    send(&f, 0, outgoing, "second").await;
    let page = history(&f, 1, incoming).await.unwrap();
    assert_eq!(page.messages.len(), 2);
    assert_eq!(page.rooms[0].unread, 2);
    assert!(history(&f, 2, incoming).await.unwrap().messages.is_empty());
    acknowledge(&f, 1, incoming, &page.messages[0]).await;
    assert_eq!(history(&f, 1, incoming).await.unwrap().rooms[0].unread, 1);
    acknowledge(&f, 1, incoming, &page.messages[1]).await;
    acknowledge(&f, 1, incoming, &page.messages[0]).await;
    let read = history(&f, 1, incoming).await.unwrap().rooms.remove(0);
    assert_eq!(read.read_through, page.messages[1].sequence);
    assert_eq!(read.unread, 0);
    assert!(matches!(
        f.store
            .chat_command(command(
                &f,
                2,
                ChatAction::Read {
                    room: incoming,
                    through: page.messages[1].sequence.clone()
                }
            ))
            .await,
        Err(StoreError::NotFound)
    ));
}
#[tokio::test]
async fn block_and_global_switch_gate_history_indicators_sends_and_fanout() {
    let f = Fixture::new().await;
    let a = f.bindings[0];
    let b = f.bindings[1];
    send(&f, 0, ChatRoom::Global, "visible first").await;
    f.social(1, SocialAction::Block { player: a.player }).await;
    let start = f
        .store
        .read_updates(b, None, 64)
        .await
        .unwrap()
        .items
        .remove(0)
        .cursor;
    send(&f, 0, ChatRoom::Global, "hidden second").await;
    let hidden = history(&f, 1, ChatRoom::Global).await.unwrap();
    assert!(hidden.messages.is_empty());
    assert_eq!(hidden.rooms[0].unread, 0);
    assert!(hidden.rooms[0].latest.is_none());
    assert!(
        f.store
            .read_updates(b, start.as_deref(), 64)
            .await
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        history(&f, 2, ChatRoom::Global)
            .await
            .unwrap()
            .messages
            .len(),
        2
    );
    for (p, other) in [(0, b.player), (1, a.player)] {
        assert!(matches!(
            f.store
                .chat_command(command(
                    &f,
                    p,
                    ChatAction::Send {
                        room: ChatRoom::Direct { player: other },
                        body: "blocked".into()
                    }
                ))
                .await,
            Err(StoreError::NotFound)
        ));
    }
    f.store
        .set_global_chat_enabled(a.universe, false)
        .await
        .unwrap();
    assert!(matches!(
        history(&f, 0, ChatRoom::Global).await,
        Err(StoreError::NotFound)
    ));
    assert!(matches!(
        f.store
            .chat_command(command(
                &f,
                0,
                ChatAction::Send {
                    room: ChatRoom::Global,
                    body: "room closed".into()
                }
            ))
            .await,
        Err(StoreError::NotFound)
    ));
    let disabled = f
        .store
        .chat_query(ChatQueryRequest {
            context: context(&f, 2),
            query: ChatQuery::Rooms,
        })
        .await
        .unwrap();
    assert!(disabled.rooms.is_empty());
    f.store
        .set_global_chat_enabled(a.universe, true)
        .await
        .unwrap();
    assert_eq!(
        history(&f, 2, ChatRoom::Global)
            .await
            .unwrap()
            .messages
            .len(),
        2
    );
}

#[tokio::test]
async fn global_scrollback_window_keeps_its_older_retained_messages() {
    let f = Fixture::new().await;
    let b = f.bindings[0];
    // Arrange the retained transcript without exercising 55 independent
    // transactions; query limits and storage retention are the regression.
    sqlx::query("INSERT INTO chat_messages(id,universe,epoch,room,sender,sender_name,body,sent_at)
        SELECT gen_random_uuid(),$1,$2,'global',$3,'Sender','Message '||n,1000 FROM generate_series(1,55) n ORDER BY n")
        .bind(b.universe.0).bind(b.epoch.0).bind(b.player.0).execute(&f.pool).await.unwrap();
    let page = history(&f, 1, ChatRoom::Global).await.unwrap();
    assert_eq!(page.messages.len(), 50);
    assert_eq!(page.messages[0].body, "Message 6");
    assert_eq!(page.messages[49].body, "Message 55");
    assert_eq!(page.rooms[0].unread, 50);
    let retained: i64 = sqlx::query_scalar("SELECT count(*) FROM chat_messages WHERE universe=$1")
        .bind(b.universe.0)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(retained, 55);
}
