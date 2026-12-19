-- A key authenticates a provider. Only the operator can authorize an issue.
CREATE TABLE press_activation (
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    generation uuid NOT NULL,
    first_deadline bigint NOT NULL,
    intake boolean NOT NULL DEFAULT false,
    enabled boolean NOT NULL DEFAULT false,
    delivery boolean NOT NULL DEFAULT false,
    publication boolean NOT NULL DEFAULT false,
    art boolean NOT NULL DEFAULT false,
    uncapped_first boolean NOT NULL DEFAULT false,
    contact_limit integer NOT NULL DEFAULT 2 CHECK (contact_limit BETWEEN 0 AND 2),
    controls jsonb NOT NULL DEFAULT '{}',
    paused text,
    PRIMARY KEY(universe,epoch),
    CHECK (first_deadline % 86400000 = 43200000 AND (first_deadline / 86400000)%7 IN (0,2,5))
);
ALTER TABLE press_production
    ADD COLUMN generation uuid,
    ADD COLUMN superseded boolean NOT NULL DEFAULT false,
    ADD COLUMN opened_at bigint,
    ADD COLUMN controls jsonb,
    ADD COLUMN approval jsonb,
    ADD COLUMN handoff text,
    ADD COLUMN phase text NOT NULL DEFAULT 'legacy',
    DROP CONSTRAINT press_production_universe_epoch_deadline_key;
CREATE UNIQUE INDEX press_active_deadline ON press_production(universe,epoch,deadline) WHERE NOT superseded;
ALTER TABLE press_turns
    DROP CONSTRAINT press_turns_purpose_check,
    ADD CHECK (purpose IN ('brief','report','followup','edit','publish','feedback',
      'discover','research','pitch','hear','assign','investigate','contacts','write','first_read','proof','revise','mail')),
    ADD COLUMN stage text NOT NULL DEFAULT 'meeting' CHECK(stage IN ('meeting','reporting','writing')),
    ADD COLUMN summary text,
    ADD COLUMN evidence text,
    ADD COLUMN notebook text,
    -- Lineage is not ownership. A production owns all its turns. Resolve
    -- prior contexts only within this production and byline.
    ADD COLUMN parent uuid,
    ADD COLUMN failures integer NOT NULL DEFAULT 0;
ALTER TABLE press_staff ADD COLUMN notebook text NOT NULL DEFAULT '';
CREATE TABLE press_rounds (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    production uuid NOT NULL REFERENCES press_production ON DELETE CASCADE,
    turn_id uuid REFERENCES press_turns ON DELETE CASCADE,
    clipping uuid,
    role text NOT NULL,
    stage text NOT NULL,
    provider text NOT NULL,
    model text NOT NULL,
    effort text NOT NULL,
    started_at timestamptz NOT NULL DEFAULT now(),
    checkpoint jsonb NOT NULL,
    request_id text,
    usage jsonb,
    output jsonb,
    outcome text NOT NULL DEFAULT 'pending',
    CHECK(num_nonnulls(turn_id,clipping)=1)
);
CREATE INDEX press_rounds_turn ON press_rounds(turn_id,started_at);
CREATE INDEX press_rounds_issue ON press_rounds(production,started_at);
CREATE UNIQUE INDEX press_rounds_inflight ON press_rounds(turn_id) WHERE outcome='pending';
CREATE TABLE press_ad_moves (
    source uuid PRIMARY KEY REFERENCES press_records ON DELETE CASCADE,
    previous_deadline bigint NOT NULL,
    next_deadline bigint,
    reason text NOT NULL
);
-- Store the tariff with each receipt. Unknown charges retain the reservation.
ALTER TABLE press_rounds ADD COLUMN reserved_micros bigint NOT NULL,
  ADD COLUMN estimated_micros bigint, ADD COLUMN tariff text NOT NULL DEFAULT 'standard-2026-12';
ALTER TABLE press_activation ADD COLUMN issue_micros bigint NOT NULL DEFAULT 40000000 CHECK(issue_micros>0),
  ADD COLUMN period_micros bigint NOT NULL DEFAULT 350000000 CHECK(period_micros>0),
  ADD COLUMN review_micros bigint NOT NULL DEFAULT 8000000 CHECK(review_micros>=0);
