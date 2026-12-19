use super::{
    PressConfig,
    harness::{self, Assignment, Harness, Session},
    mcp,
};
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
    ) -> Result<(bool, Option<Turn>), String> {
        let turn = self
            .store
            .newsroom_tick(universe, now)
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
            let packet = orbit_storage_postgres::press_worker::newsroom_view(handoff);
            t.history = match self
                .store
                .newsroom_continuation(t)
                .await
                .map_err(|e| e.to_string())?
            {
                Some(prior) => harness::resume(prior, packet),
                None => json!([{"press_at":now,"controlled_clock":controlled,"handoff":packet}]),
            };
        }
        // Live MCP calls sample the server clock at execution. In a rehearsal,
        // the operator advances the clock at each invocation, including retries.
        t.history[0]["round_at"] = json!(now);
        t.history[0]["controlled_clock"] = json!(controlled);
        if t.pending.is_none() {
            let model = if t.desk == "editor" {
                &self.config.editor_model
            } else {
                &self.config.writer_model
            };
            let context = super::prompts::round_context(t, now);
            let assignment = Assignment {
                turn: t,
                model,
                tools: &tools,
                context: &context,
            };
            let receipt = if t.generation.is_some() {
                Some(
                    self.store
                        .reserve_round(t, model, &model_request(t, model, &tools, &context)?)
                        .await
                        .map_err(|e| e.to_string())?,
                )
            } else {
                None
            };
            let response = {
                let pending = Session.step(&assignment, self);
                tokio::pin!(pending);
                loop {
                    tokio::select! {
                        result=&mut pending=>break result,
                        _=tokio::time::sleep(Duration::from_secs(45)),if receipt.is_some()=>{
                            if self.store.renew_round(t.token).await.is_err(){break Err("press_cancelled".to_owned())}
                        }
                    }
                }
            };
            let harness::Response {
                output,
                usage,
                request_id,
            } = match response {
                Ok(v) => v,
                Err(code) => {
                    if let Some(id) = receipt {
                        let outcome = harness::outcome(&code);
                        self.store
                            .settle_round(id, &json!({"outcome":outcome}))
                            .await
                            .map_err(|e| e.to_string())?;
                        return Err(format!("press_provider_{outcome}"));
                    }
                    return Err(code);
                }
            };
            t.history[0]["pending_context"] = json!(context);
            let rounds = t.history[0]["provider_requests"].as_u64().unwrap_or(0) + 1;
            t.history[0]["provider_requests"] = json!(rounds);
            t.history[0]
                .as_object_mut()
                .ok_or("press_history_invalid")?
                .remove("last_error");
            let details = &usage["input_tokens_details"];
            for (field, value) in [
                ("input_tokens", &usage["input_tokens"]),
                ("output_tokens", &usage["output_tokens"]),
                ("total_tokens", &usage["total_tokens"]),
                ("cached_tokens", &details["cached_tokens"]),
                ("cache_write_tokens", &details["cache_write_tokens"]),
            ] {
                if let Some(count) = value.as_u64() {
                    let total = t.history[0]["usage"][field].as_u64().unwrap_or(0) + count;
                    t.history[0]["usage"][field] = json!(total);
                }
            }
            tracing::info!(event="press_model_response",turn=%t.id,desk=%t.desk,request_id,model=%model,round=rounds,input_tokens=usage["input_tokens"].as_u64(),output_tokens=usage["output_tokens"].as_u64(),cached_tokens=details["cached_tokens"].as_u64(),cache_write_tokens=details["cache_write_tokens"].as_u64());
            if let Some(id) = receipt {
                self.store.settle_round(id,&json!({"outcome":"complete","output":output,"history":t.history,"usage":usage,"request_id":request_id})).await.map_err(|e|e.to_string())?;
            }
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
            let args = serde_json::from_str(item["arguments"].as_str().unwrap_or_default());
            let (result, error) = match args {
                Ok(args) => client.execute(call, name, args).await?,
                Err(error) => (format!("{name} arguments: {error}"), true),
            };
            tool_error |= error;
            results.push(json!({"type":"function_call_output","call_id":call,"output":result}));
        }
        let finished = results.is_empty()
            || (t.generation.is_some()
                && !tool_error
                && output.iter().any(|v| v["name"] == "handoff"));
        let mut entry = json!({"output":output,"tool_results":results,"tool_error":tool_error});
        // A reclaimed response keeps the context of its original provider request.
        if let Some(context) = t.history[0]
            .as_object_mut()
            .and_then(|h| h.remove("pending_context"))
        {
            entry["context"] = context;
        }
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

    pub(super) async fn respond(
        &self,
        t: &Turn,
        model: &str,
        tools: &[Value],
        context: &str,
    ) -> Result<(Value, Value, String), String> {
        let key = if self.responses.starts_with("https://api.openai.com/") {
            self.config.api_key.as_str()
        } else {
            "local-press-test"
        };
        let request = model_request(t, model, tools, context)?;
        let r = self
            .http
            .post(&self.responses)
            .bearer_auth(key)
            .timeout(Duration::from_secs(300))
            .json(&request)
            .send()
            .await
            .map_err(|e| format!("press_provider_unavailable: {}", e.without_url()))?;
        let status = r.status();
        let request_id = r
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_owned();
        let body: Value = r.json().await.map_err(|e| {
            format!(
                "press_provider_invalid_json (HTTP {status}): {}",
                e.without_url()
            )
        })?;
        if status.is_success()
            && matches!(body["status"].as_str(), None | Some("completed"))
            && has_action_or_message(&body["output"])
        {
            return Ok((body["output"].clone(), body["usage"].clone(), request_id));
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
        let detail = provider_failure_detail(&body, key);
        Err(format!(
            "{code} (HTTP {status}, request {request_id}): {detail}"
        ))
    }
}

