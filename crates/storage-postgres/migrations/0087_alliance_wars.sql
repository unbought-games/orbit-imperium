-- Keep the diplomatic record and the participant identities after disbandment.
CREATE TABLE alliance_wars (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    id uuid PRIMARY KEY,
    declarer uuid NOT NULL,
    opponent uuid NOT NULL CHECK (opponent <> declarer),
    declarer_name text NOT NULL,
    declarer_tag text NOT NULL,
    opponent_name text NOT NULL,
    opponent_tag text NOT NULL,
    declared_at bigint NOT NULL,
    starts_at bigint NOT NULL CHECK (starts_at = declared_at + 86400000),
    ends_at bigint NOT NULL CHECK (ends_at BETWEEN declared_at AND starts_at + 1209600000),
    peace_offered_by uuid CHECK (peace_offered_by IN (declarer, opponent)),
    end_reason text CHECK (end_reason IN ('peace','surrender','disbanded')),
    ended_by uuid CHECK (ended_by IN (declarer, opponent)),
    CHECK ((end_reason IS NULL) = (ended_by IS NULL)),
    CHECK (end_reason IS NOT NULL OR ends_at = starts_at + 1209600000),
    CHECK (end_reason IS NULL OR peace_offered_by IS NULL)
);
CREATE INDEX alliance_wars_pair ON alliance_wars
    (universe,epoch,least(declarer,opponent),greatest(declarer,opponent),ends_at DESC);
CREATE INDEX alliance_wars_visible ON alliance_wars (universe,epoch,ends_at);
ALTER TABLE alliance_affiliation_history ADD COLUMN departure_reason text
    CHECK (departure_reason IN ('left','kicked','disbanded','renamed'));

-- The next edition prints each queued public declaration once, even if a
-- declaration raced the previous issue or the newsroom missed a deadline.
CREATE TABLE press_war_declarations (
    war uuid PRIMARY KEY REFERENCES alliance_wars ON DELETE CASCADE,
    clipping uuid REFERENCES press_records,
    body text NOT NULL
);
ALTER TABLE alliance_circulars ADD COLUMN automated boolean NOT NULL DEFAULT false;
