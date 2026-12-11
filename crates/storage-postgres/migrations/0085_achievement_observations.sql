-- Private evidence for multi-action rules. Retain game identities across
-- body loss, fleet return and report retention for the enrolled season.
CREATE TABLE achievement_observations (
    universe uuid NOT NULL,
    epoch uuid NOT NULL,
    input uuid NOT NULL,
    kind text NOT NULL,
    player uuid NOT NULL,
    object uuid NOT NULL,
    at_ms bigint NOT NULL,
    phase integer NOT NULL,
    sequence bigint NOT NULL,
    facts jsonb NOT NULL CHECK (jsonb_typeof(facts)='object'),
    PRIMARY KEY (universe,epoch,input,kind,player,object),
    FOREIGN KEY (universe,epoch) REFERENCES achievement_seasons
);
CREATE INDEX achievement_observation_player ON achievement_observations(universe,epoch,player,kind,at_ms);
CREATE INDEX achievement_observation_object ON achievement_observations(universe,epoch,object,kind,at_ms);

-- At most one dock clock per live body. The count is derived from inventory
-- when the garrison changes. A new clock requires a witnessed threshold.
CREATE TABLE achievement_docks (
    body uuid PRIMARY KEY REFERENCES bodies ON DELETE CASCADE,
    player uuid NOT NULL,
    since_ms bigint NOT NULL
);

-- Only unsettled escapes need mutable attribution. A shortage can be linked
-- to several attacks, and a real impact may close several escape attempts.
CREATE TABLE achievement_shortages (
    id uuid PRIMARY KEY,
    body uuid NOT NULL REFERENCES bodies ON DELETE CASCADE,
    player uuid NOT NULL,
    -- Once the original garrison can afford to leave, existing hostile
    -- launches still count but future attackers cannot inherit its shortage.
    accepting boolean NOT NULL DEFAULT true,
    started_at bigint NOT NULL,
    minimum_fuel bigint NOT NULL,
    ships jsonb NOT NULL,
    remaining jsonb NOT NULL,
    attacks uuid[] NOT NULL DEFAULT '{}'
);
CREATE INDEX achievement_shortages_by_body ON achievement_shortages(body);
CREATE UNIQUE INDEX achievement_open_shortage ON achievement_shortages(body) WHERE accepting;
CREATE INDEX achievement_shortages_by_player ON achievement_shortages(player) WHERE accepting;
CREATE INDEX achievement_shortages_by_attack ON achievement_shortages USING gin(attacks);

-- A player can receive a diplomacy grant for shipping to an undefended
-- target's owner. That owner has no participating fleet to index.
CREATE INDEX achievement_battle_defender ON achievement_observations
    (universe,epoch,(facts->>'primary_defender'),at_ms) WHERE kind='pvp-battle';

-- One contact per scanner and body, regardless of the number of probes.
-- Body IDs survive loss in this private history, unlike the current roster.
CREATE TABLE achievement_spy_contacts (
    universe uuid NOT NULL,
    epoch uuid NOT NULL,
    player uuid NOT NULL,
    body uuid NOT NULL,
    target_owner uuid NOT NULL,
    body_kind text NOT NULL,
    galaxy integer NOT NULL,
    system integer NOT NULL,
    first_at bigint NOT NULL,
    last_at bigint NOT NULL,
    last_phase integer NOT NULL,
    last_sequence bigint NOT NULL,
    last_input uuid NOT NULL,
    last_report uuid NOT NULL,
    PRIMARY KEY (universe,epoch,player,body),
    FOREIGN KEY (universe,epoch) REFERENCES achievement_seasons
);
CREATE INDEX achievement_spy_planets ON achievement_spy_contacts(universe,epoch,player,galaxy,system)
    WHERE body_kind='Planet';
CREATE INDEX achievement_delay_window ON achievement_observations(universe,epoch,player,(facts->>'target'),((facts->>'new')::bigint))
    WHERE kind='intel-delay';