fn provider_failure_detail(body: &Value, key: &str) -> String {
    let error = &body["error"];
    let message = error["message"]
        .as_str()
        .or_else(|| error.as_str())
        .or_else(|| body["incomplete_details"]["reason"].as_str())
        .unwrap_or("response contained no usable action or message");
    let mut detail = message.replace(key, "[redacted]");
    // The provider can echo a masked credential that no longer matches the full key.
    if error["code"] == "invalid_api_key" && detail.contains("sk-") {
        detail = "Invalid API key.".into();
    }
    if let Some(code) = error["code"].as_str() {
        detail.push_str(&format!(" (code: {code})"));
    }
    if let Some(param) = error["param"].as_str() {
        detail.push_str(&format!(" (parameter: {param})"));
    }
    detail
}

fn model_request(t: &Turn, model: &str, tools: &[Value], context: &str) -> Result<Value, String> {
    Ok(json!({
        "model": model,
        "reasoning":{"effort":"high"},
        "max_output_tokens":16384,
        "prompt_cache_key": t.staff.to_string(),
        "input": inputs(&t.history, &super::prompts::instructions(t), context)?,
        "store": false,
        "include": ["reasoning.encrypted_content"],
        "tools": tools,
        "tool_choice": "auto",
        "parallel_tool_calls": true,
        "truncation": "auto"
    }))
}

