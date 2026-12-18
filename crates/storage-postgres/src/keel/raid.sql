WITH pools AS (
 SELECT l.*,d.player,d.at_ms,d.purpose,($3::jsonb->>resource)::bigint loss,
        sum(waiting) OVER (PARTITION BY resource) total
 FROM s001_keel_lots l JOIN s001_keel_deliveries d USING(fleet)
 WHERE (d.universe,d.epoch)=($1,$2) AND waiting>0
), shares AS (
 SELECT *,div(loss::numeric*waiting,total)::bigint base,
 row_number() OVER(PARTITION BY resource ORDER BY mod(loss::numeric*waiting,total) DESC,at_ms,fleet) priority
 FROM pools
), losses AS (
 SELECT *,base+(priority<=loss-sum(base) OVER(PARTITION BY resource))::int taken FROM shares
), debits AS (
 UPDATE s001_keel_lots l SET waiting=l.waiting-t.taken FROM losses t
 WHERE (l.fleet,l.resource)=(t.fleet,t.resource) AND t.taken>0
 RETURNING t.player,t.fleet,t.resource,t.taken,t.purpose
)
SELECT s001_keel_record($1,$2,$4,player,'keel.loss.'||fleet,$5,fleet,
  jsonb_build_object('purpose',purpose,'lost',jsonb_object_agg(resource,taken)))
FROM debits GROUP BY player,fleet,purpose
