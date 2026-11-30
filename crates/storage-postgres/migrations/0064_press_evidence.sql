-- No FK to mutable entities. A citation survives harvesting, deletion and renaming.
-- All history keys and reads include the epoch. Source keys never leave storage.
CREATE TABLE press_observations (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes(id) ON DELETE CASCADE,
    epoch uuid NOT NULL,
    position bigint GENERATED ALWAYS AS IDENTITY,
    source_key text NOT NULL,
    kind text NOT NULL,
    source text NOT NULL,
    observed_at bigint NOT NULL,
    recorded_at bigint NOT NULL,
    facts jsonb NOT NULL CHECK (jsonb_typeof(facts) = 'object'),
    UNIQUE(universe,epoch,source_key)
);
CREATE INDEX press_observations_timeline ON press_observations(universe,epoch,observed_at DESC,position DESC);

-- Combat is private. Only completed-day universe totals are visible to the press.
CREATE TABLE press_combat_days (
    id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
    universe uuid NOT NULL REFERENCES universes(id) ON DELETE CASCADE,
    epoch uuid NOT NULL,
    day_start bigint NOT NULL,
    battles bigint NOT NULL,
    raids bigint NOT NULL,
    alliance_clashes bigint NOT NULL,
    published_battles bigint NOT NULL DEFAULT 0,
    UNIQUE(universe,epoch,day_start)
);
