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
        Box::pin(self.drain()).await;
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
            keel_defenses: false,
            cargo_fill: None,
            attack_group: None,
            hold_hours: None,
            speed_percent: 100,
        };
        Box::pin(self.launch_intent(intent)).await
    }
    async fn launch_intent(&self, intent: FleetIntent) -> MissionFleet {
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
        // FleetQuoteView adds a display-only estimate outside the hashed terms.
        let mut terms = quote.facts.data;
        let odds = terms.as_object_mut().unwrap().remove("moon_destruction");
        assert_eq!(odds.is_some(), intent.mission == Mission::DestroyMoon);
        let terms: FleetTerms = serde_json::from_value(terms).unwrap();
        Box::pin(self.submit(Command::World {
            action: WorldAction::LaunchFleet {
                intent,
                expected_terms_hash: terms.terms_hash.clone(),
            },
        }))
        .await;
        let data:Value=sqlx::query_scalar("SELECT data FROM mission_fleets WHERE owner=$1 AND data->>'leg'='Outbound' ORDER BY (data->>'launched_at')::bigint DESC LIMIT 1").bind(self.b.player.0).fetch_one(&self.pool).await.unwrap();
        serde_json::from_value(data).unwrap()
    }
    async fn at(&self, time: i64) {
        self.store.set_test_time(time).await.unwrap();
        Box::pin(self.drain()).await;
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

async fn opening_wave() -> Captain {
    let (store, pool) = fresh().await;
    let u = UniverseId(Uuid::new_v4());
    let doc = document(json!([
        {"op":"add-player","user":"captain","password":"fixture","planet":"1:40:8"},
        {"op":"set","user":"captain","research":{"combustiondrive":6,"computertechnology":2,"espionagetechnology":4}},
        {"op":"set","user":"captain","planet":"1:40:8","buildings":{"shipyard":4,"roboticsfactory":2},"resources":{"metal":0,"crystal":0,"deuterium":0}}
    ]));
    store
        .apply_world_scenario(u, &doc, ScenarioMode::Create, Uuid::new_v4())
        .await
        .unwrap();
    let (player,account,home,epoch):(Uuid,Uuid,Uuid,Uuid)=sqlx::query_as("SELECT m.player,m.account,b.id,u.epoch FROM universe_memberships m JOIN universes u ON u.id=m.universe JOIN accounts a ON a.id=m.account JOIN bodies b ON b.owner=m.player WHERE a.name='captain'").fetch_one(&pool).await.unwrap();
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
    sqlx::query("UPDATE universes SET development=true,global_chat_enabled=true WHERE id=$1")
        .bind(u.0)
        .execute(&c.pool)
        .await
        .unwrap();
    c.store.opening_tern(u.0, epoch).await.unwrap();
    c.store
        .opening_schedule(u.0, epoch, "signal", START - 2000, Some(START - 1500))
        .await
        .unwrap();
    c.store
        .opening_schedule(u.0, epoch, "vigil", START - 1000, None)
        .await
        .unwrap();
    c.store
        .opening_schedule(u.0, epoch, "salvage", START, None)
        .await
        .unwrap();
    c.store
        .opening_rehearse(u.0, epoch, START - 1)
        .await
        .unwrap();
    let controller = c.store.opening_controller().unwrap();
    let bell = controller.clone();
    tokio::spawn(async move { bell.advance_opening_bell(u, Epoch(epoch)).await })
        .await
        .unwrap()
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
    c
}

#[tokio::test]
async fn a_failed_first_placement_does_not_starve_the_next_empire_or_tender() {
    let c = opening_wave().await;
    let b = c.b;
    c.store
        .apply_world_scenario(
            b.universe,
            &document(json!([{"op":"add-player","user":"neighbor","password":"fixture","planet":"1:41:9"}])),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    let players: Vec<Uuid> = sqlx::query_scalar(
        "SELECT m.player FROM universe_memberships m JOIN accounts a ON a.id=m.account
         WHERE m.universe=$1 AND a.name IN ('captain','neighbor') ORDER BY m.player",
    )
    .bind(b.universe.0)
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(players.len(), 2);
    // Reject the first captain's second assignment, after the starter and station edits.
    sqlx::query(&format!(
        "ALTER TABLE s001_salvage_assignments ADD CONSTRAINT reject_first_rich
         CHECK (sponsor <> '{}' OR tier <> 'rich')",
        players[0]
    ))
    .execute(&c.pool)
    .await
    .unwrap();
    assert!(c.store.advance_salvage(b.universe, b.epoch).await.is_err());
    let seeded: Vec<Uuid> = sqlx::query_scalar("SELECT sponsor FROM s001_salvage_fields")
        .fetch_all(&c.pool)
        .await
        .unwrap();
    assert_eq!(seeded, vec![players[1]; 2]);
    let tenders: i64 = sqlx::query_scalar("SELECT count(*) FROM s001_salvage_runs")
        .fetch_one(&c.pool)
        .await
        .unwrap();
    assert_eq!(tenders, 1);
    sqlx::query("ALTER TABLE s001_salvage_assignments DROP CONSTRAINT reject_first_rich")
        .execute(&c.pool)
        .await
        .unwrap();
    c.drain().await;
    let retry = c.store.advance_salvage(b.universe, b.epoch).await.unwrap();
    assert_eq!(retry["fields"], 4);
    assert_eq!(retry["relief_claims"], 0);
}

#[tokio::test]
async fn relief_harvest_return_probe_and_hunt_are_playable_once_per_source() {
    // Release each phase's snapshots and command futures before the next
    // begins. A single debug poll frame exhausted the Linux test thread.
    let c = Box::pin(opening_wave()).await;
    let (dest, field, station, buoy, scout, fields) = Box::pin(prepare_fields(&c)).await;
    let (tile, travel) = Box::pin(recover_tile(&c, scout, &dest, &buoy)).await;
    Box::pin(hunt_station(&c, scout, station, buoy, travel)).await;
    Box::pin(survey_with_tile(&c, scout, dest, tile)).await;
    let bearing = Box::pin(collect_artifacts(&c, fields, field)).await;
    Box::pin(decode_and_finish_chart(&c, scout, bearing)).await;
}

type Field = (Uuid, String, Uuid, Value);

async fn prepare_fields(
    c: &Captain,
) -> (MissionDestination, Uuid, Uuid, Value, Binding, Vec<Field>) {
    let b = c.b;
    let (u, player) = (b.universe, b.player.0);
    c.store.advance_salvage(u, b.epoch).await.unwrap();
    c.drain().await;
    c.store.advance_salvage(u, b.epoch).await.unwrap();
    // A neighbor already emptied the public starter. Relief refreshes that
    // same marker once while preserving its seeded station and field identity.
    sqlx::query("UPDATE debris_fields d SET data=d.data || jsonb_build_object('metal',0,'crystal',0,'deuterium',0)
        FROM s001_salvage_fields f WHERE d.id=f.field AND f.tier='starter' AND f.sponsor=$1")
        .bind(player).execute(&c.pool).await.unwrap();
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
    assert_eq!(log["buoy"], Value::Null);
    assert_eq!(log["hunt_complete"], false);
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
    // A late join gets a funded home and its own public placements after the wave.
    c.store
        .apply_world_scenario(
            u,
            &document(
                json!([{"op":"add-player","user":"scout","password":"fixture","planet":"1:41:8"}]),
            ),
            ScenarioMode::Patch,
            Uuid::new_v4(),
        )
        .await
        .unwrap();
    let (late_account,late_player):(Uuid,Uuid)=sqlx::query_as("SELECT m.account,m.player FROM universe_memberships m JOIN accounts a ON a.id=m.account WHERE m.universe=$1 AND a.name='scout'").bind(u.0).fetch_one(&c.pool).await.unwrap();
    let scout = Binding {
        account: AccountId(late_account),
        player: PlayerId(late_player),
        ..b
    };
    let relief = c
        .store
        .opening_salvage(scout, SalvageAction::ClaimRelief)
        .await
        .unwrap();
    assert!(
        serde_json::from_value::<Coordinates>(relief["field"].clone())
            .unwrap()
            .system
            .abs_diff(41)
            <= 1
    );
    let fields: Vec<(Uuid, String, Uuid, Value)> = sqlx::query_as(
        "SELECT sponsor,tier,field,coordinates FROM s001_salvage_fields ORDER BY sponsor,tier",
    )
    .fetch_all(&c.pool)
    .await
    .unwrap();
    assert_eq!(fields.len(), 4);
    // Select one deterministic rehearsal secret before the first harvest. Drive all
    // four outcomes through actual trips. The game exposes no forced-drop switch.
    let desired: Vec<_> = fields
        .iter()
        .map(|(sponsor, tier, id, _)| {
            let range = match (*sponsor == player, tier.as_str()) {
                (true, "starter") => 16..32,
                (true, _) => 0..16,
                (false, "starter") => 32..48,
                _ => 48..256,
            };
            (
                InputId(derived_id(InputId(*id), &b.player.to_string())),
                range,
            )
        })
        .collect();
    let secret = (0u32..)
        .find_map(|n| {
            let mut secret = [0; 32];
            secret[..4].copy_from_slice(&n.to_le_bytes());
            desired
                .iter()
                .all(|(id, range)| {
                    range.contains(
                        &(RandomStream::new(&secret, u, b.epoch, *id, "salvage")
                            .unwrap()
                            .read_byte()
                            .unwrap() as u16),
                    )
                })
                .then_some(secret)
        })
        .unwrap();
    sqlx::query("UPDATE mvp_bootstraps SET secret=$2 WHERE universe=$1")
        .bind(u.0)
        .bind(secret.as_slice())
        .execute(&c.pool)
        .await
        .unwrap();
    (dest, field, station, buoy, scout, fields)
}

async fn recover_tile(
    c: &Captain,
    scout: Binding,
    dest: &MissionDestination,
    buoy: &Value,
) -> (Uuid, i64) {
    let b = c.b;
    let harvest = c
        .launch(Mission::Harvest, dest.clone(), &[(ShipType::Recycler, 2)])
        .await;
    c.at(harvest.due_at).await;
    let found = c.report("Harvested", harvest.id).await;
    assert_eq!(found["salvage"]["buoy"], *buoy);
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
    assert_eq!(log["buoy"], *buoy);
    let neighbor = c
        .store
        .opening_salvage(scout, SalvageAction::Briefing)
        .await
        .unwrap();
    assert_eq!(neighbor["buoy"], Value::Null);
    let tile = log["artifacts"][0]["id"].as_str().unwrap().parse().unwrap();
    assert_eq!(log["artifacts"].as_array().unwrap().len(), 1);
    (tile, harvest.terms.duration_ms)
}

async fn hunt_station(c: &Captain, scout: Binding, station: Uuid, buoy: Value, travel: i64) {
    let b = c.b;
    let (player, late_player) = (b.player.0, scout.player.0);
    let sons = vigil_recruiter(b.universe, b.epoch).0;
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
    assert_eq!(
        c.store
            .opening_salvage(b, SalvageAction::Briefing)
            .await
            .unwrap()["hunt_complete"],
        true
    );
    assert_eq!(
        c.store
            .opening_salvage(scout, SalvageAction::Briefing)
            .await
            .unwrap()["hunt_complete"],
        false
    );
    let letter:String=sqlx::query_scalar("SELECT m.body FROM s001_salvage_hunts h JOIN conversation_messages m ON m.id=h.message WHERE h.player=$1").bind(player).fetch_one(&c.pool).await.unwrap();
    assert!(
        letter.contains("tug frequency")
            && letter.contains(&orbit_engine::world_edit::coordinate_label(
                serde_json::from_value(buoy["coordinates"].clone()).unwrap()
            ))
    );
    println!(
        "First harvest {} ms each way. Probe {} ms. Five fighters complete by {} ms. Raid {} ms. Loot {}.",
        travel,
        probe.terms.duration_ms,
        start_battle - START,
        raid.terms.duration_ms,
        battle["loot"]
    );
    c.at(raid.due_at + raid.terms.duration_ms).await;
    let scout_home =
        sqlx::query_scalar::<_, Uuid>("SELECT id FROM bodies WHERE owner=$1 AND kind='Planet'")
            .bind(late_player)
            .fetch_one(&c.pool)
            .await
            .unwrap();
    let second = Captain {
        store: c.store.clone(),
        pool: c.pool.clone(),
        b: scout,
        home: BodyId(scout_home),
    };
    let clean = second
        .launch(
            Mission::Attack,
            MissionDestination::Body {
                id: BodyId(station),
                expected_kind: BodyKind::Planet,
                expected_owner: PlayerId(sons),
            },
            &[(ShipType::SmallCargo, 1)],
        )
        .await;
    c.at(clean.due_at + clean.terms.duration_ms).await;
    let letter:String=sqlx::query_scalar("SELECT m.body FROM s001_salvage_hunts h JOIN conversation_messages m ON m.id=h.message WHERE h.player=$1 AND NOT h.escort_loss")
        .bind(late_player).fetch_one(&c.pool).await.unwrap();
    assert!(letter.contains("How far did it get you?") && !letter.contains("wreck"));
}

async fn survey_with_tile(c: &Captain, scout: Binding, dest: MissionDestination, tile: Uuid) {
    let b = c.b;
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
    assert_eq!(log["fixes"][0]["yours"], true);
    assert_eq!(
        c.store
            .opening_salvage(scout, SalvageAction::Briefing)
            .await
            .unwrap()["fixes"][0]["yours"],
        false
    );
    assert_eq!(log["artifacts"][0]["used"], true);
    assert_eq!(
        c.report("Returned", survey.id).await["route_observation"]["fixes"],
        json!([1, 2])
    );
}

async fn collect_artifacts(c: &Captain, fields: Vec<Field>, field: Uuid) -> Uuid {
    let b = c.b;
    let player = b.player.0;
    for (sponsor, tier, id, coordinates) in fields {
        if id == field {
            continue;
        }
        let target = MissionDestination::Debris {
            coordinates: serde_json::from_value(coordinates).unwrap(),
            field_identity: OperationId(id),
        };
        let flight = c
            .launch(Mission::Harvest, target, &[(ShipType::Recycler, 1)])
            .await;
        c.at(flight.due_at).await;
        let find = c.report("Harvested", flight.id).await;
        let expected = if sponsor == player {
            json!("bearing")
        } else if tier == "starter" {
            json!("reel")
        } else {
            Value::Null
        };
        assert_eq!(find["salvage"]["artifact"], expected);
        c.at(flight.due_at + flight.terms.duration_ms).await;
    }
    let inventory = c
        .store
        .opening_salvage(b, SalvageAction::Briefing)
        .await
        .unwrap();
    let pieces = inventory["artifacts"].as_array().unwrap();
    assert_eq!(pieces.len(), 3);
    pieces.iter().find(|a| a["kind"] == "bearing").unwrap()["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

async fn decode_and_finish_chart(c: &Captain, scout: Binding, bearing: Uuid) {
    let b = c.b;
    let (u, epoch) = (b.universe, b.epoch.0);
    // No future committed tender: decoding keeps the piece. A new shift buys
    // a real shipment and two retries reveal its exact destination and ETA once.
    let action = SalvageAction::Decode { artifact: bearing };
    assert!(
        c.store.opening_salvage(b, action).await.unwrap()["leads"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    c.store
        .opening_rehearse(u.0, epoch, START + 8 * 3_600_000)
        .await
        .unwrap();
    c.store.advance_salvage(u, b.epoch).await.unwrap();
    c.drain().await;
    c.store.advance_salvage(u, b.epoch).await.unwrap();
    let decoded = c.store.opening_salvage(b, action).await.unwrap();
    assert_eq!(decoded, c.store.opening_salvage(b, action).await.unwrap());
    let (destination,arrival):(Value,i64)=sqlx::query_as("SELECT t.data->'destination_coordinates',(t.data->>'due_at')::bigint FROM s001_salvage_runs r JOIN mission_fleets t ON t.id=r.fleet WHERE shift=1").fetch_one(&c.pool).await.unwrap();
    assert_eq!(decoded["leads"][0]["coordinates"], destination);
    assert_eq!(decoded["leads"][0]["arrival"], arrival);
    assert_eq!(
        c.store
            .opening_salvage(scout, SalvageAction::Briefing)
            .await
            .unwrap()["leads"],
        decoded["leads"]
    );
    assert_eq!(
        decoded["artifacts"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["kind"] == "reel")
            .unwrap()["used"],
        false
    );
    c.store
        .opening_rehearse(u.0, epoch, START + 8 * 3_600_000 + 1_800_000)
        .await
        .unwrap();
    for angle in [3, 4] {
        let flight = c
            .launch(
                Mission::Espionage,
                MissionDestination::EmptyPosition {
                    coordinates: Coordinates {
                        galaxy: 1,
                        system: 101,
                        position: angle,
                    },
                    slot_revision: 0,
                },
                &[(ShipType::EspionageProbe, 1)],
            )
            .await;
        c.at(flight.due_at + flight.terms.duration_ms).await;
        assert_eq!(
            c.report("Returned", flight.id).await["route_observation"]["fixes"],
            json!([angle])
        );
    }
    assert_eq!(
        c.store
            .opening_salvage(scout, SalvageAction::Briefing)
            .await
            .unwrap()["fixes"]
            .as_array()
            .unwrap()
            .len(),
        4
    );
}

#[path = "keel.rs"]
mod keel;
#[path = "mobilization.rs"]
mod mobilization;
#[path = "recruitment.rs"]
mod recruitment;
#[path = "referendum.rs"]
mod referendum;
