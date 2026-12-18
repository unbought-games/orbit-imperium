use orbit_engine::{Epoch, Resources, UniverseId};
use orbit_storage_postgres::PgStore;

pub async fn command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "orbit keel status|advance|stop|resume UNIVERSE EPOCH
orbit keel preview|freight UNIVERSE EPOCH RFC3339
orbit keel bill UNIVERSE EPOCH METAL CRYSTAL DEUTERIUM";
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    let [op, u, e, rest @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let u = UniverseId(u.parse()?);
    let e = Epoch(e.parse()?);
    let db = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    match (*op, rest) {
        ("preview", [at]) => {
            db.keel_schedule(
                u,
                e,
                chrono::DateTime::parse_from_rfc3339(at)?.timestamp_millis(),
            )
            .await
        }
        ("freight", [at]) => {
            db.keel_freight(
                u,
                e,
                chrono::DateTime::parse_from_rfc3339(at)?.timestamp_millis(),
            )
            .await
        }
        ("bill", [m, c, d]) => {
            db.keel_bill(
                u,
                e,
                Resources {
                    metal: m.parse()?,
                    crystal: c.parse()?,
                    deuterium: d.parse()?,
                },
            )
            .await
        }
        ("advance", []) => db.keel_advance(u, e).await,
        ("stop" | "resume", []) => db.keel_pause(u, e, *op == "stop").await,
        ("status", []) => Ok(()),
        _ => return Err(USAGE.into()),
    }
    .map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::to_string_pretty(&db.keel_status(u, e).await.map_err(|e| e.to_string())?)?
    );
    Ok(())
}

pub async fn ark(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "orbit ark publish|verify|resolve UNIVERSE EPOCH";
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let [op, u, e] = args else {
        return Err(USAGE.into());
    };
    let (u, e) = (UniverseId(u.parse()?), Epoch(e.parse()?));
    let db = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    let receipt = match op.as_str() {
        "publish" => db.ark_publish(u, e).await,
        "verify" => db.ark_verify(u, e).await,
        "resolve" => db.ark_resolve(u, e).await,
        _ => return Err(USAGE.into()),
    }
    .map_err(|e| e.to_string())?;
    println!("{}", serde_json::to_string_pretty(&receipt)?);
    Ok(())
}
