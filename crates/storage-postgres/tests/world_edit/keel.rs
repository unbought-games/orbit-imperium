// Real dispatch, ordered settlement, combat reports and shift replay.
use super::*;
async fn captain(c: &Captain, name: &str) -> Captain {
    let (player, account, home): (Uuid, Uuid, Uuid) = sqlx::query_as(
        "SELECT player,account,b.id FROM universe_memberships m
        JOIN accounts a ON a.id=m.account JOIN bodies b ON b.owner=m.player WHERE a.name=$1",
    )
    .bind(name)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    Captain {
        store: c.store.clone(),
        pool: c.pool.clone(),
        b: Binding {
            player: PlayerId(player),
            account: AccountId(account),
            ..c.b
        },
        home: BodyId(home),
    }
}
fn order(
    c: &Captain,
    destination: &MissionDestination,
    mission: Mission,
    ships: &[(ShipType, i64)],
    crystal: i64,
) -> FleetIntent {
    FleetIntent {
        origin: c.home,
        destination: destination.clone(),
        mission,
        ships: ships
            .iter()
            .map(|&(ship_type, count)| ManifestStack {
                owner: c.b.player,
                ship_type,
                count,
            })
            .collect(),
        cargo: Resources {
            crystal: crystal * SCALE,
            ..Default::default()
        },
        keel_defenses: false,
        cargo_fill: None,
        attack_group: None,
        hold_hours: (mission == Mission::Hold).then_some(4),
        speed_percent: 100,
    }
}
async fn duration(c: &Captain, intent: &FleetIntent) -> i64 {
    let snap = c
        .store
        .bound_world_query(
            c.b,
            WorldQueryKind::FleetQuote {
                intent: intent.clone(),
            },
        )
        .await
        .unwrap()
        .facts
        .0;
    quote_fleet(&snap.state, c.b.player, intent, snap.at, &snap.rules)
        .unwrap()
        .duration_ms
}
async fn preview() -> (Captain, MissionDestination) {
    let c = opening_wave().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    c.store.apply_world_scenario(u,&document(json!([
        {"op":"add-player","user":"neighbor","password":"fixture","planet":"1:48:7"},
        {"op":"add-player","user":"raider","password":"fixture","planet":"1:49:7"},
        {"op":"set","user":"neighbor","research":{"CombustionDrive":6,"HyperspaceDrive":6,"ComputerTechnology":6}},
        {"op":"set","user":"raider","research":{"CombustionDrive":6,"HyperspaceDrive":6,"ComputerTechnology":6}},
        {"op":"set","user":"captain","planet":"1:40:8","ships":{"LargeCargo":30},"resources":{"metal":500000,"crystal":1000000,"deuterium":1000000}},
        {"op":"set","user":"neighbor","planet":"1:48:7","ships":{"SmallCargo":2,"Battleship":400},"resources":{"crystal":5000,"deuterium":1000000}},
        {"op":"set","user":"raider","planet":"1:49:7","ships":{"Battleship":100,"LargeCargo":2},"resources":{"deuterium":1000000}}
    ])),ScenarioMode::Patch,Uuid::new_v4()).await.unwrap();
    c.drain().await;
    sqlx::query("UPDATE universes SET global_chat_enabled=false")
        .execute(&c.pool)
        .await
        .unwrap();
    c.store
        .referendum_control(u.0, e.0, "schedule", Some(START))
        .await
        .unwrap();
    let vote = SalvageAction::Referendum {
        round: ReserveRound::Mandate,
        choice: ReserveChoice::Council,
    };
    let before = c.store.opening_salvage(c.b, vote).await.unwrap();
    assert_eq!(before["referendum"]["mine"]["mandate"], "council");
    assert_eq!(c.store.keel_status(u, e).await.unwrap(), Value::Null);
    c.store.keel_schedule(u, e, START).await.unwrap();
    c.store.keel_work().await.unwrap();
    let status = c.store.keel_status(u, e).await.unwrap();
    assert_ne!(status["coordinates"], json!([1, 48, 7]));
    let target = MissionDestination::Body {
        id: serde_json::from_value(status["yard"]["planet"].clone()).unwrap(),
        expected_kind: BodyKind::Planet,
        expected_owner: s001::civilian(u, e),
    };
    assert_eq!(status["yard"]["freight_open"], false);
    assert!(status["yard"]["bill"].is_null());
    // Replay the original fixture schedule with a third actor present.
    c.store
        .referendum_control(u.0, e.0, "schedule", Some(START))
        .await
        .unwrap();
    let crew = captain(&c, "Keel Station Crew").await;
    assert!(
        c.store
            .opening_salvage(
                crew.b,
                SalvageAction::Referendum {
                    round: ReserveRound::Mandate,
                    choice: ReserveChoice::Council
                }
            )
            .await
            .is_err()
    );
    let after = c
        .store
        .opening_salvage(c.b, SalvageAction::Briefing)
        .await
        .unwrap();
    assert_eq!(before["referendum"], after["referendum"]);
    assert_eq!(after["keel"]["open"], false);
    (c, target)
}

