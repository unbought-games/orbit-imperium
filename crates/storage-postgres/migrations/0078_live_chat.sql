-- Chat and mail have independent history and read positions. History limits
-- apply when reading; they never delete the original message.
ALTER TABLE universes ADD COLUMN global_chat_enabled boolean NOT NULL DEFAULT true;
ALTER TABLE game_updates ADD COLUMN chat_only boolean NOT NULL DEFAULT false;

CREATE TABLE chat_messages (
    sequence bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    id uuid NOT NULL UNIQUE,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    room text NOT NULL,
    sender uuid NOT NULL,
    sender_name text NOT NULL,
    body text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 1000),
    sent_at bigint NOT NULL CHECK (sent_at >= 0)
);
CREATE INDEX chat_room_history ON chat_messages(universe, epoch, room, sequence DESC);

-- Discover conversations without having to scan their retained transcripts.
CREATE TABLE chat_direct_rooms (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    player_low uuid NOT NULL,
    player_high uuid NOT NULL CHECK (player_low < player_high),
    PRIMARY KEY (universe, epoch, player_low, player_high)
);
CREATE INDEX chat_direct_rooms_high ON chat_direct_rooms(universe, epoch, player_high);

CREATE TABLE chat_read_positions (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    player uuid NOT NULL,
    room text NOT NULL,
    -- A monotonic sequence barrier distinguishes even same-millisecond rejoins.
    history_after bigint NOT NULL DEFAULT 0 CHECK (history_after >= 0),
    read_through bigint NOT NULL DEFAULT 0 CHECK (read_through >= history_after),
    PRIMARY KEY (universe, epoch, player, room)
);

-- The alliance writer records affiliation changes before saving the new
-- roster. An existing membership here is a rename; an absent one is a join.
-- Capture this boundary even when an older server handles the roster change.
CREATE FUNCTION reset_joined_chat_history() RETURNS trigger LANGUAGE plpgsql AS $$
DECLARE
    room_key text := 'alliance:' || NEW.alliance::text;
BEGIN
    IF NOT EXISTS (
        SELECT 1 FROM alliance_memberships m WHERE m.universe=NEW.universe
          AND m.epoch=NEW.epoch AND m.player=NEW.player AND m.alliance=NEW.alliance
    ) THEN
        INSERT INTO chat_read_positions(universe,epoch,player,room,history_after,read_through)
        SELECT NEW.universe,NEW.epoch,NEW.player,room_key,
               COALESCE(max(sequence),0),COALESCE(max(sequence),0)
        FROM chat_messages WHERE universe=NEW.universe AND epoch=NEW.epoch AND room=room_key
        ON CONFLICT(universe,epoch,player,room) DO UPDATE
        SET history_after=EXCLUDED.history_after,read_through=EXCLUDED.read_through;
    END IF;
    RETURN NEW;
END
$$;
CREATE TRIGGER joined_chat_history AFTER INSERT ON alliance_affiliation_history
    FOR EACH ROW EXECUTE FUNCTION reset_joined_chat_history();

-- Callers resolve room access in the same snapshot. History, indicators and
-- read acknowledgments must all apply the identical membership and block rules.
CREATE FUNCTION visible_chat_messages(
    u uuid, e uuid, viewer uuid, room_key text, joined_at bigint, window_size integer
) RETURNS SETOF chat_messages LANGUAGE sql STABLE AS $$
    SELECT m.* FROM chat_messages m
    WHERE m.universe=u AND m.epoch=e AND m.room=room_key
      AND m.sent_at>=joined_at
      AND m.sequence>COALESCE((
          SELECT p.history_after FROM chat_read_positions p
          WHERE p.universe=u AND p.epoch=e AND p.player=viewer AND p.room=room_key
      ), 0)
      AND NOT EXISTS (
          SELECT 1 FROM player_blocks b
          WHERE b.universe=u AND b.epoch=e AND
            ((b.blocker=viewer AND b.blocked=m.sender)
              OR (b.blocker=m.sender AND b.blocked=viewer))
      )
    ORDER BY m.sequence DESC LIMIT window_size
$$;
