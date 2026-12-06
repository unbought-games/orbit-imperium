use super::*;
use serde::de::{MapAccess, Visitor};
/// Reject duplicate spellings instead of allowing map decoding to silently overwrite.
pub(super) fn catalog_values<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, i64>, D::Error> {
    struct Values;
    impl<'de> Visitor<'de> for Values {
        type Value = BTreeMap<String, i64>;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("case-insensitive catalog names mapped to nonnegative integers")
        }
        fn visit_map<M: MapAccess<'de>>(self, mut map: M) -> Result<Self::Value, M::Error> {
            let mut values = BTreeMap::new();
            while let Some((key, value)) = map.next_entry::<String, i64>()? {
                if value < 0 {
                    return Err(serde::de::Error::custom(format!("{key}: negative amount")));
                }
                if values.insert(key.to_ascii_lowercase(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate case-insensitive identifier {key}"
                    )));
                }
            }
            Ok(values)
        }
    }
    d.deserialize_map(Values)
}
impl WorldEdit {
    pub fn ban_reason(&self) -> EditResult<&str> {
        self.reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "ban requires a nonblank player-facing reason".into())
    }

    pub fn check_shape(&self) -> EditResult<()> {
        let op = self.op.to_ascii_lowercase();
        let fields: &[&str] = match op.as_str() {
            "set" | "give" => &[
                "user",
                "planet",
                "all_planets",
                "name",
                "resources",
                "buildings",
                "research",
                "ships",
                "defenses",
                "missiles",
                "stock",
                "valuation",
                "activity",
                "vacation",
                "force_vacation",
                "production",
                "presence_age_ms",
            ],
            "ban" => &[
                "user",
                "duration",
                "reason",
                "operator_notes",
                "category",
                "force_vacation",
                "planet",
                "all_planets",
                "production",
            ],
            "unban" => &["user"],
            "add-player" | "add-bot" => &["user", "name", "password", "planet", "from", "preset"],
            "add-planet" => &["user", "planet", "name", "colony"],
            "attack" | "spy" | "transport" => &[
                "user",
                "planet",
                "from",
                "ships",
                "resources",
                "arrives_in",
                "returning",
                "return_reason",
                "travel_time",
                "valuation",
            ],
            "queue" => &[
                "user",
                "planet",
                "buildings",
                "research",
                "ships",
                "defenses",
                "missiles",
                "arrives_in",
                "paid",
                "paid_rules_hash",
                "first_in",
                "waiting_buildings",
                "waiting_research",
            ],
            "finish" | "clear" => &["user", "planet", "all_planets"],
            "message" => &["user", "from", "text"],
            "report" => &["user", "kind", "resources", "payload"],
            "debris" => &["planet", "resources"],
            "alliance" => &["user", "name", "text"],
            _ => return Err(format!("unknown operation {}", self.op)),
        };
        let value = serde_json::to_value(self).map_err(|e| e.to_string())?;
        for (key, value) in value.as_object().unwrap() {
            if key != "op"
                && !(key == "returning" && value == &serde_json::Value::Bool(false))
                && !fields.contains(&key.as_str())
            {
                return Err(format!("{key} is not supported by {op}"));
            }
        }
        if self.waiting_buildings.len() >= MAX_DEVELOPMENT_QUEUE_DEPTH
            || self.waiting_research.len() >= MAX_DEVELOPMENT_QUEUE_DEPTH
        {
            return Err(format!(
                "at most {} waiting entries can follow an active order",
                MAX_DEVELOPMENT_QUEUE_DEPTH - 1
            ));
        }
        if (!self.waiting_buildings.is_empty() && self.buildings.is_empty())
            || (!self.waiting_research.is_empty() && self.research.is_empty())
        {
            return Err("waiting orders must belong to the active order's queue".into());
        }
        if matches!(op.as_str(), "ban" | "unban")
            && self
                .user
                .as_deref()
                .is_none_or(|user| user.trim().is_empty())
        {
            return Err("ban and unban require an empire username".into());
        }
        if op == "ban" {
            duration_ms(self.duration.as_deref().ok_or("ban requires duration")?)?;
            if (self.planet.is_some() || self.all_planets) && self.production.is_empty() {
                return Err("planet selection requires a production setting".into());
            }
        }
        if self.force_vacation && self.vacation.is_some() {
            return Err("force_vacation cannot be combined with vacation".into());
        }
        if op == "give" && (self.force_vacation || !self.production.is_empty()) {
            return Err("production and forced vacation require set or ban".into());
        }
        if !self.production.is_empty() && self.planet.is_none() && !self.all_planets {
            return Err("production requires planet or all_planets".into());
        }
        if !self.returning && self.return_reason.is_some() {
            return Err("return_reason requires a returning mission".into());
        }
        if self.all_planets && (self.planet.is_some() || self.user.is_none()) {
            return Err("all_planets requires user and cannot be combined with planet".into());
        }
        if let Some(p) = &self.planet {
            coordinates(p)?;
        }
        if let Some(t) = &self.arrives_in {
            duration_ms(t)?;
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mixed_case_maps_and_duplicates() {
        let e: WorldEdit =
            serde_json::from_str(r#"{"op":"SET","planet":"1:50:8","ships":{"cRuIsEr":10}}"#)
                .unwrap();
        assert_eq!(e.ships["cruiser"], 10);
        assert!(e.check_shape().is_ok());
        for text in [
            r#"{"op":"set","ships":{"Cruiser":1,"cruiser":2}}"#,
            r#"{"op":"set","ships":{"cruiser":1,"cruiser":2}}"#,
        ] {
            assert!(serde_json::from_str::<WorldEdit>(text).is_err())
        }
    }
    #[test]
    fn wrong_fields_and_ambiguous_targets_fail() {
        for text in [
            r#"{"op":"transport","return_reason":"VoluntaryRecall"}"#,
            r#"{"op":"message","user":"bob","ships":{"cruiser":1}}"#,
            r#"{"op":"set","planet":"home"}"#,
            r#"{"op":"set","all_planets":true}"#,
            r#"{"op":"set","user":"bob","planet":"1:50:8","all_planets":true}"#,
        ] {
            assert!(
                serde_json::from_str::<WorldEdit>(text)
                    .unwrap()
                    .check_shape()
                    .is_err()
            )
        }
    }
}
