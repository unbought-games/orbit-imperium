use orbit_storage_postgres::PgStore;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

struct Season {
    pool: PgPool,
    universe: Uuid,
    epoch: Uuid,
}

impl Season {
    async fn new() -> Self {
        let url = std::env::var("TEST_DATABASE_URL").unwrap();
        PgStore::connect(&url)
            .await
            .unwrap()
            .migrate()
            .await
            .unwrap();
        let s = Self {
            pool: PgPool::connect(&url).await.unwrap(),
            universe: Uuid::new_v4(),
            epoch: Uuid::new_v4(),
        };
        sqlx::query("INSERT INTO achievement_seasons VALUES($1,$2,true)")
            .bind(s.universe)
            .bind(s.epoch)
            .execute(&s.pool)
            .await
            .unwrap();
        s
    }
    async fn fact(
        &self,
        kind: &str,
        player: Uuid,
        object: Uuid,
        at: i64,
        order: i64,
        facts: Value,
    ) -> Uuid {
        let input = Uuid::new_v4();
        sqlx::query("INSERT INTO achievement_observations(universe,epoch,input,kind,player,object,at_ms,phase,sequence,facts)
                     VALUES ($1,$2,$3,$4,$5,$6,$7,0,$8,$9)")
            .bind(self.universe).bind(self.epoch).bind(input).bind(kind).bind(player).bind(object).bind(at).bind(order).bind(facts)
            .execute(&self.pool).await.unwrap();
        input
    }

    async fn eligible_harvesters(
        &self,
        field: Uuid,
        at: i64,
        order: i64,
    ) -> Vec<(Uuid, Uuid, Uuid)> {
        sqlx::query_as(include_str!("../../src/achievements/battles/cleared.sql"))
            .bind(self.universe)
            .bind(self.epoch)
            .bind(field)
            .bind(at)
            .bind(0i32)
            .bind(order)
            .fetch_all(&self.pool)
            .await
            .unwrap()
    }
}

#[tokio::test]
async fn split_harvest_credits_earlier_outsiders_at_first_empty_within_two_hours_and_isolates_refills()
 {
    let s = Season::new().await;
    let field = Uuid::new_v4();
    let first = Uuid::new_v4();
    let second = Uuid::new_v4();
    let defender = Uuid::new_v4();
    let attacker = Uuid::new_v4();
    let battle = s
        .fact("battle-opened-field", attacker, field, 100, 1, json!({}))
        .await;
    let partial = s
        .fact(
            "outside-harvest",
            first,
            battle,
            200,
            2,
            json!({"sat_out":true}),
        )
        .await;
    s.fact(
        "outside-harvest",
        first,
        battle,
        300,
        3,
        json!({"sat_out":true}),
    )
    .await;
    s.fact(
        "outside-harvest",
        defender,
        battle,
        500,
        4,
        json!({"sat_out":false}),
    )
    .await;
    let final_load = s
        .fact(
            "outside-harvest",
            second,
            battle,
            7_200_100,
            5,
            json!({"sat_out":true}),
        )
        .await;
    let mut expected = vec![(first, partial, battle), (second, final_load, battle)];
    expected.sort();
    assert_eq!(
        s.eligible_harvesters(field, 7_200_100, 4).await,
        vec![(first, partial, battle)]
    );
    assert_eq!(s.eligible_harvesters(field, 7_200_100, 5).await, expected);
    assert!(s.eligible_harvesters(field, 7_200_101, 6).await.is_empty());
    let other = s
        .fact(
            "battle-opened-field",
            attacker,
            field,
            7_300_000,
            7,
            json!({}),
        )
        .await;
    assert!(s.eligible_harvesters(field, 7_301_000, 8).await.is_empty());
    let harvest = s
        .fact(
            "outside-harvest",
            second,
            other,
            7_301_000,
            9,
            json!({"sat_out":true}),
        )
        .await;
    assert_eq!(
        s.eligible_harvesters(field, 7_301_000, 9).await,
        [(second, harvest, other)]
    );
}

#[tokio::test]
async fn previous_opponent_must_have_really_defeated_this_player_before_the_shared_victory() {
    let s = Season::new().await;
    let player = Uuid::new_v4();
    let former_rival = Uuid::new_v4();
    let stranger = Uuid::new_v4();
    let target = Uuid::new_v4();
    let defeat=s.fact("combat-history",player,target,100,2,json!({"defeated_by":[former_rival],"strong_opponents":[former_rival],"lost_attacking_military":100})).await;
    let resolve = |sequence: i64, teammate: Uuid| {
        let allies = vec![teammate.to_string()];
        sqlx::query_as::<_, (String, Uuid)>(include_str!(
            "../../src/achievements/battles/history.sql"
        ))
        .bind(s.universe)
        .bind(s.epoch)
        .bind(player)
        .bind(100i64)
        .bind(0i32)
        .bind(sequence)
        .bind(target)
        .bind(true)
        .bind(vec![stranger.to_string()])
        .bind(true)
        .bind(true)
        .bind(allies.clone())
        .bind(true)
        .bind(allies)
        .bind(false)
        .bind(stranger.to_string())
        .fetch_all(&s.pool)
    };
    assert!(resolve(2, former_rival).await.unwrap().is_empty());
    assert_eq!(
        resolve(3, stranger).await.unwrap(),
        [("twice-shy".to_string(), defeat)]
    );
    let mut actual = resolve(3, former_rival).await.unwrap();
    actual.sort();
    assert_eq!(
        actual,
        [
            ("across-the-aisle".to_string(), defeat),
            ("most-unlikely-colleague".to_string(), defeat),
            ("twice-shy".to_string(), defeat)
        ]
    );
}

#[tokio::test]
async fn fuel_escape_replay_excludes_ships_that_returned_to_the_attacked_body() {
    let encounter = super::intelligence::Encounter::setup(false).await;
    let player: Uuid = sqlx::query_scalar("SELECT owner FROM bodies WHERE id=$1")
        .bind(encounter.target.0)
        .fetch_one(&encounter.pool)
        .await
        .unwrap();
    // Both deployments have already evacuated their observed dock. One of
    // those ship types can land again before contact. Seed the precursor only;
    // the homecoming, combat, roster replay, grant and cleanup all run live.
    let cargo = Uuid::new_v4();
    let probe = Uuid::new_v4();
    for (id, ship) in [(cargo, "SmallCargo"), (probe, "EspionageProbe")] {
        sqlx::query("INSERT INTO achievement_shortages(id,body,player,accepting,started_at,minimum_fuel,ships,remaining,attacks)
                    VALUES($1,$2,$3,false,0,1000000,jsonb_build_object($4::text,1),'{}',ARRAY[$5::uuid])")
            .bind(id).bind(encounter.target.0).bind(player).bind(ship).bind(encounter.attack.0).execute(&encounter.pool).await.unwrap();
    }
    // An unthreatened shortage may have been affordable between observations.
    // Seed the refueled checkpoint and exercise the next real settlement.
    let refueled = Uuid::new_v4();
    sqlx::query("UPDATE bodies SET amounts=jsonb_set(amounts,'{deuterium}','1000000') WHERE id=$1")
        .bind(encounter.target.0)
        .execute(&encounter.pool)
        .await
        .unwrap();
    sqlx::query(
        r#"INSERT INTO achievement_shortages(id,body,player,started_at,minimum_fuel,ships,remaining)
                    VALUES($1,$2,$3,0,100000,'{"SmallCargo":1}','{"SmallCargo":1}')"#,
    )
    .bind(refueled)
    .bind(encounter.target.0)
    .bind(player)
    .execute(&encounter.pool)
    .await
    .unwrap();
    encounter.drain(29_000).await;
    assert!(
        !sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT FROM achievement_shortages WHERE id=$1)"
        )
        .bind(refueled)
        .fetch_one(&encounter.pool)
        .await
        .unwrap()
    );
    let outstanding = |id| {
        sqlx::query_scalar::<_, Value>("SELECT remaining FROM achievement_shortages WHERE id=$1")
            .bind(id)
            .fetch_one(&encounter.pool)
    };
    assert_eq!(outstanding(cargo).await.unwrap(), json!({"SmallCargo":1}));
    assert_eq!(outstanding(probe).await.unwrap(), json!({}));
    encounter.drain(30_000).await;
    let credited:Uuid=sqlx::query_scalar("SELECT (evidence->>'shortage')::uuid FROM achievement_earnings WHERE player=$1 AND achievement_id='running-on-borrowed-time'")
        .bind(player).fetch_one(&encounter.pool).await.unwrap();
    assert_eq!(credited, probe);
    assert_eq!(
        sqlx::query_scalar::<_, i64>("SELECT count(*) FROM achievement_shortages WHERE player=$1")
            .bind(player)
            .fetch_one(&encounter.pool)
            .await
            .unwrap(),
        0
    );
}
