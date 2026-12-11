//! Immutable precursor observations are seeded explicitly. The scheduled fleet
//! landings, battle, spy report, detail access and recall go through Orbit.
use orbit_application::*;
use orbit_engine::*;
use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

const AT: i64 = 1_790_000_000_000;

pub(super) struct Encounter {
    store: PgStore,
    pub(super) pool: PgPool,
    pub(super) attacker: Binding,
    pub(super) target: BodyId,
    origin: BodyId,
    pub(super) attack: FleetId,
    inbound: FleetId,
}

impl Encounter {
    pub(super) async fn setup(scout: bool) -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let store = PgStore::connect(&url).await.unwrap();
        store.migrate().await.unwrap();
        store.set_test_time(AT).await.unwrap();
        let u = UniverseId(Uuid::new_v4());
        let attacker = format!("recon-a-{}", &u.0.simple().to_string()[..10]);
        let defender = format!("recon-d-{}", &u.0.simple().to_string()[..10]);
        let mut edits = vec![
            json!({"op":"add-player","user":attacker,"password":"password","planet":"1:10:8"}),
            json!({"op":"add-player","user":defender,"password":"password","planet":"1:10:9"}),
            json!({"op":"set","user":attacker,"planet":"1:10:8","ships":{"Destroyer":5,"EspionageProbe":5},"resources":{"deuterium":1000000},"research":{"EspionageTechnology":10}}),
            json!({"op":"set","user":defender,"planet":"1:10:9","ships":{"SmallCargo":1}}),
            json!({"op":"transport","from":"1:10:9","planet":"1:10:8","returning":true,"arrives_in":"29s"}),
            json!({"op":"attack","from":"1:10:8","planet":"1:10:9","ships":{"Destroyer":5},"arrives_in":if scout{"2m"}else{"30s"}}),
        ];
        if scout {
            edits.push(json!({"op":"spy","from":"1:10:8","planet":"1:10:9","ships":{"EspionageProbe":3},"arrives_in":"45s"}));
        }
        let doc: WorldScenario =
            serde_json::from_value(json!({"version":1,"edits":edits})).unwrap();
        store
            .apply_world_scenario(u, &doc, ScenarioMode::Create, Uuid::new_v4())
            .await
            .unwrap();
        let login = SessionService::new(store.clone())
            .login(&attacker, "password", None)
            .await
            .unwrap();
        let b = GameService::new(store.clone())
            .current_binding(login.session.account, u, Uuid::new_v4())
            .await
            .unwrap()
            .binding;
        let (attack,origin,target):(Uuid,Uuid,Uuid)=sqlx::query_as("SELECT id,(data#>>'{intent,origin}')::uuid,(data#>>'{intent,destination,id}')::uuid FROM mission_fleets WHERE universe=$1 AND data#>>'{intent,mission}'='Attack'").bind(u.0).fetch_one(&pool).await.unwrap();
        let inbound: Uuid = sqlx::query_scalar(
            "SELECT id FROM mission_fleets WHERE universe=$1 AND data->>'leg'='Returning'",
        )
        .bind(u.0)
        .fetch_one(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO achievement_seasons VALUES ($1,$2,true)")
            .bind(u.0)
            .bind(b.epoch.0)
            .execute(&pool)
            .await
            .unwrap();
        Self {
            store,
            pool,
            attacker: b,
            target: BodyId(target),
            origin: BodyId(origin),
            attack: FleetId(attack),
            inbound: FleetId(inbound),
        }
    }

    async fn prior(&self, kind: &str, id: Uuid, at: i64, facts: Value) {
        let b = self.attacker;
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts) VALUES($1,$2,$3,$4,$5,$6,$7,0,0,$8)")
            .bind(b.universe.0).bind(b.epoch.0).bind(Uuid::new_v4()).bind(kind).bind(b.player.0).bind(id).bind(AT+at).bind(facts).execute(&self.pool).await.unwrap();
    }

    pub(super) async fn drain(&self, after: i64) {
        self.store.set_test_time(AT + after).await.unwrap();
        let game = GameService::new(self.store.clone());
        for _ in 0..40 {
            if matches!(
                game.step(self.attacker.universe, WorkerId(Uuid::new_v4()))
                    .await
                    .unwrap(),
                StepOutcome::Idle
            ) {
                return;
            }
        }
        panic!("scenario did not reach its next future event");
    }

    pub(super) async fn awards(&self, id: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM achievement_earnings WHERE universe=$1 AND epoch=$2 AND achievement_id=$3").bind(self.attacker.universe.0).bind(self.attacker.epoch.0).bind(id).fetch_one(&self.pool).await.unwrap()
    }

    async fn admit(&self, action: WorldAction, after: i64) -> ForegroundAction {
        let b = self.attacker;
        self.store.set_test_time(AT + after).await.unwrap();
        let id = CommandId(Uuid::new_v4());
        let env = |command_id, action| CommandEnvelopeV4 {
            protocol: 4,
            binding: b,
            command_id,
            command: CommandDto3::Progression(Command::World { action }),
        };
        let presence_body =
            matches!(action, WorldAction::RecallMission { .. }).then_some(self.origin);
        let p = ForegroundAction {
            gameplay: env(id, action),
            presence: env(
                CommandId(Uuid::new_v4()),
                WorldAction::RecordForegroundPresence {
                    body: presence_body,
                    cause: PresenceCause::GameplayGesture,
                    paired_command_id: Some(id),
                },
            ),
        };
        self.store.bound_admit4(p.clone()).await.unwrap();
        p
    }
    async fn order(&self, action: WorldAction, after: i64) {
        let p = self.admit(action, after).await;
        self.drain(after).await;
        let receipt = self.store.bound_admit4(p).await.unwrap();
        assert!(
            matches!(receipt.status, ReceiptStatus::Committed { .. }),
            "{receipt:?}"
        );
    }
}

