use crate::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum SocialAction {
    ArchiveInbox { targets: Vec<InboxMoveTarget> },
    RestoreInbox { targets: Vec<InboxMoveTarget> },
    Send { player: PlayerId, body: String },
    Read { player: PlayerId, message: Uuid },
    Hide { player: PlayerId, message: Uuid },
    Restore { player: PlayerId, message: Uuid },
    Circular { alliance: Uuid, body: String },
    ReadApplication { application: Uuid },
    ReadPressNotice { notice: Uuid },
    HidePressNotice { notice: Uuid },
    RestorePressNotice { notice: Uuid },
    ReadCircular { circular: Uuid },
    HideCircular { circular: Uuid },
    RestoreCircular { circular: Uuid },
    RequestFriend { player: PlayerId },
    AcceptFriend { player: PlayerId, request: Uuid },
    RemoveFriend { player: PlayerId, request: Uuid },
    Block { player: PlayerId },
    Unblock { player: PlayerId },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum InboxMoveTarget {
    Report { report: orbit_engine::ReportId },
    Conversation { player: PlayerId, message: Uuid },
    Circular { circular: Uuid },
    PressNotice { notice: Uuid },
}

impl SocialAction {
    pub fn inbox_move(&self) -> Option<(&[InboxMoveTarget], bool)> {
        match self {
            Self::ArchiveInbox { targets } => Some((targets, true)),
            Self::RestoreInbox { targets } => Some((targets, false)),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum SocialQuery {
    UnreadSummary {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        include_press: bool,
    },
    PressNotices {
        cursor: Option<Uuid>,
        limit: u32,
        #[serde(default)]
        archived: bool,
        #[serde(default)]
        unread_only: bool,
    },
    Conversations {
        cursor: Option<Uuid>,
        limit: u32,
    },
    ArchivedConversations {
        cursor: Option<Uuid>,
        limit: u32,
    },
    Messages {
        player: PlayerId,
        before: Option<Uuid>,
        after: Option<Uuid>,
        limit: u32,
    },
    Circulars {
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        include_application_notices: bool,
        cursor: Option<Uuid>,
        limit: u32,
    },
    ArchivedCirculars {
        cursor: Option<Uuid>,
        limit: u32,
    },
    Contacts {
        kind: ContactKind,
        cursor: Option<Uuid>,
        limit: u32,
    },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ContactKind {
    Friends,
    Requests,
    Blocks,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialQueryRequest {
    pub context: QueryContext,
    pub query: SocialQuery,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialCommandRequest {
    pub context: QueryContext,
    pub command_id: Uuid,
    pub action: SocialAction,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialCommandResult {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewer_revision: Option<String>,
    pub command_id: Uuid,
    pub message: Option<Uuid>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialMessage {
    pub id: Uuid,
    pub sequence: String,
    pub sender: PlayerId,
    pub body: String,
    pub sent_at: i64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialContact {
    pub player: PlayerId,
    pub username: String,
    pub blocked: bool,
    pub request: Option<Uuid>,
    pub requested_by: Option<PlayerId>,
    pub accepted: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialConversation {
    pub contact: SocialContact,
    pub latest: SocialMessage,
    pub unread: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialCircular {
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automated: bool,
    pub id: Uuid,
    pub alliance: Uuid,
    pub alliance_name: String,
    pub alliance_tag: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sender: Option<PlayerId>,
    pub sender_name: String,
    pub body: String,
    pub sent_at: i64,
    pub read: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationNotice {
    pub created_at: i64,
    pub read: bool,
    pub id: Uuid,
    pub username: String,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialUnreadCounts {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub press: Option<u32>,
    pub conversations: u32,
    pub circulars: u32,
    pub applications: u32,
    pub reports: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialView {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread_counts: Option<SocialUnreadCounts>,
    pub binding: Binding,
    pub request_id: Uuid,
    pub conversations: Vec<SocialConversation>,
    pub messages: Vec<SocialMessage>,
    pub circulars: Vec<SocialCircular>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub application_notices: Vec<ApplicationNotice>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub press_notices: Vec<PressNotice>,
    pub contacts: Vec<SocialContact>,
    pub contact: Option<SocialContact>,
    pub next_cursor: Option<Uuid>,
}
/// Validate before the transaction. Render Markdown only on the client; never store HTML.
pub fn valid_social_body(body: &str) -> bool {
    body.len() <= 16000 && body.chars().count() <= 4000 && readable_public_text(body)
}

/// Public copy may contain paragraphs and tabs. Exclude invisible control
/// and bidirectional override characters regardless of the publication format.
pub fn readable_public_text(body: &str) -> bool {
    !body.trim().is_empty()
        && !body.chars().any(|c| {
            (c.is_control() && c != '\n' && c != '\t' && c != '\r')
                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}
impl<S: GameStore> GameService<S> {
    pub async fn social_query(
        &self,
        p: Principal,
        q: SocialQueryRequest,
    ) -> Result<SocialView, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        self.store.social_query(q).await.map_err(Into::into)
    }
    pub async fn social_command(
        &self,
        p: Principal,
        q: SocialCommandRequest,
    ) -> Result<SocialCommandResult, ServiceError> {
        Self::principal(p, q.context.binding)?;
        if let Some((targets, _)) = q.action.inbox_move()
            && !(1..=500).contains(&targets.len())
        {
            return Err(ServiceError::Malformed);
        }
        self.store.social_command(q).await.map_err(Into::into)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unread_summary_accepts_no_paging_or_identity_fields() {
        assert!(
            serde_json::from_value::<SocialQuery>(serde_json::json!({"type":"UnreadSummary"}))
                .is_ok()
        );
        assert!(
            serde_json::from_value::<SocialQuery>(
                serde_json::json!({"type":"UnreadSummary","limit":1})
            )
            .is_err()
        );
    }
    #[test]
    fn markdown_bounds() {
        assert!(valid_social_body("**Hello**\n> world"));
        assert!(valid_social_body(&"🌌".repeat(4000)));
        for body in [
            " \n".to_string(),
            "x".repeat(4001),
            "hello\0".into(),
            "hi\u{202e}".into(),
        ] {
            assert!(!valid_social_body(&body));
        }
    }
}
