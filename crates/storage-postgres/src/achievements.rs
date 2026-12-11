mod battles;
mod docks;
pub(crate) mod earning;
pub(crate) mod intelligence;
mod logistics;
mod shortage;
use crate::*;

const DEFINITIONS: &str = include_str!("../../../rules/content/achievements.json");

impl PgStore {
    pub(crate) async fn prepare_achievements(&self) -> Result<(), StoreError> {
        // A fully installed catalog takes the read-only path on normal startup.
        let current: bool = sqlx::query_scalar(
            "SELECT NOT EXISTS (SELECT FROM jsonb_array_elements($1::text::jsonb) d
             LEFT JOIN achievements a ON a.id=d->>'id'
             WHERE a.id IS NULL OR a.revision < COALESCE((d->>'revision')::int,1))",
        )
        .bind(DEFINITIONS)
        .fetch_one(&self.pool)
        .await
        .map_err(db_error)?;
        if current {
            return Ok(());
        }
        sqlx::query(
            "INSERT INTO achievements(id,name,rarity,condition,points,traits,rewards,revision)
             SELECT id,name,rarity,condition,COALESCE(points,0),COALESCE(traits,'{}'),COALESCE(rewards,'[]'::jsonb),COALESCE(revision,1)
             FROM jsonb_to_recordset($1::text::jsonb)
               AS d(id text,name text,rarity text,condition text,points int,traits text[],rewards jsonb,revision int)
             ORDER BY id
             ON CONFLICT(id) DO UPDATE SET name=excluded.name,rarity=excluded.rarity,
               condition=excluded.condition,points=excluded.points,traits=excluded.traits,rewards=excluded.rewards,revision=excluded.revision
             WHERE achievements.revision < excluded.revision",
        ).bind(DEFINITIONS).execute(&self.pool).await.map_err(db_error)?;
        Ok(())
    }
}

pub(super) fn is_military(ship: orbit_engine::ShipType) -> bool {
    use orbit_engine::ShipType::*;
    matches!(
        ship,
        LightFighter
            | HeavyFighter
            | Cruiser
            | Battleship
            | Battlecruiser
            | Bomber
            | Destroyer
            | Dreadnought
    )
}
