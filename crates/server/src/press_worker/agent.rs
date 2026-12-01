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
    pub async fn step(
        &self,
        universe: UniverseId,
        now: i64,
        controlled: bool,
    ) -> Result<bool, String> {
        self.store
            .schedule_press_edition(universe, now, controlled)
            .await
            .map_err(|e| e.to_string())?;
        if self
            .store
            .press_provider_held()
            .await
            .map_err(|e| e.to_string())?
        {
            return self
                .store
                .press_emergency_print(universe, now)
                .await
                .map_err(|e| e.to_string());
        }
        let Some(mut t) = self
            .store
            .press_claim_for(
                universe,
                now,
                controlled.then(|| orbit_storage_postgres::press_worker::edition_noon(now)),
            )
            .await
            .map_err(|e| e.to_string())?
        else {
            if self
                .store
                .press_stalled_at_deadline(universe, now)
                .await
                .map_err(|e| e.to_string())?
            {
                return self
                    .store
                    .press_emergency_print(universe, now)
                    .await
                    .map_err(|e| e.to_string());
            }
            return Ok(false);
        };
        let outcome = if t.purpose == "publish" {
            self.store
                .press_print(&t, now)
                .await
                .map_err(|e| e.to_string())
        } else {
            self.turn(&mut t, now, controlled).await
        };
        if let Err(code) = outcome {
            self.store
                .press_release(t.token, &code)
                .await
                .map_err(|e| e.to_string())?;
            let cooldown = match code.as_str() {
                "press_provider_quota" | "press_provider_credentials" => 21_600,
                "press_provider_rate_limited" => 300,
                "press_provider_unavailable" | "press_provider_incomplete" => 60,
                "press_provider_request_rejected" => 3600,
                _ => 0,
            };
            if cooldown > 0 {
                self.store
                    .press_hold_provider(&code, cooldown)
                    .await
                    .map_err(|e| e.to_string())?;
                tracing::warn!(event="press_provider_cooldown",error_code=%code,seconds=cooldown);
                return self
                    .store
                    .press_emergency_print(universe, now)
                    .await
                    .map_err(|e| e.to_string());
            }
            return Err(code);
        }
        Ok(true)
    }
    async fn turn(&self, t: &mut Turn, now: i64, controlled: bool) -> Result<(), String> {
        let client = mcp::Client::new(&self.http, &self.private.endpoint, t.token);
        let tools = client.initialize().await?;
        let proof_tools = tools
            .iter()
            .filter(|tool| is_proof_tool(&tool["name"]))
            .cloned()
            .collect::<Vec<_>>();
        let history = t.history.as_array_mut().ok_or("press_history_invalid")?;
        if history.is_empty() {
            let handoff = self
                .store
                .press_handoff(t, now.min(t.deadline))
                .await
                .map_err(|e| e.to_string())?;
            t.history = json!([{"press_at":now,"controlled_clock":controlled,"handoff":handoff}]);
            self.store
                .press_checkpoint(t.token, &t.history, None, false)
                .await
                .map_err(|e| e.to_string())?;
        }
        let instruction = super::prompts::instructions(t);
        let model = if t.desk == "editor" {
            &self.config.editor_model
        } else {
            &self.config.writer_model
        };
        loop {
            let phase = filing_phase(&t.purpose, &t.history, now < t.deadline - 1_800_000)?;
            if t.pending.is_none() {
                if phase.exhausted {
                    self.store
                        .press_finish_unfiled(t, &t.history, now)
                        .await
                        .map_err(|e| e.to_string())?;
                    tracing::warn!(event="press_filing_fallback",turn=%t.id,role=%t.purpose);
                    return Ok(());
                }
                let input = inputs(&t.history)?;
                let mut prompt = instruction.clone();
                if let Some(name) = phase.required {
                    prompt.push_str(&format!("\nDeadline. Call {name} now. If the last call failed, apply its specific feedback. Preserve the voice and the strongest supported angle."));
                } else {
                    prompt.push_str(&format!("\nYou have up to {} further tool rounds before the deadline. Finish when your copy is ready.",phase.remaining));
                }
                let available_tools = if phase.on_proof {
                    prompt.push_str("\nThe proof is on your desk. Reporting is closed. Line-edit or cut the weak pieces now. Select the issue when you stand behind every headline and opening.");
                    &proof_tools
                } else {
                    &tools
                };
                let (output, usage) = self
                    .respond(model, &prompt, available_tools, input, phase.required)
                    .await?;
                let rounds = t.history[0]["provider_requests"].as_u64().unwrap_or(0) + 1;
                t.history[0]["provider_requests"] = json!(rounds);
                t.history[0]["pending_required"] = json!(phase.required);
                for field in ["input_tokens", "output_tokens", "total_tokens"] {
                    let total = t.history[0]["usage"][field].as_u64().unwrap_or(0)
                        + usage[field].as_u64().unwrap_or(0);
                    t.history[0]["usage"][field] = json!(total);
                }
                tracing::info!(event="press_model_response",turn=%t.id,model=%model,round=rounds,input_tokens=usage["input_tokens"].as_u64(),output_tokens=usage["output_tokens"].as_u64(),forced_tool=phase.required);
                self.store
                    .press_checkpoint(t.token, &t.history, Some(&output), false)
                    .await
                    .map_err(|e| e.to_string())?;
                t.pending = Some(output);
            }
            let output = t
                .pending
                .as_ref()
                .and_then(Value::as_array)
                .ok_or("press_response_output")?;
            let mut results = Vec::new();
            let mut completed = false;
            let mut failed = false;
            let forced = t.history[0]["pending_required"].as_str();

            for item in output.iter().filter(|item| item["type"] == "function_call") {
                let call = item["call_id"].as_str().ok_or("press_missing_call_id")?;
                let name = item["name"].as_str().ok_or("press_missing_tool")?;
                let args = item["arguments"]
                    .as_str()
                    .and_then(|raw| serde_json::from_str(raw).ok());
                let (result, error) = match args {
                    Some(_) if completed => ("Turn already filed.".into(), true),
                    Some(_) if forced.is_some_and(|expected| expected != name) => (
                        "The outstanding assignment requires the filing tool.".into(),
                        true,
                    ),
                    Some(args) => client.execute(call, name, args).await?,
                    None => ("Invalid JSON arguments.".into(), true),
                };
                failed |= error;
                if !error
                    && matches!(
                        name,
                        "set_brief"
                            | "file_story"
                            | "await_comment"
                            | "select_for_edition"
                            | "review_reader_letters"
                    )
                {
                    completed = true;
                }
                results.push(json!({"type":"function_call_output","call_id":call,"output":result}));
            }
            let needs_action = results.is_empty();
            let entry = json!({"output":output,"tool_results":results,"needs_action":needs_action,"forced":forced,"tool_error":failed});
            t.history
                .as_array_mut()
                .ok_or("press_history_invalid")?
                .push(entry);
            t.pending = None;
            self.store
                .press_checkpoint(t.token, &t.history, None, completed)
                .await
                .map_err(|e| e.to_string())?;
            if completed {
                return Ok(());
            }
        }
    }
    async fn respond(
        &self,
        model: &str,
        instructions: &str,
        tools: &[Value],
        input: Vec<Value>,
        required: Option<&str>,
    ) -> Result<(Value, Value), String> {
        let key = if self.responses.starts_with("https://api.openai.com/") {
            self.config.api_key.as_str()
        } else {
            "local-press-test"
        };
        let choice = required
            .map(|name| json!({"type":"function","name":name}))
            .unwrap_or(json!("required"));
        let r=self.http.post(&self.responses).bearer_auth(key).timeout(Duration::from_secs(110)).json(&json!({
            "model":model,"instructions":instructions,"input":input,"store":false,
            "include":["reasoning.encrypted_content"],"tools":tools,"tool_choice":choice,"parallel_tool_calls":false,
            "max_output_tokens":6000
        })).send().await.map_err(|_|"press_provider_unavailable")?;
        let status = r.status();
        let body: Value = r.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            return Err(match status.as_u16() {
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
            }
            .into());
        }
        if body["status"] == "incomplete" || body["output"].as_array().is_none_or(Vec::is_empty) {
            return Err("press_provider_incomplete".into());
        }
        Ok((body["output"].clone(), body["usage"].clone()))
    }
}

