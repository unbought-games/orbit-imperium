use super::*;

async fn stock(f: &Rehearsal, name: &str, ship: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT coalesce(sum(i.count),0)::bigint FROM inventories i JOIN bodies b ON b.id=i.body
        WHERE b.name=$1 AND i.item->>'id'=$2 AND i.owner=b.owner",
    )
    .bind(name)
    .bind(ship)
    .fetch_one(&f.pool)
    .await
    .unwrap()
}

async fn schedule(f: &Rehearsal) -> Value {
    f.db.warfare_status(f.u, f.epoch).await.unwrap()["schedule"].clone()
}

async fn simultaneous_passes(f: &Rehearsal) {
    let (u, e) = (f.u, f.epoch);
    let pass = || {
        let db = f.controller.clone();
        tokio::spawn(async move { db.advance_warfare(u, e).await })
    };
    let (one, two) = tokio::join!(pass(), pass());
    one.unwrap().unwrap();
    two.unwrap().unwrap();
    f.settle().await;
}

const RADIO: &str = "You can keep the metal over Vigil. We kept the flight logs.";

#[tokio::test]
async fn stocked_vigil_and_bell_reduce_the_grant_and_a_restart_cannot_duplicate_the_wave() {
    let mut f = Rehearsal::new(false).await;
    let viewer = f.arms().await;
    let installed = schedule(&f).await;
    assert_eq!(installed["relief"]["slots"], 9);
    assert_eq!(
        installed["relief"]["Vigil"]["ships_added"],
        json!({"LargeCargo":14,"EspionageProbe":18})
    );
    assert_eq!(
        installed["relief"]["Vigil"]["resources_added"]["deuterium"],
        0
    );
    assert_eq!(stock(&f, "Vigil", "Cruiser").await, 48);
    assert_eq!(stock(&f, "Ash Depot", "Battleship").await, 1164);
    assert_eq!(stock(&f, "Ash Depot", "Cruiser").await, 556);
    assert_eq!(stock(&f, "Ember Depot", "Battleship").await, 24);
    assert_eq!(stock(&f, "Ember Depot", "Cruiser").await, 48);
    assert!(f.log(viewer).await["warfare"]["depot"]["arrival"].is_null());
    assert!(!f.messages().await.iter().any(|m| m == RADIO));
    for _ in 0..3 {
        f.war().await;
    }
    let arrival = f.log(viewer).await["warfare"]["depot"]["arrival"]
        .as_i64()
        .unwrap();
    assert!(arrival > START);
    let count = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM s001_warfare_orders o JOIN mission_fleets f ON o.result=f.id
        WHERE o.task='reinforce' AND f.data->>'leg'='Outbound'",
        )
        .fetch_one(&f.pool)
    };
    assert_eq!(count().await.unwrap(), 2);
    assert_eq!(f.messages().await.iter().filter(|m| *m == RADIO).count(), 1);

    f.controller = PgStore::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap()
        .opening_controller()
        .unwrap();
    f.db.warfare_schedule(f.u, f.epoch, START + 100, START + 3 * DAY)
        .await
        .unwrap();
    simultaneous_passes(&f).await;
    assert_eq!(count().await.unwrap(), 2);
    assert_eq!(f.messages().await.iter().filter(|m| *m == RADIO).count(), 1);
    assert_eq!(stock(&f, "Vigil", "LargeCargo").await, 10);
    assert_eq!(schedule(&f).await["relief"], installed["relief"]);
    f.db.audit_universe(f.u).await.unwrap();
}