#[tokio::test]
async fn preview_accepts_friends_and_real_holds_while_ballot_is_open() {
    let (c, target) = preview().await;
    c.store
        .social_command(SocialCommandRequest {
            context: QueryContext {
                binding: c.b,
                request_id: Uuid::new_v4(),
            },
            command_id: Uuid::new_v4(),
            action: SocialAction::RequestFriend {
                player: s001::civilian(c.b.universe, c.b.epoch),
            },
        })
        .await
        .unwrap();
    c.store.keel_work().await.unwrap();
    let flight = c
        .launch_intent(order(
            &c,
            &target,
            Mission::Hold,
            &[(ShipType::LargeCargo, 1)],
            0,
        ))
        .await;
    assert_eq!(flight.intent.hold_hours, Some(4));
    c.at(flight.due_at).await;
    let log = c
        .store
        .opening_salvage(c.b, SalvageAction::Briefing)
        .await
        .unwrap();
    assert_eq!(log["keel"]["friend"], true);
    assert_eq!(log["referendum"]["mine"]["mandate"], "council");
    assert_eq!(log["referendum"]["shares"], 3);
    assert_eq!(log["keel"]["open"], false);
}

async fn setup() -> (Captain, MissionDestination) {
    let (c, target) = preview().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    let bill = Resources {
        metal: 120_000_000,
        crystal: 500_000, // Plus four 25,000 shield banks.
        deuterium: 30_000_000,
    };
    assert!(
        c.store
            .keel_bill(u, e, Resources::all(200_000_000))
            .await
            .is_err()
    );
    c.store.keel_bill(u, e, bill).await.unwrap();
    assert!(c.store.keel_bill(u, e, Resources::all(1)).await.is_err());
    assert!(c.store.keel_freight(u, e, START).await.is_err());
    let terms = order(
        &c,
        &target,
        Mission::Transport,
        &[(ShipType::LargeCargo, 1)],
        10,
    );
    let snap = c
        .store
        .bound_world_query(
            c.b,
            WorldQueryKind::FleetQuote {
                intent: terms.clone(),
            },
        )
        .await
        .unwrap()
        .facts
        .0;
    assert_eq!(
        quote_fleet(&snap.state, c.b.player, &terms, snap.at, &snap.rules).unwrap_err(),
        GameError::UnavailableContent
    );
    let receipt = c.store.ark_publish(u, e).await.unwrap();
    assert_eq!(receipt, c.store.ark_publish(u, e).await.unwrap());
    assert_eq!(receipt["chance"], 500);
    assert!(receipt.get("reveal").is_none());
    assert_eq!(receipt["capacity"]["crystal"], 600000);
    c.store.keel_freight(u, e, START).await.unwrap();
    (c, target)
}