fn inputs(history: &Value) -> Result<Vec<Value>, String> {
    let history = history.as_array().ok_or("press_history_invalid")?;
    let handoff = history.first().ok_or("press_missing_handoff")?;
    let mut input = vec![json!({"role":"user","content":handoff.to_string()})];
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
        if entry["needs_action"] == true {
            input.push(json!({"role":"user","content":"Finish this assignment using the appropriate filing tool."}));
        }
    }
    Ok(input)
}
fn is_proof_tool(name: &Value) -> bool {
    matches!(
        name.as_str(),
        Some("list_copy" | "edit_copy" | "dismiss_staff" | "select_for_edition")
    )
}

struct FilingPhase {
    on_proof: bool,
    required: Option<&'static str>,
    remaining: usize,
    exhausted: bool,
}
fn filing_phase(purpose: &str, history: &Value, can_wait: bool) -> Result<FilingPhase, String> {
    let history = history.as_array().ok_or("press_history_invalid")?;
    let mut research = 0;
    let mut actions = 0;
    let mut forced_attempts = 0;
    let mut errors = 0;
    let mut has_interview = false;
    for round in history.iter().skip(1) {
        actions += 1;
        if round["forced"].is_string() {
            forced_attempts += 1
        }
        if round["tool_error"] == true {
            errors += 1
        }
        for item in round["output"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|i| i["type"] == "function_call")
        {
            match item["name"].as_str() {
                Some(
                    "look_up_universe"
                    | "search_observations"
                    | "search_newsroom"
                    | "read_record"
                    | "list_staff"
                    | "list_copy",
                ) => research += 1,
                Some("request_comment") if round["tool_error"] != true => has_interview = true,
                _ => {}
            }
        }
    }
    let (research_limit, action_limit, terminal): (usize, usize, &str) = match purpose {
        "feedback" => (3, 6, "review_reader_letters"),
        "brief" => (4, 6, "set_brief"),
        // Leave room to read the proof and repair each of up to twelve selectable filings.
        "edit" => (18, 18, "select_for_edition"),
        "followup" => (5, 8, "file_story"),
        "report" if can_wait && has_interview => (6, 12, "await_comment"),
        "report" => (6, 12, "file_story"),
        _ => return Err("press_turn_purpose".into()),
    };
    let remaining = research_limit
        .saturating_sub(research)
        .min(action_limit.saturating_sub(actions));
    let required = (remaining == 0
        || forced_attempts > 0
        || (errors >= 2 && purpose != "edit")
        || (can_wait && has_interview && purpose == "report"))
        .then_some(terminal);
    Ok(FilingPhase {
        required,
        remaining,
        // Six open rounds leave twelve rounds for the pencil on a full twelve-story proof.
        on_proof: purpose == "edit" && actions >= 6,
        exhausted: forced_attempts >= 2,
    })
}

