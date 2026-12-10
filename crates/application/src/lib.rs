mod salvage;
pub use salvage::*;
mod opening;
pub use opening::*;
mod api_keys;
pub use api_keys::*;
mod cosmetic_catalog;
pub mod diagnostics;
pub mod player_permissions;
mod request_observation;
pub use cosmetic_catalog::*;
pub use request_observation::*;
mod community_rewards;
mod game_invitation;
pub use community_rewards::*;
pub use game_invitation::*;
mod player_preferences;
pub use player_preferences::*;
pub mod newspaper;
pub use newspaper::*;
pub mod announcements;
mod arrival;
pub use arrival::*;
mod empire_identity;
pub use empire_identity::*;
mod empire_history;
pub use empire_history::*;
mod insignia;
pub use insignia::*;
mod bots;
pub use bots::*;
mod simulation;
pub use simulation::*;
mod report_sharing;
pub use report_sharing::*;
mod report_reads;
pub use report_reads::*;
mod location;
pub use location::*;
mod catalog_view;
mod technical_data;
pub use catalog_view::*;
mod public_universe;
pub use public_universe::*;
mod rankings;
pub use rankings::*;
pub mod report_preview;
pub use orbit_engine::{
    AccountId, Actor, BodyId, CommandId, Epoch, PlayerId, UniverseId, WorkerId,
};
pub use report_preview::report_preview;
mod player_profiles;
mod ports;
pub use player_profiles::*;
mod snapshot;
pub use snapshot::*;
mod scheduling;
pub use scheduling::*;
mod execution;
pub use execution::*;
mod command_window;
pub use command_window::*;
mod session;
pub use ports::*;
pub use session::*;
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("press filing declined: {0}")]
    PressFiling(String),
    #[error(transparent)]
    CommandTime(CommandTimeError),
    #[error("cosmetic access denied")]
    CosmeticDenied,
    #[error("session refresh in progress")]
    SessionRefreshing(u64),
    #[error("snapshot serialization retry")]
    SnapshotRetry,
    #[error("game rejected")]
    GameRejected(orbit_engine::GameError),
    #[error(transparent)]
    BotDenied(BotDenial),
    #[error("automatic universe name pool exhausted")]
    UniverseNamesExhausted,
    #[error("persisted format or content unsupported by this binary")]
    UnsupportedState,
    #[error("signup closed")]
    SignupClosed,
    #[error("universe full")]
    UniverseFull,
    #[error("invalid cursor")]
    InvalidCursor,
    #[error("unsupported protocol")]
    UnsupportedProtocol,
    #[error("epoch changed")]
    EpochChanged,
    #[error("rate limited")]
    RateLimited,
    #[error("storage unavailable")]
    Unavailable,
    #[error("conflict")]
    Conflict,
    #[error("stale claim")]
    StaleClaim,
    #[error("incompatible schema")]
    IncompatibleSchema,
    #[error("corrupt data")]
    CorruptData,
    #[error("not found")]
    NotFound,
}
#[derive(Debug, thiserror::Error)]
pub enum ServiceError {
    #[error(transparent)]
    CommandTime(CommandTimeError),
    #[error("session refresh in progress")]
    SessionRefreshing(u64),
    #[error(transparent)]
    BotDenied(BotDenial),
    #[error("persisted format or content unsupported by this binary")]
    UnsupportedState,
    #[error("universe full")]
    UniverseFull,
    #[error("invalid cursor")]
    InvalidCursor,
    #[error("epoch changed")]
    EpochChanged,
    #[error("unsupported protocol")]
    UnsupportedProtocol,
    #[error("game rejected")]
    GameRejected(orbit_engine::GameError),
    #[error("rate limited")]
    RateLimited,
    #[error("unauthenticated")]
    Unauthenticated,
    #[error("forbidden")]
    Forbidden,
    #[error("malformed")]
    Malformed,
    #[error("conflict")]
    Conflict,
    #[error("unavailable")]
    Unavailable,
    #[error("invariant failure")]
    InvariantFailure,
    #[error("not found")]
    NotFound,
}
impl From<StoreError> for ServiceError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::CommandTime(e) => Self::CommandTime(e),
            StoreError::SessionRefreshing(ms) => Self::SessionRefreshing(ms),
            StoreError::GameRejected(e) => Self::GameRejected(e),
            StoreError::BotDenied(e) => Self::BotDenied(e),
            StoreError::UniverseNamesExhausted => Self::Unavailable,
            StoreError::SignupClosed | StoreError::CosmeticDenied => Self::Forbidden,
            StoreError::UniverseFull => Self::UniverseFull,
            StoreError::InvalidCursor => Self::InvalidCursor,
            StoreError::UnsupportedProtocol => Self::UnsupportedProtocol,
            StoreError::EpochChanged => Self::EpochChanged,
            StoreError::RateLimited => Self::RateLimited,
            StoreError::UnsupportedState => Self::UnsupportedState,
            StoreError::SnapshotRetry | StoreError::Unavailable | StoreError::StaleClaim => {
                Self::Unavailable
            }
            StoreError::Conflict => Self::Conflict,
            StoreError::NotFound => Self::NotFound,
            _ => Self::InvariantFailure,
        }
    }
}
mod views;
pub use views::*;
mod game;
pub use game::*;
pub use orbit_engine::{Command, GameError, Hash, InputId, Quote, QuoteRequest};
mod dto;
pub use dto::*;

mod binding;
pub use binding::*;

mod progression;
pub use progression::*;

mod world;
pub use world::*;

pub use orbit_engine::ReportId;

mod bootstrap;
pub use bootstrap::*;

mod rules_update;
pub use rules_update::*;

mod updates;
pub use updates::*;

mod runtime_status;
pub use runtime_status::*;

mod universe_config;
pub use universe_config::*;
mod setup;
pub use setup::UniverseSetup;

mod alliances;
pub use alliances::*;

mod chat;
pub use chat::*;
mod social;
pub use social::*;

mod world_edit;
pub use world_edit::*;

#[cfg(test)]
fn test_rules(draft: &orbit_engine::RulesData) -> orbit_engine::Ruleset {
    // Some projection tests deliberately use semantically incomplete artifacts.
    let mut wire = serde_json::to_value(draft).unwrap();
    wire["hash"] = serde_json::json!(orbit_engine::hash(&(&wire["artifact"], &wire["speed"])));
    serde_json::from_value(wire).unwrap()
}

mod auth_observation;
pub use auth_observation::*;

mod tutorial;
pub use tutorial::*;
mod mission_sites;
pub use mission_sites::MissionSiteView;

mod alliance_media;
pub use alliance_media::*;

mod asset_store;
pub use asset_store::*;

mod ship_appearance;
pub use ship_appearance::*;
