mod api_keys;
pub mod press_art;
pub mod press_worker;

mod arrival;
mod community_rewards;
mod empire_identity;
mod game_invitations;
mod player_preferences;
pub use empire_identity::grant_cosmetic;
mod empire_history;
pub use empire_history::{correct_history_event, record_campaign_closure, record_campaign_result};
mod alliance_identity;
mod alliance_media;
mod alliance_presentation;
mod alliances;
mod bots;
mod chat;
mod colonization;
mod destination;
mod empire_deletion;
mod holding;
mod insignias;
mod moon_removal;
mod moons;
pub mod opening_bell;
pub mod press_art_evidence;
pub mod press_evidence;
mod public_universe;
pub use public_universe::PublicationClaim;
mod ranking_scores;
mod rankings;
mod report_sharing;
mod social;
use orbit_application::StoreError;
use sqlx::{PgPool, postgres::PgPoolOptions};
mod enrollment;
mod universe_config;
pub use universe_config::{SetupOutcome, UniverseConfigChange};
mod pools;
pub use pools::{PoolLimits, PoolSnapshot};
mod migrations;
pub use migrations::MigrationError;
mod activity;
mod analytics;
mod retention;
pub mod worker_observation;
pub use activity::with_activity_collection;
mod identity;
mod keel;
mod lighthouse;
mod mobilization;
mod native_sessions;
mod oidc;
mod oidc_wait;
mod recruitment;
pub mod referendum;
mod salvage;
#[cfg(feature = "test-support")]
mod seed;
mod warfare;
#[derive(Clone)]
pub struct PgStore {
    pub(crate) newspaper_enabled: bool,
    pub(crate) press_art_cosmetics: std::sync::Arc<press_art_evidence::PressArtCosmetics>,
    pool: PgPool,
    workloads: pools::WorkloadPools,
    native_session_idle_seconds: u32,
    admission_limit: i64,
    legacy_universe_config: bool,
    scan_cursors: std::sync::Arc<scoped_ordering::ScanCursors>,
    retention_positions: std::sync::Arc<retention::ScanPositions>,
    observer: std::sync::Arc<dyn orbit_application::RuntimeObserver>,
    update_hub: std::sync::Arc<update_signals::UpdateHub>,
    refresh_waiters: std::sync::Arc<oidc_wait::Waiters>,
}
impl PgStore {
    pub fn with_newspaper_enabled(mut self, enabled: bool) -> Self {
        self.newspaper_enabled = enabled;
        self
    }