#[tokio::test]
async fn stripped_vigil_waits_for_committed_attack_then_launches_once_even_with_global_closed() {
    let f = Rehearsal::new(false).await;
    f.scene_until("broadcast").await;
    let viewer = binding(&f.db, "middle", f.u).await;
    let install = &f.status().await["installation"];
    let vigil = BodyId(id(&install["vigil"]));
    let bell = BodyId(id(&install["bell"]));
    let recruiter = PlayerId(id(&install["recruiter"]));
    let home = f.body(50, 8).await;
    f.db.salvage_install(f.u, f.epoch).await.unwrap();
    f.db.opening_schedule(f.u.0, f.epoch.0, "salvage", START, None)
        .await
        .unwrap();
    f.at(START).await;
    f.db.opening_salvage(viewer, SalvageAction::ClaimRelief)
        .await
        .unwrap();
    let fixture = serde_json::from_value(json!({"version":1,"edits":[
        {"op":"give","user":"middle","planet":"1:50:8","ships":{"Battleship":800},
        "research":{"HyperspaceDrive":8},"resources":{"deuterium":2500000}}
    ]}))
    .unwrap();
    f.db.apply_world_scenario(f.u, &fixture, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    // Strip both sites in settled combat with real loot, losses and debris.
    for (site, kind) in [(vigil, BodyKind::Planet), (bell, BodyKind::Moon)] {
        let mut raid = flight(
            viewer,
            home,
            site,
            recruiter,
            kind,
            Mission::Attack,
            ShipType::Battleship,
        );
        raid.ships[0].count = 350;
        f.launch(viewer, raid).await;
    }
    let impact: i64 = sqlx::query_scalar(
        "SELECT max((data->>'due_at')::bigint) FROM mission_fleets WHERE owner=$1",
    )
    .bind(viewer.player.0)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    f.at(impact).await;
    for name in ["Vigil", "the Bell"] {
        for ship in [
            "Battleship",
            "Cruiser",
            "EspionageProbe",
            "LightFighter",
            "SmallCargo",
        ] {
            assert_eq!(stock(&f, name, ship).await, 0);
        }
    }
    assert_eq!(f.status().await["fuel_micro"], 122_500 * SCALE);
    let attack = f
        .launch(
            viewer,
            flight(
                viewer,
                home,
                vigil,
                recruiter,
                BodyKind::Planet,
                Mission::Attack,
                ShipType::SmallCargo,
            ),
        )
        .await;
    let committed = || {
        sqlx::query_scalar::<_, Value>("SELECT data FROM mission_fleets WHERE id=$1")
            .bind(attack)
            .fetch_one(&f.pool)
    };
    let before = committed().await.unwrap();
    assert_eq!(before["leg"], "Outbound");
    f.db.set_global_chat_enabled(f.u, false).await.unwrap();
    f.db.warfare_schedule(f.u, f.epoch, impact, impact + 8 * DAY)
        .await
        .unwrap();
    simultaneous_passes(&f).await;
    let waiting = schedule(&f).await;
    assert!(waiting["installed_at"].is_number());
    assert!(waiting["vigil_at"].is_null());
    assert_eq!(stock(&f, "Ash Depot", "Battleship").await, 1200);
    assert_eq!(stock(&f, "Ash Depot", "Cruiser").await, 600);
    assert_eq!(stock(&f, "Ember Depot", "Battleship").await, 24);
    assert_eq!(stock(&f, "Vigil", "LargeCargo").await, 0);
    assert_eq!(stock(&f, "Vigil", "Cruiser").await, 0);
    assert_eq!(before, committed().await.unwrap());
    assert!(f.log(viewer).await["warfare"]["depot"]["arrival"].is_null());
    f.at(before["due_at"].as_i64().unwrap()).await;
    assert_eq!(committed().await.unwrap()["leg"], "Returning");
    f.war().await;
    for _ in 0..3 {
        f.war().await;
    }
    let receipt = schedule(&f).await;
    assert_eq!(
        receipt["relief"]["Vigil"]["ships_added"],
        json!({"LargeCargo":14,"Cruiser":28,
        "SmallCargo":1,"LightFighter":1,"EspionageProbe":30})
    );
    assert_eq!(receipt["relief"]["Vigil"]["loads"], 7);
    assert_eq!(receipt["announced"], false);
    assert!(!f.messages().await.iter().any(|m| m == RADIO));
    assert!(f.log(viewer).await["warfare"]["depot"]["arrival"].is_number());
    assert_eq!(stock(&f, "Vigil", "LargeCargo").await, 10);
    assert_eq!(stock(&f, "Vigil", "Cruiser").await, 20);
    assert_eq!(stock(&f, "Vigil", "SmallCargo").await, 1);
    assert_eq!(stock(&f, "Vigil", "LightFighter").await, 1);
    assert!(f.due("probe").await > impact);
    assert_eq!(f.status().await["fuel_micro"], 117_500 * SCALE);
    assert_eq!(
        f.db.warfare_status(f.u, f.epoch).await.unwrap()["scans_left"],
        23
    );
    exercise_supply_line(&f, viewer, home, vigil, recruiter, &receipt).await;
    f.db.audit_universe(f.u).await.unwrap();
}

async fn exercise_supply_line(
    f: &Rehearsal,
    viewer: Binding,
    home: BodyId,
    vigil: BodyId,
    recruiter: PlayerId,
    receipt: &Value,
) {
    let ready = receipt["vigil_at"].as_i64().unwrap();
    f.at(ready + DAY / 2).await;
    for _ in 0..3 {
        f.war().await;
    }
    let tanker = f.due("bell-fuel").await;
    let before = f.status().await["fuel_micro"].as_i64().unwrap();
    assert_eq!(before, 112_500 * SCALE); // Another paid sweep, no early credit.
    f.at(tanker).await;
    assert_eq!(f.status().await["fuel_micro"], before + 90_000 * SCALE);

    // A second raid removes the remaining deployment hulls. The real next
    // shifts must fail, while a depot can still fly paid reconnaissance.
    let mut raid = flight(
        viewer,
        home,
        vigil,
        recruiter,
        BodyKind::Planet,
        Mission::Attack,
        ShipType::Battleship,
    );
    raid.ships[0].count = 350;
    let id = f.launch(viewer, raid).await;
    let hit: i64 =
        sqlx::query_scalar("SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1")
            .bind(id)
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.at(hit).await;
    assert_eq!(stock(f, "Vigil", "LargeCargo").await, 0);
    for day in 1..=4 {
        f.at(ready + day * DAY).await;
        for _ in 0..3 {
            f.war().await;
        }
    }
    assert_eq!(schedule(f).await["relief"], receipt["relief"]);
    assert_eq!(stock(f, "Vigil", "LargeCargo").await, 0);
    assert_eq!(stock(f, "Vigil", "Cruiser").await, 0);
    let orders:(i64,i64,i64,i64)=sqlx::query_as(
        "SELECT count(*) FILTER(WHERE o.task='bell-fuel'),
                count(*) FILTER(WHERE o.task='reinforce' AND o.result IS NOT NULL),
                count(*) FILTER(WHERE o.task='reinforce' AND o.rejected),
                count(*) FILTER(WHERE o.task='probe' AND o.due_at>$1 AND o.result IS NOT NULL
                  AND EXISTS(SELECT FROM s001_warfare_depots d WHERE d.body::text=o.intent->'intent'->>'origin'))
            FROM s001_warfare_orders o")
        .bind(hit).fetch_one(&f.pool).await.unwrap();
    assert_eq!(orders, (1, 2, 4, 4));
}
