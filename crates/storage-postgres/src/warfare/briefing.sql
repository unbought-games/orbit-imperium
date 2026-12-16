WITH flights AS (
    SELECT l.ships,l.ship,o.task,o.player,o.return_at,o.result,f.data->>'leg' AS leg,(f.data->>'due_at')::bigint AS eta,
           f.data->'origin_coordinates' AS origin,f.data->'destination_coordinates' AS destination,o.target
    FROM s001_warfare_orders o JOIN mission_fleets f ON f.id=o.result
    LEFT JOIN s001_warfare_leads l ON (l.report,l.planet,l.player,l.return_at)=(o.evidence,o.target,o.player,o.return_at)
    WHERE (o.universe,o.epoch)=($1,$2) AND (o.task='reinforce' OR (o.task IN ('raid','intercept') AND o.player=$3))
),posts AS (
    SELECT d.body,jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position) AS coordinates,
           b.name, (SELECT min(eta) FROM flights WHERE task='reinforce' AND leg='Outbound' AND eta>$4 AND target=d.body) AS arrival
    FROM s001_warfare_depots d JOIN bodies b ON b.id=d.body JOIN s001_opening_bell v ON (v.universe,v.epoch,v.recruiter)=(d.universe,d.epoch,b.owner)
    WHERE (d.universe,d.epoch)=($1,$2)
)
SELECT jsonb_build_object('vigil',v.coordinates,
    'bell',EXISTS(SELECT FROM bodies WHERE universe=$1 AND id=v.bell),
    'sons',EXISTS(SELECT FROM alliance_memberships WHERE (universe,epoch,player,alliance)=($1,$2,$3,v.alliance)),
    'depots',coalesce((SELECT jsonb_agg(to_jsonb(p)-'body' ORDER BY name DESC) FROM posts p),'[]'::jsonb),
    'depot',(SELECT to_jsonb(p)-'body' FROM posts p ORDER BY arrival NULLS LAST,
        (SELECT min(abs(b.system-(p.coordinates->>'system')::int)) FROM bodies b WHERE b.owner=$3 AND b.universe=$1 AND b.galaxy=1),body LIMIT 1),
    'threat',(SELECT jsonb_build_object('origin',origin,'target',destination,'homecoming',return_at,'impact',eta,'ships',ships,'ship',ship,'body',target)
        FROM flights WHERE player=$3 AND task IN ('raid','intercept') AND leg='Outbound' AND eta>$4 ORDER BY eta LIMIT 1),
    'last',(SELECT jsonb_build_object('origin',f.origin,'report',r.id,'ships',f.ships,'ship',f.ship,'impact',r.at_ms,'homecoming',f.return_at,'outcome',r.data->'payloads'->($3::uuid::text)->>'outcome',
           'survived',s.effect->'survived','lost',s.effect->'lost')
        FROM flights f JOIN s001_warfare_service s ON (s.universe,s.epoch,s.player,s.role)=($1,$2,$3,'warfare.defend')
        JOIN mission_reports r ON r.id=s.source AND r.data->>'fleet'=f.result::text
        JOIN mission_report_recipients rr ON rr.report=r.id AND rr.recipient=$3 AND NOT rr.hidden
        WHERE f.task IN ('raid','intercept') ORDER BY r.at_ms DESC,r.id LIMIT 1))
FROM s001_warfare w JOIN s001_opening_bell v USING(universe,epoch)
WHERE (w.universe,w.epoch)=($1,$2) AND w.installed_at IS NOT NULL AND s001_opening_beat($1,$2)='salvage'
