-- Private event index. The worker never connects an analyst to this database.
-- Event provenance survives retention of the source gameplay row, without
-- borrowing a public Observation ID or duplicating a season for each issue.
CREATE TABLE press_history (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    position bigint GENERATED ALWAYS AS IDENTITY,
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    source_key text NOT NULL,
    kind text NOT NULL,
    at_ms bigint NOT NULL,
    available_at bigint NOT NULL CHECK (available_at >= at_ms),
    player uuid,
    flight uuid,
    place text,
    facts jsonb NOT NULL CHECK (jsonb_typeof(facts)='object'),
    UNIQUE (universe,epoch,source_key)
);
CREATE INDEX press_history_time ON press_history(universe,epoch,at_ms,kind);
CREATE INDEX press_history_kind ON press_history(universe,epoch,kind,at_ms);
CREATE INDEX press_history_flight ON press_history(universe,epoch,flight) WHERE flight IS NOT NULL;
CREATE INDEX press_history_player ON press_history(universe,epoch,player,at_ms);
CREATE INDEX press_history_place ON press_history(universe,epoch,place,at_ms) WHERE place IS NOT NULL;

CREATE TABLE press_evidence_releases (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    production uuid NOT NULL UNIQUE REFERENCES press_production ON DELETE CASCADE,
    captured_at bigint NOT NULL,
    cutoff bigint NOT NULL CHECK (cutoff<=captured_at),
    previous_cutoff bigint NOT NULL,
    history_head bigint NOT NULL,
    wire_head bigint NOT NULL,
    version bigint NOT NULL DEFAULT 1,
    refreshed_at bigint NOT NULL DEFAULT 0,
    digest jsonb NOT NULL DEFAULT '{}',
    sample_gaps jsonb NOT NULL DEFAULT '[]'
);
-- A grant never applies to another edition. Save the exact tip revision so an
-- edit or withdrawal cannot authorize a subsequent verification.
CREATE TABLE press_evidence_grants (
    release uuid NOT NULL REFERENCES press_evidence_releases ON DELETE CASCADE,
    event uuid NOT NULL REFERENCES press_history ON DELETE CASCADE,
    tip uuid NOT NULL,
    revision bigint NOT NULL,
    version bigint NOT NULL,
    unlocked_at bigint NOT NULL,
    PRIMARY KEY (release,event,tip)
);
CREATE INDEX press_evidence_grants_by_tip ON press_evidence_grants(release,tip);
