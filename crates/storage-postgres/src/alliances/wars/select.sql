SELECT w.id, w.declarer, w.opponent, w.declared_at, w.starts_at, w.ends_at,
       w.peace_offered_by, w.ended_by, w.end_reason,
       coalesce(a.name,w.declarer_name) AS declarer_name,
       coalesce(a.tag,w.declarer_tag) AS declarer_tag,
       coalesce(b.name,w.opponent_name) AS opponent_name,
       coalesce(b.tag,w.opponent_tag) AS opponent_tag
FROM alliance_wars w
LEFT JOIN alliances a ON (a.universe,a.epoch,a.id)=(w.universe,w.epoch,w.declarer)
LEFT JOIN alliances b ON (b.universe,b.epoch,b.id)=(w.universe,w.epoch,w.opponent)
WHERE w.universe=$1 AND w.epoch=$2
