//! Private universe newspaper worker. `run_at` is the explicit local CLI entry
//! point. Only the caller reads configuration or selects a development universe.
#[path = "press_worker/agent.rs"]
mod agent;
#[path = "press_worker/catalog.rs"]
mod catalog;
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
    while !*drain.borrow() {
        tokio::select! {
            _=drain.changed()=>return,
            result=store.universes()=>match result {
                Ok(ids)=>for id in ids {
                    let now=chrono::Utc::now().timestamp_millis();
                    tokio::select!{
                        _=drain.changed()=>return,
                        result=runtime.step(id,now,false)=>if let Err(error)=result {
                            tracing::warn!(event="press_turn_failed",universe=%id,%error);
                        }
                    }
                },
                Err(error)=>tracing::warn!(event="press_scan_failed",%error)
            }
        }
        tokio::select! {_=drain.changed()=>return,_=tokio::time::sleep(Duration::from_secs(3))=>{}}
    }
}

/// Runs the same provider, MCP transport, scheduler and publication path as
/// serving. The caller must restrict this clock override to a development world.
pub async fn run_at(
    store: PgStore,
    config: PressConfig,
    universe: UniverseId,
    at_ms: i64,
) -> Result<usize, String> {
    let runtime = agent::Runtime::new(store.clone(), config).await?;
    let mut finished = 0;
    while !store
        .press_printed_today(universe, at_ms)
        .await
        .map_err(|e| e.to_string())?
        && runtime.step(universe, at_ms, true).await?
    {
        finished += 1;
    }
    Ok(finished)
}
