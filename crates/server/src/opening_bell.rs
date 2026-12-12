use orbit_engine::{Epoch, UniverseId};
use orbit_storage_postgres::PgStore;
use std::{error::Error, time::Duration};
use tokio::sync::watch;

pub async fn worker(store: PgStore, mut shutdown: watch::Receiver<bool>) {
    let store = match store.opening_controller() {
        Ok(store) => store,
        Err(error) => {
            orbit_application::orbit_log!(ERROR,event="opening_bell_worker_unavailable",error_code=%error);
            return;
        }
    };
    while !*shutdown.borrow() {
        let interval = match store.run_bell_work().await {
            Ok(true) => Duration::from_secs(1),
            Ok(false) => Duration::from_secs(5),
            Err(err) => {
                orbit_application::orbit_log!(WARN,event="opening_bell_scan_failed",error=%err);
                Duration::from_secs(5)
            }
        };
        tokio::select! {_=shutdown.changed()=>return,_=tokio::time::sleep(interval)=>{}}
    }
}
pub async fn run(args: &[String]) -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let help = "opening-bell status|advance --universe UUID --epoch UUID
opening-bell scan-returns --universe UUID --epoch UUID --planet UUID --source UUID
opening-bell order --universe UUID --epoch UUID --role tern|recruiter --source UUID < order.json";
    if args == ["--help"] {
        println!("{help}");
        return Ok(());
    }
    let [action, "--universe", u, "--epoch", e, rest @ ..] = args.as_slice() else {
        return Err(help.into());
    };
    let u = UniverseId(u.parse()?);
    let e = Epoch(e.parse()?);
    let store = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    let result = match (*action, rest) {
        ("advance", []) => {
            store
                .advance_opening_bell(u, e)
                .await
                .map_err(|e| e.to_string())?;
            store.opening_bell_status(u, e).await
        }
        ("status", []) => store.opening_bell_status(u, e).await,
        ("order", ["--role", role @ ("tern" | "recruiter"), "--source", source]) => {
            let order = serde_json::from_reader(std::io::stdin().lock())?;
            store
                .opening_order(u, e, role, source.parse()?, order)
                .await
                .map(|receipt| serde_json::json!(receipt))
        }
        ("scan-returns", ["--planet", planet, "--source", source]) => {
            store
                .opening_scan_returns(u, e, orbit_engine::BodyId(planet.parse()?), source.parse()?)
                .await
        }
        _ => return Err(help.into()),
    }
    .map_err(|e| e.to_string())?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}
