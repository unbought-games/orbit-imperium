use super::{PressConfig, mcp};
use orbit_application::UniverseId;
use orbit_storage_postgres::{PgStore, press_worker::Turn};
use serde_json::{Value, json};
use std::time::Duration;

pub struct Runtime {
    store: PgStore,
    private: mcp::PrivateMcp,
    http: reqwest::Client,
    config: PressConfig,
    responses: String,
}

pub(super) fn endpoint() -> Result<String, String> {
    #[cfg(feature = "test-support")]
    if let Ok(value) = std::env::var("ORBIT_PRESS_TEST_RESPONSES_URL") {
        let url = reqwest::Url::parse(&value).map_err(|_| "press_test_endpoint_invalid")?;
        if url.scheme() != "http"
            || !matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("press_test_endpoint_must_be_loopback".into());
        }
        return Ok(url.into());
    }
    Ok("https://api.openai.com/v1/responses".into())
}
impl Runtime {
    pub async fn new(store: PgStore, config: PressConfig) -> Result<Self, String> {
        // Never send a configured key to a redirect destination. Test endpoints
        // always receive a synthetic credential even if a real key is present.
        let http = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|_| "press_http_client")?;
        Ok(Self {
            private: mcp::PrivateMcp::start(store.clone()).await?,
            store,
            http,
            config,
            responses: endpoint()?,
        })
    }

    /// Called by the deadline clock independently of active model requests.
    pub async fn poll(
        &self,
        universe: UniverseId,
        now: i64,
        rehearsal_deadline: Option<i64>,
    ) -> Result<(bool, Option<Turn>), String> {
        self.store
            .schedule_press_edition(universe, now, rehearsal_deadline.is_some())
            .await
            .map_err(|e| e.to_string())?;
        if self
            .store
            .press_close_due(universe, now)
            .await
            .map_err(|e| e.to_string())?
        {
            return Ok((true, None));
        }
        let turn = self
            .store
            .press_claim_for(universe, now, rehearsal_deadline)
            .await
            .map_err(|e| e.to_string())?;
        Ok((false, turn))
    }

    /// A claim makes one model round or resumes its saved output. Yielding after
    /// tools lets fresh assignments run without terminating the conversation.
    pub async fn work(&self, mut turn: Turn, now: i64, controlled: bool) -> Result<(), String> {
        let result = self.round(&mut turn, now, controlled).await;
        if let Err(code) = &result {
            self.store
                .press_release(turn.token, code)
                .await
                .map_err(|e| e.to_string())?;
            tracing::warn!(event="press_turn_failed",turn=%turn.id,desk=%turn.desk,error_code=%code);
        }
        result
    }

    async fn round(&self, t: &mut Turn, now: i64, controlled: bool) -> Result<(), String> {
        let client = mcp::Client::new(&self.http, &self.private.endpoint, t.token);
        let tools = client.initialize().await?;
        if t.history
            .as_array()
            .ok_or("press_history_invalid")?
            .is_empty()
        {
            let handoff = self
                .store
                .press_handoff(t, now.min(t.deadline))
                .await
                .map_err(|e| e.to_string())?;
            t.history = json!([{"press_at":now,"controlled_clock":controlled,"handoff":orbit_storage_postgres::press_worker::newsroom_view(handoff)}]);
        }
        // Live MCP calls sample the server clock at execution. In a rehearsal,
        // the operator advances the clock at each invocation, including retries.
        t.history[0]["round_at"] = json!(now);
        t.history[0]["controlled_clock"] = json!(controlled);
        t.history[0]["last_error"] = json!(t.last_failure);
        if t.pending.is_none() {
            let model = if t.desk == "editor" {
                &self.config.editor_model
            } else {
                &self.config.writer_model
            };
            let (output, usage) = self.respond(t, model, &tools, now).await?;
            let rounds = t.history[0]["provider_requests"].as_u64().unwrap_or(0) + 1;
            t.history[0]["provider_requests"] = json!(rounds);
            t.history[0]
                .as_object_mut()
                .ok_or("press_history_invalid")?
                .remove("last_error");
            for field in ["input_tokens", "output_tokens", "total_tokens"] {
                let total = t.history[0]["usage"][field].as_u64().unwrap_or(0)
                    + usage[field].as_u64().unwrap_or(0);
                t.history[0]["usage"][field] = json!(total);
            }
            tracing::info!(event="press_model_response",turn=%t.id,model=%model,round=rounds,input_tokens=usage["input_tokens"].as_u64(),output_tokens=usage["output_tokens"].as_u64());
            t.pending = Some(output);
        }
        self.store
            .press_checkpoint(t.token, &t.history, t.pending.as_ref(), false)
            .await
            .map_err(|e| e.to_string())?;
        let output = t
            .pending
            .as_ref()
            .and_then(Value::as_array)
            .ok_or("press_response_output")?;
        let mut results = Vec::new();
        let mut tool_error = false;
        // Each call has its own committed receipt. Execute in the order supplied
        // so two writes to the same draft have deterministic revision semantics.
        for item in output.iter().filter(|v| v["type"] == "function_call") {
            let call = item["call_id"].as_str().ok_or("press_missing_call_id")?;
            let name = item["name"].as_str().ok_or("press_missing_tool")?;
            let args = item["arguments"]
                .as_str()
                .and_then(|v| serde_json::from_str(v).ok());
            let (result, error) = match args {
                Some(args) => client.execute(call, name, args).await?,
                None => (
                    "Invalid JSON arguments. Correct the tool call or continue with another lead."
                        .into(),
                    true,
                ),
            };
            tool_error |= error;
            results.push(json!({"type":"function_call_output","call_id":call,"output":result}));
        }
        let finished = results.is_empty();
        let entry = json!({"output":output,"tool_results":results,"tool_error":tool_error});
        t.history
            .as_array_mut()
            .ok_or("press_history_invalid")?
            .push(entry);
        if finished {
            self.store
                .press_checkpoint(t.token, &t.history, None, true)
                .await
        } else {
            self.store.press_yield(t.token, &t.history).await
        }
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    async fn respond(
        &self,
        t: &Turn,
        model: &str,
        tools: &[Value],
        now: i64,
    ) -> Result<(Value, Value), String> {
        let key = if self.responses.starts_with("https://api.openai.com/") {
            self.config.api_key.as_str()
        } else {
            "local-press-test"
        };
        let request = json!({
            "model": model,
            "instructions": super::prompts::instructions(t, now),
            "input": inputs(&t.history)?,
            "store": false,
            "include": ["reasoning.encrypted_content"],
            "tools": tools,
            "tool_choice": "auto",
            "parallel_tool_calls": true,
            "truncation": "auto"
        });
        let r = self
            .http
            .post(&self.responses)
            .bearer_auth(key)
            .timeout(Duration::from_secs(110))
            .json(&request)
            .send()
            .await
            .map_err(|_| "press_provider_unavailable")?;
        let status = r.status();
        let request_id = r
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let body: Value = r.json().await.map_err(|_| "press_provider_invalid_json")?;
        if status.is_success()
            && matches!(body["status"].as_str(), None | Some("completed"))
            && has_action_or_message(&body["output"])
        {
            return Ok((body["output"].clone(), body["usage"].clone()));
        }
        let code = match status.as_u16() {
            200..=299 => "press_provider_incomplete",
            401 | 403 => "press_provider_credentials",
            429 if matches!(
                body["error"]["code"].as_str(),
                Some(
                    "insufficient_quota"
                        | "credit_balance_exhausted"
                        | "billing_hard_limit_reached"
                )
            ) =>
            {
                "press_provider_quota"
            }
            429 => "press_provider_rate_limited",
            500..=599 => "press_provider_unavailable",
            _ => "press_provider_request_rejected",
        };
        tracing::warn!(event="press_provider_response_failed",turn=%t.id,model,http_status=status.as_u16(),request_id,code,reason=body["incomplete_details"]["reason"].as_str(),provider_code=body["error"]["code"].as_str(),input_tokens=body["usage"]["input_tokens"].as_u64(),output_tokens=body["usage"]["output_tokens"].as_u64());
        Err(code.into())
    }
}

