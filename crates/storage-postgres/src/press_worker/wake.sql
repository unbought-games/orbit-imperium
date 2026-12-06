-- An inbox is a wake-up to inspect the live desk, not a queue of work per
-- source. Track each stream independently; a reporter filing at the same
-- instant as a tip must still change the editor's cursor.
WITH wire AS (
    (SELECT 'wire:'||position AS key FROM press_observations
     WHERE universe=$2 AND epoch=$3 AND recorded_at BETWEEN $5 AND $4 AND observed_at<=$4
       AND kind<>'public_lookup'
     ORDER BY recorded_at DESC,position DESC LIMIT 1)
    UNION ALL
    (SELECT 'record:'||at_ms||':'||count(*) FROM press_records WHERE universe=$2 AND epoch=$3
       AND at_ms BETWEEN $5 AND $4 AND kind IN ('Tip','Dispute','Reply','Ad')
     GROUP BY at_ms ORDER BY at_ms DESC LIMIT 1)
), editorial_inbox AS (
    (SELECT 'filing:'||c.filed_at||':'||count(*) FROM press_filed_copy c
     JOIN press_turns t ON t.id=c.author_turn_id JOIN press_staff s ON s.id=t.staff
     WHERE t.production=$1 AND s.desk<>'editor' AND c.filed_at<=$4
     GROUP BY c.filed_at ORDER BY c.filed_at DESC LIMIT 1)
    UNION ALL
    (SELECT 'letter:'||at_ms||':'||count(*) FROM press_reader_letters
     WHERE universe=$2 AND epoch=$3 AND at_ms BETWEEN $5 AND $4
     GROUP BY at_ms ORDER BY at_ms DESC LIMIT 1)
), signals AS (
    SELECT s.id,s.desk,'inbox:'||s.id||':'||cursor.key AS cause
    FROM press_staff s CROSS JOIN LATERAL (
        SELECT string_agg(key,',' ORDER BY key) AS key
        FROM (SELECT * FROM wire UNION ALL SELECT * FROM editorial_inbox WHERE s.desk='editor') inputs
    ) cursor
    WHERE s.universe=$2 AND s.epoch=$3 AND s.dismissed_at IS NULL AND cursor.key IS NOT NULL
), superseded AS (
    -- A newer signal can start a fresh context on a failed desk. A leased
    -- round or a pending provider response retains its tool replay fence.
    UPDATE press_turns old SET finished=true FROM signals s
    WHERE old.production=$1 AND old.staff=s.id AND NOT old.finished
      AND old.cause LIKE 'inbox:%' AND old.cause<>s.cause AND old.last_failure IS NOT NULL
      AND old.pending IS NULL AND old.lease_token IS NULL
    RETURNING old.id
)
INSERT INTO press_turns(production,staff,purpose,cause,assignment,available_at)
SELECT $1,s.id,CASE WHEN s.desk='editor' THEN 'edit' ELSE 'followup' END,
       s.cause,
       CASE WHEN s.desk='editor' THEN 'The desk has new material. Review filings, sources and your running edition.'
            ELSE 'The wire or tip desk has new material. Decide what is worth pursuing on your beat.' END,$4
FROM signals s
WHERE NOT EXISTS (SELECT FROM press_turns open WHERE open.production=$1 AND open.staff=s.id
    AND NOT open.finished AND NOT EXISTS(SELECT FROM superseded WHERE id=open.id)
    AND (open.cause LIKE 'inbox:%' OR (open.attempts=0 AND open.available_at<=$4)))
ON CONFLICT DO NOTHING