#[tokio::test]
async fn keel_1750_raid_and_real_hold_change_the_1800_shift() {
    for defend in [false, true] {
        let (c, target) = setup().await;
        let (u, e) = (c.b.universe, c.b.epoch);
        let small = captain(&c, "neighbor").await;
        let attacker = captain(&c, "raider").await;
        // Recruitment opens the installed faction in 0086. Exercise the
        // ordinary human join even when running this lane independently.
        let alliance=sqlx::query_scalar("UPDATE alliances SET recruitment='Open' WHERE id=(SELECT alliance FROM s001_opening_bell) RETURNING id")
            .fetch_one(&c.pool).await.unwrap();
        c.store
            .alliance_command(AllianceCommandRequest {
                context: QueryContext {
                    binding: attacker.b,
                    request_id: Uuid::new_v4(),
                },
                command_id: Uuid::new_v4(),
                action: AllianceAction::Join { alliance },
                expected_revision: None,
            })
            .await
            .unwrap();
        let dock = START / 86_400_000 * 86_400_000 + 86_400_000 + 14 * 3_600_000 + 600_000;
        let shift = dock + 230 * 60_000;
        let bulk = order(
            &c,
            &target,
            Mission::Transport,
            &[(ShipType::LargeCargo, 25)],
            599_997,
        );
        let tiny = order(
            &small,
            &target,
            Mission::Transport,
            &[(ShipType::SmallCargo, 1)],
            5,
        );
        let mut convoy = vec![
            (dock - duration(&c, &bulk).await, &c, bulk),
            (dock + 1 - duration(&small, &tiny).await, &small, tiny),
        ];
        convoy.sort_by_key(|x| x.0);
        for (at, sender, intent) in convoy {
            c.at(at).await;
            sender.launch_intent(intent).await;
        }
        c.at(dock + 1).await;
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM s001_keel_actions WHERE role='keel.launch.ark' AND human"
            )
            .fetch_one(&c.pool)
            .await
            .unwrap(),
            2
        );
        let docked: Vec<(Value, Value)> =
            sqlx::query_as("SELECT accepted,returned FROM s001_keel_deliveries ORDER BY at_ms")
                .fetch_all(&c.pool)
                .await
                .unwrap();
        assert_eq!(docked[0].0["crystal"], 599_997);
        assert_eq!(docked[1].0["crystal"], 3);
        assert_eq!(docked[1].1["crystal"], 2);
        if defend {
            small
                .store
                .social_command(SocialCommandRequest {
                    context: QueryContext {
                        binding: small.b,
                        request_id: Uuid::new_v4(),
                    },
                    command_id: Uuid::new_v4(),
                    action: SocialAction::RequestFriend {
                        player: s001::civilian(u, e),
                    },
                })
                .await
                .unwrap();
            c.store.keel_advance(u, e).await.unwrap();
            let hold = order(
                &small,
                &target,
                Mission::Hold,
                &[(ShipType::Battleship, 400)],
                0,
            );
            let guard = small.launch_intent(hold).await;
            assert!(guard.due_at < shift - 600_000 && guard.due_at + 14_400_000 > shift);
        }
        let raid = order(
            &attacker,
            &target,
            Mission::Attack,
            &[(ShipType::LargeCargo, 2), (ShipType::Battleship, 100)],
            0,
        );
        c.at(shift - 600_000 - duration(&attacker, &raid).await)
            .await;
        let flight = attacker.launch_intent(raid).await;
        assert_eq!(flight.due_at, shift - 600_000);
        c.store.set_test_time(shift + 1).await.unwrap();
        c.store.keel_shifts(u, e, i64::MAX).await.unwrap();
        assert_eq!(
            c.store.keel_status(u, e).await.unwrap()["yard"]["dock"]["crystal"],
            600_000
        );
        c.drain().await;
        let battle = attacker.report("Combat", flight.id).await;
        if !defend {
            assert_eq!(battle["loot"]["crystal"], "200000000000");
        }
        for _ in 0..2 {
            c.store.keel_shifts(u, e, i64::MAX).await.unwrap();
        }
        let story = c
            .store
            .opening_salvage(small.b, SalvageAction::Briefing)
            .await
            .unwrap();
        let yard = &story["keel"];
        assert_eq!(yard["battle"]["leader"]["player"], json!(attacker.b.player));
        assert_eq!(
            yard["battle"]["guards"].as_array().unwrap().len(),
            usize::from(defend)
        );
        assert_eq!(
            yard["latest"]["used"]["crystal"],
            if defend { 3 } else { 2 }
        );
        let report: ReportId = serde_json::from_value(yard["latest"]["report"].clone()).unwrap();
        assert!(c.store.world_report(attacker.b, report).await.is_err());
        assert_eq!(
            c.store
                .world_report(small.b, report)
                .await
                .unwrap()
                .facts
                .0
                .payload["keel"]["used"]["crystal"],
            if defend { 3 } else { 2 }
        );
        assert_eq!(sqlx::query_scalar::<_,i64>("SELECT count(*) FROM s001_keel_actions WHERE role='keel.raid' AND side='sons' AND human").fetch_one(&c.pool).await.unwrap(),1);
        let installed: Vec<i64> =
            sqlx::query_scalar("SELECT installed FROM s001_keel_lots ORDER BY installed")
                .fetch_all(&c.pool)
                .await
                .unwrap();
        assert_eq!(
            installed,
            if defend {
                vec![3, 599_997]
            } else {
                vec![2, 399_998]
            }
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM s001_keel_actions WHERE role='keel.hold' AND human"
            )
            .fetch_one(&c.pool)
            .await
            .unwrap(),
            i64::from(defend)
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM conversation_messages WHERE body LIKE '%lights came on%'"
            )
            .fetch_one(&c.pool)
            .await
            .unwrap(),
            i64::from(defend)
        );
    }
}

