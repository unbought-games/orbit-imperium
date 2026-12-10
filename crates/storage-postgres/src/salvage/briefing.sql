WITH assigned AS (
    SELECT DISTINCT ON (x.tier) x.tier,f.coordinates,
      coalesce((d.data->>'marker_present')::boolean AND
        (d.data->>'metal')::numeric+(d.data->>'crystal')::numeric+coalesce((d.data->>'deuterium')::numeric,0)>=300000000,false) AS visible
    FROM s001_salvage_assignments x JOIN s001_salvage_fields f USING(universe,epoch,field)
    LEFT JOIN debris_fields d ON (d.universe,d.id)=(x.universe,x.field)
    WHERE (x.universe,x.epoch,x.sponsor)=($1,$2,$3) ORDER BY x.tier,x.wave DESC
)
SELECT jsonb_build_object(
    'relief_claimed',EXISTS(SELECT FROM s001_salvage_relief WHERE (universe,epoch,player)=($1,$2,$3)),
    'field',(SELECT coordinates FROM assigned WHERE tier='starter'),
    'rich',(SELECT coordinates FROM assigned WHERE tier='rich'),
    'field_available',EXISTS(SELECT FROM assigned WHERE tier='starter' AND visible),
    'rich_available',EXISTS(SELECT FROM assigned WHERE tier='rich' AND visible),
    'first_angle',$4::int,
    'relief_open',s001_opening_now(rehearsal_ms)<salvage_ms+604800000,
    'window_remaining_ms',1800000-((s001_opening_now(rehearsal_ms)-salvage_ms)%1800000),
    'artifacts',coalesce((SELECT jsonb_agg(jsonb_build_object('id',r.harvest_report,'kind',r.artifact,'used',r.used_source IS NOT NULL,
        'mounted',coalesce(m.first_angle=$4,false),'flying',EXISTS(SELECT FROM s001_salvage_surveys WHERE tile=r.harvest_report AND settled_at IS NULL)) ORDER BY r.discovered_at,r.harvest_report)
        FROM s001_salvage_recoveries r LEFT JOIN s001_salvage_mounts m ON m.artifact=r.harvest_report
        WHERE (r.universe,r.epoch,r.player)=($1,$2,$3) AND r.artifact IS NOT NULL AND r.return_report IS NOT NULL),'[]'),
    'fixes',coalesce((SELECT jsonb_agg(jsonb_build_object('angle',f.angle,'player',a.name,'at',s.observation_at) ORDER BY f.angle)
        FROM s001_salvage_fixes f JOIN s001_salvage_surveys s ON s.fleet=f.fleet JOIN universe_memberships m ON (m.universe,m.player)=(s.universe,s.player)
        JOIN accounts a ON a.id=m.account WHERE (f.universe,f.epoch)=($1,$2)),'[]'),
    'leads',coalesce((SELECT jsonb_agg(jsonb_build_object('coordinates',l.destination,'arrival',l.arrival,'player',a.name) ORDER BY l.decoded_at DESC)
        FROM s001_salvage_leads l JOIN universe_memberships m USING(universe,player) JOIN accounts a ON a.id=m.account WHERE (l.universe,l.epoch)=($1,$2)),'[]')) FROM s001_opening WHERE (universe,epoch)=($1,$2)
