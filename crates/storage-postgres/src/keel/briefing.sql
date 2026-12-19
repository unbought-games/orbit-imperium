WITH deliveries AS (
 SELECT jsonb_agg(jsonb_build_object('at',d.at_ms,'purpose',d.purpose,'report',d.report,'shift',d.shift_ms,'accepted',d.accepted,
     'returned',d.returned,'waiting',coalesce((SELECT jsonb_object_agg(resource,waiting) FROM s001_keel_lots WHERE fleet=d.fleet),'{}'),
     'used',coalesce((SELECT jsonb_object_agg(resource,installed) FROM s001_keel_lots WHERE fleet=d.fleet),'{}'))
 ORDER BY d.at_ms DESC,d.fleet DESC) log
 FROM s001_keel_deliveries d WHERE (d.universe,d.epoch,d.player)=($1,$2,$3)
)
SELECT jsonb_build_object(
 'planet',k.planet,'civilian',k.civilian,'name',a.name,'coordinates',jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position),
 'open',k.freight_open,'paused',k.paused,'freight_at',k.freight_at,'bill',k.bill,'dock',k.dock,'installed',k.installed,
 'next_shift',k.next_shift,'battery',k.battery,'quantity',$4::bigint,'duration',k.duration_ms,'sponsored',k.sponsored,
 'finishes_at',k.finishes_at,'friend',EXISTS(SELECT FROM friend_relationships WHERE (universe,epoch,player_low,player_high)=
 ($1,$2,least($3,k.civilian),greatest($3,k.civilian)) AND accepted_at IS NOT NULL),
 'observed_at',(SELECT s001_opening_now(rehearsal_ms) FROM s001_opening WHERE (universe,epoch)=($1,$2)),
 'latest',deliveries.log->0,'history',coalesce(deliveries.log,'[]'),
 'sons',EXISTS(SELECT FROM alliance_memberships am JOIN s001_opening_bell ob USING(universe,epoch,alliance)
             WHERE (am.universe,am.epoch,am.player)=($1,$2,$3)),
 'ark',coalesce(r.outcome,f.facts||jsonb_build_object('chance',f.chance)),
 'watch',coalesce((SELECT jsonb_agg(jsonb_build_object('at',x.at_ms,'role',x.role,
    'report',CASE WHEN x.role IN ('keel.hold','keel.raid') THEN x.source END) ORDER BY x.at_ms DESC,x.source)
    FROM s001_keel_actions x WHERE (x.universe,x.epoch,x.player)=($1,$2,$3)
    AND (x.role LIKE 'keel.launch.%' OR x.role IN ('keel.hold','keel.raid'))),'[]'),
 'shifts',coalesce((SELECT jsonb_agg(jsonb_build_object('at',t,'installed',used,'lights',lights) ORDER BY t DESC)
    FROM (SELECT at_ms t,bool_or(effect->'lights'='true') lights,
       jsonb_build_object('metal',sum((effect->'installed'->>'metal')::bigint),
       'crystal',sum((effect->'installed'->>'crystal')::bigint),
       'deuterium',sum((effect->'installed'->>'deuterium')::bigint)) used
       FROM s001_keel_actions WHERE (universe,epoch,role)=($1,$2,'keel.install') GROUP BY at_ms) q),'[]'),
 'battle',(SELECT jsonb_build_object('at',x.at_ms,'lost',x.effect->'dock_loss',
     'leader',jsonb_build_object('player',x.player,'name',coalesce(c.name,'Departed captain')),
     'guards',coalesce((SELECT jsonb_agg(jsonb_build_object('player',h.player,'name',coalesce(a.name,'Departed captain')) ORDER BY h.player)
         FROM s001_keel_actions h LEFT JOIN universe_memberships g ON (g.universe,g.player)=(h.universe,h.player)
         LEFT JOIN accounts a ON a.id=g.account
         WHERE (h.universe,h.epoch,h.source,h.role)=($1,$2,x.source,'keel.hold')),'[]'))
     FROM s001_keel_actions x LEFT JOIN universe_memberships n ON (n.universe,n.player)=(x.universe,x.player)
     LEFT JOIN accounts c ON c.id=n.account WHERE (x.universe,x.epoch,x.role)=($1,$2,'keel.raid') AND x.effect->>'leader'='true' ORDER BY x.at_ms DESC LIMIT 1)
) FROM s001_keel_stock k CROSS JOIN deliveries LEFT JOIN s001_ark_forecast f ON (f.universe,f.epoch)=(k.universe,k.epoch) LEFT JOIN s001_ark_result r ON (r.universe,r.epoch)=(k.universe,k.epoch) JOIN bodies b ON b.id=k.planet JOIN universe_memberships m ON (m.universe,m.player)=(k.universe,k.civilian)
JOIN accounts a ON a.id=m.account WHERE (k.universe,k.epoch)=($1,$2) AND k.visible
