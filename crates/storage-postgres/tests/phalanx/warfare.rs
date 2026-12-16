use super::*;
const START: i64 = AT + 3_000;
const DAY: i64 = 86_400_000;

impl Rehearsal {
    async fn war(&self) {
        let controller = self.controller.clone();
        let (u, e) = (self.u, self.epoch);
        tokio::spawn(async move { controller.advance_warfare(u, e).await })
            .await
            .unwrap()
            .unwrap();
        self.settle().await;
    }
    async fn due(&self, task: &str) -> i64 {
        sqlx::query_scalar("SELECT (f.data->>'due_at')::bigint FROM s001_warfare_orders o JOIN mission_fleets f ON f.id=o.result WHERE o.task=$1 ORDER BY o.due_at DESC LIMIT 1")
            .bind(task).fetch_one(&self.pool).await.unwrap_or_else(|e|panic!("missing {task}: {e:?}"))
    }
    async fn at(&self, t: i64) {
        self.db.set_test_time(t).await.unwrap();
        self.db
            .opening_rehearse(self.u.0, self.epoch.0, t)
            .await
            .unwrap();
        self.settle().await;
    }
    async fn log(&self, b: Binding) -> Value {
        self.db
            .opening_salvage(b, SalvageAction::Briefing)
            .await
            .unwrap()
    }
    async fn arms(&self) -> Binding {
        // Complete the demonstration scan before checking the cost of each new observation.
        self.scene_until("broadcast").await;
        assert_eq!(self.status().await["fuel_micro"], 245000 * SCALE);
        let b = binding(&self.db, "middle", self.u).await;
        self.db.salvage_install(self.u, self.epoch).await.unwrap();
        self.db
            .opening_schedule(self.u.0, self.epoch.0, "salvage", START, None)
            .await
            .unwrap();
        self.at(START).await;
        self.db
            .opening_salvage(b, SalvageAction::ClaimRelief)
            .await
            .unwrap();
        assert!(self.log(b).await.get("warfare").is_none());
        for _ in 0..2 {
            self.db
                .warfare_schedule(self.u, self.epoch, START + 100, START + 3 * DAY)
                .await
                .unwrap()
        }
        self.war().await;
        assert!(self.log(b).await.get("warfare").is_none());
        // The level-ten Bell puts the recruiter beyond the opening fixture's
        // beginner ratio. Establish eligibility with noncombat assets.
        let edit = serde_json::from_value(json!({"version":1,"edits":[
            {"op":"give","user":"middle","planet":"1:50:8","buildings":{"MetalMine":27}}
        ]}))
        .unwrap();
        self.db
            .apply_world_scenario(self.u, &edit, ScenarioMode::Patch, Uuid::new_v4())
            .await
            .unwrap();
        self.at(START + 100).await;
        self.war().await;
        b
    }
}
async fn befriend(f: &Rehearsal, host: Binding, guard: Binding) {
    let social = |b, action| SocialCommandRequest {
        context: context(b),
        command_id: Uuid::new_v4(),
        action,
    };
    f.db.social_command(social(
        guard,
        SocialAction::RequestFriend {
            player: host.player,
        },
    ))
    .await
    .unwrap();
    let request =
        f.db.social_query(SocialQueryRequest {
            context: context(host),
            query: SocialQuery::Contacts {
                kind: ContactKind::Requests,
                cursor: None,
                limit: 20,
            },
        })
        .await
        .unwrap()
        .contacts[0]
            .request
            .unwrap();
    f.db.social_command(social(
        host,
        SocialAction::AcceptFriend {
            player: guard.player,
            request,
        },
    ))
    .await
    .unwrap();
}

