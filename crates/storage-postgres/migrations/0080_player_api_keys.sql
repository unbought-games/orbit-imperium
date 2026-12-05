CREATE TABLE player_api_keys (
    id uuid PRIMARY KEY,
    universe uuid NOT NULL,
    player uuid NOT NULL,
    account uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    name text NOT NULL CHECK (char_length(name) BETWEEN 1 AND 80),
    digest text UNIQUE NOT NULL,
    permissions jsonb NOT NULL DEFAULT '{"mode":"read_only"}',
    created_at bigint NOT NULL DEFAULT (extract(epoch FROM clock_timestamp()) * 1000)::bigint,
    FOREIGN KEY (universe, player) REFERENCES universe_memberships(universe, player) ON DELETE CASCADE
);
CREATE INDEX player_api_keys_owner ON player_api_keys(universe, player, account);

-- A reset can replace the player in a membership row in place. Invalidate the
-- old credential before updating the referenced row, just as for a deletion.
CREATE FUNCTION revoke_rebound_player_api_keys() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    DELETE FROM player_api_keys
    WHERE (universe,player,account) = (OLD.universe,OLD.player,OLD.account);
    RETURN NEW;
END;
$$;
CREATE TRIGGER revoke_rebound_player_api_keys
BEFORE UPDATE OF universe,player,account ON universe_memberships
FOR EACH ROW WHEN ((OLD.universe,OLD.player,OLD.account) IS DISTINCT FROM (NEW.universe,NEW.player,NEW.account))
EXECUTE FUNCTION revoke_rebound_player_api_keys();
