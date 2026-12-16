SELECT jsonb_build_object(
    'alliance',a.id,'name',a.name,'tag',a.tag,
    'vigil',jsonb_build_object('galaxy',v.galaxy,'system',v.system,'position',v.position),
    'bell',EXISTS(SELECT FROM bodies b WHERE (b.universe,b.id,b.owner)=($1,s.bell,s.recruiter)),
    'address',(SELECT f.buoy FROM s001_salvage_fields f JOIN bodies b ON (b.universe,b.id,b.owner)=($1,f.station,s.recruiter)
        WHERE (f.universe,f.epoch)=($1,$2) ORDER BY (f.sponsor=$3) DESC,f.wave DESC,f.field LIMIT 1),
    'membership',CASE WHEN m.alliance=a.id THEN 'sons' WHEN m.alliance IS NOT NULL THEN 'other' ELSE 'none' END,
    'invitation',CASE WHEN c.stopped OR m.alliance=a.id OR i.message IS NULL OR EXISTS(SELECT FROM player_blocks x WHERE
        (x.universe,x.epoch)=($1,$2) AND ((x.blocker,x.blocked)=($3,s.recruiter) OR (x.blocker,x.blocked)=(s.recruiter,$3))) THEN NULL
        WHEN i.declined_at IS NOT NULL THEN 'declined'
        WHEN NOT EXISTS(SELECT FROM alliance_affiliation_history h WHERE (h.universe,h.epoch,h.player,h.alliance)=($1,$2,$3,a.id)) THEN i.reason END,
    'report',CASE WHEN EXISTS(SELECT FROM mission_report_recipients WHERE report=i.evidence AND recipient=$3 AND NOT hidden) THEN i.evidence END,
    'accessions',coalesce((SELECT jsonb_agg(jsonb_build_object('id',r.player,'name',n.name) ORDER BY r.joined_at)
        FROM s001_recruits r JOIN universe_memberships z USING(universe,player) JOIN accounts n ON n.id=z.account
        JOIN alliance_memberships am ON (am.universe,am.epoch,am.player,am.alliance)=(r.universe,r.epoch,r.player,a.id)
        WHERE (r.universe,r.epoch)=($1,$2) AND r.joined_at IS NOT NULL),'[]'),
    'orders',CASE WHEN m.alliance=a.id AND NOT c.stopped THEN jsonb_build_object(
        'station',(SELECT jsonb_build_object('name',b.name,'coordinates',jsonb_build_object('galaxy',b.galaxy,'system',b.system,'position',b.position))
            FROM s001_salvage_stations st JOIN bodies b ON (b.universe,b.id,b.owner)=($1,st.body,s.recruiter)
            WHERE (st.universe,st.epoch)=($1,$2) ORDER BY b.id LIMIT 1)) END,
    'service',(SELECT jsonb_build_object('role',role,'outcome',effect->>'outcome','side',side)
        FROM s001_actions WHERE (universe,epoch,player)=($1,$2,$3)
        AND role IN ('recruitment.fuel','recruitment.guard') ORDER BY at_ms DESC,source LIMIT 1)
)
FROM s001_recruitment c JOIN s001_opening_bell s USING(universe,epoch)
JOIN alliances a ON (a.universe,a.epoch,a.id)=(s.universe,s.epoch,s.alliance)
JOIN bodies v ON (v.universe,v.id,v.owner)=(s.universe,s.vigil,s.recruiter)
LEFT JOIN alliance_memberships m ON (m.universe,m.epoch,m.player)=($1,$2,$3)
LEFT JOIN s001_invitations i ON (i.universe,i.epoch,i.player)=($1,$2,$3)
WHERE (c.universe,c.epoch)=($1,$2) AND c.opened_at IS NOT NULL AND s001_opening_beat($1,$2)='salvage'
