-- $1 universe, $2 epoch, $3 first game time in this pass, $4 snapshot ceiling.
-- Emit separate rows for starts and outcomes. Never copy a fleet's mutable
-- manifest, current leg, scheduled return, inventory, or reconnaissance dump.
WITH members AS (
    SELECT ep.player,p.account,coalesce(ep.joined_at,m.joined_at_ms) AS joined,
           b.admitted_at,b.retired_at
    FROM empire_profiles ep JOIN orbit_profiles p ON p.id=ep.profile
    LEFT JOIN universe_memberships m ON m.player=ep.player AND m.universe=ep.universe
    LEFT JOIN bot_participation b ON b.player=ep.player AND b.universe=ep.universe
    WHERE ep.universe=$1 AND ep.epoch=$2
), events(key,kind,ms,player,detail) AS (
    SELECT k||':'||m.player,k,t,m.player,'{}'::jsonb
    FROM members m CROSS JOIN LATERAL
         (VALUES ('Joined',joined),('BotStarted',admitted_at),('BotRetired',retired_at)) x(k,t)
    UNION ALL
    SELECT 'name:'||m.player||':'||n.observed_at,'CommanderName',greatest(m.joined,n.observed_at),
           m.player,jsonb_build_object('name',n.name,'observed',n.observed_at)
    FROM members m JOIN orbit_name_history n ON n.account=m.account
    WHERE n.observed_at>=m.joined OR n.observed_at=(
        SELECT max(old.observed_at) FROM orbit_name_history old
        WHERE old.account=m.account AND old.observed_at<m.joined)
    UNION ALL
    SELECT k||':'||a.id,k,t,a.player,
           jsonb_build_object('alliance',a.alliance,'name',a.name,'tag',a.tag)
    FROM alliance_affiliation_history a CROSS JOIN LATERAL
         (VALUES ('Affiliated',valid_from),('AffiliationEnded',valid_until)) x(k,t)
    WHERE a.universe=$1 AND a.epoch=$2
    UNION ALL
    SELECT 'milestone:'||h.id,h.kind,h.at_ms,h.player,
           jsonb_build_object('name',h.facts->'name','tag',h.facts->'tag','alliance',h.facts->'alliance')
    FROM empire_history h JOIN members m ON m.player=h.player
    WHERE h.kind IN ('AllianceLeft','AllianceJoined','AllianceKicked','AllianceDisbanded')
    UNION ALL
    SELECT k||':'||c.id,k,t,c.owner,
           jsonb_build_object('order',c.id,'body',c.body,'item',c.building,'level',c.target_level,'paid',c.paid)
    FROM constructions c CROSS JOIN LATERAL
         (VALUES ('BuildingOrdered',c.started_at),
                 ('BuildingCompleted',CASE WHEN c.status='Completed' THEN c.due_at END)) x(k,t)
    WHERE c.universe=$1
    UNION ALL
    SELECT k||':'||s.id,k,t,s.owner,
           jsonb_build_object('order',s.id,'body',s.body,'item',s.data->'research',
                              'level',s.data->'target_level','paid',s.data#>'{commitment,paid}')
    FROM research_operations s CROSS JOIN LATERAL
         (VALUES ('ResearchOrdered',(s.data#>>'{commitment,started_at}')::bigint),
                 ('ResearchCompleted',CASE WHEN s.data->>'status'='Completed'
                    THEN (s.data#>>'{commitment,due_at}')::bigint END)) x(k,t)
    WHERE s.universe=$1
    UNION ALL
    SELECT k||':'||b.id,k,t,b.owner,
           jsonb_build_object('order',b.id,'body',b.body,'item',coalesce(b.data#>'{item,id}',b.data->'item'),
                              'quantity',b.data->'quantity','paid',b.data#>'{commitment,paid}')
    FROM manufacturing_batches b CROSS JOIN LATERAL
         (VALUES ('ManufactureOrdered',(b.data#>>'{commitment,accepted_at}')::bigint),
                 ('ManufactureCompleted',CASE WHEN b.data->>'status'='Completed'
                    THEN (b.data->>'final_due_at')::bigint END)) x(k,t)
    WHERE b.universe=$1
)
INSERT INTO press_history(universe,epoch,source_key,kind,at_ms,available_at,player,flight,place,facts)
SELECT $1,$2,key,kind,ms,ms,player,NULL,NULL,jsonb_strip_nulls(detail)
FROM events WHERE ms BETWEEN $3 AND $4
ON CONFLICT (universe,epoch,source_key) DO NOTHING
