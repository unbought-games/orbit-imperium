-- Each subquery is gated by the profile ledger, so a player who has finished
-- the lifetime surveys pays only for checking the current opponent's roster.
WITH earned AS MATERIALIZED (
    SELECT e.achievement_id AS id FROM empire_profiles p
    JOIN achievement_earnings e USING(universe,epoch,profile)
    WHERE p.universe=$1 AND p.epoch=$2 AND p.player=$3
      AND e.achievement_id IN ('local-knowledge','wide-angle','field-survey','second-look','i-know-where-else-you-live')
), planets AS NOT MATERIALIZED (
    SELECT galaxy,system FROM achievement_spy_contacts
    WHERE universe=$1 AND epoch=$2 AND player=$3 AND body_kind='Planet'
), target_bodies AS (
    SELECT id FROM bodies WHERE universe=$1 AND owner=$4
)
SELECT 'local-knowledge' WHERE NOT EXISTS (SELECT FROM earned WHERE id='local-knowledge')
    AND EXISTS (SELECT FROM planets WHERE galaxy=$7 AND system=$8 OFFSET 2)
UNION ALL SELECT 'wide-angle' WHERE NOT EXISTS (SELECT FROM earned WHERE id='wide-angle')
    AND EXISTS (SELECT FROM (SELECT DISTINCT galaxy,system FROM planets) systems OFFSET 4)
UNION ALL SELECT 'field-survey' WHERE NOT EXISTS (SELECT FROM earned WHERE id='field-survey')
    AND EXISTS (SELECT FROM planets OFFSET 9)
UNION ALL SELECT 'second-look' WHERE NOT EXISTS (SELECT FROM earned WHERE id='second-look')
    AND EXISTS (SELECT FROM achievement_spy_contacts WHERE universe=$1 AND epoch=$2 AND player=$3
       AND body=$5 AND body_kind='Planet' AND first_at/86400000<>last_at/86400000)
UNION ALL SELECT 'i-know-where-else-you-live' WHERE NOT EXISTS (SELECT FROM earned WHERE id='i-know-where-else-you-live')
    AND EXISTS (SELECT FROM target_bodies OFFSET 5) AND NOT EXISTS (
        SELECT FROM target_bodies b WHERE NOT EXISTS (
            SELECT FROM achievement_spy_contacts c WHERE c.universe=$1 AND c.epoch=$2 AND c.player=$3 AND c.body=b.id
              AND c.target_owner=$4 AND c.last_at>$6::bigint-3600000 AND c.last_at<=$6
        )
    )
