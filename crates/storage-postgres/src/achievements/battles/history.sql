-- Run only on a qualifying attack or defense. The projection is one row per
-- player and battle, even when the player supplied several ACS fleets.
WITH prior AS NOT MATERIALIZED (
    SELECT input,object,facts FROM achievement_observations
    WHERE universe=$1 AND epoch=$2 AND player=$3 AND kind='combat-history'
    AND (at_ms,phase,sequence)<($4,$5,$6)
)
SELECT match.rule, observation.input
FROM (VALUES ('return-fire'),('twice-shy'),('across-the-aisle'),('most-unlikely-colleague'),('changing-shifts')) match(rule)
CROSS JOIN LATERAL (
    SELECT input FROM prior WHERE CASE match.rule
        WHEN 'return-fire' THEN $8 AND facts->'strong_attackers' ?| $9
        WHEN 'twice-shy' THEN $10 AND object=$7 AND (facts->>'lost_attacking_military')::bigint>=100
        WHEN 'across-the-aisle' THEN $11 AND facts->'defeated_by' ?| $12
        WHEN 'most-unlikely-colleague' THEN $13 AND facts->'strong_opponents' ?| $14
        WHEN 'changing-shifts' THEN $15 AND facts->>'helped_player' <> $16
    END LIMIT 1
) observation
