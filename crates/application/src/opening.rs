use crate::PlayerId;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpeningStatus {
    pub beat: Option<String>,
    pub discovery: Option<OpeningDiscovery>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct OpeningDiscovery {
    pub source_id: Uuid,
    pub player: Option<PlayerId>,
    pub at_ms: i64,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub enum OpeningMail {
    Inbox,
    Read {
        channel: String,
        inbound: Uuid,
    },
    Reply {
        channel: String,
        inbound: Uuid,
        body: String,
    },
}
