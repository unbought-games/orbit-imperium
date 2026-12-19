use crate::newsroom::{self, PressConfig};
use chrono::DateTime;
use orbit_application::UniverseId;
use orbit_storage_postgres::PgStore;

pub const HELP: &str = "orbit newspaper status UUID
orbit newspaper configure UUID < activation.json
orbit newspaper run --universe UUID --at RFC3339 [--step]

Give each due newsroom session one model round in a development universe at the specified time.
Run before the deadline to report and save the lineup. At 12:00 UTC the press closes the edition.
An empty lineup records a missed edition. --step runs at most one eligible model round at this instant.";

pub fn configured(get: impl Fn(&str) -> Option<String>) -> Option<PressConfig> {
    let read = |key: &str| {
        get(key)
            .map(|value| value.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    let mut config = PressConfig::new(
        read("ORBIT_PRESS_OPENAI_API_KEY")?,
        read("ORBIT_PRESS_EDITOR_MODEL").unwrap_or_else(|| "gpt-6.3-astra".into()),
        read("ORBIT_PRESS_WRITER_MODEL").unwrap_or_else(|| "gpt-6.3-astra".into()),
    );
    if let Some(model) = read("ORBIT_PRESS_IMAGE_MODEL") {
        config.image_model = model
    }
    Some(config)
}

pub fn operator(args: &[String]) -> Result<Option<UniverseId>, String> {
    match args {
        [verb, id] if matches!(verb.as_str(), "status" | "configure") => id
            .parse()
            .map(UniverseId)
            .map(Some)
            .map_err(|_| HELP.into()),
        _ => Ok(None),
    }
}

pub fn parse(args: &[String]) -> Result<(UniverseId, i64, bool), String> {
    let (args, step) = match args.split_last() {
        Some((flag, rest)) if flag == "--step" => (rest, true),
        _ => (args, false),
    };
    let [verb, universe_flag, universe, time_flag, at] = args else {
        return Err(HELP.into());
    };
    if (verb.as_str(), universe_flag.as_str(), time_flag.as_str()) != ("run", "--universe", "--at")
    {
        return Err(HELP.into());
    }
    let universe = universe.parse().map_err(|_| "--universe requires a UUID")?;
    let at = DateTime::parse_from_rfc3339(at).map_err(|_| "--at requires an RFC3339 timestamp")?;
    Ok((UniverseId(universe), at.timestamp_millis(), step))
}

pub async fn run(store: PgStore, args: &[String]) -> Result<(), String> {
    if let Some(u) = operator(args)? {
        if args[0] == "configure" {
            let settings = serde_json::from_reader(std::io::stdin().lock())
                .map_err(|_| "Invalid newsroom settings")?;
            store
                .configure_newsroom(u, settings, chrono::Utc::now().timestamp_millis())
                .await
                .map_err(|_| "Newsroom configuration rejected")?;
        }
        println!(
            "{}",
            store
                .newsroom_status(u)
                .await
                .map_err(|_| "Newsroom status unavailable")?
        );
        return Ok(());
    }
    let (universe, at, single_step) = parse(args)?;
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
    let status = store
        .newsroom_status(universe)
        .await
        .map_err(|e| e.to_string())?;
    if !status["activation"].is_null() {
        if !local
            || !store
                .press_development_universe(universe)
                .await
                .map_err(|e| e.to_string())?
            || status["activation"]["delivery"] != false
            || status["activation"]["art"] != false
        {
            return Err("Activated issue rehearsal requires an isolated local development universe with delivery and art disabled.".into());
        }
        newsroom::local_issue(store.clone(), config, universe, at).await?;
        println!(
            "{}",
            store
                .newsroom_status(universe)
                .await
                .map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let run = newsroom::run_at(store.clone(), config, universe, at, single_step).await?;
    let deadline = DateTime::from_timestamp_millis(run.deadline)
        .ok_or("Invalid newsroom deadline")?
        .to_rfc3339();
    let printed = store
        .press_printed_today(universe, run.deadline)
        .await
        .map_err(|e| e.to_string())?;
    let state = if printed {
        "published"
    } else if store
        .press_closed_today(universe, run.deadline)
        .await
        .map_err(|e| e.to_string())?
    {
        "missed"
    } else if at < run.deadline {
        "in progress"
    } else {
        return Err(format!(
            "Edition for {universe} is still pending after the {deadline} deadline ({} completed rounds, {} failed).",
            run.completed_rounds, run.failed_rounds
        ));
    };
    println!(
        "Edition for {universe} closing {deadline}: {state}. Completed model rounds: {}. Failed model rounds: {}.",
        run.completed_rounds, run.failed_rounds
    );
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
    fn rehearsal_clock_can_be_advanced_after_a_single_round() {
        let mut args = [
            "run",
            "--universe",
            "00000000-0000-0000-0000-000000000001",
            "--at",
            "2026-12-06T11:59:00Z",
        ]
        .map(str::to_owned)
        .to_vec();
        assert!(!parse(&args).unwrap().2);
        args.push("--step".into());
        assert!(parse(&args).unwrap().2);
    }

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
