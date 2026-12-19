-- Personal mail never enters the searchable or quotable press_records archive.
-- Existing Interview and Reply records retain their original attribution terms.
CREATE TABLE press_personal_threads (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    staff uuid NOT NULL REFERENCES press_staff ON DELETE CASCADE,
    player uuid NOT NULL,
    clipping uuid REFERENCES press_records ON DELETE CASCADE,
    deadline bigint NOT NULL,
    from_player boolean NOT NULL,
    body text NOT NULL
);
CREATE TABLE press_private_mail (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    staff uuid NOT NULL REFERENCES press_staff ON DELETE CASCADE,
    player uuid NOT NULL,
    interview uuid NOT NULL,
    at_ms bigint NOT NULL,
    body text NOT NULL
);
CREATE INDEX press_mail_by_staff ON press_private_mail(universe,epoch,staff,at_ms DESC,id);
CREATE INDEX press_mail_by_thread ON press_private_mail(interview,at_ms DESC);
CREATE TABLE press_mutes (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    player uuid NOT NULL,
    PRIMARY KEY(universe,epoch,player)
);
ALTER TABLE press_notices ADD COLUMN declined_at bigint;
CREATE INDEX press_contact_history ON press_notices(universe,epoch,player,at_ms DESC)
    WHERE kind='Interview';

-- A proposal confers no authority. The terminal decision and actual notice
-- commit together under the production row lock. Replays see the same decision.
CREATE TABLE press_contact_proposals (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    production uuid NOT NULL REFERENCES press_production ON DELETE CASCADE,
    generation uuid NOT NULL,
    staff uuid NOT NULL REFERENCES press_staff ON DELETE CASCADE,
    player uuid NOT NULL,
    proposed_at bigint NOT NULL,
    story uuid REFERENCES press_records ON DELETE CASCADE,
    clipping uuid REFERENCES press_records ON DELETE CASCADE,
    interview uuid,
    personal boolean NOT NULL,
    body text NOT NULL CHECK (length(body) BETWEEN 1 AND 320),
    decision jsonb,
    sent_at bigint,
    thread uuid,
    CHECK ((sent_at IS NULL) = (thread IS NULL)),
    CHECK (sent_at IS NULL OR decision IS NOT NULL),
    UNIQUE(production,staff,player,body)
);
CREATE UNIQUE INDEX press_contact_open_once ON press_contact_proposals(production,player)
    WHERE sent_at IS NOT NULL AND interview IS NULL;
CREATE UNIQUE INDEX press_contact_follow_once ON press_contact_proposals(interview)
    WHERE sent_at IS NOT NULL AND interview IS NOT NULL;
CREATE INDEX press_contact_by_thread ON press_contact_proposals(thread) WHERE sent_at IS NOT NULL;

-- A temporary stop must not leave authorized messages waiting for a restart.
CREATE FUNCTION press_expire_contacts() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP='UPDATE' AND (NEW.generation,NEW.enabled,NEW.delivery,NEW.first_deadline,NEW.intake,NEW.paused,NEW.contact_limit)
        IS NOT DISTINCT FROM (OLD.generation,OLD.enabled,OLD.delivery,OLD.first_deadline,OLD.intake,OLD.paused,OLD.contact_limit)
    THEN RETURN NULL;
    END IF;
    UPDATE press_contact_proposals c SET decision='{"suppressed":"activation_changed"}'
    FROM press_production p WHERE c.production=p.id AND p.universe=OLD.universe
      AND p.epoch=OLD.epoch AND c.generation=OLD.generation AND c.decision IS NULL;
    RETURN NULL;
END;
$$;
CREATE TRIGGER press_expire_on_stop AFTER DELETE OR UPDATE OF generation,enabled,delivery,first_deadline,intake,paused,contact_limit
    ON press_activation FOR EACH ROW EXECUTE FUNCTION press_expire_contacts();
