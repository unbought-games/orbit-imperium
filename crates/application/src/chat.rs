use crate::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Direct rooms are addressed by the other player. Alliance IDs keep drafts and
/// retries addressed to their original alliance across membership changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ChatRoom {
    Global,
    Alliance { alliance: Uuid },
    Direct { player: PlayerId },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ChatQuery {
    Rooms,
    History { room: ChatRoom },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum ChatAction {
    Send { room: ChatRoom, body: String },
    Read { room: ChatRoom, through: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatQueryRequest {
    pub context: QueryContext,
    pub query: ChatQuery,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatCommandRequest {
    pub context: QueryContext,
    pub command_id: Uuid,
    pub action: ChatAction,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatCommandResult {
    pub command_id: Uuid,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatMessage {
    pub id: Uuid,
    pub sequence: String,
    pub sender: PlayerId,
    pub sender_name: String,
    pub body: String,
    pub sent_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatRoomSummary {
    pub room: ChatRoom,
    pub label: String,
    pub unread: u32,
    pub read_through: String,
    pub latest: Option<ChatMessage>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChatView {
    pub binding: Binding,
    pub request_id: Uuid,
    pub rooms: Vec<ChatRoomSummary>,
    pub messages: Vec<ChatMessage>,
}

pub fn valid_chat_body(body: &str) -> bool {
    body.chars().count() <= 1000 && valid_social_body(body)
}

impl<S: GameStore> GameService<S> {
    pub async fn chat_query(
        &self,
        p: Principal,
        q: ChatQueryRequest,
    ) -> Result<ChatView, ServiceError> {
        Self::principal(p, q.context.binding)?;
        self.store.bot_observe(q.context.binding).await?;
        self.store.chat_query(q).await.map_err(Into::into)
    }
    pub async fn chat_command(
        &self,
        p: Principal,
        q: ChatCommandRequest,
    ) -> Result<ChatCommandResult, ServiceError> {
        Self::principal(p, q.context.binding)?;
        if let ChatAction::Send { body, .. } = &q.action
            && !valid_chat_body(body)
        {
            return Err(ServiceError::Malformed);
        }
        self.store.chat_command(q).await.map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chat_text_limit_counts_unicode_characters_and_rejects_blank_or_control_text() {
        assert!(valid_chat_body(&"🌍".repeat(1000)));
        assert!(!valid_chat_body(&"🌍".repeat(1001)));
        assert!(!valid_chat_body("  \n "));
        assert!(!valid_chat_body("abc\0def"));
    }
}
