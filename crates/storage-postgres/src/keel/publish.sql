-- Generate inside PostgreSQL. Neither bind parameters nor a client ever
-- handle unrevealed material. A partial or corrupt pair must never be reseeded.
WITH eligible AS (
 SELECT k.universe,k.epoch,k.planet,k.bill,s001_opening_now(o.rehearsal_ms) t
 FROM s001_keel_gate k JOIN s001_opening o USING(universe,epoch)
 JOIN universes u ON (u.id,u.epoch)=(k.universe,k.epoch)
 WHERE (k.universe,k.epoch)=($1,$2) AND k.bill IS NOT NULL AND k.visible AND NOT k.paused
 AND k.freight_at IS NULL AND s001_opening_now(o.rehearsal_ms)<1798988400000
 AND NOT EXISTS(SELECT FROM s001_keel_publication WHERE (universe,epoch)=($1,$2))
 AND NOT EXISTS(SELECT FROM jsonb_each_text(s001_ark_capacity(k.bill)) WHERE value::bigint>200000000)
), minted AS (
 INSERT INTO s001_ark_draw
 SELECT universe,epoch,s001_ark_hash(gen_random_uuid()::text||gen_random_uuid()::text||gen_random_uuid()::text)
 FROM eligible ON CONFLICT DO NOTHING RETURNING *
)
INSERT INTO s001_keel_publication
SELECT universe,epoch,planet,bill,s001_ark_terms(bill),
 s001_ark_hash(s001_ark_prefix(universe,epoch,planet,bill)||seed),t
FROM eligible JOIN minted USING(universe,epoch)
