-- Freeze each version of a completed day's totals. If an in-flight transaction
-- crosses midnight, the next observation records the corrected count and both
-- versions retain their original citation. Never expose a partial current day.
WITH changed AS (
    UPDATE press_combat_days SET published_battles=battles
    WHERE universe=$1 AND epoch=$2 AND day_start+86400000 <= $3 AND published_battles<battles
    RETURNING day_start,battles,raids,alliance_clashes
)
INSERT INTO press_observations(universe,epoch,source_key,kind,source,observed_at,recorded_at,facts)
SELECT $1,$2,'combat:' || day_start || ':' || battles,'combat_totals','Completed UTC day',$3,$3,
       jsonb_build_object('from_ms',day_start,'until_ms',day_start+86400000,'battles',battles,
           'successful_raids',raids,'opposing_alliance_battles',alliance_clashes)
FROM changed ON CONFLICT(universe,epoch,source_key) DO NOTHING
