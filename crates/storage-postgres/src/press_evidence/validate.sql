SELECT EXISTS (
    SELECT FROM press_evidence_releases r JOIN press_production p ON r.production=p.id
    WHERE p.id=$1 AND (
        EXISTS (SELECT FROM press_observations o WHERE o.id=ANY($2)
            AND (o.universe<>p.universe OR o.epoch<>p.epoch OR o.position>r.wire_head
                 OR greatest(o.observed_at,o.recorded_at,(o.facts->>'game_at')::bigint)>r.cutoff))
        OR EXISTS (
            SELECT FROM unnest($3::uuid[]) source(id)
            WHERE NOT EXISTS (
                SELECT FROM press_history h WHERE h.id=source.id
                AND h.universe=p.universe AND h.epoch=p.epoch
                AND ((h.available_at<=r.cutoff AND h.position<=r.history_head)
                  OR EXISTS (
                    SELECT FROM press_evidence_grants g JOIN press_records t
                      ON t.id=g.tip AND t.revision=g.revision AND t.universe=p.universe
                      AND t.epoch=p.epoch AND t.data->>'attribution'='Signed'
                    WHERE g.release=r.id AND g.event=h.id AND g.unlocked_at<=p.deadline
                  ))
            )
        )
    )
) OR EXISTS (
    SELECT FROM press_production p LEFT JOIN press_evidence_releases r ON r.production=p.id
    WHERE p.id=$1 AND p.generation IS NOT NULL AND r.id IS NULL
)
