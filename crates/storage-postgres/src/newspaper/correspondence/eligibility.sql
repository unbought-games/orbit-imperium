-- All statements run with the production lock and the shared player desk
-- advisory lock. Archive and bulk read commands also take a notice row lock.
WITH history AS (
    SELECT n.subject,n.at_ms,n.declined_at,n.archived_at,
        coalesce(p.staff,(r.data->>'staff')::uuid) AS staff,
        coalesce(p.from_player,false) AS from_player,
        (SELECT max(c.sent_at) FROM press_contact_proposals c WHERE c.thread=n.subject) AS last_sent
    FROM press_notices n
    LEFT JOIN press_personal_threads p ON p.id=n.subject AND p.universe=$1 AND p.epoch=$2 AND p.player=$3
    LEFT JOIN press_records r ON r.id=n.subject AND r.kind='Interview' AND r.universe=$1
        AND r.epoch=$2 AND r.data->>'player'=$3::uuid::text
    WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND n.kind='Interview'
    FOR UPDATE OF n
), replies AS (
    SELECT m.interview AS thread,m.at_ms,m.body FROM press_private_mail m
    WHERE m.universe=$1 AND m.epoch=$2 AND m.player=$3 AND m.at_ms<=$7
    UNION ALL
    SELECT (r.data->>'interview')::uuid,r.at_ms,r.data->>'body' FROM press_records r
    WHERE r.universe=$1 AND r.epoch=$2 AND r.kind='Reply' AND r.data->>'player'=$3::uuid::text AND r.at_ms<=$7
), boundary AS (
    SELECT coalesce(max(e.closes_at),0) AS last_print FROM press_editions e
    WHERE e.universe=$1 AND e.epoch=$2 AND e.closes_at<$8
)
SELECT CASE
    WHEN NOT EXISTS(SELECT FROM universe_memberships WHERE universe=$1 AND player=$3)
        OR EXISTS(SELECT FROM bot_participation WHERE universe=$1 AND player=$3) THEN 'ineligible'
    WHEN EXISTS(SELECT FROM press_mutes WHERE universe=$1 AND epoch=$2 AND player=$3) THEN 'muted'
    WHEN $9::uuid IS NOT NULL AND NOT EXISTS(
        SELECT FROM press_records WHERE universe=$1 AND epoch=$2 AND id=$9 AND kind='Story'
          AND at_ms<=$7 AND data->>'closed'='false') THEN 'story_unavailable'
    WHEN EXISTS(SELECT FROM history WHERE staff IS NULL)
        OR EXISTS(SELECT FROM press_records r WHERE r.universe=$1 AND r.epoch=$2 AND r.kind='Interview'
            AND r.data->>'player'=$3::uuid::text AND NOT EXISTS(SELECT FROM history WHERE subject=r.id))
        THEN 'unknown_history'
    WHEN EXISTS(SELECT FROM history WHERE declined_at IS NOT NULL AND NOT from_player) AND $4::uuid IS NULL
        THEN 'declined'
    -- Opening is disallowed after any recent approach, even if answered.
    -- Older unanswered outreach remains closed to reminders across all desks.
    WHEN $4::uuid IS NULL AND EXISTS(
        SELECT FROM history h,boundary b WHERE h.at_ms>=b.last_print OR h.last_sent>=b.last_print
        OR NOT EXISTS(SELECT FROM replies WHERE thread=h.subject AND at_ms>=coalesce(h.last_sent,h.at_ms)))
        THEN 'already_contacted'
    WHEN $4::uuid IS NOT NULL AND EXISTS(SELECT FROM press_contact_proposals
        WHERE interview=$4 AND sent_at IS NOT NULL) THEN 'already_followed_up'
    WHEN $4::uuid IS NOT NULL AND EXISTS(SELECT FROM press_contact_proposals
        WHERE production=$6 AND player=$3 AND sent_at IS NOT NULL AND thread<>$4) THEN 'another_thread'
    -- A response must predate the proposal and still be the latest response
    -- at selection. A late reply cannot authorize a previously drafted ping.
    WHEN $4::uuid IS NOT NULL AND NOT EXISTS(
        SELECT FROM history h
        JOIN LATERAL (
            SELECT * FROM replies WHERE thread=h.subject ORDER BY at_ms DESC LIMIT 1
        ) r ON true
        CROSS JOIN boundary b WHERE h.subject=$4 AND h.staff=$5 AND h.declined_at IS NULL AND h.archived_at IS NULL
            AND r.at_ms<=$10 AND (r.at_ms >= $8::bigint-150*60000 OR (h.from_player AND r.at_ms>=b.last_print))
            AND (h.from_player OR EXISTS(SELECT FROM press_contact_proposals c
                WHERE c.production=$6 AND c.thread=h.subject AND c.interview IS NULL AND c.sent_at<r.at_ms))
            AND length(btrim(r.body))>=12
            AND lower(r.body) !~ '(no comment|leave me alone|do not (ask|contact)|stop (asking|messaging)|decline|not interested)'
        ) THEN 'no_eligible_reply'
    ELSE NULL
END
