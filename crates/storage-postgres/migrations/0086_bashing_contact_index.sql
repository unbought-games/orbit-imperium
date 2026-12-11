-- Every fleet in a single encounter has the same stable target body and contact time.
-- The partial index also covers battles committed before automatic enforcement.
CREATE FUNCTION first_qualifying_attack(audits jsonb) RETURNS jsonb
LANGUAGE sql IMMUTABLE STRICT PARALLEL SAFE AS $$
    SELECT jsonb_path_query_first(audits, '$[*] ? (@.kind == "AttackEvidence")')
$$;

-- Startup builds the partial index concurrently after the bounded ledger transaction.
