use orbit_application::*;
use orbit_engine::{PresenceCause, WorldAction};
use orbit_storage_postgres::PgStore;
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

const START: i64 = 1_790_000_000_000;
const DAY: i64 = 86_400_000;

struct Garrison {
    store: PgStore,
    pool: PgPool,
    binding: Binding,
    home: BodyId,
}

impl Garrison {
    async fn create() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        let store = PgStore::connect(&url).await.unwrap();
        store.migrate().await.unwrap();
        store.set_test_time(START).await.unwrap();
        let pool = PgPool::connect(&url).await.unwrap();
        let u = UniverseId(Uuid::new_v4());
        let user = format!("dock-{}", &u.0.simple().to_string()[..10]);
        let enemy = format!("raid-{}", &u.0.simple().to_string()[..10]);
        let scenario:WorldScenario=serde_json::from_value(json!({"version":1,"edits":[
            {"op":"add-player","user":user,"password":"password","planet":"1:10:8"},
            {"op":"add-player","user":enemy,"password":"password","planet":"1:10:9"},
            {"op":"set","user":user,"planet":"1:10:8","ships":{"Battleship":1000,"SmallCargo":3}},
            {"op":"set","user":enemy,"planet":"1:10:9","ships":{"LightFighter":1}},
            {"op":"transport","from":"1:10:8","planet":"1:10:9","ships":{"SmallCargo":1},"returning":true,"arrives_in":"1s"},
            {"op":"transport","from":"1:10:8","planet":"1:10:9","ships":{"Battleship":1},"returning":true,"arrives_in":"2s"},
            {"op":"transport","from":"1:10:8","planet":"1:10:9","ships":{"SmallCargo":1},"returning":true,"arrives_in":"3s"},
            {"op":"attack","from":"1:10:9","planet":"1:10:8","ships":{"LightFighter":1},"arrives_in":"4s"}
        ]})).unwrap();
        store
            .apply_world_scenario(u, &scenario, ScenarioMode::Create, Uuid::new_v4())
            .await
            .unwrap();
        let login = SessionService::new(store.clone())
            .login(&user, "password", None)
            .await
            .unwrap();
        let binding = GameService::new(store.clone())
            .current_binding(login.session.account, u, Uuid::new_v4())
            .await
            .unwrap()
            .binding;
        let home: Uuid =
            sqlx::query_scalar("SELECT id FROM bodies WHERE owner=$1 AND kind='Planet'")
                .bind(binding.player.0)
                .fetch_one(&pool)
                .await
                .unwrap();
        store
            .enable_achievement_earning(u, binding.epoch)
            .await
            .unwrap();
        Self {
            store,
            pool,
            binding,
            home: BodyId(home),
        }
    }

    async fn step_due(&self, at: i64) {
        self.store.set_test_time(at).await.unwrap();
        let game = GameService::new(self.store.clone());
        while matches!(
            game.step(self.binding.universe, WorkerId(Uuid::new_v4()))
                .await
                .unwrap(),
            StepOutcome::Committed { .. }
        ) {}
    }

    async fn since(&self) -> Option<i64> {
        sqlx::query_scalar("SELECT since_ms FROM achievement_docks WHERE body=$1 AND player=$2")
            .bind(self.home.0)
            .bind(self.binding.player.0)
            .fetch_optional(&self.pool)
            .await
            .unwrap()
    }

    async fn visit(&self, at: i64) -> bool {
        self.step_due(at).await;
        let b = self.binding;
        let player = Principal {
            account: b.account,
            player: b.player,
            universe: b.universe,
        };
        let game = GameService::new(self.store.clone());
        let command_id = CommandId(command_id_at(at));
        let presence = CommandEnvelopeV4 {
            protocol: 4,
            binding: b,
            command_id,
            command: CommandDto3::Progression(Command::World {
                action: WorldAction::RecordForegroundPresence {
                    body: Some(self.home),
                    cause: PresenceCause::BodyVisit,
                    paired_command_id: None,
                },
            }),
        };
        game.world_presence(player, presence).await.unwrap();
        self.step_due(at).await;
        let receipt = game.bound_receipt(player, b, command_id).await.unwrap();
        assert!(
            matches!(receipt.status, ReceiptStatus::Committed { .. }),
            "{:?}",
            receipt.status
        );
        sqlx::query_scalar("SELECT EXISTS(SELECT FROM achievement_earnings WHERE player=$1 AND achievement_id='parked-fleet')")
            .bind(b.player.0).fetch_one(&self.pool).await.unwrap()
    }
}

#[tokio::test]
async fn a_body_visit_requires_a_full_day_after_the_last_garrison_change_or_battle() {
    let g = Garrison::create().await;
    g.step_due(START + 1000).await;
    assert_eq!(
        g.since().await,
        None,
        "999 military ships and two cargoes are below the threshold"
    );
    g.step_due(START + 2000).await;
    assert_eq!(
        g.since().await,
        Some(START + 2000),
        "the thousandth battleship landed"
    );
    g.step_due(START + 3000).await;
    assert_eq!(
        g.since().await,
        Some(START + 3000),
        "a later cargo landing touched the fleet"
    );
    g.step_due(START + 4000).await;
    let intact: i64 = sqlx::query_scalar(
        "SELECT count FROM inventories WHERE body=$1 AND item->>'id'='Battleship'",
    )
    .bind(g.home.0)
    .fetch_one(&g.pool)
    .await
    .unwrap();
    assert_eq!(intact, 1000);
    assert_eq!(
        g.since().await,
        Some(START + 4000),
        "a battle reset the clock even though the battleships survived"
    );
    assert!(!g.visit(START + 4000 + DAY - 1).await);
    assert!(g.visit(START + 4000 + DAY).await);
}
