-- A fresh deployment has no schedule, characters, or observations.
CREATE TABLE s001_opening (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    signal_ms bigint NOT NULL CHECK (signal_ms >= 0),
    dawn_ms bigint NOT NULL CHECK (dawn_ms > signal_ms),
    vigil_ms bigint CHECK (vigil_ms >= signal_ms),
    salvage_ms bigint CHECK (vigil_ms IS NOT NULL AND salvage_ms >= vigil_ms OR salvage_ms IS NULL),
    rehearsal_ms bigint CHECK (rehearsal_ms >= 0),
    PRIMARY KEY (universe, epoch)
);

CREATE FUNCTION s001_opening_now(rehearsal_ms bigint) RETURNS bigint
LANGUAGE sql STABLE AS $$
    SELECT coalesce(rehearsal_ms, floor(extract(epoch FROM statement_timestamp()) * 1000)::bigint)
$$;

CREATE FUNCTION s001_opening_beat(u uuid, e uuid) RETURNS text LANGUAGE sql STABLE AS $$
    SELECT CASE WHEN t >= salvage_ms THEN 'salvage'
                WHEN t >= vigil_ms THEN 'vigil'
                WHEN t >= signal_ms THEN 'signal' END
    FROM s001_opening o JOIN universes w ON (w.id,w.epoch)=(o.universe,o.epoch)
    CROSS JOIN LATERAL (SELECT s001_opening_now(o.rehearsal_ms) AS t) clock
    WHERE (o.universe,o.epoch)=(u,e)
$$;

CREATE TABLE s001_opening_actors (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    role text NOT NULL CHECK (role IN ('tern','recruiter')),
    player uuid NOT NULL,
    inbox_key_digest text UNIQUE,
    PRIMARY KEY (universe,epoch,role),
    UNIQUE (universe,epoch,player),
    FOREIGN KEY (universe,player) REFERENCES universe_memberships(universe,player) ON DELETE CASCADE
);

CREATE TABLE s001_opening_discoveries (
    universe uuid NOT NULL,
    epoch uuid NOT NULL,
    source_id uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    player uuid,
    at_ms bigint NOT NULL,
    radio_command uuid,
    PRIMARY KEY (universe,epoch),
    FOREIGN KEY (universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);

CREATE TABLE s001_opening_replies (
    universe uuid NOT NULL, epoch uuid NOT NULL, role text NOT NULL,
    channel text NOT NULL CHECK (channel IN ('mail','direct','global')),
    inbound uuid NOT NULL, peer uuid NOT NULL,
    command_id uuid NOT NULL UNIQUE, body_digest text NOT NULL,
    PRIMARY KEY (universe,epoch,role,channel,inbound),
    FOREIGN KEY (universe,epoch,role) REFERENCES s001_opening_actors ON DELETE CASCADE
);

-- Only this character's conversations, its direct rooms, and enabled Global.
-- A single visibility predicate protects the inbox, thread and final reply.
CREATE FUNCTION s001_correspondence(u uuid, e uuid, actor uuid, actor_role text)
RETURNS TABLE(channel text, id uuid, peer uuid, sender uuid, body text, at_ms bigint, addressed boolean)
LANGUAGE sql STABLE AS $$
    SELECT m.channel, m.id, m.peer, m.sender, m.body, m.at_ms, m.addressed
    FROM (
        SELECT 'mail'::text AS channel, msg.id,
               CASE WHEN c.player_low=actor THEN c.player_high ELSE c.player_low END AS peer,
               msg.sender, msg.body, msg.sent_at AS at_ms, msg.sender<>actor AS addressed
        FROM conversations c JOIN conversation_messages msg ON msg.conversation=c.id
        LEFT JOIN conversation_player_state s ON s.conversation=c.id AND s.player=actor
        WHERE (c.universe,c.epoch)=(u,e) AND actor IN(c.player_low,c.player_high)
          AND msg.sequence>coalesce(s.hidden_through_sequence,0)
        UNION ALL
        SELECT 'direct',msg.id,
               CASE WHEN r.player_low=actor THEN r.player_high ELSE r.player_low END,
               msg.sender,msg.body,msg.sent_at,msg.sender<>actor
        FROM chat_direct_rooms r JOIN chat_messages msg
          ON (msg.universe,msg.epoch)=(r.universe,r.epoch)
          AND msg.room='direct:'||r.player_low::text||':'||r.player_high::text
        WHERE (r.universe,r.epoch)=(u,e) AND actor IN(r.player_low,r.player_high)
        UNION ALL
        SELECT 'global',msg.id,msg.sender,msg.sender,msg.body,msg.sent_at,
               msg.sender<>actor AND CASE actor_role WHEN 'tern' THEN msg.body ~* '\mtern\M'
                   WHEN 'recruiter' THEN msg.body ~* '\m(sons|recruiter)\M' ELSE false END
        FROM chat_messages msg JOIN universes w ON (w.id,w.epoch)=(msg.universe,msg.epoch)
        WHERE (msg.universe,msg.epoch,msg.room)=(u,e,'global') AND w.global_chat_enabled
    ) m
    WHERE NOT EXISTS (SELECT FROM player_blocks b WHERE (b.universe,b.epoch)=(u,e)
        AND ((b.blocker,b.blocked)=(actor,m.peer) OR (b.blocker,b.blocked)=(m.peer,actor)))
$$;
