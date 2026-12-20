INSERT INTO press_history(universe,epoch,source_key,kind,at_ms,available_at,player,place,facts)
SELECT universe,epoch,'wire:'||id,kind,observed_at,greatest(recorded_at,observed_at),
    CASE WHEN facts->>'player' ~ '^[[:xdigit:]]{8}(-[[:xdigit:]]{4}){3}-[[:xdigit:]]{12}$'
        THEN (facts->>'player')::uuid END,
    CASE WHEN facts ? 'coordinates' THEN concat_ws(':',facts#>>'{coordinates,galaxy}',
        facts#>>'{coordinates,system}',facts#>>'{coordinates,position}') END,
    facts
FROM press_observations
WHERE universe=$1 AND epoch=$2 AND greatest(observed_at,recorded_at) BETWEEN $3 AND $4
    AND kind<>'public_lookup' AND position<=$5
    AND (facts->>'game_at' IS NULL OR (facts->>'game_at')::bigint<=$4)
ON CONFLICT (universe,epoch,source_key) DO NOTHING
