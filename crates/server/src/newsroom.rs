//! Private universe newspaper worker. `run_at` is the explicit local CLI entry
//! point. Only the caller reads configuration or selects a development universe.
#[path = "press_worker/agent.rs"]
mod agent;
#[path = "press_worker/catalog.rs"]
mod catalog;
#[path = "press_worker/harness.rs"]
mod harness;
#[path = "press_worker/mcp.rs"]
mod mcp;
#[path = "press_worker/prompts.rs"]
mod prompts;

use orbit_application::UniverseId;
use orbit_storage_postgres::PgStore;
use std::time::Duration;
use tokio::sync::watch;

#[derive(Clone)]
pub struct PressConfig {
    api_key: String,
    editor_model: String,
    writer_model: String,
    pub(crate) image_model: String,
}
impl PressConfig {
    pub(crate) fn caption_model(&self, desk: &str) -> &str {
        if matches!(desk, "editor" | "editorial") {
            &self.editor_model
        } else {
            &self.writer_model
        }
    }
    pub(crate) fn openai_key(&self) -> &str {
        &self.api_key
    }
    pub fn new(api_key: String, editor_model: String, writer_model: String) -> Self {
        Self {
            api_key,
            editor_model,
            writer_model,
            image_model: "gpt-image-2.6-flare".into(),
        }
    }
}
pub(crate) fn responses_endpoint() -> Result<String, String> {
    agent::endpoint()
}
pub async fn run(store: PgStore, config: PressConfig, mut drain: watch::Receiver<bool>) {
    let runtime = match agent::Runtime::new(store.clone(), config).await {
        Ok(runtime) => runtime,
        Err(error) => {
            tracing::error!(event="press_worker_start_failed", %error);
            return;
        }
    };
    let runtime = std::sync::Arc::new(runtime);
    let mut active = tokio::task::JoinSet::new();
    let mut scan = tokio::time::interval(Duration::from_secs(3));
    scan.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    while !*drain.borrow() {
        tokio::select! {
            _=drain.changed()=>return,
            completion=active.join_next(), if !active.is_empty()=>{
                if let Some(Err(error))=completion {
                    tracing::error!(event="press_turn_task_failed",%error);
                }
            }
            _=scan.tick()=>{
                match store.universes().await {
                    Ok(universes)=>for universe in universes {
                        let now=chrono::Utc::now().timestamp_millis();
                        match runtime.poll(universe,now).await {
                            Ok((_,Some(turn)))=>{
                                let runtime=runtime.clone();
                                active.spawn(async move {
                                    if let Err(error)=runtime.work(turn,now,false).await {
                                        tracing::debug!(event="press_work_released",%universe,%error);
                                    }
                                });
                            }
                            Ok((_,None))=>{}
                            Err(error)=>tracing::warn!(event="press_scan_failed",%universe,%error),
                        }
                    }
                    Err(error)=>tracing::warn!(event="press_scan_failed",%error),
                }
            }
        }
    }
}

/// Run one claim on the same clock as the deployed worker, inside a disposable
/// development database. The CLI checks isolation before entering this path.
pub async fn local_issue(
    store: PgStore,
    config: PressConfig,
    universe: UniverseId,
    at: i64,
) -> Result<(), String> {
    let runtime = agent::Runtime::new(store.clone(), config).await?;
    if let Some(turn) = store
        .newsroom_tick(universe, at)
        .await
        .map_err(|e| e.to_string())?
    {
        runtime.work(turn, at, true).await?;
    }
    Ok(())
}

pub struct RehearsalRun {
    pub deadline: i64,
    pub completed_rounds: usize,
    pub failed_rounds: usize,
}

/// Give each due session one opportunity at an operator-supplied instant.
pub async fn run_at(
    store: PgStore,
    config: PressConfig,
    universe: UniverseId,
    at_ms: i64,
    single_step: bool,
) -> Result<RehearsalRun, String> {
    use orbit_storage_postgres::press_worker::{DAY_MS, edition_noon};
    let today = edition_noon(at_ms);
    let already_closed = store
        .press_closed_today(universe, today)
        .await
        .map_err(|e| e.to_string())?;
    let target = if already_closed && at_ms > today {
        today + DAY_MS
    } else {
        today
    };
    let mut receipt = RehearsalRun {
        deadline: target,
        completed_rounds: 0,
        failed_rounds: 0,
    };
    // Repeating a closing instant reports the stored outcome without starting
    // tomorrow's reporting. An instant after a closed deadline can open tomorrow.
    if already_closed && target == today {
        return Ok(receipt);
    }
    store
        .schedule_press_edition(universe, at_ms, true)
        .await
        .map_err(|e| e.to_string())?;
    while store
        .press_close_due(universe, at_ms)
        .await
        .map_err(|e| e.to_string())?
    {
        if single_step
            || store
                .press_closed_today(universe, target)
                .await
                .map_err(|e| e.to_string())?
        {
            return Ok(receipt);
        }
    }
    let mut sessions = store
        .press_rehearsal_sessions(universe, target, at_ms)
        .await
        .map_err(|e| e.to_string())?;
    let runtime = agent::Runtime::new(store.clone(), config).await?;
    while !sessions.is_empty() {
        let Some(turn) = store
            .press_claim_from(universe, at_ms, Some(target), Some(&sessions))
            .await
            .map_err(|e| e.to_string())?
        else {
            break;
        };
        sessions.retain(|id| *id != turn.id);
        match runtime.work(turn, at_ms, true).await {
            Ok(()) => receipt.completed_rounds += 1,
            Err(error) => {
                receipt.failed_rounds += 1;
                tracing::warn!(event="press_rehearsal_work_released",%universe,%error);
            }
        }
        if single_step {
            break;
        }
    }
    Ok(receipt)
}