#[tokio::test]
async fn defense_sponsorship_buys_one_batch_and_never_fills_the_hull() {
    let (c, target) = setup().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    let mut load = order(
        &c,
        &target,
        Mission::Transport,
        &[(ShipType::LargeCargo, 2)],
        0,
    );
    load.cargo.metal = 40_005 * SCALE;
    load.keel_defenses = true;
    let flight = c.launch_intent(load).await;
    c.at(flight.due_at).await;
    let yard = c.store.keel_status(u, e).await.unwrap();
    assert_eq!(yard["yard"]["sponsored"]["metal"], 40000);
    for _ in 0..2 {
        c.store.keel_work().await.unwrap();
        c.drain().await;
    }
    let yard = c.store.keel_status(u, e).await.unwrap();
    assert!(yard["yard"]["batch"].is_string());
    assert_eq!(yard["yard"]["dock"], json!({}));
    assert_eq!(yard["yard"]["sponsored"]["metal"], 0);
    let receipt = c.report("Delivered", flight.id).await;
    assert_eq!(receipt["keel"]["returned"]["metal"], 5);
    assert_eq!(receipt["keel"]["used"]["metal"], 40000);
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM s001_keel_actions WHERE role='keel.sponsor'"
        )
        .fetch_one(&c.pool)
        .await
        .unwrap(),
        1
    );
}

