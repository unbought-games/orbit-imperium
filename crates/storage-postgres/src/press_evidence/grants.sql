-- Match the signed attachment to one battle, never to a claim in its text.
-- A place opens only that incident, then precisely the same flights back home.
WITH matches AS (
    SELECT r.id AS tip,r.revision,h.at_ms,h.place,
           count(*) OVER (PARTITION BY r.id) AS n
    FROM press_records r
    JOIN press_source_identities i ON i.source=r.id
        AND i.player::text=r.data#>>'{author,player}'
    JOIN press_history h ON h.universe=r.universe AND h.epoch=r.epoch
        AND h.kind='Combat' AND h.available_at<=r.at_ms
        AND h.at_ms=(r.data#>>'{attachment,observed_at}')::bigint
        AND h.place=concat_ws(':',r.data#>>'{attachment,payload,target,galaxy}',
            r.data#>>'{attachment,payload,target,system}',r.data#>>'{attachment,payload,target,position}')
        AND h.facts->'participants' @> jsonb_build_array(jsonb_build_object('owner',i.player))
    WHERE r.universe=$1 AND r.epoch=$2 AND r.kind='Tip'
      AND r.at_ms<=$3 AND r.at_ms>$4-172800000
      AND r.data->>'attribution'='Signed' AND r.data#>>'{attachment,payload,kind}'='Combat'
), direct AS (
    SELECT m.tip,m.revision,m.at_ms,h.id,h.flight,h.available_at
    FROM matches m JOIN press_history h ON h.universe=$1 AND h.epoch=$2
      AND h.place=m.place AND h.kind IN ('Combat','Launch','Espionage','Harvested',
           'Deployed','Delivered','Phalanx','MoonCreated')
      AND h.available_at<=$3
      AND h.at_ms BETWEEN m.at_ms-172800000 AND m.at_ms+172800000
    WHERE m.n=1
), linked AS (
    SELECT tip,revision,id FROM direct WHERE available_at>$4
    UNION
    SELECT m.tip,m.revision,h.id
    FROM direct m JOIN press_history h ON h.universe=$1 AND h.epoch=$2
       AND h.flight=m.flight AND h.available_at BETWEEN $4+1 AND $3
       AND h.at_ms BETWEEN m.at_ms-172800000 AND m.at_ms+172800000
)
INSERT INTO press_evidence_grants(release,event,tip,revision,version,unlocked_at)
SELECT $5,id,tip,revision,$6,$3 FROM linked
ON CONFLICT DO NOTHING
