use crate::newsroom::{self, PressConfig};
use chrono::DateTime;
use orbit_application::UniverseId;
use orbit_storage_postgres::PgStore;

pub const HELP: &str = "orbit newspaper run --universe UUID --at RFC3339

Run due newsroom work at the specified time in a development universe.
Uses the configured OpenAI models. Editions close at 12:00 UTC.
Running again at the same time resumes outstanding work.";

pub fn configured(get: impl Fn(&str) -> Option<String>) -> Option<PressConfig> {
    let read = |key: &str| {
        get(key)
            .map(|value| value.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let mut config = PressConfig::new(
        read("ORBIT_PRESS_OPENAI_API_KEY")?,
        read("ORBIT_PRESS_EDITOR_MODEL").unwrap_or_else(|| "gpt-6.1-terra".into()),
        read("ORBIT_PRESS_WRITER_MODEL").unwrap_or_else(|| "gpt-6-luna".into()),
    );
    if let Some(model) = read("ORBIT_PRESS_IMAGE_MODEL") {
        config.image_model = model
    }
    Some(config)
}

pub fn parse(args: &[String]) -> Result<(UniverseId, i64), String> {
    let [verb, universe_flag, universe, time_flag, at] = args else {
        return Err(HELP.into());
    };
    if (verb.as_str(), universe_flag.as_str(), time_flag.as_str()) != ("run", "--universe", "--at")
    {
        return Err(HELP.into());
    }
    let universe = universe.parse().map_err(|_| "--universe requires a UUID")?;
    let at = DateTime::parse_from_rfc3339(at).map_err(|_| "--at requires an RFC3339 timestamp")?;
    Ok((UniverseId(universe), at.timestamp_millis()))
}

pub async fn run(store: PgStore, args: &[String]) -> Result<(), String> {
    let (universe, at) = parse(args)?;
    let config = configured(|name| std::env::var(name).ok())
        .ok_or("Set ORBIT_PRESS_OPENAI_API_KEY to run the newsroom.")?;
    let local = is_local_playground(
        std::env::var("ORBIT_PRESS_LOCAL_PLAYGROUND")
            .ok()
            .as_deref(),
        std::env::var("DATABASE_URL").ok().as_deref(),
    );
    if !local
        && !store
            .press_development_universe(universe)
            .await
            .map_err(|error| error.to_string())?
    {
        return Err("The controlled press clock requires a development universe. Use ./orbit newspaper in your local playground.".into());
    }
    let store = store.with_newspaper_enabled(true);
    let completed = newsroom::run_at(store.clone(), config, universe, at).await?;
    let printed = store
        .press_printed_today(universe, at)
        .await
        .map_err(|e| e.to_string())?;
    if printed {
        println!("Edition in print for {universe}. Ran {completed} newsroom steps.");
    } else if at < orbit_storage_postgres::press_worker::edition_noon(at) {
        println!(
            "Ran {completed} newsroom steps for {universe}. This edition closes at 12:00 UTC."
        );
    } else {
        return Err(format!(
            "The edition for {universe} is still pending after {completed} newsroom steps. Check press worker diagnostics and resume this deadline."
        ));
    }
    Ok(())
}

fn is_local_playground(flag: Option<&str>, database_url: Option<&str>) -> bool {
    flag == Some("1")
        && database_url
            .and_then(|url| reqwest::Url::parse(url).ok())
            .is_some_and(|url| {
                matches!(url.scheme(), "postgres" | "postgresql")
                    && matches!(url.host_str(), Some("127.0.0.1" | "[::1]"))
            })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simulated_deadlines_are_local_to_an_explicit_playground() {
        let local = Some("postgres://orbit@127.0.0.1:55044/orbit");
        assert!(is_local_playground(Some("1"), local));
        assert!(!is_local_playground(None, local));
        assert!(!is_local_playground(
            Some("1"),
            Some("postgres://db.example/game")
        ));
    }

    #[test]
    fn only_a_nonempty_dedicated_key_enables_the_newsroom() {
        for key in [None, Some("  ")] {
            assert!(
                configured(|name| match name {
                    "OPENAI_API_KEY" => Some("unrelated".into()),
                    "ORBIT_PRESS_OPENAI_API_KEY" => key.map(str::to_owned),
                    _ => None,
                })
                .is_none()
            );
        }
        assert!(
            configured(|name| (name == "ORBIT_PRESS_OPENAI_API_KEY").then(|| "test-key".into()))
                .is_some()
        );
    }
}
