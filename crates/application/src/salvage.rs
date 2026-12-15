use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum SalvageAction {
    Briefing,
    ClaimRelief,
    DeclineInvitation,
    Decode { artifact: Uuid },
    Mount { artifact: Uuid },
    Unmount { artifact: Uuid },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalvageRequest {
    pub context: crate::QueryContext,
    pub action: SalvageAction,
}
