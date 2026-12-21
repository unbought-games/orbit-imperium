-- Recipient access is checked again when reading the log. The report reader
-- remains authoritative for the full scan and simulator, including shared links.
WITH mine AS (
 SELECT a.*,p.report visible FROM s001_anchorage_service a
 LEFT JOIN mission_report_recipients p ON p.report=a.report AND p.recipient=$3 AND NOT p.hidden
 WHERE (a.universe,a.epoch,a.player)=($1,$2,$3)
)
SELECT jsonb_build_object(
 'scan',(SELECT jsonb_build_object('at',m.at_ms,'report',m.visible,'fleet',r.data->'payloads'->($3::text)->'fleet')
   FROM mine m JOIN mission_reports r ON r.id=m.visible AND r.universe=m.universe
   WHERE role='scout' AND r.kind='Espionage' ORDER BY m.at_ms DESC,m.report LIMIT 1),
 'last',(SELECT jsonb_build_object('at',at_ms,'outcome',outcome,'survivors',survivors,'wreckage',wreckage)
   FROM s001_anchorage_battles WHERE (universe,epoch)=($1,$2) ORDER BY at_ms DESC,report LIMIT 1),
 'service',coalesce((SELECT jsonb_agg(jsonb_build_object('at',m.at_ms,'role',m.role,'report',m.visible,
   'recovered',m.recovered,'home',CASE WHEN f.data->>'leg'='Returning' THEN (f.data->>'due_at')::bigint END,
   'returned',coalesce(f.data->>'leg'='Returned',false)) ORDER BY m.at_ms DESC,m.report)
   FROM mine m LEFT JOIN mission_fleets f ON f.universe=m.universe AND f.id=m.fleet AND f.owner=m.player
   WHERE m.role<>'scout' AND m.visible IS NOT NULL),'[]'::jsonb))