    pub async fn connect(url: &str) -> Result<Self, StoreError> {
        let pool = PgPoolOptions::new()
            .max_connections(10)
            .acquire_timeout(std::time::Duration::from_secs(3))
            .connect(url)
            .await
            .map_err(db_error)?;
        Ok(Self {
            newspaper_enabled: false,
            press_art_cosmetics: Default::default(),
            workloads: pools::WorkloadPools::shared(
                &pool,
                PgPoolOptions::new()
                    .max_connections(2)
                    .acquire_timeout(std::time::Duration::from_secs(3))
                    .connect_lazy(url)
                    .map_err(db_error)?,
            ),
            pool,
            native_session_idle_seconds: orbit_application::NATIVE_SESSION_IDLE_SECONDS,
            admission_limit: 60,
            legacy_universe_config: false,
            refresh_waiters: Default::default(),
            update_hub: Default::default(),
            scan_cursors: Default::default(),
            retention_positions: Default::default(),
            observer: std::sync::Arc::new(orbit_application::NoopRuntimeObserver),
        })
    }
}
fn db_error(error: sqlx::Error) -> StoreError {
    if error.as_database_error().and_then(|e| e.code()).as_deref() == Some("40001") {
        return StoreError::SnapshotRetry;
    }
    if let sqlx::Error::Database(ref db) = error
        && db.code().as_deref() == Some("PON01")
    {
        return StoreError::UniverseNamesExhausted;
    }

    if matches!(
        &error,
        sqlx::Error::Decode(_)
            | sqlx::Error::ColumnDecode { .. }
            | sqlx::Error::ColumnNotFound(_)
            | sqlx::Error::TypeNotFound { .. }
            | sqlx::Error::RowNotFound
    ) {
        return StoreError::CorruptData;
    }
    if let sqlx::Error::Database(ref db) = error
        && matches!(db.code().as_deref(), Some("42P01" | "42703"))
    {
        return StoreError::IncompatibleSchema;
    }

    if let sqlx::Error::Database(ref db) = error
        && db.is_unique_violation()
    {
        return StoreError::Conflict;
    }
    // Never include driver text, constraint names or SQL values.
    orbit_application::orbit_log!(
        WARN,
        event = "database_operation_failed",
        stage = "storage",
        error_code = "StorageUnavailable",
        diagnostic = connection_diagnostic(&error),
        commit_outcome = "unknown"
    );
    StoreError::Unavailable
}
// Keep arbitrary driver messages (which can contain credentials or SQL values) out of logs.
fn connection_diagnostic(error: &sqlx::Error) -> &'static str {
    match error {
        sqlx::Error::PoolTimedOut => {
            "connection pool timed out; check database host/port reachability and pool capacity; for local Docker check the published port with docker compose port db 5432"
        }
        sqlx::Error::Io(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
            "connection refused; check that PostgreSQL is running and its port is published"
        }
        sqlx::Error::Io(_) => "database connection I/O failed",
        sqlx::Error::Tls(_) => "database TLS negotiation failed; check TLS configuration",
        sqlx::Error::Configuration(_) => "invalid database connection configuration",
        sqlx::Error::Protocol(_) => "database protocol error",
        sqlx::Error::PoolClosed => "database connection pool is closed",
        sqlx::Error::Database(db) if db.code().as_deref() == Some("28P01") => {
            "password authentication failed; check DATABASE_URL and the database role password; existing PostgreSQL volumes retain their original password"
        }
        _ => "database request failed",
    }
}
mod admission;
mod newspaper;
mod progression_state;
mod runtime_barriers;
mod runtime_control;
mod runtime_status;
mod scope_references;
mod scoped_commit;
mod scoped_facts;
mod scoped_ordering;
mod snapshots;
mod update_signals;
mod updates;
mod views;
mod world;

mod startup;
pub use startup::{ServerGuard, StartupError};
mod audit;
pub use audit::AuditError;

mod command_window;
mod commit;
mod facts;
mod opening;
mod opening_control;
mod opening_mail;
mod opening_worker;
mod ordering;
mod paired_activity;

impl PgStore {
    pub async fn universes(&self) -> Result<Vec<orbit_engine::UniverseId>, StoreError> {
        Ok(
            sqlx::query_scalar::<_, uuid::Uuid>("SELECT id FROM universes ORDER BY id")
                .fetch_all(&self.pool)
                .await
                .map_err(db_error)?
                .into_iter()
                .map(Into::into)
                .collect(),
        )
    }
}
mod entities;
#[cfg(feature = "test-support")]
mod faults;

impl PgStore {
    pub fn with_admission_limit(mut self, limit: i64) -> Result<Self, StoreError> {
        if !(1..=10000).contains(&limit) {
            return Err(StoreError::Conflict);
        }
        self.admission_limit = limit;
        Ok(self)
    }
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;

    #[test]
    fn connection_failures_have_actionable_diagnostics() {
        let timeout = connection_diagnostic(&sqlx::Error::PoolTimedOut);
        assert!(timeout.contains("host/port"));
        let refused = connection_diagnostic(&sqlx::Error::Io(std::io::Error::from(
            std::io::ErrorKind::ConnectionRefused,
        )));
        assert!(refused.contains("connection refused"));
    }

    #[test]
    fn diagnostics_do_not_include_raw_connection_errors() {
        for error in [
            sqlx::Error::Protocol("private connection details".into()),
            sqlx::Error::Configuration("private connection details".into()),
            sqlx::Error::Io(std::io::Error::other("private connection details")),
        ] {
            assert!(!connection_diagnostic(&error).contains("private connection details"));
        }
    }
}

mod progression;

mod binding;

mod bootstrap;
#[cfg(feature = "test-support")]
pub use bootstrap::MvpAccount;

mod rules_update;

mod world_edit;

mod attack_groups;

mod phalanx;

mod inbox_reads;
mod objectives;
mod report_pages;
mod report_reads;
mod tutorial;

mod mission_sites;

mod ship_appearances;
