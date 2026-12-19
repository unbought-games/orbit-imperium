-- Include only this release's immutable ordinary rows and live validated grants.
WITH grants AS MATERIALIZED (
    SELECT DISTINCT ON (g.event) g.event,g.tip
    FROM press_evidence_grants g JOIN press_evidence_releases r ON g.release=r.id
    JOIN press_production p ON p.id=r.production
    JOIN press_records t ON t.id=g.tip AND t.revision=g.revision AND t.universe=p.universe
        AND t.epoch=p.epoch AND t.data->>'attribution'='Signed'
    WHERE r.production=$1 AND g.unlocked_at<=$2 ORDER BY g.event,g.unlocked_at,g.tip
), sample AS MATERIALIZED (
    SELECT h.id,h.position,h.kind,h.at_ms,h.player,h.flight,h.place,
        CASE WHEN h.available_at>r.cutoff THEN g.tip END AS tip,
        h.facts
    FROM press_evidence_releases r JOIN press_production p ON p.id=r.production
    JOIN press_history h ON h.universe=p.universe AND h.epoch=p.epoch
    LEFT JOIN grants g ON g.event=h.id
    WHERE r.production=$1 AND r.captured_at<=$2
      AND ((h.position<=r.history_head AND h.available_at<=r.cutoff) OR g.tip IS NOT NULL)
      AND ($3::text[] IS NULL OR h.kind=ANY($3))
      AND ($4::bigint IS NULL OR h.at_ms>=$4)
      AND ($5::bigint IS NULL OR h.at_ms<$5)
      AND ($6::uuid IS NULL OR h.player=$6)
      AND ($7::uuid IS NULL OR h.flight=$7)
      AND ($8::text IS NULL OR h.place=$8)
    LIMIT 20001
), size AS MATERIALIZED (
    SELECT count(*) AS n,sum(octet_length(facts::text)) AS bytes FROM sample
)
SELECT id,kind,at_ms,player,flight,place,tip,
       CASE WHEN size.n<=20000 AND size.bytes<=12582912 THEN facts::text END AS detail
FROM sample CROSS JOIN size ORDER BY position
