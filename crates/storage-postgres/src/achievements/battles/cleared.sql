WITH source AS (
    SELECT input,at_ms FROM achievement_observations WHERE universe=$1 AND epoch=$2 AND object=$3 AND kind='battle-opened-field'
    AND (at_ms,phase,sequence)<($4,$5,$6) ORDER BY at_ms DESC,phase DESC,sequence DESC LIMIT 1)
 SELECT DISTINCT ON (h.player) h.player,h.input,s.input FROM source s JOIN achievement_observations h ON h.object=s.input
 WHERE h.universe=$1 AND h.epoch=$2 AND h.kind='outside-harvest' AND h.facts->'sat_out'='true'::jsonb AND (h.at_ms,h.phase,h.sequence)<=($4,$5,$6) AND s.at_ms >= $4::bigint-7200000
 ORDER BY h.player,h.at_ms,h.phase,h.sequence
