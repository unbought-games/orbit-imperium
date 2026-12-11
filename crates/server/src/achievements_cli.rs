use orbit_application::{Epoch, GameStore, PlayerId, StoreError, UniverseId};
use orbit_storage_postgres::PgStore;
use uuid::Uuid;

pub const HELP: &str = "orbit achievements enable --universe UUID --epoch UUID\norbit achievements reconcile --universe UUID --epoch UUID --player UUID";

pub enum Command {
    Enable(UniverseId, Epoch),
    Reconcile(UniverseId, Epoch, PlayerId),
}

pub fn parse(args: &[String]) -> Result<Command, &'static str> {
    let id = |v: &str| Uuid::parse_str(v).ok().filter(|v| !v.is_nil()).ok_or(HELP);
    match args {
        [cmd, u, universe, e, epoch] if cmd == "enable" && u == "--universe" && e == "--epoch" => {
            Ok(Command::Enable(
                UniverseId(id(universe)?),
                Epoch(id(epoch)?),
            ))
        }
        [cmd, u, universe, e, epoch, p, player]
            if cmd == "reconcile" && u == "--universe" && e == "--epoch" && p == "--player" =>
        {
            Ok(Command::Reconcile(
                UniverseId(id(universe)?),
                Epoch(id(epoch)?),
                PlayerId(id(player)?),
            ))
        }
        _ => Err(HELP),
    }
}

pub async fn run(store: &PgStore, cmd: Command) -> Result<(), StoreError> {
    let mut guard = store.acquire_server_guard().await?;
    store.ready().await?;
    tokio::select! {
        result=async {
            match cmd {
                Command::Enable(u,e)=>{
                    store.enable_achievement_earning(u,e).await?;
                    println!("Achievement earning is enabled for universe {u}, epoch {e}.");
                }
                Command::Reconcile(u,e,p)=>{
                    let count=store.reconcile_achievement_holdings(u,e,p).await?;
                    println!("Recorded {count} new holdings achievements for player {p}.");
                }
            }
            Ok(())
        } => result,
        result=guard.monitor()=>result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enabling_requires_the_named_live_epoch_and_reconciliation_also_names_a_player() {
        let u = Uuid::from_u128(1).to_string();
        let e = Uuid::from_u128(2).to_string();
        let p = Uuid::from_u128(3).to_string();
        let args = |s: &[&str]| s.iter().map(|v| v.to_string()).collect::<Vec<_>>();
        assert!(matches!(
            parse(&args(&["enable", "--universe", &u, "--epoch", &e])),
            Ok(Command::Enable(..))
        ));
        assert!(parse(&args(&["enable", "--universe", &u])).is_err());
        assert!(parse(&args(&["reconcile", "--universe", &u, "--epoch", &e])).is_err());
        assert!(matches!(
            parse(&args(&[
                "reconcile",
                "--universe",
                &u,
                "--epoch",
                &e,
                "--player",
                &p
            ])),
            Ok(Command::Reconcile(..))
        ));
    }
}
