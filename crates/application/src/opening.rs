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
