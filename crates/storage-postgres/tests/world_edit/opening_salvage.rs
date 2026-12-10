//! A small empire takes its own paid flights. Retry the actual scheduler transaction.
use super::*;
const START: i64 = 1_790_000_000_000;
struct Captain {
    store: PgStore,
    pool: sqlx::PgPool,
    b: Binding,
    home: BodyId,
}

impl Captain {
    async fn drain(&self) {
        while let Some(claim) = self
            .store
            .claim_next(self.b.universe, WorkerId(Uuid::new_v4()))
            .await
            .unwrap()
        {
            let snapshot = self.store.load_claim(&claim).await.unwrap();
            let change = transition(&snapshot.state, &claim.input, &snapshot.rules);
            assert!(matches!(change, TransitionResult::Applied(_)), "{change:?}");
            let result = self
                .store
                .commit_claim(&claim, change.clone())
                .await
                .unwrap();
            assert!(
                matches!(result, CommitOutcome::Committed { .. }),
                "{result:?}"
            );
            let retry = self.store.commit_claim(&claim, change).await.unwrap();
            assert!(matches!(retry, CommitOutcome::Committed { .. }));
        }
    }
    async fn submit(&self, cmd: Command) {
        let id = CommandId(Uuid::new_v4());
        let envelope = |id, command| CommandEnvelopeV4 {
            protocol: 4,
            binding: self.b,
            command_id: id,
            command: CommandDto3::Progression(command),
        };
        self.store
            .bound_admit4(ForegroundAction {
                gameplay: envelope(id, cmd),
                presence: envelope(
                    CommandId(Uuid::new_v4()),
                    Command::World {
                        action: WorldAction::RecordForegroundPresence {
                            body: Some(self.home),
                            cause: PresenceCause::GameplayGesture,
                            paired_command_id: Some(id),
                        },
                    },
                ),
            })
            .await
            .unwrap();
        self.drain().await;
    }
    async fn launch(
        &self,
        mission: Mission,
        destination: MissionDestination,
        ships: &[(ShipType, i64)],
    ) -> MissionFleet {
        let intent = FleetIntent {
            origin: self.home,
            destination,
            mission,
            ships: ships
                .iter()
                .map(|(ship_type, count)| ManifestStack {
                    owner: self.b.player,
                    ship_type: *ship_type,
                    count: *count,
                })
                .collect(),
            cargo: Resources::default(),
            cargo_fill: None,
            attack_group: None,
            hold_hours: None,
            speed_percent: 100,
        };
        let p = Principal {
            universe: self.b.universe,
            player: self.b.player,
            account: self.b.account,
        };
        let quote = GameService::new(self.store.clone())
            .world_query(
                p,
                WorldQuery {
                    context: QueryContext {
                        binding: self.b,
                        request_id: Uuid::new_v4(),
                    },
                    query: WorldQueryKind::FleetQuote {
                        intent: intent.clone(),
                    },
                },
            )
            .await
            .unwrap();
        let terms: FleetTerms = serde_json::from_value(quote.facts.data).unwrap();
        self.submit(Command::World {
            action: WorldAction::LaunchFleet {
                intent,
                expected_terms_hash: terms.terms_hash.clone(),
            },
        })
        .await;
        let data:Value=sqlx::query_scalar("SELECT data FROM mission_fleets WHERE owner=$1 AND data->>'leg'='Outbound' ORDER BY (data->>'launched_at')::bigint DESC LIMIT 1").bind(self.b.player.0).fetch_one(&self.pool).await.unwrap();
        serde_json::from_value(data).unwrap()
    }
    async fn at(&self, time: i64) {
        self.store.set_test_time(time).await.unwrap();
        self.drain().await;
    }
    async fn report(&self, kind: &str, fleet: FleetId) -> Value {
        let id: Uuid = sqlx::query_scalar(
            "SELECT id FROM mission_reports WHERE universe=$1 AND kind=$2 AND data->>'fleet'=$3",
        )
        .bind(self.b.universe.0)
        .bind(kind)
        .bind(fleet.to_string())
        .fetch_one(&self.pool)
        .await
        .unwrap();
        let result = self.store.world_report(self.b, ReportId(id)).await.unwrap();
        result.facts.0.payload
    }
}

