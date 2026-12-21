use orbit_engine::{Epoch, UniverseId};
use orbit_storage_postgres::PgStore;
use std::error::Error;
pub async fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let help = "orbit lighthouse status|stop|advance UNIVERSE EPOCH\norbit lighthouse schedule UNIVERSE EPOCH START_RFC3339 END_RFC3339 PLAN_JSON";
    if args == ["--help"] {
        println!("{help}");
        return Ok(());
    }
    let [verb, u, e, rest @ ..] = args.as_slice() else {
        return Err(help.into());
    };
    let u = UniverseId(u.parse()?);
    let e = Epoch(e.parse()?);
    let store = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    match (*verb, rest) {
        ("status", []) => {}
        ("schedule", [start, end, plan]) => store
            .lighthouse_schedule(
                u,
                e,
                chrono::DateTime::parse_from_rfc3339(start)?.timestamp_millis(),
                chrono::DateTime::parse_from_rfc3339(end)?.timestamp_millis(),
                serde_json::from_str(plan)?,
            )
            .await
            .map_err(|e| e.to_string())?,
        ("stop", []) => store
            .lighthouse_stop(u, e)
            .await
            .map_err(|e| e.to_string())?,
        ("advance", []) => {
            store
                .advance_lighthouse(u, e)
                .await
                .map_err(|e| e.to_string())?;
        }
        _ => return Err(help.into()),
    }
    println!(
        "{}",
        serde_json::to_string_pretty(
            &store
                .lighthouse_status(u, e)
                .await
                .map_err(|e| e.to_string())?
        )?
    );
    Ok(())
}
