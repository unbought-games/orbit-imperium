WITH counts AS (
    SELECT h.kind,count(*) AS total,min(h.at_ms) AS earliest,max(h.at_ms) AS latest,
        count(*) FILTER (WHERE h.available_at>r.previous_cutoff) AS fresh
    FROM press_evidence_releases r JOIN press_production p ON p.id=r.production
    JOIN press_history h ON h.universe=p.universe AND h.epoch=p.epoch
         AND h.position<=r.history_head AND h.available_at<=r.cutoff
    WHERE r.id=$1 GROUP BY h.kind
), digest AS (
    SELECT coalesce(jsonb_object_agg(kind,jsonb_build_object(
        'total',total,'first_ms',earliest,'last_ms',latest,'fresh',fresh)),'{}') AS value
    FROM counts
), samples AS (
    SELECT h.at_ms FROM press_history h
    JOIN press_production p ON p.universe=h.universe AND p.epoch=h.epoch
    JOIN press_evidence_releases r ON r.production=p.id
    WHERE r.id=$1 AND h.kind='player_totals' AND h.position<=r.history_head
        AND h.available_at<=r.cutoff AND h.at_ms>=r.previous_cutoff
    UNION ALL SELECT previous_cutoff FROM press_evidence_releases WHERE id=$1
    UNION ALL SELECT cutoff FROM press_evidence_releases WHERE id=$1
), intervals AS (
    SELECT at_ms AS start_ms,lead(at_ms) OVER (ORDER BY at_ms) AS end_ms FROM samples
), gaps AS (
    -- Player counts are sampled hourly. Flag gaps at least two hours long.
    SELECT start_ms,end_ms FROM intervals WHERE end_ms-start_ms>=7200000
    ORDER BY start_ms DESC LIMIT 12
)
UPDATE press_evidence_releases SET digest=digest.value,
    sample_gaps=coalesce((SELECT jsonb_agg(gaps ORDER BY start_ms) FROM gaps),'[]')
FROM digest WHERE id=$1
