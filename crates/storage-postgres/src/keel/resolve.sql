WITH settled AS (
 SELECT f.*,d.seed,
   (('x'||left(s001_ark_hash('roll|'||d.seed),8))::bit(32)::bigint*10000/4294967296) roll
 FROM s001_ark_forecast f JOIN s001_ark_draw d USING(universe,epoch)
 JOIN s001_keel_stock k USING(universe,epoch) JOIN s001_opening o USING(universe,epoch)
 WHERE (f.universe,f.epoch)=($1,$2) AND s001_opening_now(o.rehearsal_ms)>=$3
 AND NOT k.paused AND k.visible AND k.next_shift IS NULL
 AND (f.facts->>'offline')::int BETWEEN 0 AND 3
 AND NOT EXISTS(SELECT FROM pending_inputs WHERE universe=$1 AND at_ms<=$3)
)
INSERT INTO s001_ark_result
SELECT universe,epoch,facts||jsonb_build_object('chance',chance,'reveal',seed,'roll',roll,'crossed',roll<chance)
FROM settled ON CONFLICT DO NOTHING
