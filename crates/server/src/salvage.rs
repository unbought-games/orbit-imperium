use orbit_engine::{Epoch, UniverseId};
use orbit_storage_postgres::PgStore;
use std::time::Duration;
use tokio::sync::watch;

pub async fn command(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str =
        "orbit-server opening-salvage install|advance|status --universe UUID --epoch UUID";
    if args == ["--help"] {
        println!("{USAGE}");
        return Ok(());
    }
    let [verb, uflag, u, eflag, e] = args else {
        return Err(USAGE.into());
    };
    if uflag != "--universe" || eflag != "--epoch" {
        return Err(USAGE.into());
    }
    let u = UniverseId(u.parse()?);
    let e = Epoch(e.parse()?);
    let store = PgStore::connect(&std::env::var("DATABASE_URL")?).await?;
    let result = match verb.as_str() {
        "install" => store.salvage_install(u, e).await,
        "advance" => store.advance_salvage(u, e).await,
        "status" => store.salvage_status(u, e).await,
        _ => return Err(USAGE.into()),
    }
    .map_err(|err| err.to_string())?;
    println!("{}", serde_json::to_string_pretty(&result)?);
    Ok(())
}

pub async fn run(store: PgStore, mut drain: watch::Receiver<bool>) {
    let Ok(store) = store.opening_controller() else {
        return;
    };
    while !*drain.borrow() {
        tokio::select! {
            _=drain.changed()=>return,
            result=store.advance_installed_salvage()=>if let Err(error)=result {
                orbit_application::orbit_log!(WARN,event="salvage_wave_failed",error_code=%error);
            }
        }
        tokio::select! {
            _=drain.changed()=>return,
            result=store.run_recruitment()=>if let Err(error)=result {
                orbit_application::orbit_log!(WARN,event="recruitment_failed",error_code=%error);
            }
        }
        tokio::select! {_=drain.changed()=>return,_=tokio::time::sleep(Duration::from_secs(60))=>{}}
    }
}
