use orbit_engine::{Epoch, PlayerId, UniverseId};
use orbit_storage_postgres::{MvpAccount, PgStore};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn holdings_combine_stationed_and_surviving_active_ships_once_in_an_enabled_season() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| MvpAccount {
        name: format!("ach-{i}"),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 1000, &accounts, &[82; 32])
        .await
        .unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (epoch,player,body):(Uuid,Uuid,Uuid)=sqlx::query_as("SELECT u.epoch,b.owner,b.id FROM bodies b JOIN universes u ON u.id=b.universe WHERE u.id=$1 ORDER BY b.id LIMIT 1")
        .bind(u.0).fetch_one(&pool).await.unwrap();
    let p = PlayerId(player);
    let e = Epoch(epoch);
    sqlx::query("INSERT INTO inventories(body,owner,item,count) VALUES ($1,$2,$3,600) ON CONFLICT(body,owner,item) DO UPDATE SET count=600")
        .bind(body).bind(player).bind(json!({"kind":"Ship","id":"LightFighter"})).execute(&pool).await.unwrap();
    let insert = |leg: &str, count: i64| {
        sqlx::query("INSERT INTO mission_fleets(universe,id,owner,data) VALUES($1,$2,$3,$4)")
            .bind(u.0).bind(Uuid::new_v4()).bind(player).bind(json!({"leg":leg,"ships":[{"owner":player,"ship_type":"LightFighter","count":count}],
                "intent":{"ships":[{"owner":player,"ship_type":"LightFighter","count":"2000"}]},"cargo":{"metal":0,"crystal":0,"deuterium":0}})).execute(&pool)
    };
    insert("Holding", 399).await.unwrap();
    insert("Returned", 1000).await.unwrap();
    assert_eq!(
        store.reconcile_achievement_holdings(u, e, p).await.unwrap(),
        0
    );
    sqlx::query("INSERT INTO achievement_seasons VALUES ($1,$2,true)")
        .bind(u.0)
        .bind(epoch)
        .execute(&pool)
        .await
        .unwrap();
    store.reconcile_achievement_holdings(u, e, p).await.unwrap();
    let tiers = || {
        sqlx::query_scalar::<_,String>("SELECT achievement_id FROM achievement_earnings WHERE player=$1 AND achievement_id=ANY(ARRAY['flight-school','crowded-skies','a-thousand-little-problems']) ORDER BY achievement_id").bind(player).fetch_all(&pool)
    };
    assert_eq!(tiers().await.unwrap(), ["crowded-skies", "flight-school"]);
    insert("Returning", 1).await.unwrap();
    assert_eq!(
        store.reconcile_achievement_holdings(u, e, p).await.unwrap(),
        1
    );
    assert_eq!(
        tiers().await.unwrap(),
        [
            "a-thousand-little-problems",
            "crowded-skies",
            "flight-school"
        ]
    );
    assert_eq!(
        store.reconcile_achievement_holdings(u, e, p).await.unwrap(),
        0
    );
}

#[path = "achievement_earning/battles.rs"]
mod battles;
#[path = "achievement_earning/intelligence.rs"]
mod intelligence;
#[path = "achievement_earning/logistics.rs"]
mod logistics;

