use orbit_storage_postgres::PgStore;
use sqlx::{PgPool, migrate::Migrator};
use uuid::Uuid;

#[tokio::test]
async fn existing_universe_upgrades_without_enrollment_or_earnings() {
    let url = std::env::var("TEST_DATABASE_URL").unwrap();
    let pool = PgPool::connect(&url).await.unwrap();
    let store = PgStore::connect(&url).await.unwrap();
    let previous = Migrator {
        migrations: sqlx::migrate!("./migrations")
            .iter()
            .filter(|m| m.version < 84)
            .cloned()
            .collect::<Vec<_>>()
            .into(),
        ..Migrator::DEFAULT
    };
    store.migrate_with_for_test(&previous).await.unwrap();
    let universe = Uuid::new_v4();
    let epoch = Uuid::new_v4();
    let player = Uuid::new_v4();
    sqlx::query("INSERT INTO rulesets VALUES ('achievement-upgrade-fixture','fixture','{}')")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO universes(id,epoch,development,speed,started_at,profile_hash,name)
                 VALUES($1,$2,true,1,0,'achievement-upgrade-fixture','Prior season')",
    )
    .bind(universe)
    .bind(epoch)
    .execute(&pool)
    .await
    .unwrap();
    let account = Uuid::new_v4();
    sqlx::query("INSERT INTO accounts(id,name,password_hash) VALUES($1,'Earner','fixture')")
        .bind(account)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO players(id,universe) VALUES($1,$2)")
        .bind(player)
        .bind(universe)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO universe_memberships(universe,account,player) VALUES($1,$2,$3)")
        .bind(universe)
        .bind(account)
        .bind(player)
        .execute(&pool)
        .await
        .unwrap();

    store.migrate().await.unwrap();
    store.migrate().await.unwrap();
    let counts: (i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM achievements),
                (SELECT count(*) FROM achievement_seasons),
                (SELECT count(*) FROM achievement_earnings)",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(counts, (208, 0, 0));
    let lone_cargo: (String, i32, bool) = sqlx::query_as(
        "SELECT condition,points,'hidden'=ANY(traits) FROM achievements WHERE id='sole-cargo'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(lone_cargo.0.contains("100 of your own military ships"));
    assert_eq!((lone_cargo.1, lone_cargo.2), (15, true));

    let profile: Uuid = sqlx::query_scalar("SELECT profile FROM empire_profiles WHERE player=$1")
        .bind(player)
        .fetch_one(&pool)
        .await
        .unwrap();

    let insert = "INSERT INTO achievement_earnings(achievement_id,profile,universe,epoch,player,earned_at,points,definition_revision,evidence)
                  VALUES('first-fighter',$1,$2,$3,$4,now(),5,1,'{}')";
    let earn = |player| {
        sqlx::query(insert)
            .bind(profile)
            .bind(universe)
            .bind(epoch)
            .bind(player)
            .execute(&pool)
    };
    sqlx::query("INSERT INTO achievement_seasons(universe,epoch) VALUES($1,$2)")
        .bind(universe)
        .bind(epoch)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        earn(player)
            .await
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .code()
            .as_deref(),
        Some("23514")
    );
    sqlx::query("UPDATE achievement_seasons SET earn_enabled=true WHERE universe=$1 AND epoch=$2")
        .bind(universe)
        .bind(epoch)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        earn(Uuid::new_v4())
            .await
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .code()
            .as_deref(),
        Some("23514")
    );
    earn(player).await.unwrap();

    // Even a replacement empire cannot earn a second copy for the profile.
    let replacement = Uuid::new_v4();
    sqlx::query("INSERT INTO empire_profiles(player,profile,universe,epoch,universe_name,recorded_name) VALUES($1,$2,$3,$4,'Prior season','Replacement')")
        .bind(replacement).bind(profile).bind(universe).bind(epoch).execute(&pool).await.unwrap();
    assert_eq!(
        earn(replacement)
            .await
            .unwrap_err()
            .as_database_error()
            .unwrap()
            .code()
            .as_deref(),
        Some("23505")
    );

    sqlx::query("UPDATE achievements SET points=10,revision=2 WHERE id='first-fighter'")
        .execute(&pool)
        .await
        .unwrap();
    store.migrate().await.unwrap();
    let preserved: (i32, i32, i32, i32) = sqlx::query_as(
        "SELECT a.points,a.revision,e.points,e.definition_revision
         FROM achievements a JOIN achievement_earnings e ON e.achievement_id=a.id",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(preserved, (10, 2, 5, 1));
}
