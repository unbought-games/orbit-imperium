use super::{Preview, SharedReport, escape};
use serde_json::Value;

fn label(key: &str) -> String {
    let mut result = String::new();
    for (index, ch) in key.chars().enumerate() {
        if ch == '_' {
            result.push(' ');
        } else {
            if index != 0 && ch.is_ascii_uppercase() {
                result.push(' ');
            }
            result.push(if index == 0 {
                ch.to_ascii_uppercase()
            } else {
                ch
            });
        }
    }
    result
}

pub(super) fn address(target: &Value) -> Option<String> {
    Some(format!(
        "[{}:{}:{}]",
        target["galaxy"].as_u64()?,
        target["system"].as_u64()?,
        target["position"].as_u64()?
    ))
}

fn resource(value: &str) -> Option<String> {
    let ticks: u64 = value.parse().ok()?;
    let amount = format!("{}.{:06}", ticks / 1_000_000, ticks % 1_000_000);
    Some(amount.trim_end_matches('0').trim_end_matches('.').into())
}

// Only the public projection reaches this renderer. Preserve historical fields
// and exact decimal quantities even for readers without JavaScript.
fn observation(key: &str, value: &Value, report: &SharedReport) -> String {
    match value {
        Value::Null => "Unknown".into(),
        Value::Bool(flag) => if *flag { "Yes" } else { "No" }.into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            if key == "owner" {
                return escape(report.player_names.get(s).unwrap_or(s));
            }
            if matches!(key, "metal" | "crystal" | "deuterium")
                && let Some(amount) = resource(s)
            {
                return amount;
            }
            escape(s)
        }
        Value::Array(values) if values.is_empty() => "None".into(),
        Value::Array(values) => {
            let rows = values
                .iter()
                .map(|v| format!("<li>{}</li>", observation(key, v, report)))
                .collect::<String>();
            format!("<ol>{rows}</ol>")
        }
        Value::Object(_) if value.get("visibility").is_some() => {
            if value["visibility"] == "Known" {
                observation(key, &value["value"], report)
            } else {
                "Unknown".into()
            }
        }
        Value::Object(fields) => {
            if key == "origin" {
                for (field, label) in [("Fleet", "Fleet"), ("Stationed", "Garrison")] {
                    if let Some(number) = value[field]
                        .as_str()
                        .and_then(|id| id.strip_prefix("participant-"))
                        .and_then(|suffix| suffix.parse::<usize>().ok())
                    {
                        return format!("{label} {number}");
                    }
                }
            }
            if let Some(at) = address(value) {
                return at;
            }
            if let Some(id) = value["item"]["id"].as_str().or(value["ship_type"].as_str())
                && let Some(n) = value["count"].as_str()
            {
                return format!("{} × {}", escape(n), escape(&label(id)));
            }
            let rows = fields
                .iter()
                .map(|(k, v)| {
                    format!(
                        "<div><dt>{}</dt><dd>{}</dd></div>",
                        escape(&label(k)),
                        observation(k, v, report)
                    )
                })
                .collect::<String>();
            format!("<dl>{rows}</dl>")
        }
    }
}

pub(super) fn body(preview: &Preview, report: Option<&SharedReport>) -> String {
    let title = escape(&preview.title);
    let desc = escape(&preview.description);
    let mut content = format!(
        r#"<main id="main-content" class="printed-report"><a href="/">Orbit Imperium</a><header><h1>{title}</h1><p>{desc}</p></header>"#
    );
    if let Some(report) = report {
        if let Some(time) = chrono::DateTime::from_timestamp_millis(report.observed_at) {
            content.push_str(&format!(
                r#"<time datetime="{}">{}</time>"#,
                time.to_rfc3339(),
                time.format("%e %B %Y · %H:%M UTC")
            ));
        }
        let payload = &report.payload;
        let context = ["target_name", "target_kind", "target", "mission"]
            .into_iter()
            .filter_map(|key| {
                payload.get(key).filter(|v| !v.is_null()).map(|v| {
                    format!(
                        "<div><dt>{}</dt><dd>{}</dd></div>",
                        label(key),
                        observation(key, v, report)
                    )
                })
            })
            .collect::<String>();
        if !context.is_empty() {
            content.push_str(&format!(r#"<dl class="report-context">{context}</dl>"#));
        }
        for key in [
            "participants",
            "resources",
            "fleet",
            "defenses",
            "buildings",
            "research",
            "activity",
            "counterespionage",
            "own_lost_ships",
            "own_cargo_loss",
            "loot",
            "debris",
            "survivors",
            "gross_losses",
            "recovered",
            "permanent_losses",
            "moon_creation",
            "moon_destruction",
            "rounds",
        ] {
            if let Some(value) = payload.get(key).filter(|v| !v.is_null()) {
                content.push_str(&format!(
                    "<section><h2>{}</h2>{}</section>",
                    label(key),
                    observation(key, value, report)
                ));
            }
        }
    }
    content.push_str("</main>");
    content
}
