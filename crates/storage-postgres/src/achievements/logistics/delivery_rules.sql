-- Facts from successful arrivals only. Compare full engine order when two
-- movements share a millisecond, and preserve the destination's body identity.
WITH current_move AS (
    SELECT *, (facts->>'recipient')::uuid AS recipient, (facts->>'target')::uuid AS target
    FROM achievement_observations
    WHERE universe=$1 AND epoch=$2 AND player=$3 AND object=$4 AND input=$5 AND kind='cargo-arrival'
), sent AS (
    SELECT o.*, (o.facts->>'recipient')::uuid AS recipient FROM achievement_observations o, current_move m
    WHERE o.universe=$1 AND o.epoch=$2 AND o.player=$3 AND o.kind='cargo-arrival'
      AND (o.at_ms,o.phase,o.sequence)<=(m.at_ms,m.phase,m.sequence)
), reverse_move AS (
    SELECT o.* FROM achievement_observations o, current_move m
    WHERE o.universe=$1 AND o.epoch=$2 AND o.player=m.recipient AND o.kind='cargo-arrival'
      AND m.recipient<>m.player AND o.facts->>'recipient'=m.player::text
      AND (o.at_ms,o.phase,o.sequence)<(m.at_ms,m.phase,m.sequence)
), peer_moves AS (
    SELECT count(DISTINCT recipient) AS peers,count(DISTINCT facts->'system') AS systems
    FROM sent WHERE player<>recipient
), same_peer_days AS (
    SELECT count(DISTINCT s.at_ms/86400000) AS days FROM sent s,current_move m
    WHERE s.recipient=m.recipient AND m.recipient<>m.player
), same_target AS (
    SELECT count(DISTINCT s.object) FILTER (WHERE s.at_ms >= m.at_ms-60000) AS shipments,
           count(DISTINCT s.facts->>'origin') FILTER (WHERE m.recipient=m.player AND s.facts->>'origin_kind'='Planet') AS planets
    FROM sent s,current_move m WHERE s.facts->>'target'=m.target::text AND s.at_ms>=m.at_ms-43200000
), recipient_battle_ids AS (
    -- A partner can own an undefended target, lead a battle, or contribute
    -- one fleet to someone else's fight. Each lookup starts at that player.
    SELECT o.input FROM achievement_observations o,current_move m
    WHERE o.universe=m.universe AND o.epoch=m.epoch AND o.player=m.recipient
        AND o.kind IN ('combat-history','pvp-battle') AND o.at_ms<=m.at_ms
    UNION
    SELECT o.input FROM achievement_observations o,current_move m
    WHERE o.universe=m.universe AND o.epoch=m.epoch AND o.kind='pvp-battle'
        AND o.facts->>'primary_defender'=m.recipient::text AND o.at_ms<=m.at_ms
), battles AS (
    SELECT o.* FROM recipient_battle_ids r JOIN achievement_observations o USING(input),current_move m
    WHERE o.universe=m.universe AND o.epoch=m.epoch AND o.kind='pvp-battle'
        AND (o.at_ms,o.phase,o.sequence)<(m.at_ms,m.phase,m.sequence)
), opposing AS (
    SELECT b.* FROM battles b,current_move m
    WHERE ((b.facts->'attackers' ? m.player::text) AND (b.facts->'defenders' ? m.recipient::text OR b.facts->>'primary_defender'=m.recipient::text))
       OR ((b.facts->'defenders' ? m.player::text OR b.facts->>'primary_defender'=m.player::text) AND (b.facts->'attackers' ? m.recipient::text))
    ORDER BY b.at_ms DESC,b.phase DESC,b.sequence DESC LIMIT 1
), mutual_allies AS (
    SELECT r.input FROM reverse_move r,current_move m WHERE r.facts->>'alliance'=m.facts->>'alliance'
    ORDER BY r.at_ms DESC,r.phase DESC,r.sequence DESC LIMIT 1
), returned_favor AS (
    SELECT r.input FROM reverse_move r
    WHERE r.facts->>'transport'='true' AND (
        EXISTS (SELECT FROM mission_fleets f WHERE f.id=r.object AND f.data->>'leg'='Returning')
        OR EXISTS (SELECT FROM fleets f WHERE f.id=r.object AND f.status='Returning'))
    ORDER BY r.at_ms,r.phase,r.sequence LIMIT 1
)
SELECT m.player, 'regular-route' AS id, jsonb_build_object('utc_days',d.days) AS evidence FROM current_move m,same_peer_days d WHERE d.days>=5
UNION ALL
SELECT m.player,'address-book',jsonb_build_object('recipients',p.peers) FROM current_move m,peer_moves p WHERE m.player<>m.recipient AND p.peers>=5
UNION ALL
SELECT m.player,'postal-district',jsonb_build_object('recipients',p.peers,'systems',p.systems) FROM current_move m,peer_moves p WHERE m.player<>m.recipient AND p.peers>=10 AND p.systems>=3
UNION ALL
SELECT m.player,'by-appointment',jsonb_build_object('shipments',t.shipments) FROM current_move m,same_target t WHERE t.shipments>=3
UNION ALL
SELECT m.player,'closing-time',jsonb_build_object('planets',t.planets) FROM current_move m,same_target t WHERE t.planets>=3
UNION ALL
SELECT m.player,'opening-hours',jsonb_build_object('colony_genesis',g.data->'input') FROM current_move m JOIN colony_genesis g ON g.id=m.target
WHERE m.player=m.recipient AND m.at_ms BETWEEN (g.data->>'created_at')::bigint AND (g.data->>'created_at')::bigint+86400000
UNION ALL
SELECT m.player,'taking-the-furniture',jsonb_build_object('launch',a.input) FROM current_move m JOIN achievement_observations a
ON a.universe=m.universe AND a.epoch=m.epoch AND a.player=m.player AND a.object=m.object AND a.kind='full-deployment'
WHERE m.facts->>'transport'='false' AND m.recipient=m.player
UNION ALL
SELECT m.player,'revolving-door',jsonb_build_object('prior_delivery',r.input)
FROM current_move m CROSS JOIN (SELECT input FROM reverse_move ORDER BY at_ms DESC,phase DESC,sequence DESC LIMIT 1) r
UNION ALL
SELECT p.player,'dinner-for-two',jsonb_build_object('prior_delivery',r.input)
FROM current_move m CROSS JOIN mutual_allies r CROSS JOIN LATERAL (VALUES(m.player),(m.recipient)) p(player)
UNION ALL
SELECT m.recipient,'round-trip',jsonb_build_object('outward_delivery',r.input) FROM current_move m,returned_favor r
UNION ALL
SELECT m.player,'cooling-off',jsonb_build_object('recall',r.input) FROM current_move m CROSS JOIN LATERAL (
    SELECT o.input FROM achievement_observations o WHERE o.universe=$1 AND o.epoch=$2 AND o.kind='attack-recall'
    AND o.player=m.player AND o.facts->>'recipient'=m.recipient::text AND o.at_ms>=m.at_ms-86400000
    AND (o.at_ms,o.phase,o.sequence)<(m.at_ms,m.phase,m.sequence) ORDER BY o.at_ms DESC LIMIT 1
) r
UNION ALL
SELECT m.player,'old-address',jsonb_build_object('other_delivery',d.input) FROM current_move m CROSS JOIN LATERAL (
    SELECT s.input FROM sent s WHERE s.facts->>'origin'=m.facts->>'origin' AND s.facts->>'homeworld'='true' AND s.facts->>'redirected'='true'
    AND s.recipient<>m.recipient ORDER BY s.at_ms LIMIT 1
) d WHERE m.facts->>'homeworld'='true' AND m.facts->>'redirected'='true'
UNION ALL
SELECT m.player,'customer-relations',jsonb_build_object('battle',b.input) FROM current_move m CROSS JOIN LATERAL (
    SELECT b.input FROM battles b WHERE b.facts->>'primary_defender'=m.player::text AND b.facts->'attackers' ? m.recipient::text
    ORDER BY b.at_ms DESC LIMIT 1
) b
UNION ALL
SELECT m.player,'no-hard-feelings',jsonb_build_object('battle',b.input) FROM current_move m,opposing b
WHERE b.facts->'lost_ships' ? m.player::text
UNION ALL
SELECT m.player,'nobody-asked-who-won',jsonb_build_object('battle',proof.battle,'other_delivery',proof.delivery)
FROM current_move m CROSS JOIN LATERAL (
    SELECT b.input battle, s.input delivery FROM battles b JOIN sent s ON (s.at_ms,s.phase,s.sequence)>(b.at_ms,b.phase,b.sequence)
    WHERE NOT (b.facts->'ship_participants' ? m.player::text)
      AND ((m.recipient=b.player AND s.recipient=(b.facts->>'primary_defender')::uuid)
        OR (m.recipient=(b.facts->>'primary_defender')::uuid AND s.recipient=b.player))
    ORDER BY b.at_ms DESC,s.at_ms LIMIT 1
) proof
