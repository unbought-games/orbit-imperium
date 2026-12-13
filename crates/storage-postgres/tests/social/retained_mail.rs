use super::*;

impl Fixture {
    // The membership is removed after alliance and relationship cleanup. Migration
    // 0030 deliberately keeps the player and their messages at this boundary.
    async fn remove_membership(&self, p: usize) {
        let b = self.bindings[p];
        let result =
            sqlx::query("DELETE FROM universe_memberships WHERE universe=$1 AND player=$2")
                .bind(b.universe.0)
                .bind(b.player.0)
                .execute(&self.pool)
                .await
                .unwrap();
        assert_eq!(result.rows_affected(), 1);
    }

    async fn mark_removed(&self, p: usize) {
        let b = self.bindings[p];
        sqlx::query("UPDATE player_policies SET data=jsonb_set(data,'{lifecycle}', '\"Removed\"') WHERE universe=$1 AND id=$2")
            .bind(b.universe.0)
            .bind(b.player.0)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn read_mail(&self, p: usize, query: SocialQuery) -> (StatusCode, Value) {
        let binding = self.bindings[p];
        let request = SocialQueryRequest {
            context: QueryContext {
                binding,
                request_id: Uuid::new_v4(),
            },
            query,
        };
        http(
            &orbit_transport_http::router(self.store.clone(), social_config()),
            &format!("/v1/universes/{}/social/query", binding.universe),
            Some(serde_json::to_value(request).unwrap()),
            Some(&self.sessions[p]),
            Some("https://game.test"),
            true,
        )
        .await
    }
}

#[tokio::test]
async fn retained_thread_survives_peer_removal_without_opening_access_to_strangers() {
    let f = Fixture::new().await;
    let player = f.bindings[0].player;
    let message = f.send(0, 1, "Retained").await;
    let other = f.send(2, 1, "Still here").await;
    let inbox = || SocialQuery::Conversations {
        cursor: None,
        limit: 50,
    };
    assert_eq!(f.read_mail(1, inbox()).await.0, StatusCode::OK);
    f.remove_membership(0).await;
    // A missing identity alone is not proof of removal. Simulate inconsistent
    // data, then supply the removal fact and retry the same authenticated read.
    let (status, problem) = f.read_mail(1, inbox()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(problem["code"], "NotFound");
    f.mark_removed(0).await;

    let (status, body) = f.read_mail(1, inbox()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = serde_json::from_value::<SocialView>(body)
        .unwrap()
        .conversations;
    assert_eq!(rows.len(), 2);
    let retained = rows.iter().find(|row| row.latest.id == message).unwrap();
    assert_eq!(retained.contact.player, player);
    assert_eq!(retained.contact.username, "Former empire");
    assert!(retained.unread);
    assert!(
        rows.iter()
            .any(|row| row.latest.id == other && row.contact.username != "Former empire")
    );
    let history = || f.messages(0, None, None, 50);
    let thread = f.query(1, history()).await;
    assert_eq!(thread.contact.unwrap().username, "Former empire");
    assert_eq!(thread.messages[0].body, "Retained");
    f.social(1, SocialAction::Read { player, message }).await;
    f.social(1, SocialAction::Hide { player, message }).await;
    let archive = f
        .query(
            1,
            SocialQuery::ArchivedConversations {
                cursor: None,
                limit: 50,
            },
        )
        .await;
    assert_eq!(archive.conversations[0].latest.id, message);
    assert!(!archive.conversations[0].unread);
    f.social(1, SocialAction::Restore { player, message }).await;
    assert_eq!(f.query(1, inbox()).await.conversations.len(), 2);

    let (status, problem) = f.read_mail(2, history()).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(problem["code"], "NotFound");
    for action in [
        SocialAction::Send {
            player,
            body: "New".into(),
        },
        SocialAction::RequestFriend { player },
    ] {
        assert!(matches!(
            f.store.social_command(f.social_request(1, action)).await,
            Err(StoreError::NotFound)
        ));
    }
}

#[tokio::test]
async fn retained_circular_survives_sender_removal_only_for_its_recipients() {
    let f = Fixture::new().await;
    let alliance = f.create(0, "Mail alliance", "MAIL").await;
    f.update(0, alliance, AllianceRecruitment::Open).await;
    f.command(1, AllianceAction::Join { alliance }, None).await;
    let circular = f
        .social(
            0,
            SocialAction::Circular {
                alliance,
                body: "Delivered".into(),
            },
        )
        .await
        .message
        .unwrap();
    let revision = f.detail(0, alliance).await.revision;
    f.command(0, AllianceAction::Disband { alliance }, Some(revision))
        .await;
    f.mark_removed(0).await;
    f.remove_membership(0).await;
    let inbox = || SocialQuery::Circulars {
        cursor: None,
        limit: 50,
        include_application_notices: true,
    };
    let (status, body) = f.read_mail(1, inbox()).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = serde_json::from_value::<SocialView>(body)
        .unwrap()
        .circulars;
    assert_eq!(rows[0].sender_name, "Former empire");
    assert_eq!(rows[0].sender, Some(f.bindings[0].player));
    assert_eq!(rows[0].body, "Delivered");
    assert!(f.query(2, inbox()).await.circulars.is_empty());
    f.social(1, SocialAction::HideCircular { circular }).await;
    let archive = f
        .query(
            1,
            SocialQuery::ArchivedCirculars {
                cursor: None,
                limit: 50,
            },
        )
        .await;
    assert_eq!(archive.circulars[0].id, circular);
}
