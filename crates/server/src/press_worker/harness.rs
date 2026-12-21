//! An assignment, a provider and the session strategy can each change without
//! giving either adapter mutation privileges. Effects run only in Orbit's
//! checkpointed tool loop.
use super::agent::Runtime;
use orbit_storage_postgres::press_worker::Turn;
use serde_json::{Value, json};

pub(super) struct Assignment<'a> {
    pub turn: &'a Turn,
    pub model: &'a str,
    pub tools: &'a [Value],
    pub context: &'a str,
}
pub(super) struct Response {
    pub output: Value,
    pub usage: Value,
    pub request_id: String,
}
pub(super) trait Provider: Sync {
    fn generate(
        &self,
        assignment: &Assignment<'_>,
    ) -> impl Future<Output = Result<Response, String>> + Send;
}
pub(super) trait Harness {
    fn step(
        &self,
        assignment: &Assignment<'_>,
        provider: &impl Provider,
    ) -> impl Future<Output = Result<Response, String>> + Send;
}
pub(super) struct Session;
impl Harness for Session {
    async fn step(&self, a: &Assignment<'_>, provider: &impl Provider) -> Result<Response, String> {
        let result = provider.generate(a).await?;
        if !super::agent::has_action_or_message(&result.output) {
            return Err("press_provider_incomplete".into());
        }
        Ok(result)
    }
}
impl Provider for Runtime {
    async fn generate(&self, a: &Assignment<'_>) -> Result<Response, String> {
        let (output, usage, request_id) = self.respond(a.turn, a.model, a.tools, a.context).await?;
        Ok(Response {
            output,
            usage,
            request_id,
        })
    }
}
pub(super) fn outcome(error: &str) -> &'static str {
    match error.split_whitespace().next() {
        Some("press_provider_credentials") => "credentials",
        Some("press_provider_quota") => "quota",
        Some("press_provider_request_rejected") => "rejected",
        Some("press_provider_rate_limited") => "rate_limited",
        Some("press_provider_incomplete") => "incomplete",
        _ => "uncertain",
    }
}
pub(super) fn resume(mut history: Value, handoff: Value) -> Value {
    // Preserve the prior transcript exactly. New instructions and tool
    // permissions come from the current assignment, never from its parent.
    history[0]["handoff"] = json!({"previous":history[0]["handoff"],"current":handoff});
    history[0]["provider_requests"] = json!(0);
    history[0]["usage"] = json!({});
    history
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Recorded(Value);
    impl Provider for Recorded {
        async fn generate(&self, _: &Assignment<'_>) -> Result<Response, String> {
            Ok(Response {
                output: self.0.clone(),
                usage: json!({}),
                request_id: "test".into(),
            })
        }
    }
    struct Replay(Value);
    impl Harness for Replay {
        async fn step(&self, _: &Assignment<'_>, _: &impl Provider) -> Result<Response, String> {
            Ok(Response {
                output: self.0.clone(),
                usage: json!({}),
                request_id: "replay".into(),
            })
        }
    }
    #[tokio::test]
    async fn replay_uses_the_saved_output_without_consulting_the_new_provider() {
        let turn = super::super::agent::tests::editor_turn();
        let assignment = Assignment {
            turn: &turn,
            model: "fixture",
            tools: &[],
            context: "read",
        };
        let recorded = json!([{"type":"message","content":[{"text":"hold"}]}]);
        let one = Session
            .step(&assignment, &Recorded(recorded.clone()))
            .await
            .unwrap();
        let two = Replay(recorded)
            .step(&assignment, &Recorded(Value::Null))
            .await
            .unwrap();
        assert_eq!(one.output, two.output);
        assert!(
            Session
                .step(&assignment, &Recorded(Value::Null))
                .await
                .is_err()
        );
    }
}
