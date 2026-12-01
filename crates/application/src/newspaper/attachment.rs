//! Strip entity identifiers before making a durable, player-submitted press copy.
use super::*;
use serde_json::{Value, json};

pub fn press_report_attachment(
    id: Uuid,
    at: i64,
    source: &Value,
    anonymous: bool,
) -> Result<PressAttachment, StoreError> {
    let kind = source["kind"].as_str().ok_or(StoreError::CorruptData)?;
    let payload = if shareable_report(source) {
        project_shared_report(
            orbit_engine::ReportId(id),
            at,
            source,
            &Default::default(),
            ReportShareOptions {
                include_coordinates: !anonymous,
                include_identity: false,
            },
        )?
        .payload
    } else {
        // Even a future report can enter the desk with its server-authored heading.
        // Only copy recognized quantities from other recipient previews.
        let preview = report_preview(source);
        let mut safe = json!({"kind":kind});
        for field in [
            "diameter_km",
            "intercepted",
            "sent",
            "penetrating",
            "detected",
        ] {
            if let Some(v) = preview.get(field).filter(|v| v.is_u64() || v.is_boolean()) {
                safe[field] = v.clone();
            }
        }
        for field in ["cargo", "harvested", "debris", "loot"] {
            if let Some(values) = preview.get(field).and_then(Value::as_object) {
                let mut resources = serde_json::Map::new();
                for key in ["metal", "crystal", "deuterium"] {
                    if let Some(v) = values.get(key).and_then(Value::as_str).filter(|v| {
                        !v.is_empty() && v.len() <= 20 && v.bytes().all(|c| c.is_ascii_digit())
                    }) {
                        resources.insert(key.to_owned(), json!(v));
                    }
                }
                if !resources.is_empty() {
                    safe[field] = Value::Object(resources);
                }
            }
        }
        if !anonymous {
            for key in [
                "coordinates",
                "origin_coordinates",
                "destination_coordinates",
            ] {
                if let Ok(c) =
                    serde_json::from_value::<orbit_engine::Coordinates>(preview[key].clone())
                {
                    safe[key] = json!(c);
                }
            }
        }
        safe
    };
    Ok(PressAttachment {
        observed_at: at,
        payload,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anonymous_harvest_preserves_yield_without_identity_or_coordinates() {
        let id = Uuid::new_v4();
        let coords = json!({"galaxy":1,"system":3,"position":4});
        let source = json!({"kind":"Harvested","fleet":id,"origin_coordinates":coords,"origin_name":"Home","harvested":{"metal":"9040000000","crystal":"2","private":id},"cargo":{"deuterium":"6"}});
        let anonymous = press_report_attachment(id, 1000, &source, true).unwrap();
        assert_eq!(
            anonymous.payload,
            json!({"kind":"Harvested","harvested":{"metal":"9040000000","crystal":"2"},"cargo":{"deuterium":"6"}})
        );
        assert_eq!(
            press_report_attachment(id, 1000, &source, false)
                .unwrap()
                .payload["origin_coordinates"],
            coords
        );
    }
}
