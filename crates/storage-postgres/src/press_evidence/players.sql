-- A release has its own historical roster. Never join these private queries
-- to current membership, email, profile or account tables.
SELECT h.player AS id,
    (array_agg(h.facts->>'name' ORDER BY h.at_ms DESC,(h.facts->>'observed')::bigint DESC)
        FILTER (WHERE h.kind='CommanderName'))[1] AS name,
    bool_or(h.kind='BotStarted') AS bot,bool_or(h.kind='BotRetired') AS retired
FROM press_evidence_releases r JOIN press_production p ON p.id=r.production
JOIN press_history h ON h.universe=p.universe AND h.epoch=p.epoch
WHERE r.production=$1 AND r.captured_at<=$2 AND h.available_at<=r.cutoff AND h.position<=r.history_head
    AND h.player IS NOT NULL AND h.kind IN ('CommanderName','Joined','BotStarted','BotRetired')
GROUP BY h.player ORDER BY h.player LIMIT 10001