#[tokio::test]
async fn paid_dock_and_home_scans_leave_a_real_hold_time_to_save_the_convoy() {
    let f = Rehearsal::new(false).await;
    let b = f.arms().await;
    let yard = binding(&f.db, "west", f.u).await;
    let guard = binding(&f.db, "east", f.u).await;
    let home = f.body(50, 8).await;
    let port = f.body(1, 8).await;
    // Stand in only for 0089's public gate and the accepted unload receipt.
    sqlx::raw_sql("ALTER VIEW IF EXISTS s001_keel_gate RENAME TO original_keel_gate;
      ALTER TABLE IF EXISTS s001_keel_deliveries RENAME TO original_keel_deliveries;
      CREATE TABLE s001_keel_gate(universe uuid,epoch uuid,planet uuid,civilian uuid,freight_open boolean);
      CREATE TABLE s001_keel_deliveries(universe uuid,epoch uuid,planet uuid,player uuid,fleet uuid,at_ms bigint,accepted jsonb)").execute(&f.pool).await.unwrap();
    sqlx::query("INSERT INTO s001_keel_gate VALUES($1,$2,$3,$4,true)")
        .bind(f.u.0)
        .bind(f.epoch.0)
        .bind(port.0)
        .bind(yard.player.0)
        .execute(&f.pool)
        .await
        .unwrap();
    let edit=serde_json::from_value(json!({"version":1,"edits":[
        {"op":"give","user":"middle","planet":"1:50:8","ships":{"LargeCargo":4},"resources":{"crystal":40000},"research":{"CombustionDrive":1,"ArmourTechnology":24}},
        {"op":"give","user":"east","planet":"1:100:8","ships":{"Battleship":80},"resources":{"deuterium":2000000},"research":{"HyperspaceDrive":8}}
    ]})).unwrap();
    f.db.apply_world_scenario(f.u, &edit, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    befriend(&f, b, guard).await;
    let mut convoy = flight(
        b,
        home,
        port,
        yard.player,
        BodyKind::Planet,
        Mission::Transport,
        ShipType::LargeCargo,
    );
    convoy.ships[0].count = 4;
    convoy.cargo.crystal = 40_000 * SCALE;
    let fleet = f.launch(b, convoy).await;
    let deadline = || {
        sqlx::query_scalar::<_, i64>(
            "SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1",
        )
        .bind(fleet)
        .fetch_one(&f.pool)
    };
    let dock = deadline().await.unwrap();
    let mut hold = flight(
        guard,
        f.body(100, 8).await,
        home,
        b.player,
        BodyKind::Planet,
        Mission::Hold,
        ShipType::Battleship,
    );
    hold.ships[0].count = 80;
    hold.hold_hours = Some(16);
    f.launch(guard, hold).await;
    for _ in 0..3 {
        f.war().await
    }
    assert_eq!(f.status().await["fuel_micro"], 240000 * SCALE);
    f.at(dock).await;
    let return_at = deadline().await.unwrap();
    assert!(return_at > dock);
    f.war().await;
    assert_eq!(f.status().await["fuel_micro"], 240000 * SCALE);
    sqlx::query("INSERT INTO s001_keel_deliveries VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(f.u.0)
        .bind(f.epoch.0)
        .bind(port.0)
        .bind(b.player.0)
        .bind(fleet)
        .bind(dock)
        .bind(json!({"crystal":40000}))
        .execute(&f.pool)
        .await
        .unwrap();
    for _ in 0..4 {
        f.war().await
    }
    assert_eq!(f.status().await["fuel_micro"], 235000 * SCALE);
    let launch: i64 =
        sqlx::query_scalar("SELECT due_at FROM s001_warfare_orders WHERE task='intercept'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    f.at(launch).await;
    for _ in 0..2 {
        f.war().await
    }
    let impact = f.due("intercept").await;
    assert_eq!(impact, return_at + 1000);
    assert_eq!(f.log(b).await["warfare"]["threat"]["homecoming"], return_at);
    assert!(f.log(guard).await["warfare"]["threat"].is_null());
    f.at(impact).await;
    let last = &f.log(b).await["warfare"]["last"];
    assert_eq!(last["outcome"], "DefenderVictory");
    let report = ReportId(id(&last["report"]));
    let owner = f.db.world_report(b, report).await.unwrap().facts.0.payload;
    assert_eq!(owner["warfare"]["homecoming"], return_at);
    assert_eq!(owner["warfare"]["ships"], 4);
    assert_eq!(owner["warfare"]["ship"], "Large Cargo");
    let ally =
        f.db.world_report(guard, report)
            .await
            .unwrap()
            .facts
            .0
            .payload;
    assert!(ally.get("warfare").is_none());
    let count: i64 = sqlx::query_scalar(
        "SELECT count FROM inventories WHERE body=$1 AND item->>'id'='LargeCargo'",
    )
    .bind(home.0)
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(count, 4);
    let letters: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM conversation_messages WHERE body LIKE 'The Bell heard you.%'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert_eq!(letters, 1);
}

#[tokio::test]
async fn a_fleet_save_after_the_probe_leaves_the_attacker_no_cargos_to_destroy() {
    let f = Rehearsal::new(false).await;
    let b = f.arms().await;
    let west = binding(&f.db, "west", f.u).await;
    for _ in 0..3 {
        f.war().await
    }
    f.at(f.due("probe").await).await;
    for _ in 0..2 {
        f.war().await
    }
    let hit = f.due("raid").await;
    let mut escape = flight(
        b,
        f.body(50, 8).await,
        f.body(1, 8).await,
        west.player,
        BodyKind::Planet,
        Mission::Transport,
        ShipType::SmallCargo,
    );
    escape.ships[0].count = 4;
    escape.cargo.deuterium = 1000 * SCALE;
    escape.speed_percent = 20;
    let fleet = f.launch(b, escape).await;
    // A stop after admission must still deliver the already visible incoming
    // flight and its report. The next day's controller must not spend again.
    let before = f.db.warfare_status(f.u, f.epoch).await.unwrap();
    assert_eq!(before["depots"].as_array().unwrap().len(), 2);
    assert_eq!(before["orders"].as_array().unwrap().len(), 5);
    assert_eq!(f.status().await["fuel_micro"], 240000 * SCALE);
    assert_eq!(f.log(b).await["warfare"]["threat"]["impact"], hit);
    assert!(f.log(west).await["warfare"]["threat"].is_null());
    f.db.warfare_stop(f.u, f.epoch).await.unwrap();
    assert!(
        f.db.warfare_schedule(f.u, f.epoch, START + 100, START + 3 * DAY)
            .await
            .is_err()
    );
    f.at(hit).await;
    let saved: Value = sqlx::query_scalar("SELECT data FROM mission_fleets WHERE id=$1")
        .bind(fleet)
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(saved["leg"], "Outbound");
    let last = &f.log(b).await["warfare"]["last"];
    let detail =
        f.db.world_report(b, ReportId(id(&last["report"])))
            .await
            .unwrap()
            .facts
            .0
            .payload;
    assert_eq!(detail["warfare"]["homecoming"], Value::Null);
    assert!(detail["warfare"]["origin"].is_object());
    assert!(!detail["permanent_losses"].as_array().unwrap().iter().any(|g|g["owner"]==json!(b.player) && g["units"].to_string().contains("SmallCargo")));
    assert!(f.log(west).await["warfare"]["last"].is_null());
    f.at(START + DAY).await;
    f.war().await;
    assert_eq!(
        f.db.warfare_status(f.u, f.epoch).await.unwrap()["orders"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
    f.db.audit_universe(f.u).await.unwrap();
}

#[path = "warfare_relief.rs"]
mod relief;

#[tokio::test]
async fn an_ember_raid_and_a_paid_return_commit_one_heavy_sortie() {
    let f = Rehearsal::new(false).await;
    let b = f.arms().await;
    let home = f.body(50, 8).await;
    let west = binding(&f.db, "west", f.u).await;
    let edit=serde_json::from_value(json!({"version":1,"edits":[
        {"op":"give","user":"middle","planet":"1:50:8","ships":{"LargeCargo":200,"Battleship":250},"resources":{"deuterium":3000000,"metal":1000},"research":{"HyperspaceDrive":8}}
    ]})).unwrap();
    f.db.apply_world_scenario(f.u, &edit, ScenarioMode::Patch, Uuid::new_v4())
        .await
        .unwrap();
    let (ember, owner): (Uuid, Uuid) =
        sqlx::query_as("SELECT id,owner FROM bodies WHERE name='Ember Depot'")
            .fetch_one(&f.pool)
            .await
            .unwrap();
    let mut raid = flight(
        b,
        home,
        BodyId(ember),
        PlayerId(owner),
        BodyKind::Planet,
        Mission::Attack,
        ShipType::Battleship,
    );
    raid.ships[0].count = 250;
    let battle = f.launch(b, raid).await;
    let deadline = |fleet: Uuid| {
        sqlx::query_scalar::<_, i64>(
            "SELECT (data->>'due_at')::bigint FROM mission_fleets WHERE id=$1",
        )
        .bind(fleet)
        .fetch_one(&f.pool)
    };
    f.at(deadline(battle).await.unwrap()).await;
    let credit: i64=sqlx::query_scalar("SELECT count(*) FROM s001_warfare_service WHERE role='warfare.attack' AND player=$1 AND target=$2 AND effect->>'outcome'='AttackerVictory' AND (effect->>'sons_lost_in_battle')::bigint>0").bind(b.player.0).bind(ember).fetch_one(&f.pool).await.unwrap();
    assert_eq!(credit, 1);
    let mut convoy = flight(
        b,
        home,
        f.body(1, 8).await,
        west.player,
        BodyKind::Planet,
        Mission::Transport,
        ShipType::LargeCargo,
    );
    convoy.ships[0].count = 100;
    convoy.cargo.metal = 100 * SCALE;
    convoy.speed_percent = 60;
    let first = f.launch(b, convoy.clone()).await;
    convoy.speed_percent = 50;
    let second = f.launch(b, convoy.clone()).await;
    f.at(deadline(second).await.unwrap()).await;
    let homecoming = deadline(first).await.unwrap();
    for _ in 0..4 {
        f.war().await;
    }
    assert_eq!(f.status().await["fuel_micro"], 240_000 * SCALE);
    let count = || {
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM s001_warfare_orders WHERE heavy")
            .fetch_one(&f.pool)
    };
    assert_eq!(count().await.unwrap(), 1);
    let launch: i64 = sqlx::query_scalar(
        "SELECT due_at FROM s001_warfare_orders WHERE heavy AND task='intercept'",
    )
    .fetch_one(&f.pool)
    .await
    .unwrap();
    assert!(homecoming + 1000 - launch >= 300_000);
    f.at(launch).await;
    for _ in 0..3 {
        f.war().await;
    }
    let now = f.log(b).await;
    assert_eq!(now["warfare"]["threat"]["impact"], homecoming + 1000);
    assert!(f.log(west).await["warfare"]["threat"].is_null());
    let fleet:Value=sqlx::query_scalar("SELECT f.data FROM mission_fleets f JOIN s001_warfare_orders o ON o.result=f.id WHERE o.heavy").fetch_one(&f.pool).await.unwrap();
    assert_eq!(fleet["leg"], "Outbound");
    let manifest: Vec<ShipStack> = serde_json::from_value(fleet["ships"].clone()).unwrap();
    assert!(
        manifest
            .iter()
            .any(|s| s.ship_type == ShipType::Battleship && s.count == 100)
    );
    assert!(
        manifest
            .iter()
            .any(|s| s.ship_type == ShipType::Cruiser && s.count == 50)
    );
    f.at(homecoming + 1000).await;
    assert!(f.log(b).await["warfare"]["last"]["report"].is_string());
    assert_eq!(count().await.unwrap(), 1);
    // Another qualifying sighting in the same rolling day still costs
    // fuel. Once the first strike is home only the captain limit applies.
    f.at(START + DAY / 2 + 100).await;
    let back:bool=sqlx::query_scalar("SELECT f.data->>'leg' IN ('Returned','Destroyed') FROM mission_fleets f JOIN s001_warfare_orders o ON o.result=f.id WHERE o.heavy").fetch_one(&f.pool).await.unwrap();
    assert!(back);
    let third = f.launch(b, convoy).await;
    f.at(deadline(third).await.unwrap()).await;
    for _ in 0..4 {
        f.war().await;
    }
    assert_eq!(f.status().await["fuel_micro"], 235_000 * SCALE);
    let leads: i64 = sqlx::query_scalar("SELECT count(*) FROM s001_warfare_leads WHERE decided")
        .fetch_one(&f.pool)
        .await
        .unwrap();
    assert_eq!(leads, 3);
    assert_eq!(count().await.unwrap(), 1);
    f.db.audit_universe(f.u).await.unwrap();
}