#[tokio::test]
async fn relief_harvest_return_probe_and_hunt_are_playable_once_per_source() {
    let (store, pool) = fresh().await;
    let u = UniverseId(Uuid::new_v4());
    let doc = document(json!([
        {"op":"add-player","user":"captain","password":"fixture","planet":"1:40:8"},
        {"op":"set","user":"captain","research":{"combustiondrive":6,"computertechnology":2,"espionagetechnology":4}},
        {"op":"set","user":"captain","planet":"1:40:8","buildings":{"shipyard":4,"roboticsfactory":2},"resources":{"metal":0,"crystal":0,"deuterium":0}},
        {"op":"add-player","user":"quartermaster","password":"fixture","planet":"1:70:8"},
        {"op":"alliance","user":"quartermaster","name":"Sons of the Last Sun","text":"SONS"}
    ]));
    store
        .apply_world_scenario(u, &doc, ScenarioMode::Create, Uuid::new_v4())
        .await
        .unwrap();
    let (player,account,home,epoch):(Uuid,Uuid,Uuid,Uuid)=sqlx::query_as("SELECT m.player,m.account,b.id,u.epoch FROM universe_memberships m JOIN universes u ON u.id=m.universe JOIN accounts a ON a.id=m.account JOIN bodies b ON b.owner=m.player WHERE a.name='captain'").fetch_one(&pool).await.unwrap();
    let sons:Uuid=sqlx::query_scalar("SELECT m.player FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE a.name='quartermaster'").fetch_one(&pool).await.unwrap();
    let b = Binding {
        account: AccountId(account),
        player: PlayerId(player),
        universe: u,
        epoch: Epoch(epoch),
    };
    let c = Captain {
        store,
        pool,
        b,
        home: BodyId(home),
    };
    sqlx::query("INSERT INTO s001_opening(universe,epoch,signal_ms,dawn_ms,vigil_ms,salvage_ms,rehearsal_ms) VALUES($1,$2,1,2,3,$3,$3-1)").bind(u.0).bind(epoch).bind(START).execute(&c.pool).await.unwrap();
    sqlx::query(
        "INSERT INTO s001_opening_actors(universe,epoch,role,player) VALUES($1,$2,'recruiter',$3)",
    )
    .bind(u.0)
    .bind(epoch)
    .bind(sons)
    .execute(&c.pool)
    .await
    .unwrap();
    c.store.salvage_install(u, b.epoch).await.unwrap();
    assert!(
        c.store
            .opening_salvage(b, SalvageAction::ClaimRelief)
            .await
            .is_err()
    );
    sqlx::query("UPDATE s001_opening SET rehearsal_ms=salvage_ms")
        .execute(&c.pool)
        .await
        .unwrap();
    c.store.advance_salvage(u, b.epoch).await.unwrap();
    let log = c
        .store
        .opening_salvage(b, SalvageAction::ClaimRelief)
        .await
        .unwrap();
    assert_eq!(
        log,
        c.store
            .opening_salvage(b, SalvageAction::ClaimRelief)
            .await
            .unwrap()
    );
    let start: Coordinates = serde_json::from_value(log["field"].clone()).unwrap();
    let rich: Coordinates = serde_json::from_value(log["rich"].clone()).unwrap();
    assert!(start.system.abs_diff(40) <= 1 && (5..=10).contains(&rich.system.abs_diff(40)));
    let (field, station, buoy): (Uuid, Uuid, Value) = sqlx::query_as(
        "SELECT field,station,buoy FROM s001_salvage_fields WHERE sponsor=$1 AND tier='starter'",
    )
    .bind(player)
    .fetch_one(&c.pool)
    .await
    .unwrap();
    let dest = MissionDestination::Debris {
        coordinates: start,
        field_identity: OperationId(field),
    };
    // Pick a fixture universe secret that makes this captain's one roll a star tile.
    for n in 0..=255u8 {
        let secret = [n; 32];
        let key = InputId(derived_id(InputId(field), &b.player.to_string()));
        let ticket = RandomStream::new(&secret, u, b.epoch, key, "salvage")
            .unwrap()
            .read_byte()
            .unwrap();
        if (16..32).contains(&ticket) {
            sqlx::query("UPDATE mvp_bootstraps SET secret=$2 WHERE universe=$1")
                .bind(u.0)
                .bind(secret.as_slice())
                .execute(&c.pool)
                .await
                .unwrap();
            break;
        }
    }
    let harvest = c
        .launch(Mission::Harvest, dest.clone(), &[(ShipType::Recycler, 2)])
        .await;
    c.at(harvest.due_at).await;
    let found = c.report("Harvested", harvest.id).await;
    assert_eq!(found["salvage"]["buoy"], buoy);
    assert_eq!(found["salvage"]["artifact"], "tile");
    assert_eq!(
        c.store
            .opening_salvage(b, SalvageAction::Briefing)
            .await
            .unwrap()["artifacts"],
        json!([])
    );
    c.at(harvest.due_at + harvest.terms.duration_ms).await;
    let log = c
        .store
        .opening_salvage(b, SalvageAction::Briefing)
        .await
        .unwrap();
    let tile = log["artifacts"][0]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(log["artifacts"].as_array().unwrap().len(), 1);
    let target = MissionDestination::Body {
        id: BodyId(station),
        expected_kind: BodyKind::Planet,
        expected_owner: PlayerId(sons),
    };
    let probe = c
        .launch(
            Mission::Espionage,
            target.clone(),
            &[(ShipType::EspionageProbe, 2)],
        )
        .await;
    c.at(probe.due_at).await;
    assert_eq!(
        c.report("Espionage", probe.id).await["target"]["body"],
        json!(station)
    );
    c.at(probe.due_at + probe.terms.duration_ms).await;
    let snap = c.store.bound_world(b).await.unwrap().facts.0;
    let item = ManufacturedItem::Ship(ShipType::LightFighter);
    let quote = quote(
        &snap.state,
        Actor::Player(b.player),
        &QuoteRequest::Manufacture {
            body: c.home,
            item,
            quantity: 5,
        },
        snap.at,
        &snap.rules,
    )
    .unwrap();
    c.submit(Command::StartManufacture {
        body: c.home,
        item,
        quantity: 5,
        expected_terms_hash: quote.terms_hash,
    })
    .await;
    let start_battle = probe.due_at + probe.terms.duration_ms + 5 * quote.duration;
    c.at(start_battle).await;
    let raid = c
        .launch(
            Mission::Attack,
            target,
            &[(ShipType::LightFighter, 5), (ShipType::SmallCargo, 2)],
        )
        .await;
    c.at(raid.due_at).await;
    let battle = c.report("Combat", raid.id).await;
    assert_eq!(battle["outcome"], "AttackerVictory");
    let letter:String=sqlx::query_scalar("SELECT m.body FROM s001_salvage_hunts h JOIN conversation_messages m ON m.id=h.message WHERE h.player=$1").bind(player).fetch_one(&c.pool).await.unwrap();
    assert!(
        letter.contains("tug frequency")
            && letter.contains(&orbit_engine::world_edit::coordinate_label(
                serde_json::from_value(buoy["coordinates"].clone()).unwrap()
            ))
    );
    println!(
        "First harvest {} ms each way. Probe {} ms. Five fighters complete by {} ms. Raid {} ms. Loot {}.",
        harvest.terms.duration_ms,
        probe.terms.duration_ms,
        start_battle - START,
        raid.terms.duration_ms,
        battle["loot"]
    );
    c.at(raid.due_at + raid.terms.duration_ms).await;
    for expected in [true, false] {
        let repeat = c
            .launch(Mission::Harvest, dest.clone(), &[(ShipType::Recycler, 2)])
            .await;
        c.at(repeat.due_at).await;
        let payload = c.report("Harvested", repeat.id).await;
        assert!(payload.get("salvage").is_none());
        assert_eq!(payload["harvested"]["metal"] != "0", expected);
        c.at(repeat.due_at + repeat.terms.duration_ms).await;
    }
    c.store
        .opening_salvage(b, SalvageAction::Mount { artifact: tile })
        .await
        .unwrap();
    let survey = c
        .launch(
            Mission::Espionage,
            MissionDestination::EmptyPosition {
                coordinates: Coordinates {
                    galaxy: 1,
                    system: 101,
                    position: 1,
                },
                slot_revision: 0,
            },
            &[(ShipType::EspionageProbe, 1)],
        )
        .await;
    c.at(survey.due_at + survey.terms.duration_ms).await;
    let log = c
        .store
        .opening_salvage(b, SalvageAction::Briefing)
        .await
        .unwrap();
    assert_eq!(log["fixes"].as_array().unwrap().len(), 2);
    assert_eq!(log["artifacts"][0]["used"], true);
}
