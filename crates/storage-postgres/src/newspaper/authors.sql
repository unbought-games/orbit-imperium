SELECT a.id, a.byline, a.desk, a.public_bio, a.kind, a.hired_at, a.dismissed_at,
       outgoing.public_reason, outgoing.clipping,
       previous.id AS previous_id, previous.byline AS previous_name,
       following.id AS next_id, following.byline AS next_name,
       (SELECT count(*) FROM press_records r WHERE r.kind='Clipping' AND r.universe=a.universe
            AND COALESCE(r.credited_staff,r.credited_house)=a.id) AS article_count
FROM (
    SELECT * FROM press_public_bylines
    WHERE universe=$1 AND ($2::uuid IS NULL OR id=$2)
      AND ($3::bigint IS NULL OR (listed_at,id)<($3,$4::uuid))
    ORDER BY listed_at DESC,id DESC LIMIT $5
) a
LEFT JOIN press_published_personnel incoming ON incoming.successor=a.id
LEFT JOIN press_staff previous ON previous.id=incoming.former AND previous.universe=a.universe AND previous.epoch=a.epoch
LEFT JOIN press_published_personnel outgoing ON outgoing.former=a.id
LEFT JOIN press_staff following ON following.id=outgoing.successor AND following.universe=a.universe AND following.epoch=a.epoch
ORDER BY a.listed_at DESC,a.id DESC