#[tokio::test]
async fn one_failed_site_does_not_starve_a_later_universe() {
    let c = opening_wave().await;
    c.drain().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    let other = UniverseId(Uuid::new_v4());
    c.store
        .apply_world_scenario(
            other,
            &document(json!([
                {"op":"add-player","user":"other","password":"fixture","planet":"1:41:8"}
            ])),
            ScenarioMode::Create,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    let other_epoch = Epoch(sqlx::query_scalar("INSERT INTO s001_opening SELECT id,epoch,1,2,3,4,$2 FROM universes WHERE id=$1 RETURNING epoch")
        .bind(other.0).bind(START).fetch_one(&c.pool).await.unwrap());
    c.store.salvage_install(other, other_epoch).await.unwrap();
    // Force an actor collision in the earlier job. The failed site must roll back.
    sqlx::query(
        "INSERT INTO s001_opening_actors(universe,epoch,role,player) VALUES($1,$2,'civilian',$3)",
    )
    .bind(u.0)
    .bind(e.0)
    .bind(c.b.player.0)
    .execute(&c.pool)
    .await
    .unwrap();
    c.store.keel_schedule(u, e, START - 1).await.unwrap();
    c.store
        .keel_schedule(other, other_epoch, START)
        .await
        .unwrap();
    assert!(c.store.keel_work().await.is_err());
    assert!(c.store.keel_status(u, e).await.unwrap()["yard"].is_null());
    assert_eq!(
        c.store.keel_status(other, other_epoch).await.unwrap()["yard"]["visible"],
        true
    );
}

#[tokio::test]
async fn ark_publication_survives_restart_and_fails_closed_on_corruption() {
    let (c, _) = setup().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    let store = PgStore::connect(&std::env::var("TEST_DATABASE_URL").unwrap())
        .await
        .unwrap();
    let receipt = store.ark_verify(u, e).await.unwrap();
    assert_eq!(
        receipt["commitment"],
        c.store.keel_status(u, e).await.unwrap()["yard"]["commitment"]
    );
    assert!(store.ark_resolve(u, e).await.is_err());
    sqlx::query("UPDATE s001_ark_draw SET seed=''")
        .execute(&c.pool)
        .await
        .unwrap();
    assert!(store.ark_verify(u, e).await.is_err());
    assert!(store.ark_publish(u, e).await.is_err());
    assert!(store.keel_freight(u, e, START).await.is_err());
    assert_eq!(
        store.keel_status(u, e).await.unwrap()["yard"]["freight_open"],
        false
    );
}

#[tokio::test]
async fn ark_scores_only_installed_surplus_and_distinct_objectives() {
    let (c, _) = setup().await;
    let (u, e) = (c.b.universe, c.b.epoch);
    let insert = "INSERT INTO s001_keel_deliveries SELECT universe,epoch,gen_random_uuid(),civilian,planet,preview_at,'ark',s001_ark_capacity(bill),'{}',gen_random_uuid(),preview_at FROM s001_keel RETURNING fleet";
    let fleet: Uuid = sqlx::query_scalar(insert).fetch_one(&c.pool).await.unwrap();
    sqlx::query("INSERT INTO s001_keel_lots VALUES ($1,'crystal',1,599999),($1,'deuterium',0,36000000),($1,'metal',1,119999999)")
        .bind(fleet).execute(&c.pool).await.unwrap();
    let work = c.store.ark_verify(u, e).await.unwrap();
    assert_eq!(work["chance"], 500);
    assert_eq!(work["potential"], 6250);
    sqlx::query("UPDATE s001_keel_lots SET installed=installed+waiting,waiting=0")
        .execute(&c.pool)
        .await
        .unwrap();
    assert_eq!(c.store.ark_verify(u, e).await.unwrap()["chance"], 6500);
    sqlx::query("INSERT INTO s001_ark_events SELECT universe,epoch,kind,gen_random_uuid(),preview_at FROM s001_keel CROSS JOIN unnest(ARRAY['defended','defended','damage','damage','damage','bell','repair']) kind")
       .execute(&c.pool).await.unwrap();
    assert_eq!(c.store.ark_verify(u, e).await.unwrap()["chance"], 7200);
}

#[tokio::test]
async fn bell_credit_follows_the_original_impact_on_either_side_of_publication() {
    for early in [false, true] {
        let (c, _) = preview().await;
        let (u, e) = (c.b.universe, c.b.epoch);
        c.store.keel_bill(u, e, Resources::all(100)).await.unwrap();
        c.store.apply_world_scenario(u,&document(json!([
            {"op":"set","user":"captain","planet":"1:40:8","ships":{"Dreadnought":200},"resources":{"deuterium":1000000},"research":{"HyperspaceDrive":7}}
        ])),ScenarioMode::Patch,Uuid::new_v4()).await.unwrap();
        c.drain().await;
        let (moon, owner): (Uuid, Uuid) =
            sqlx::query_as("SELECT bell,recruiter FROM s001_opening_bell")
                .fetch_one(&c.pool)
                .await
                .unwrap();
        let target = MissionDestination::Body {
            id: BodyId(moon),
            expected_kind: BodyKind::Moon,
            expected_owner: PlayerId(owner),
        };
        // Enough surviving ships to guarantee destruction irrespective of the fleet roll.
        let hit = c
            .launch(
                Mission::DestroyMoon,
                target,
                &[(ShipType::Dreadnought, 200)],
            )
            .await;
        if !early {
            let pending = c.store.ark_publish(u, e).await.unwrap();
            assert_eq!(pending["bell"], false);
            assert_eq!(pending["potential"], 4500);
        }
        c.at(hit.due_at).await;
        if early {
            assert_eq!(
                sqlx::query_scalar::<_, i64>("SELECT count(*) FROM s001_ark_events")
                    .fetch_one(&c.pool)
                    .await
                    .unwrap(),
                0
            );
            c.store.ark_publish(u, e).await.unwrap();
        }
        let earned = c.store.ark_verify(u, e).await.unwrap();
        assert_eq!(earned["chance"], 500);
        assert_eq!(earned["potential"], 5500);
        assert_eq!(earned["events"], json!([{"kind":"bell","at":hit.due_at}]));
        assert_eq!(earned, c.store.ark_publish(u, e).await.unwrap());
        assert!(sqlx::query_scalar::<_,bool>("SELECT EXISTS(SELECT FROM s001_ark_events a JOIN mission_reports r ON r.event=a.source AND r.kind='Combat' WHERE r.data->>'fleet'=$1)").bind(hit.id.to_string()).fetch_one(&c.pool).await.unwrap());
    }
}
