SELECT id,kind,source,observed_at,facts FROM press_observations
WHERE universe=$1 AND epoch=$2 AND observed_at <= $3 AND recorded_at <= $3 AND position <= $16
    AND (facts->>'game_at' IS NULL OR (facts->>'game_at')::bigint <= $3)
    AND ($4::text[] IS NULL OR kind=ANY($4))
    AND ($5::uuid IS NULL OR id=$5)
    AND ($6::uuid IS NULL OR facts->>'player'=$6::text)
    AND ($7::uuid IS NULL OR facts->>'alliance'=$7::text OR facts#>>'{declarer,id}'=$7::text OR facts#>>'{opponent,id}'=$7::text)
    AND ($8::jsonb IS NULL OR facts->'coordinates'=$8)
    AND ($9::text IS NULL OR kind=ANY($15::text[])
         OR strpos(lower(kind || ' ' || source || ' ' || facts::text),lower($9))>0
         OR concat_ws(':',facts#>>'{coordinates,galaxy}',facts#>>'{coordinates,system}',facts#>>'{coordinates,position}')=$9)
    AND ($10::bigint IS NULL OR observed_at >= $10)
    AND ($11::bigint IS NULL OR observed_at < $11)
    AND ($12::bigint IS NULL OR (observed_at,position)<($12,(
        SELECT position FROM press_observations cursor WHERE cursor.universe=$1 AND cursor.epoch=$2 AND cursor.id=$13::uuid)))
ORDER BY observed_at DESC,position DESC LIMIT $14
