ALTER TABLE press_turns DROP CONSTRAINT press_turns_purpose_check;
ALTER TABLE press_turns ADD CHECK (purpose IN ('brief','report','followup','edit','publish','feedback'));

-- A bounded batch belongs to an edition, not a lease. An unfinished batch
-- does not acknowledge its letters; the next edition can take them again.
CREATE TABLE press_feedback_batch (
    turn_id uuid NOT NULL REFERENCES press_turns ON DELETE CASCADE,
    letter uuid NOT NULL REFERENCES press_reader_letters ON DELETE CASCADE,
    PRIMARY KEY(turn_id,letter)
);
CREATE TABLE press_editorial_guidance (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes ON DELETE CASCADE,
    epoch uuid NOT NULL,
    desk text NOT NULL CHECK(desk IN ('paper','salvage','community','diplomacy')),
    instruction text NOT NULL CHECK (length(instruction) BETWEEN 1 AND 600),
    letter uuid NOT NULL REFERENCES press_reader_letters ON DELETE CASCADE,
    created_at bigint NOT NULL,
    retired_at bigint,
    retirement text
);
CREATE UNIQUE INDEX press_active_guidance ON press_editorial_guidance(universe,epoch,desk) WHERE retired_at IS NULL;
CREATE TABLE press_feedback_decisions (
    letter uuid PRIMARY KEY REFERENCES press_reader_letters ON DELETE CASCADE,
    -- Preserve the origin ID even if the transient agent turn is pruned.
    turn_id uuid NOT NULL,
    disposition text NOT NULL CHECK(disposition IN ('file','investigate','paper','desk','reinforce')),
    reason text NOT NULL,
    lesson uuid REFERENCES press_editorial_guidance ON DELETE CASCADE,
    dispute uuid REFERENCES press_records ON DELETE CASCADE,
    at_ms bigint NOT NULL
);
CREATE TABLE press_feedback_proofs (
    -- Editorial audit has the lifetime of its lesson, independent of run logs.
    turn_id uuid NOT NULL,
    copy uuid NOT NULL,
    deadline bigint NOT NULL,
    headline text NOT NULL,
    revision integer NOT NULL,
    lesson uuid NOT NULL REFERENCES press_editorial_guidance ON DELETE CASCADE,
    assessment text NOT NULL,
    PRIMARY KEY(turn_id,copy,revision,lesson)
);
