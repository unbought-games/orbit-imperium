use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(tag = "type", deny_unknown_fields)]
pub enum SalvageAction {
    Briefing,
    Lighthouse {
        planet: Uuid,
        previous: Option<Uuid>,
        order: ArrayOrder,
    },
    Mobilize {
        planet: Uuid,
        quote: Uuid,
    },
    Referendum {
        round: ReserveRound,
        choice: ReserveChoice,
    },
    ClaimRelief,
    DeclineInvitation,
    Decode {
        artifact: Uuid,
    },
    Mount {
        artifact: Uuid,
    },
    Unmount {
        artifact: Uuid,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SalvageRequest {
    pub context: crate::QueryContext,
    pub action: SalvageAction,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArrayOrder {
    Volunteer,
    Distress,
    Withdraw,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveChoice {
    Council,
    Independent,
    Freight,
    Escorts,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReserveRound {
    Mandate,
    Resolution,
    Claim,
}
