use orbit_storage_postgres::PgStore;
use tokio::sync::watch;

pub async fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    const HELP: &str = "orbit mobilization status|schedule|stop|resume|advance UNIVERSE EPOCH [RFC3339 KITS | KITS for status]";
    if args == ["--help"] {
        println!("{HELP}");
        return Ok(());
    }
    let [verb, u, e, rest @ ..] = args else {
        return Err(HELP.into());
    };
    let (start, kits) = match rest {
        [] => (None, None),
        [k] if verb == "status" => (None, Some(k.parse()?)),
        [at, k] if verb == "schedule" => (
            Some(chrono::DateTime::parse_from_rfc3339(at)?.timestamp_millis()),
            Some(k.parse()?),
        ),
        _ => return Err(HELP.into()),
    };
    let db = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    let status = db
        .mobilization_control(u.parse()?, e.parse()?, verb, start, kits)
        .await
        .map_err(|err| err.to_string())?;
    println!("{}", serde_json::to_string_pretty(&status)?);
    Ok(())
}

pub async fn worker(store: PgStore, mut drain: watch::Receiver<bool>) {
    while !*drain.borrow() {
        if let Err(error) = Box::pin(store.advance_mobilization()).await {
            orbit_application::orbit_log!(WARN,event="mobilization_tick_failed",error_code=%error);
        }
        tokio::select! {_=drain.changed()=>return,_=tokio::time::sleep(std::time::Duration::from_secs(5))=>{}}
    }
}