fn has_action_or_message(output: &Value) -> bool {
    output.as_array().is_some_and(|items| {
        let actionable = items
            .iter()
            .any(|item| item["type"] == "function_call" || item["type"] == "message");
        // Never checkpoint an unusable call ID: a pending output is replayed until
        // every effect has a durable receipt. Bad arguments can go back to the model.
        actionable
            && items
                .iter()
                .filter(|item| item["type"] == "function_call")
                .all(|item| {
                    item["call_id"].as_str().is_some_and(|s| !s.is_empty())
                        && item["name"].is_string()
                })
    })
}

fn inputs(history: &Value) -> Result<Vec<Value>, String> {
    let history = history.as_array().ok_or("press_history_invalid")?;
    let header = history.first().ok_or("press_missing_handoff")?;
    let mut input = vec![json!({"role":"user","content":header["handoff"].to_string()})];
    for entry in &history[1..] {
        input.extend(
            entry["output"]
                .as_array()
                .ok_or("press_history_invalid")?
                .iter()
                .cloned(),
        );
        input.extend(
            entry["tool_results"]
                .as_array()
                .ok_or("press_history_invalid")?
                .iter()
                .cloned(),
        );
    }
    if let Some(code) = header["last_error"].as_str() {
        input.push(json!({"role":"user","content":format!("Your last attempt returned {code}. Your saved work is available. You may try a different approach or finish this session.")}));
    }
    Ok(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_reporter_finishing_without_a_filing_but_rejects_empty_generation() {
        assert!(has_action_or_message(
            &json!([{"type":"message","content":[{"type":"output_text","text":"I will follow up tomorrow."}]}])
        ));
        assert!(!has_action_or_message(&json!([{"type":"reasoning"}])));
    }

    #[test]
    fn resumed_session_preserves_tool_results_without_legacy_forced_filing_instructions() {
        let history = json!([{"handoff":{"assignment":"Follow the news"},"last_error":"press_provider_incomplete"},{"output":[{"type":"function_call","name":"file_story","call_id":"a"}],"tool_results":[{"type":"function_call_output","call_id":"a","output":"saved"}],"needs_action":true}]);
        let entries = inputs(&history).unwrap();
        assert_eq!(entries[2]["output"], "saved");
        assert!(
            entries[3]["content"]
                .as_str()
                .unwrap()
                .contains("press_provider_incomplete")
        );
        assert!(
            !json!(entries)
                .to_string()
                .contains("Finish this assignment using the appropriate filing tool")
        );
    }
}