pub(super) fn has_action_or_message(output: &Value) -> bool {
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

fn inputs(history: &Value, instructions: &str, context: &str) -> Result<Vec<Value>, String> {
    let history = history.as_array().ok_or("press_history_invalid")?;
    let header = history.first().ok_or("press_missing_handoff")?;
    let mut input = vec![
        json!({"role":"developer","content":instructions}),
        json!({"role":"user","content":header["handoff"].to_string()}),
    ];
    for entry in &history[1..] {
        if let Some(previous) = entry["context"].as_str() {
            input.push(json!({"role":"user","content":previous}));
        }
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
    input.push(json!({"role":"user","content":context}));
    Ok(input)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn provider_diagnostics_keep_the_rejected_parameter_and_protect_echoed_credentials() {
        let body = json!({"error":{"message":"Unrecognized setting","code":"invalid_value","param":"tools[2].name"}});
        assert_eq!(
            provider_failure_detail(&body, "secret"),
            "Unrecognized setting (code: invalid_value) (parameter: tools[2].name)"
        );
        let auth = json!({"error":{"message":"Incorrect key provided: sk-secret***123","code":"invalid_api_key"}});
        assert_eq!(
            provider_failure_detail(&auth, "secret-key"),
            "Invalid API key. (code: invalid_api_key)"
        );
    }

    #[test]
    fn accepts_a_reporter_finishing_without_a_filing_but_rejects_empty_generation() {
        assert!(has_action_or_message(
            &json!([{"type":"message","content":[{"type":"output_text","text":"I will follow up tomorrow."}]}])
        ));
        assert!(!has_action_or_message(&json!([{"type":"reasoning"}])));
    }

    pub(in crate::newsroom) fn editor_turn() -> Turn {
        let id = uuid::Uuid::nil();
        Turn {
            id,
            production: id,
            universe: id,
            epoch: id,
            staff: id,
            desk: "editor".into(),
            deadline: 10000,
            byline: "Vell".into(),
            persona: "Editor".into(),
            purpose: "edit".into(),
            generation: None,
            stage: "writing".into(),
            instructions: None,
            assignment: String::new(),
            brief: None,
            history: json!([{"handoff":{"assignment":"Edit"}}]),
            pending: None,
            last_failure: None,
            running_order: vec![],
            token: id,
        }
    }

    #[test]
    fn editor_and_reporters_receive_the_correspondence_brief_before_player_material() {
        let mut turn = editor_turn();
        let brief = include_str!("correspondence.md").trim();
        assert!(!brief.is_empty());
        for (desk, purpose) in [("editor", "edit"), ("community", "report")] {
            turn.desk = desk.into();
            turn.purpose = purpose.into();
            let request = model_request(&turn, "test", &[], "now").unwrap();
            let instruction = &request["input"][0];
            assert_eq!(instruction["role"], "developer");
            assert!(instruction["content"].as_str().unwrap().contains(brief));
        }
    }

    #[test]
    fn next_request_extends_the_entire_previous_input_after_the_clock_and_lineup_change() {
        let mut turn = editor_turn();
        let id = turn.id;
        let tools = super::super::catalog::tools("edit");
        let context = super::super::prompts::round_context(&turn, 1000);
        let first = model_request(&turn, "editor", &tools, &context).unwrap();
        turn.history.as_array_mut().unwrap().push(json!({"context":context,"output":[{"type":"function_call","call_id":"r","name":"list_copy","arguments":"{}"}],"tool_results":[{"type":"function_call_output","call_id":"r","output":"drafts"}]}));
        turn.running_order.push(id);
        turn.last_failure = Some("temporary provider failure".into());
        let next_context = super::super::prompts::round_context(&turn, 2000);
        let next = model_request(&turn, "editor", &tools, &next_context).unwrap();
        let next_input = next["input"].as_array().unwrap();
        assert!(next_input.starts_with(first["input"].as_array().unwrap()));
        assert_eq!(first["input"][0]["role"], "developer");
        assert!(next.get("instructions").is_none());
        assert_eq!(first["prompt_cache_key"], next["prompt_cache_key"]);
        assert_eq!(first["tools"], next["tools"]);
        assert!(next_context.contains("00:00:02") && next_context.contains(&id.to_string()));
        assert!(next_context.contains("temporary provider failure"));
        assert_eq!(next_input.last().unwrap()["content"], next_context);
    }

    #[test]
    fn resumed_session_preserves_tool_results_without_legacy_forced_filing_instructions() {
        let history = json!([{"handoff":{"assignment":"Follow the news"},"last_error":"press_provider_incomplete"},{"output":[{"type":"function_call","name":"file_story","call_id":"a"}],"tool_results":[{"type":"function_call_output","call_id":"a","output":"saved"}],"needs_action":true}]);
        let entries = inputs(&history, "editor", "current time and retry detail").unwrap();
        assert_eq!(entries[3]["output"], "saved");
        assert_eq!(entries[4]["content"], "current time and retry detail");
        assert!(
            !json!(entries)
                .to_string()
                .contains("Finish this assignment using the appropriate filing tool")
        );
    }
}
