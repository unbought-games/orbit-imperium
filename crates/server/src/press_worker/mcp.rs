use super::catalog;
use axum::{
    Json, Router,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
};
use orbit_application::StoreError;
use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::task::JoinHandle;
use uuid::Uuid;
const VERSION: &str = "2025-06-18";

pub struct PrivateMcp {
    pub endpoint: String,
    server: JoinHandle<()>,
}
impl Drop for PrivateMcp {
    fn drop(&mut self) {
        self.server.abort()
    }
}
impl PrivateMcp {
    pub async fn start(store: PgStore) -> Result<Self, String> {
        let socket = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .map_err(|_| "press_mcp_bind")?;
        let endpoint = format!(
            "http://{}/mcp",
            socket.local_addr().map_err(|_| "press_mcp_address")?
        );
        let router = Router::new().route("/mcp", post(rpc)).with_state(store);
        let server = tokio::spawn(async move {
            if axum::serve(socket, router).await.is_err() {
                tracing::error!(event = "press_mcp_serve_failed");
            }
        });
        Ok(Self { endpoint, server })
    }
}

fn response(id: &Value, code: i32, message: &str) -> Response {
    Json(json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})).into_response()
}

async fn rpc(State(store): State<PgStore>, headers: HeaderMap, Json(msg): Json<Value>) -> Response {
    if headers.contains_key("origin") {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(token) = headers
        .get("authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .and_then(|h| Uuid::parse_str(h).ok())
    else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    let turn = match store.press_turn(token).await {
        Ok(turn) => turn,
        Err(error @ StoreError::StaleClaim) => {
            return (StatusCode::UNAUTHORIZED, error.to_string()).into_response();
        }
        Err(error) => return (StatusCode::SERVICE_UNAVAILABLE, error.to_string()).into_response(),
    };
    let id = &msg["id"];
    if msg["jsonrpc"] != "2.0" {
        return response(id, -32600, "Invalid request");
    }
    let value = match msg["method"].as_str() {
        Some("initialize") => {
            json!({"protocolVersion":VERSION,"serverInfo":{"name":"orbit-press","version":"1"},"capabilities":{"tools":{}}})
        }
        Some("notifications/initialized") if id.is_null() => {
            return StatusCode::ACCEPTED.into_response();
        }
        Some("tools/list") => json!({"tools":catalog::tools(&turn.purpose)}),
        Some("tools/call") => {
            let params = &msg["params"];
            let Some(name) = params["name"].as_str() else {
                return response(id, -32602, "Missing tool name");
            };
            let Some(call) = params["_meta"]["orbit/callId"].as_str() else {
                return response(id, -32602, "Missing response call ID");
            };
            let now = tool_time(&turn.history, chrono::Utc::now().timestamp_millis());
            let Some(now) = now else {
                return response(id, -32602, "Turn has no rehearsal clock");
            };
            let args = &params["arguments"];
            // The model cannot set its own identity, clock, or invent another call.
            let saved = turn
                .pending
                .as_ref()
                .and_then(Value::as_array)
                .is_some_and(|output| {
                    output.iter().any(|item| {
                        item["type"] == "function_call"
                            && item["call_id"] == call
                            && item["name"] == name
                            && item["arguments"]
                                .as_str()
                                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                                .as_ref()
                                == Some(args)
                    })
                });
            if !saved {
                return response(id, -32602, "Call does not match the saved response");
            }
            match store.press_worker_tool(&turn, call, name, args, now).await {
                Ok(payload) => {
                    json!({"content":[{"type":"text","text":orbit_storage_postgres::press_worker::newsroom_view(payload).to_string()}],"isError":false})
                }
                Err(StoreError::PressFiling(detail)) => {
                    json!({"content":[{"type":"text","text":detail}],"isError":true})
                }
                Err(
                    error @ (StoreError::NotFound
                    | StoreError::InvalidCursor
                    | StoreError::Conflict),
                ) => {
                    json!({"content":[{"type":"text","text":format!("{name}: {error}")}],"isError":true})
                }
                Err(error @ (StoreError::StaleClaim | StoreError::EpochChanged)) => {
                    return (StatusCode::UNAUTHORIZED, error.to_string()).into_response();
                }
                Err(error) => {
                    return (StatusCode::SERVICE_UNAVAILABLE, error.to_string()).into_response();
                }
            }
        }
        _ => return response(id, -32601, "Unknown method"),
    };
    Json(json!({"jsonrpc":"2.0","id":id,"result":value})).into_response()
}

pub struct Client<'a> {
    http: &'a reqwest::Client,
    endpoint: &'a str,
    token: Uuid,
}
impl<'a> Client<'a> {
    pub fn new(http: &'a reqwest::Client, endpoint: &'a str, token: Uuid) -> Self {
        Self {
            http,
            endpoint,
            token,
        }
    }
    async fn send(&self, body: Value) -> Result<reqwest::Response, String> {
        let response = self
            .http
            .post(self.endpoint)
            .bearer_auth(self.token)
            .header("MCP-Protocol-Version", VERSION)
            .header("Accept", "application/json, text/event-stream")
            .timeout(Duration::from_secs(30))
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("press_mcp_transport: {}", e.without_url()))?;
        let status = response.status();
        if status == StatusCode::PAYLOAD_TOO_LARGE {
            return Err("press_mcp_payload_too_large".into());
        }
        if !status.is_success() {
            let detail = response
                .text()
                .await
                .map_err(|e| e.without_url().to_string())?;
            return Err(format!("press_mcp_transport: HTTP {status}: {detail}"));
        }
        Ok(response)
    }
    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let rpc: Value = self
            .send(json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}))
            .await?
            .json()
            .await
            .map_err(|e| format!("press_mcp_decode: {}", e.without_url()))?;
        if let Some(error) = rpc.get("error") {
            return Err(format!("{method}: {error}"));
        }
        rpc.get("result")
            .cloned()
            .ok_or_else(|| format!("{method}: missing JSON-RPC result"))
    }
    pub async fn initialize(&self) -> Result<Vec<Value>, String> {
        self.request("initialize",json!({"protocolVersion":VERSION,"capabilities":{},"clientInfo":{"name":"orbit-newsroom","version":"1"}})).await?;
        self.send(json!({"jsonrpc":"2.0","method":"notifications/initialized"}))
            .await?;
        let list = self.request("tools/list", json!({})).await?;
        let tools=list["tools"].as_array().ok_or("press_mcp_catalog")?.iter().map(|v|
            json!({"type":"function","name":v["name"],"description":v["description"],"parameters":v["inputSchema"],"strict":false})
        ).collect();
        Ok(tools)
    }
    pub async fn execute(
        &self,
        call: &str,
        name: &str,
        args: Value,
    ) -> Result<(String, bool), String> {
        let response = self
            .request(
                "tools/call",
                json!({"name":name,"arguments":args,"_meta":{"orbit/callId":call}}),
            )
            .await;
        let v = match response {
            Ok(payload) => payload,
            Err(code) if code == "press_mcp_payload_too_large" => {
                return Ok(("This request is too large for the transport. Send a smaller change or work on another item.".into(), true));
            }
            Err(code) => return Err(code),
        };
        let text = v["content"][0]["text"]
            .as_str()
            .ok_or("press_mcp_result")?
            .to_owned();
        Ok((text, v["isError"] == true))
    }
}

fn tool_time(history: &Value, now: i64) -> Option<i64> {
    if history.pointer("/0/controlled_clock") == Some(&Value::Bool(true)) {
        let header = history.get(0)?;
        header["round_at"]
            .as_i64()
            .or_else(|| header["press_at"].as_i64())
    } else {
        Some(now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_resumed_search_and_rehearsal_use_their_respective_current_time() {
        let live = json!([{"press_at":7,"round_at":10,"controlled_clock":false}]);
        assert_eq!(tool_time(&live, 13), Some(13));
        let replay = json!([{"press_at":7,"round_at":10,"controlled_clock":true}]);
        assert_eq!(tool_time(&replay, 13), Some(10));
    }
}
