-- The shared desk can search these source records without access to submitter identity.
CREATE TABLE press_records (
    id uuid PRIMARY KEY,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    kind text NOT NULL CHECK(kind IN ('Tip','Dispute','Story','Note','Interview','Reply','Ad','Clipping')),
    at_ms bigint NOT NULL,
    revision bigint NOT NULL DEFAULT 1,
    data jsonb NOT NULL
);
CREATE INDEX press_records_by_time ON press_records(universe,epoch,at_ms DESC,id);
CREATE INDEX press_records_by_kind ON press_records(universe,epoch,kind,at_ms DESC,id);

CREATE TABLE press_source_identities (
    source uuid PRIMARY KEY REFERENCES press_records(id) ON DELETE CASCADE,
    account uuid NOT NULL,
    player uuid NOT NULL
);
CREATE TABLE press_command_receipts (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    actor uuid NOT NULL,
    staff boolean NOT NULL,
    command_id uuid NOT NULL,
    intent_hash text NOT NULL,
    result_id uuid NOT NULL,
    PRIMARY KEY(universe,epoch,actor,staff,command_id)
);
CREATE TABLE press_placements (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    closes_at bigint NOT NULL,
    author uuid NOT NULL,
    source uuid NOT NULL UNIQUE REFERENCES press_records ON DELETE CASCADE,
    PRIMARY KEY(universe,epoch,closes_at,author)
);
CREATE TABLE press_editions (
    id uuid PRIMARY KEY,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    closes_at bigint NOT NULL CHECK (closes_at % 86400000 = 43200000),
    number bigint NOT NULL CHECK (number > 0),
    edition jsonb NOT NULL,
    UNIQUE(universe,epoch,closes_at),
    UNIQUE(universe,epoch,number)
);
CREATE TABLE press_notices (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    sequence bigint GENERATED ALWAYS AS IDENTITY UNIQUE,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    player uuid NOT NULL,
    at_ms bigint NOT NULL,
    read_at bigint,
    subject uuid NOT NULL,
    kind text NOT NULL CHECK(kind IN ('Interview','Edition','Clipping')),
    UNIQUE(universe,epoch,player,kind,subject)
);
CREATE INDEX press_notices_by_recipient ON press_notices(universe,epoch,player,sequence DESC);
CREATE INDEX press_notices_unread ON press_notices(universe,epoch,player) WHERE read_at IS NULL;
CREATE INDEX press_replies_by_interview ON press_records(universe,epoch,(data->>'interview'),at_ms,id) WHERE kind='Reply';