#[tokio::test]
async fn phalanx_battle_requires_the_observed_fleet_and_destroys_the_returned_contingent() {
    for correct in [false, true] {
        let e = Encounter::setup(false).await;
        let observed = if correct { e.inbound.0 } else { Uuid::new_v4() };
        e.prior(
            "intel-scan",
            observed,
            0,
            json!({"target":e.target,"phase":"Returning","report":Uuid::new_v4()}),
        )
        .await;
        e.prior("intel-attack", e.attack.0, 1000, json!({"target":e.target}))
            .await;
        e.drain(30_500).await;
        for id in [
            "beat-the-unloading-crew",
            "right-on-the-tick",
            "wish-i-hadnt-checked",
        ] {
            assert_eq!(
                e.awards(id).await,
                i64::from(correct),
                "{id}: correct fleet {correct}"
            );
        }
    }
}

#[tokio::test]
async fn acs_probe_sees_arrived_ships_and_requires_exact_report_access_before_recall() {
    for (opened, already_admitted) in [(false, false), (true, false), (true, true)] {
        let e = Encounter::setup(true).await;
        let b = e.attacker;
        // A live group identifies the attack as outbound; we seed the accepted
        // delay (40s -> 120s) and dispatch receipt, then exercise the 45s probe.
        e.order(WorldAction::CreateAttackGroup { fleet: e.attack }, 1000)
            .await;
        let group: Uuid = sqlx::query_scalar("SELECT id FROM attack_groups WHERE universe=$1")
            .bind(b.universe.0)
            .fetch_one(&e.pool)
            .await
            .unwrap();
        let probe:Uuid=sqlx::query_scalar("SELECT id FROM mission_fleets WHERE universe=$1 AND data#>>'{intent,mission}'='Espionage'").bind(b.universe.0).fetch_one(&e.pool).await.unwrap();
        e.prior("intel-attack", e.attack.0, 0, json!({"target":e.target}))
            .await;
        e.prior("intel-delay",e.attack.0,2000,json!({"target":e.target,"old":AT+40000,"new":AT+120000,"group":group,"join":Uuid::new_v4()})).await;
        e.prior("intel-probe", probe, 3000, json!({})).await;
        e.drain(45_500).await;
        assert_eq!(e.awards("one-last-look").await, 1);
        let spy: Uuid = sqlx::query_scalar(
            "SELECT id FROM mission_reports WHERE universe=$1 AND kind='Espionage'",
        )
        .bind(b.universe.0)
        .fetch_one(&e.pool)
        .await
        .unwrap();
        let id = ReportId(spy);
        // A bulk acknowledgment sets the identical read bit; only opening the
        // report detail carries the evidence needed for the rare recall.
        e.order(WorldAction::MarkReportsRead { reports: vec![id] }, 46000)
            .await;
        e.store.set_test_time(AT + 47000).await.unwrap();
        let recall = WorldAction::RecallMission { fleet: e.attack };
        let pending = if already_admitted {
            Some(e.admit(recall.clone(), 47000).await)
        } else {
            None
        };
        if opened {
            let ctx = QueryContext {
                binding: b,
                request_id: Uuid::new_v4(),
            };
            let p = Principal {
                account: b.account,
                universe: b.universe,
                player: b.player,
            };
            GameService::new(e.store.clone())
                .report4(p, ctx, id)
                .await
                .unwrap();
        }
        if let Some(p) = pending {
            e.drain(47000).await;
            assert!(matches!(
                e.store.bound_admit4(p).await.unwrap().status,
                ReceiptStatus::Committed { .. }
            ));
        } else {
            e.order(recall, 47000).await;
        }
        assert_eq!(
            e.awards("table-for-one-fewer").await,
            i64::from(opened && !already_admitted)
        );
    }
}
