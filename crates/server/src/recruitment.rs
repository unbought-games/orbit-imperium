use orbit_engine::{Epoch, UniverseId};
use orbit_storage_postgres::PgStore;

pub async fn command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    const HELP: &str = "orbit recruitment status|schedule|advance|stop UNIVERSE EPOCH [START_RFC3339 SECOND_RFC3339]";
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let [verb, u, e, rest @ ..] = args else {
        return Err(HELP.into());
    };
    let (u, e) = (UniverseId(u.parse()?), Epoch(e.parse()?));
    let store = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    match (verb.as_str(), rest) {
        ("status", []) => {}
        ("schedule", [start, second]) => store
            .schedule_recruitment(
                u,
                e,
                chrono::DateTime::parse_from_rfc3339(start)?.timestamp_millis(),
                chrono::DateTime::parse_from_rfc3339(second)?.timestamp_millis(),
            )
            .await
            .map_err(|err| err.to_string())?,
        ("advance", []) => store
            .advance_recruitment(u, e)
            .await
            .map_err(|err| err.to_string())?,
        ("stop", []) => store
            .stop_recruitment(u, e)
            .await
            .map_err(|err| err.to_string())?,
        _ => return Err(HELP.into()),
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &store
                .recruitment_status(u, e)
                .await
                .map_err(|err| err.to_string())?
        )?
    );
    Ok(())
}
