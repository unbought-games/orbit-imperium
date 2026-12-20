-- The launch authorization is immutable. Do not read the current cargo or
-- surviving ship list for a historical launch. Report details are allowlisted.
WITH missions AS (
    SELECT f.id,f.owner,f.data->'intent' AS plan,
        f.data->'origin_coordinates' AS home,f.data->'destination_coordinates' AS target,
        (f.data->>'launched_at')::bigint AS launched,
        CASE WHEN f.data->>'return_reason'='VoluntaryRecall' AND f.data->>'leg'='Returned'
            THEN (f.data->>'due_at')::bigint END AS recalled_home
    FROM mission_fleets f WHERE f.universe=$1
), reports AS (
    SELECT r.id,r.kind,r.at_ms,r.data->>'fleet' AS fleet,v,p,
        m.target,m.owner,m.home
    FROM mission_reports r
    CROSS JOIN LATERAL (
        SELECT v,p FROM jsonb_each(r.data->'payloads') x(p,v)
        WHERE v->>'kind'=r.kind ORDER BY p LIMIT 1
    ) obs
    LEFT JOIN missions m ON m.id=(r.data->>'fleet')::uuid
    WHERE r.universe=$1 AND r.at_ms BETWEEN $3 AND $4
      AND r.kind IN ('Combat','Espionage','Returned','Deployed','Harvested','Delivered',
                     'Phalanx','Colonized','Recalled','PlanetAbandoned','MoonCreated',
                     'MissileImpact','ColonizationFailed')
), events(key,kind,ms,player,flight,coords,detail) AS (
    SELECT 'launch:'||id,'Launch',launched,owner,id,target,
        jsonb_build_object('origin',plan->'origin','mission',plan->'mission',
            'ships',plan->'ships','cargo',plan->'cargo','speed_percent',plan->'speed_percent',
            'subject',plan#>'{destination,expected_owner}','body',plan#>'{destination,id}',
            'attack_group',plan->'attack_group',
            'from_place',concat_ws(':',home->>'galaxy',home->>'system',home->>'position'))
    FROM missions WHERE launched BETWEEN $3 AND $4
    UNION ALL
    SELECT 'recall:'||id,'RecallHome',recalled_home,owner,id,home,
           jsonb_build_object('mission',plan->'mission')
    FROM missions WHERE recalled_home BETWEEN $3 AND $4
    UNION ALL
    SELECT 'report:'||id,kind,at_ms,coalesce(owner,p::uuid),fleet::uuid,
        CASE kind WHEN 'Returned' THEN coalesce(v->'origin_coordinates',home)
                  WHEN 'Combat' THEN v->'target'
                  WHEN 'Phalanx' THEN v#>'{observation,report,target,coordinates}'
                  WHEN 'MoonCreated' THEN v->'coordinates'
                  WHEN 'Espionage' THEN v#>'{target,coordinates}'
                  WHEN 'Colonized' THEN v->'destination_coordinates'
                  WHEN 'PlanetAbandoned' THEN v#>'{abandonment,coordinates}'
                  WHEN 'MissileImpact' THEN v#>'{target,coordinates}'
                  ELSE target END,
        CASE kind WHEN 'Combat' THEN jsonb_build_object(
                     'participants',v->'participants','outcome',v->'outcome',
                     'gross_losses',v->'gross_losses','permanent_losses',v->'permanent_losses',
                     'recovered',v->'recovered','debris',v->'debris','loot',v->'loot')
                  WHEN 'Espionage' THEN jsonb_build_object('subject',v#>'{target,owner}',
                     'body',v#>'{target,body}','detected',v#>'{counterespionage,detected}')
                  WHEN 'MoonCreated' THEN jsonb_build_object('parent',v->'parent','moon',v->'moon')
                  ELSE jsonb_build_object('body',v->'body','recipient',v->'recipient',
                     'cargo',v->'cargo','ships',v->'ships','harvested',v->'harvested') END
    FROM reports
)
INSERT INTO press_history(universe,epoch,source_key,kind,at_ms,available_at,player,flight,place,facts)
SELECT $1,$2,key,kind,ms,ms,player,flight,
       CASE WHEN coords ?& ARRAY['galaxy','system','position'] THEN
         concat_ws(':',coords->>'galaxy',coords->>'system',coords->>'position') END,
       jsonb_strip_nulls(detail)
FROM events
ON CONFLICT (universe,epoch,source_key) DO NOTHING
