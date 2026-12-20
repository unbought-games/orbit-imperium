-- The ordered input is the durable private link to the combat participants.
-- A retired scheduler row is optional. The original body ID belongs to exactly
-- one installation, even if a new moon later occupies its coordinates.
INSERT INTO s001_ark_events(universe,epoch,kind,source,at_ms)
SELECT b.universe,b.epoch,'bell',r.event,r.at_ms
FROM s001_opening_bell b
JOIN universes u ON (u.id,u.epoch)=(b.universe,b.epoch)
JOIN s001_opening o ON (o.universe,o.epoch)=(b.universe,b.epoch)
JOIN s001_keel_publication p ON (p.universe,p.epoch)=(b.universe,b.epoch)
JOIN destroyed_moons d ON (d.universe,d.id,d.owner)=(b.universe,b.bell,b.recruiter)
JOIN mission_reports r ON (r.universe,r.event,r.kind)=(b.universe,(d.data->>'input')::uuid,'MoonDestroyed')
JOIN world_evidence w ON (w.universe,w.input)=(b.universe,r.event)
LEFT JOIN scheduled_events s ON s.id=r.event
WHERE (b.universe,b.epoch)=($1,$2)
 AND r.at_ms>=o.vigil_ms AND r.at_ms<1799006400000
 AND (s.id IS NULL OR (s.universe=b.universe AND NOT s.cancelled AND s.at_ms=r.at_ms
      AND s.input @> jsonb_build_object('epoch',b.epoch,'universe',b.universe,'at',r.at_ms,'id',r.event)))
 AND d.data @> jsonb_build_object('body',b.bell,'parent',b.vigil,'owner',b.recruiter,
                                  'coordinates',b.coordinates,'at',r.at_ms,'input',r.event)
 AND r.data @> jsonb_build_object('id',r.id,'kind','MoonDestroyed','event',r.event,'at',r.at_ms)
 AND r.data->'payloads'->(b.recruiter::text) @> jsonb_build_object(
     'kind','MoonDestroyed','body',b.bell,'parent',b.vigil,'coordinates',b.coordinates,'at',r.at_ms)
 AND w.audits @> jsonb_build_array(jsonb_build_object('kind','MoonDestruction','target',b.bell,
                                      'result',jsonb_build_object('moon_destroyed',true)))
ON CONFLICT DO NOTHING
