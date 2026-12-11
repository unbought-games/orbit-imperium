CREATE INDEX CONCURRENTLY world_evidence_bashing_window ON public.world_evidence
    (universe, ((public.first_qualifying_attack(audits)->>'target_body')::uuid),
               ((public.first_qualifying_attack(audits)->>'at_ms')::bigint))
    WHERE public.first_qualifying_attack(audits) IS NOT NULL;
