-- An installed migration alone never recruits, announces, or changes an alliance.
CREATE TABLE s001_recruitment (
    universe uuid NOT NULL, epoch uuid NOT NULL,
    start_ms bigint NOT NULL, second_ms bigint NOT NULL,
    stopped boolean NOT NULL DEFAULT false, opened_at bigint,
    PRIMARY KEY (universe,epoch),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE,
    CHECK (start_ms >= 0 AND second_ms/86400000 > start_ms/86400000)
);
CREATE FUNCTION s001_recruiting(u uuid,e uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT FROM s001_recruitment r JOIN s001_opening o USING(universe,epoch)
        WHERE (r.universe,r.epoch)=(u,e) AND NOT stopped AND s001_opening_beat(u,e)='salvage'
        AND s001_opening_now(o.rehearsal_ms)>=r.start_ms)
$$;

CREATE TABLE s001_invitations (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL,
    evidence uuid NOT NULL, reason text NOT NULL CHECK (reason IN ('salvage','battle')),
    message uuid UNIQUE, declined_at bigint,
    PRIMARY KEY (universe,epoch,player),
    FOREIGN KEY (universe,epoch) REFERENCES s001_recruitment ON DELETE CASCADE
);
CREATE TABLE s001_recruits (
    universe uuid NOT NULL, epoch uuid NOT NULL,
    duty text NOT NULL CHECK (duty IN ('fuel','guard')), player uuid NOT NULL,
    fallback boolean NOT NULL, join_command uuid UNIQUE, joined_at bigint, announced_at bigint,
    source uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(), envelope jsonb, fleet uuid UNIQUE,
    rejected boolean NOT NULL DEFAULT false,
    PRIMARY KEY (universe,epoch,duty), UNIQUE(universe,epoch,player),
    FOREIGN KEY (universe,epoch) REFERENCES s001_recruitment ON DELETE CASCADE,
    FOREIGN KEY (universe,player) REFERENCES bot_participation
);
-- The action itself owns its evidence. Never project the current roster onto history.
CREATE TABLE s001_actions (
    universe uuid NOT NULL, epoch uuid NOT NULL, source uuid NOT NULL,
    player uuid NOT NULL, role text NOT NULL, at_ms bigint NOT NULL, target uuid,
    side text NOT NULL CHECK(side IN ('sons','independent')), effect jsonb NOT NULL,
    PRIMARY KEY (universe,epoch,source,player,role),
    FOREIGN KEY (universe,epoch) REFERENCES s001_opening ON DELETE CASCADE,
    CHECK(jsonb_typeof(effect)='object' AND effect ?& ARRAY['quantity','outcome'])
);
CREATE FUNCTION s001_record_action(u uuid,e uuid,src uuid,p uuid,job text,t bigint,dest uuid,facts jsonb)
RETURNS boolean LANGUAGE plpgsql AS $$
BEGIN
    INSERT INTO s001_actions
    SELECT u,e,src,p,job,t,dest,CASE WHEN EXISTS(
        SELECT FROM alliance_affiliation_history h WHERE (h.universe,h.epoch,h.player,h.alliance)=(u,e,p,v.alliance)
            AND h.valid_from<=t AND (h.valid_until IS NULL OR h.valid_until>t)
    ) THEN 'sons' ELSE 'independent' END,facts
    FROM s001_opening_bell v JOIN universes w ON (w.id,w.epoch)=(v.universe,v.epoch)
    JOIN universe_memberships m ON (m.universe,m.player)=(w.id,p)
    WHERE (v.universe,v.epoch)=(u,e)
      AND NOT EXISTS(SELECT FROM bot_participation WHERE universe=u AND player=p)
      AND NOT EXISTS(SELECT FROM s001_opening_actors WHERE universe=u AND epoch=e AND player=p)
    ON CONFLICT DO NOTHING;
    RETURN FOUND;
END $$;
