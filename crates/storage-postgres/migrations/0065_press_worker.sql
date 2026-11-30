-- One staff roster and one production schedule per incarnation of a universe.
CREATE TABLE press_staff (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes(id) ON DELETE CASCADE,
    epoch uuid NOT NULL,
    desk text NOT NULL CHECK (desk IN ('editor','salvage','community','diplomacy')),
    byline text NOT NULL,
    persona text NOT NULL,
    hired_at bigint NOT NULL,
    dismissed_at bigint,
    dismissal_reason text
);
CREATE UNIQUE INDEX press_staff_desk ON press_staff(universe,epoch,desk) WHERE dismissed_at IS NULL;

CREATE TABLE press_production (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes(id) ON DELETE CASCADE,
    epoch uuid NOT NULL,
    deadline bigint NOT NULL,
    brief text,
    selection uuid[],
    published boolean NOT NULL DEFAULT false,
    UNIQUE (universe,epoch,deadline)
);
CREATE TABLE press_turns (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    production uuid NOT NULL REFERENCES press_production(id) ON DELETE CASCADE,
    staff uuid NOT NULL REFERENCES press_staff(id) ON DELETE CASCADE,
    purpose text NOT NULL CHECK (purpose IN ('brief','report','followup','edit','publish')),
    cause text NOT NULL,
    assignment text NOT NULL DEFAULT '',
    available_at bigint NOT NULL,
    lease_token uuid,
    lease_until timestamptz,
    retry_after timestamptz,
    attempts integer NOT NULL DEFAULT 0,
    last_failure text,
    finished boolean NOT NULL DEFAULT false,
    history jsonb NOT NULL DEFAULT '[]',
    -- Pending Responses output is saved before any tool effects become visible.
    pending jsonb,
    UNIQUE(production,cause)
);
CREATE INDEX press_turns_available ON press_turns(production,available_at) WHERE NOT finished;
CREATE UNIQUE INDEX press_turn_lease ON press_turns(lease_token) WHERE lease_token IS NOT NULL;

CREATE TABLE press_filed_copy (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    turn_id uuid NOT NULL UNIQUE REFERENCES press_turns(id) ON DELETE CASCADE,
    copy jsonb NOT NULL
);
CREATE TABLE press_tool_receipts (
    turn_id uuid NOT NULL REFERENCES press_turns(id) ON DELETE CASCADE,
    call_id text NOT NULL,
    tool text NOT NULL,
    arguments jsonb NOT NULL,
    result jsonb NOT NULL,
    PRIMARY KEY(turn_id,call_id)
);

-- Shared across replicas using the installation's press provider.
CREATE TABLE press_provider_hold (
    singleton boolean PRIMARY KEY DEFAULT true CHECK(singleton),
    until_at timestamptz NOT NULL,
    reason text NOT NULL
);
