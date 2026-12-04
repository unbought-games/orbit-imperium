ALTER TABLE universe_policies_v2
    ADD COLUMN player_access jsonb NOT NULL DEFAULT '{}'::jsonb;
