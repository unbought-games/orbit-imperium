WITH worlds AS (
 SELECT x.*,coalesce(b.name,'Planet') AS name,a.id,a.started_at,a.ended_at,a.published,a.distress,a.strike,last_battle.report,last_battle.summary,
 jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position) AS coordinates,
 CASE WHEN (a.distress OR x.player=$3) AND f.data->>'leg'='Outbound' THEN (f.data->>'due_at')::bigint END impact
 FROM s001_lighthouse_worlds x JOIN bodies b ON b.id=x.planet
 LEFT JOIN LATERAL (SELECT * FROM s001_lighthouse_attempts a WHERE (a.universe,a.epoch,a.planet,a.player)=(x.universe,x.epoch,x.planet,x.player)
 ORDER BY started_at DESC,id DESC LIMIT 1) a ON true
 LEFT JOIN LATERAL (SELECT report,summary FROM s001_lighthouse_attempts h
   WHERE x.player=$3 AND (h.universe,h.epoch,h.planet,h.player)=(x.universe,x.epoch,x.planet,x.player) AND report IS NOT NULL
   ORDER BY ended_at DESC,id DESC LIMIT 1) last_battle ON true
 LEFT JOIN mission_fleets f ON f.id=a.strike
 WHERE (x.universe,x.epoch)=($1,$2) AND (x.player=$3 OR (a.published AND a.ended_at IS NULL))
)
SELECT jsonb_build_object('planet',w.planet,'name',w.name,'player',w.player,'coordinates',w.coordinates,'impactAt',impact,
 'mine',w.player=$3,'published',coalesce(published AND ended_at IS NULL,false),
 'cover',CASE WHEN impact IS NOT NULL THEN (SELECT count(*) FROM mission_fleets h
  WHERE h.universe=$1 AND (h.owner=$3 OR w.player=$3)
  AND h.data->'intent'->>'mission'='Hold' AND h.data->'intent'->'destination'->>'id'=w.planet::text
  AND CASE h.data->>'leg' WHEN 'Holding' THEN (h.data->>'due_at')::bigint>impact
  WHEN 'Outbound' THEN (h.data->>'due_at')::bigint<impact AND (h.data->>'due_at')::bigint+(h.data->'terms'->'holding'->>'duration_ms')::bigint>impact
  ELSE false END) END)
 || CASE WHEN w.player=$3 THEN jsonb_build_object(
 'previous',w.id,'lab',lab,'earned',earned,'sons',sons,'distress',coalesce(distress,false),
 'yard',coalesce((SELECT level FROM building_levels WHERE body=planet AND building='Shipyard'),0),
 'contact',(SELECT max((f.data->>'launched_at')::bigint+ (f.data->'terms'->>'duration_ms')::bigint) FROM s001_lighthouse_orders o JOIN mission_fleets f ON f.id=o.result
 WHERE o.attempt=w.id AND NOT o.attack AND f.data->>'leg'<>'Outbound'),
 'incomingProbe',(SELECT min((f.data->>'due_at')::bigint) FROM s001_lighthouse_orders o JOIN mission_fleets f ON f.id=o.result WHERE o.attempt=w.id AND NOT o.attack AND f.data->>'leg'='Outbound'),
 'last',summary,'report',(SELECT report FROM mission_report_recipients WHERE recipient=$3 AND report=w.report AND NOT hidden))
 ELSE '{}'::jsonb END
FROM worlds w ORDER BY impact NULLS LAST,started_at DESC NULLS LAST,lab DESC,planet
