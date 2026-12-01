-- Votes express a reader's current opinion. A letter remains on file even if
-- its author later changes their vote or withdraws it.
CREATE TABLE press_article_votes (
    clipping uuid NOT NULL REFERENCES press_records(id) ON DELETE CASCADE,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    player uuid NOT NULL,
    vote text NOT NULL CHECK (vote IN ('Up', 'Down')),
    at_ms bigint NOT NULL,
    PRIMARY KEY (clipping, player)
);
CREATE INDEX press_article_votes_activity ON press_article_votes(universe, epoch, at_ms DESC, clipping);

CREATE TABLE press_reader_letters (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    clipping uuid NOT NULL REFERENCES press_records(id) ON DELETE CASCADE,
    body text NOT NULL CHECK (char_length(body) BETWEEN 1 AND 4000),
    passage text CHECK (char_length(passage) BETWEEN 1 AND 1000),
    author_name text,
    dispute uuid REFERENCES press_records(id) ON DELETE CASCADE CHECK (dispute = id),
    may_print boolean NOT NULL,
    at_ms bigint NOT NULL
);
CREATE INDEX press_reader_letters_activity ON press_reader_letters(universe, epoch, at_ms DESC, id DESC);
CREATE INDEX press_reader_letters_clipping ON press_reader_letters(clipping, at_ms DESC, id DESC);

-- This private mapping is excluded from newsroom tools and public responses.
CREATE TABLE press_reader_letter_senders (
    letter uuid PRIMARY KEY REFERENCES press_reader_letters(id) ON DELETE CASCADE,
    account uuid NOT NULL,
    player uuid NOT NULL
);

-- A correction already produces a Dispute and an investigation. Give that same
-- player submission a single stable inbox entry, including submissions made by
-- older server binaries during a rolling upgrade.
CREATE FUNCTION press_retain_player_dispute(submission uuid) RETURNS void
LANGUAGE sql AS $$
    WITH retained AS (
        INSERT INTO press_reader_letters (id,universe,epoch,clipping,body,author_name,dispute,may_print,at_ms)
        SELECT r.id,r.universe,r.epoch,c.id,r.data->>'body',
               CASE WHEN r.data->>'attribution'='Signed' THEN r.data #>> '{author,name}' END,
               r.id,false,GREATEST(r.at_ms,c.at_ms)
        FROM press_source_identities s
        JOIN press_records r ON r.id=s.source AND r.kind='Dispute'
        JOIN press_records c ON c.id=(r.data->>'clipping')::uuid AND c.kind='Clipping'
                             AND (c.universe,c.epoch)=(r.universe,r.epoch)
        WHERE s.source=submission
        ON CONFLICT (id) DO NOTHING
        RETURNING id
    )
    INSERT INTO press_reader_letter_senders(letter,account,player)
    SELECT r.id,s.account,s.player FROM retained r JOIN press_source_identities s ON s.source=r.id;
$$;

CREATE FUNCTION press_copy_player_dispute() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM press_retain_player_dispute(NEW.source);
    RETURN NEW;
END;
$$;
CREATE TRIGGER press_dispute_feedback_after_sender
AFTER INSERT ON press_source_identities
FOR EACH ROW EXECUTE FUNCTION press_copy_player_dispute();

SELECT press_retain_player_dispute(r.id)
FROM press_records r JOIN press_source_identities s ON s.source=r.id WHERE r.kind='Dispute';