#[cfg(test)]
mod budget_tests {
    use super::*;
    #[test]
    fn editor_with_saved_research_must_file_and_gets_two_attempts() {
        let mut history = vec![json!({})];
        for _ in 0..16 {
            history.push(json!({"output":[{"type":"function_call","name":"open_story"}]}))
        }
        assert_eq!(
            filing_phase("brief", &json!(history), false)
                .unwrap()
                .required,
            Some("set_brief")
        );
        history.push(json!({"forced":"set_brief","tool_error":true}));
        assert!(
            !filing_phase("brief", &json!(history), false)
                .unwrap()
                .exhausted
        );
        history.push(json!({"forced":"set_brief","tool_error":true}));
        assert!(
            filing_phase("brief", &json!(history), false)
                .unwrap()
                .exhausted
        );
    }
    #[test]
    fn editing_can_continue_after_research_and_a_rejected_revision() {
        let mut history = vec![json!({})];
        for tool in [
            "list_copy",
            "read_field_guide",
            "read_record",
            "search_newsroom",
        ] {
            history.push(json!({"output":[{"type":"function_call","name":tool}]}));
        }
        for _ in 0..2 {
            history.push(
                json!({"tool_error":true,"output":[{"type":"function_call","name":"edit_copy"}]}),
            );
        }
        assert_eq!(
            filing_phase("edit", &json!(history), false)
                .unwrap()
                .required,
            None
        );
        assert!(
            filing_phase("edit", &json!(history), false)
                .unwrap()
                .on_proof
        );
        assert!(is_proof_tool(&json!("edit_copy")));
        assert!(!is_proof_tool(&json!("request_comment")));
        for _ in 0..12 {
            history.push(json!({"output":[{"type":"function_call","name":"edit_copy"}]}));
        }
        assert_eq!(
            filing_phase("edit", &json!(history), false)
                .unwrap()
                .required,
            Some("select_for_edition")
        );
    }

    #[test]
    fn reporter_pauses_after_an_interview_when_there_is_time() {
        let history = json!([{},{"output":[{"type":"function_call","name":"request_comment"}]}]);
        assert_eq!(
            filing_phase("report", &history, true).unwrap().required,
            Some("await_comment")
        );
        assert_eq!(
            filing_phase("report", &history, false).unwrap().required,
            None
        );
    }
}
