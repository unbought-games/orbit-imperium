use orbit_storage_postgres::PgStore;
use std::{error::Error, time::Duration};
use tokio::sync::watch;
use uuid::Uuid;

const HELP: &str = "orbit opening status UNIVERSE
orbit opening prepare-tern UNIVERSE EPOCH
orbit opening schedule UNIVERSE EPOCH signal OPEN_AT DAWN_AT
orbit opening schedule UNIVERSE EPOCH vigil|salvage OPEN_AT
orbit opening rehearse UNIVERSE EPOCH AT
orbit opening set-key UNIVERSE EPOCH tern|recruiter SHA256
orbit opening revoke-key UNIVERSE EPOCH tern|recruiter

Times use RFC3339 with an explicit offset. Rehearsal requires a development universe.
set-key accepts the SHA-256 digest of the character credential generated on the operator host.";

fn instant(s: &str) -> Result<i64, Box<dyn Error>> {
    Ok(chrono::DateTime::parse_from_rfc3339(s)?.timestamp_millis())
}

pub async fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let argv: Vec<_> = args.iter().map(String::as_str).collect();
    if argv == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let u = Uuid::parse_str(argv.get(1).ok_or(HELP)?)?;
    let db = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    match argv.as_slice() {
        ["status", _] => {}
        ["prepare-tern", _, e] => db.opening_tern(u, e.parse()?).await?,
        ["schedule", _, e, "signal", at, dawn] => {
            db.opening_schedule(u, e.parse()?, "signal", instant(at)?, Some(instant(dawn)?))
                .await?
        }
        ["schedule", _, e, beat @ ("vigil" | "salvage"), at] => {
            db.opening_schedule(u, e.parse()?, beat, instant(at)?, None)
                .await?
        }
        ["rehearse", _, e, at] => db.opening_rehearse(u, e.parse()?, instant(at)?).await?,
        ["set-key", _, e, role @ ("tern" | "recruiter"), digest] => {
            db.opening_key(u, e.parse()?, role, Some(digest)).await?;
        }
        ["revoke-key", _, e, role @ ("tern" | "recruiter")] => {
            db.opening_key(u, e.parse()?, role, None).await?;
        }
        _ => return Err(HELP.into()),
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&db.opening_inspect(u).await?)?
    );
    Ok(())
}

pub async fn worker(store: PgStore, mut drain: watch::Receiver<bool>) {
    let controller = store.opening_controller().ok();
    let mut ticks = tokio::time::interval(Duration::from_secs(5));
    ticks.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    while !*drain.borrow() {
        tokio::select! {_ = drain.changed()=>return,_=ticks.tick()=>{}}
        if let Some(db) = &controller
            && let Err(error) = Box::pin(db.keel_work()).await
        {
            orbit_application::orbit_log!(WARN,event="keel_work_failed",error_code=%error);
        }
        match store.pending_openings().await {
            Ok(scopes) => {
                for (u, e) in scopes {
                    if let Err(error) = store.opening_tick(u, e).await {
                        orbit_application::orbit_log!(WARN,event="opening_dispatch_failed", universe=%u, epoch=%e,error_code=%error);
                    }
                }
            }
            Err(error) => {
                orbit_application::orbit_log!(WARN,event="opening_scan_failed",error_code=%error);
            }
        }
    }
}
