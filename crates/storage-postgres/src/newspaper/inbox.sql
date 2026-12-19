SELECT n.id,n.sequence,n.at_ms,n.read_at IS NOT NULL AS read,
    CASE n.kind
    WHEN 'Edition' THEN jsonb_build_object('type','Edition','edition',n.subject,'headline',e.edition->'headline')
    WHEN 'Clipping' THEN jsonb_build_object('type','Clipping','clipping',n.subject,
        'edition',r.data->'article'->'edition','headline',r.data->'article'->'headline')
    WHEN 'Interview' THEN jsonb_build_object('type','Interview','interview',n.subject,
        'author_id',coalesce(t.staff,(r.data->>'staff')::uuid),
        'byline',coalesce(a.byline,r.data->>'byline'),
        'question',coalesce(t.body,r.data->>'question'),
        'deadline',coalesce(follow.deadline,t.deadline,(r.data->>'deadline')::bigint),
        'personal',t.id IS NOT NULL,'from_player',coalesce(t.from_player,false),
        'clipping',coalesce(follow.clipping,t.clipping,(r.data->>'clipping')::uuid),
        'declined',n.declined_at IS NOT NULL,
        'muted',EXISTS(SELECT FROM press_mutes WHERE universe=$1 AND epoch=$2 AND player=$3),
        'replies',COALESCE((SELECT jsonb_agg(jsonb_build_object('id',h.id,'sent_at',h.at_ms,
            'body',h.body,'personal',h.personal,'from_writer',h.from_writer)
            ORDER BY h.at_ms,h.id) FROM (
            SELECT s.id,s.at_ms,s.data->>'body' AS body,false AS personal,false AS from_writer
            FROM press_records s WHERE s.universe=$1 AND s.epoch=$2 AND s.kind='Reply'
              AND s.data->>'interview'=n.subject::text AND s.data->>'player'=$3::uuid::text
            UNION ALL
            SELECT m.id,m.at_ms,m.body,true,false FROM press_private_mail m WHERE m.universe=$1 AND m.epoch=$2
              AND m.player=$3 AND m.interview=n.subject AND m.id<>n.subject
            UNION ALL
            SELECT c.id,c.sent_at,c.body,c.personal,true FROM press_contact_proposals c
            WHERE c.player=$3 AND c.thread=n.subject AND c.interview IS NOT NULL AND c.sent_at IS NOT NULL
        ) h),'[]'::jsonb)) END AS content
FROM press_notices n
LEFT JOIN press_editions e ON n.kind='Edition' AND e.id=n.subject
LEFT JOIN press_records r ON n.kind<>'Edition' AND r.id=n.subject AND r.universe=$1 AND r.epoch=$2
LEFT JOIN press_personal_threads t ON n.kind='Interview' AND t.id=n.subject
    AND t.universe=$1 AND t.epoch=$2 AND t.player=$3
LEFT JOIN press_staff a ON a.id=t.staff
LEFT JOIN LATERAL (
    SELECT p.deadline,c.clipping FROM press_contact_proposals c JOIN press_production p ON p.id=c.production
    WHERE n.kind='Interview' AND c.thread=n.subject AND c.interview=n.subject
      AND c.player=n.player AND c.sent_at IS NOT NULL AND p.universe=n.universe AND p.epoch=n.epoch
    ORDER BY c.sent_at DESC,c.id DESC LIMIT 1
) follow ON true
WHERE n.universe=$1 AND n.epoch=$2 AND n.player=$3 AND ($4::bigint IS NULL OR n.sequence<$4)
  AND (n.archived_at IS NOT NULL)=$5 AND (NOT $6 OR n.read_at IS NULL)
ORDER BY n.sequence DESC LIMIT $7