#[tokio::test]
async fn every_reviewed_ownership_and_level_rule_can_be_earned_with_completed_assets() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    store.migrate().await.unwrap();
    let u = UniverseId(Uuid::new_v4());
    let accounts = std::array::from_fn(|i| MvpAccount {
        name: format!("hold-{}-{i}", &u.to_string()[..8]),
        password: Uuid::new_v4().to_string(),
    });
    store
        .bootstrap_mvp_fleets(u, 1000, &accounts, &[91; 32])
        .await
        .unwrap();
    let pool = sqlx::PgPool::connect(&url).await.unwrap();
    let (epoch,player,body):(Uuid,Uuid,Uuid)=sqlx::query_as("SELECT u.epoch,b.owner,b.id FROM bodies b JOIN universes u ON u.id=b.universe WHERE u.id=$1 ORDER BY b.id LIMIT 1")
        .bind(u.0).fetch_one(&pool).await.unwrap();
    let e = Epoch(epoch);
    let p = PlayerId(player);
    assert!(
        store
            .enable_achievement_earning(u, Epoch(Uuid::new_v4()))
            .await
            .is_err()
    );
    store.enable_achievement_earning(u, e).await.unwrap();
    sqlx::query("INSERT INTO inventories(body,owner,item,count) VALUES ($1,$2,$3,1) ON CONFLICT(body,owner,item) DO UPDATE SET count=1")
        .bind(body).bind(player).bind(json!({"kind":"Ship","id":"Cruiser"})).execute(&pool).await.unwrap();
    store.reconcile_achievement_holdings(u, e, p).await.unwrap();
    let capitals:bool=sqlx::query_scalar("SELECT EXISTS(SELECT FROM achievement_earnings WHERE player=$1 AND achievement_id='ship-of-the-line')").bind(player).fetch_one(&pool).await.unwrap();
    assert!(!capitals, "one Cruiser cannot satisfy a four-class fleet");
    sqlx::query("INSERT INTO bodies(id,universe,owner,kind,galaxy,system,position,fields,max_temperature,amounts,carry,checkpoint_at)
        SELECT gen_random_uuid(),b.universe,b.owner,k.kind,2,sys,pos,100,10,b.amounts,b.carry,0 FROM bodies b
        CROSS JOIN generate_series(1,5) sys CROSS JOIN unnest(ARRAY[1,3,7,8,15]) pos CROSS JOIN unnest(ARRAY['Planet','Moon']) k(kind) WHERE b.id=$1")
        .bind(body).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO building_levels(body,building,level) SELECT b.id,k,30 FROM bodies b CROSS JOIN unnest(ARRAY['MetalMine','CrystalMine','DeuteriumSynthesizer','SolarPlant','FusionReactor','MetalStorage','CrystalStorage','DeuteriumTank','Shipyard','NaniteFactory','Terraformer','RoboticsFactory','ResearchLab','AllianceDepot','SensorPhalanx','JumpGate','LunarBase']) k WHERE b.owner=$1 ON CONFLICT(body,building) DO UPDATE SET level=30")
        .bind(player).execute(&pool).await.unwrap();
    sqlx::query("INSERT INTO research_levels(owner,research,level) SELECT $1,k,20 FROM unnest(ARRAY['CombustionDrive','ImpulseDrive','HyperspaceDrive','ComputerTechnology','EspionageTechnology','LaserTechnology','IonTechnology','PlasmaTechnology','WeaponsTechnology','ShieldingTechnology','ArmourTechnology','IntergalacticResearchNetwork','GravitonTechnology']) k ON CONFLICT(owner,research) DO UPDATE SET level=20")
        .bind(player).execute(&pool).await.unwrap();
    for (kind, items) in [
        (
            "Ship",
            "SmallCargo LargeCargo LightFighter HeavyFighter Cruiser Battleship Battlecruiser Bomber Destroyer Recycler EspionageProbe ColonyShip Dreadnought SolarSatellite",
        ),
        (
            "Defense",
            "RocketLauncher LightLaser HeavyLaser GaussCannon IonCannon PlasmaTurret LargeShieldDome SmallShieldDome",
        ),
    ] {
        sqlx::query("INSERT INTO inventories(body,owner,item,count) SELECT $1,$2,jsonb_build_object('kind',$3::text,'id',k),10000 FROM unnest($4::text[]) k ON CONFLICT(body,owner,item) DO UPDATE SET count=10000")
            .bind(body).bind(player).bind(kind).bind(items.split_whitespace().collect::<Vec<_>>()).execute(&pool).await.unwrap();
    }
    store.reconcile_achievement_holdings(u, e, p).await.unwrap();
    let missing:Vec<String>=sqlx::query_scalar("SELECT id FROM achievements WHERE (condition LIKE 'Own %' OR condition LIKE 'Reach %') AND NOT EXISTS(SELECT FROM achievement_earnings WHERE player=$1 AND achievement_id=id)")
        .bind(player).fetch_all(&pool).await.unwrap();
    assert!(
        missing.is_empty(),
        "unreachable catalog conditions: {missing:?}"
    );
}

#[path = "achievement_earning/docks.rs"]
mod docks;
