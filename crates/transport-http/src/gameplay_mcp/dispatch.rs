use super::{Caller, Operation};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, header},
};
use rmcp::{ErrorData, model::CallToolResult};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum ContextKind {
    None,
    Flat,
    Nested,
}

fn invalid(message: impl Into<String>) -> ErrorData {
    ErrorData::invalid_params(message.into(), None)
}

async fn send(
    api: &Router,
    caller: &Caller,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> Result<Result<Value, CallToolResult>, ErrorData> {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, &caller.authorization)
        .header(header::CONTENT_TYPE, "application/json")
        .body(body.map_or_else(Body::empty, |v| Body::from(v.to_string())))
        .map_err(|_| invalid("Invalid gameplay request"))?;
    let response = api
        .clone()
        .oneshot(request)
        .await
        .expect("infallible router");
    let status = response.status();
    let bytes = to_bytes(response.into_body(), 32 * 1024 * 1024)
        .await
        .map_err(|_| {
            ErrorData::internal_error("Gameplay response exceeded the MCP response limit", None)
        })?;
    if !status.is_success() {
        return Ok(Err(CallToolResult::structured_error(
            json!({"status":status.as_u16(),"problem":serde_json::from_slice::<Value>(&bytes).unwrap_or_default()}),
        )));
    }
    Ok(Ok(serde_json::from_slice(&bytes).map_err(|_| {
        ErrorData::internal_error("Invalid gameplay response", None)
    })?))
}

fn prepare(
    op: &Operation,
    universe: orbit_application::UniverseId,
    mut args: Map<String, Value>,
) -> Result<(String, Map<String, Value>), ErrorData> {
    let schema = &op.tool.input_schema;
    let props = schema["properties"]
        .as_object()
        .expect("generated object tool");
    if let Some(extra) = args.keys().find(|k| !props.contains_key(*k)) {
        return Err(invalid(format!("Unexpected argument {extra}")));
    }
    for (k, v) in props {
        if let Some(default) = v.get("default") {
            args.entry(k).or_insert_with(|| default.clone());
        }
    }
    for k in schema
        .get("required")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        if !args.contains_key(k) {
            return Err(invalid(format!("Missing argument {k}")));
        }
    }
    let mut url = reqwest::Url::parse("http://orbit.invalid").expect("constant base");
    {
        let mut segments = url.path_segments_mut().expect("hierarchical URL");
        for part in op.path.trim_start_matches('/').split('/') {
            if part == "{universe}" {
                segments.push(&universe.to_string());
            } else if let Some(name) = part.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                let value = args
                    .remove(name)
                    .ok_or_else(|| invalid(format!("Missing {name}")))?;
                let segment = value
                    .as_str()
                    .filter(|s| !s.is_empty() && !matches!(*s, "." | "..") && !s.contains('/'))
                    .ok_or_else(|| invalid(format!("Invalid {name}")))?;
                if props[name].get("format").and_then(Value::as_str) == Some("uuid")
                    && Uuid::parse_str(segment).is_err()
                {
                    return Err(invalid(format!("{name} must be a UUID")));
                }
                segments.push(segment);
            } else {
                segments.push(part);
            }
        }
    }
    for name in &op.query {
        if name == "request_id" {
            url.query_pairs_mut()
                .append_pair(name, &Uuid::new_v4().to_string());
        } else if let Some(value) = args.remove(name)
            && !value.is_null()
        {
            url.query_pairs_mut().append_pair(
                name,
                &match value {
                    Value::String(s) => s,
                    v => v.to_string(),
                },
            );
        }
    }
    let path = match url.query() {
        Some(q) => format!("{}?{q}", url.path()),
        None => url.path().to_owned(),
    };
    Ok((path, args))
}

pub(super) async fn call(
    api: &Router,
    caller: &Caller,
    op: &Operation,
    args: Map<String, Value>,
) -> Result<CallToolResult, ErrorData> {
    let (path, mut args) = prepare(op, caller.universe, args)?;
    if op.context != ContextKind::None {
        let path = format!(
            "/v1/universes/{}/binding?request_id={}",
            caller.universe,
            Uuid::new_v4()
        );
        let binding = match send(api, caller, "GET", &path, None).await? {
            Ok(value) => value
                .get("binding")
                .cloned()
                .ok_or_else(|| ErrorData::internal_error("Binding unavailable", None))?,
            Err(e) => return Ok(e),
        };
        let context = json!({"binding":binding,"request_id":Uuid::new_v4()});
        if op.context == ContextKind::Nested {
            args.insert("context".into(), context);
        } else {
            args.extend(context.as_object().expect("context object").clone());
        }
    }
    let result = send(
        api,
        caller,
        &op.method,
        &path,
        (op.method != "GET").then_some(Value::Object(args)),
    )
    .await?;
    Ok(match result {
        Ok(data) => CallToolResult::structured(if data.is_object() {
            data
        } else {
            json!({"result":data})
        }),
        Err(e) => e,
    })
}
