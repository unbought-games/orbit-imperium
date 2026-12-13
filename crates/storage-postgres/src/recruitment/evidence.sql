-- The report's full participant list survives loss of the attacker's fleet.
-- Use it only to verify opposition. Never mail the other side's report.
WITH battles AS (
    SELECT DISTINCT r.id,r.at_ms,mine->>'owner' AS pilot
    FROM mission_reports r
    CROSS JOIN LATERAL (SELECT value FROM jsonb_each(r.data->'payloads')
        WHERE value->>'kind'='Combat' LIMIT 1) full_report
    CROSS JOIN LATERAL jsonb_array_elements(full_report.value->'participants') mine
    WHERE r.universe=$1 AND r.kind='Combat' AND r.at_ms >= $4
    AND EXISTS (SELECT FROM jsonb_array_elements(full_report.value->'participants') foe
        WHERE foe->>'side'<>mine->>'side' AND (foe->>'owner'=$3::uuid::text OR EXISTS (
            SELECT FROM alliance_affiliation_history h WHERE (h.universe,h.epoch,h.alliance)=($1,$2,$5)
            AND h.player::text=foe->>'owner' AND h.valid_from<=r.at_ms AND (h.valid_until IS NULL OR h.valid_until>r.at_ms))))
), evidence AS (
    SELECT player,harvest_report AS id,discovered_at AS at_ms,'salvage' AS reason
    FROM s001_salvage_recoveries WHERE (universe,epoch)=($1,$2)
    UNION ALL
    SELECT m.player,b.id,b.at_ms,'battle' FROM battles b JOIN universe_memberships m
      ON m.universe=$1 AND m.player::text=b.pilot
)
SELECT DISTINCT ON (x.player) x.player,x.id,x.reason,
    '/u/'||universe_name_key(w.name)||'/b/'||home.id::text AS base
FROM evidence x JOIN universes w ON (w.id,w.epoch)=($1,$2)
JOIN universe_memberships m ON (m.universe,m.player)=($1,x.player)
CROSS JOIN LATERAL (SELECT id FROM bodies WHERE universe=$1 AND owner=x.player AND kind='Planet' ORDER BY id LIMIT 1) home
WHERE NOT EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=x.player)
AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=$1 AND epoch=$2 AND player=x.player)
AND NOT EXISTS(SELECT FROM s001_invitations WHERE (universe,epoch,player)=($1,$2,x.player))
AND NOT EXISTS(SELECT FROM alliance_affiliation_history WHERE (universe,epoch,player,alliance)=($1,$2,x.player,$5))
ORDER BY x.player,x.at_ms,x.id
