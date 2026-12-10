-- Global definitions. Installing the catalog never enrolls a universe.
CREATE TABLE achievements (
    id text PRIMARY KEY CHECK (id ~ '^[a-z0-9]+(-[a-z0-9]+)*$'),
    name text NOT NULL CHECK (btrim(name) <> ''),
    rarity text NOT NULL CHECK (rarity IN ('Common', 'Uncommon', 'Rare', 'Legendary', 'Mythic')),
    condition text NOT NULL CHECK (btrim(condition) <> ''),
    points integer NOT NULL DEFAULT 0 CHECK (points >= 0),
    traits text[] NOT NULL DEFAULT '{}',
    rewards jsonb NOT NULL DEFAULT '[]' CHECK (jsonb_typeof(rewards) = 'array'),
    revision integer NOT NULL DEFAULT 1 CHECK (revision > 0)
);

-- Epoch-scoped records persist across universe resets, like empire_profiles.
CREATE TABLE achievement_seasons (
    universe uuid NOT NULL,
    epoch uuid NOT NULL,
    earn_enabled boolean NOT NULL DEFAULT false,
    PRIMARY KEY (universe, epoch)
);

-- Store points and the definition revision as awarded. Empire replacement in
-- the same season must not award the lasting profile a second copy.
CREATE TABLE achievement_earnings (
    earning_id uuid NOT NULL UNIQUE DEFAULT gen_random_uuid(),
    achievement_id text NOT NULL REFERENCES achievements,
    profile uuid NOT NULL REFERENCES orbit_profiles,
    universe uuid NOT NULL,
    epoch uuid NOT NULL,
    player uuid NOT NULL REFERENCES empire_profiles,
    earned_at timestamptz NOT NULL,
    points integer NOT NULL CHECK (points >= 0),
    definition_revision integer NOT NULL CHECK (definition_revision > 0),
    evidence jsonb NOT NULL CHECK (jsonb_typeof(evidence) = 'object'),
    PRIMARY KEY (profile, universe, epoch, achievement_id),
    FOREIGN KEY (universe, epoch) REFERENCES achievement_seasons
);
CREATE INDEX achievement_holders_by_season ON achievement_earnings(universe, epoch, achievement_id);

-- Check the earn gate and the historical empire's identity only when a ledger
-- entry is written. Existing player and gameplay tables need no new triggers.
CREATE FUNCTION check_achievement_earning_scope() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    PERFORM 1 FROM achievement_seasons s
    WHERE s.universe = NEW.universe AND s.epoch = NEW.epoch AND s.earn_enabled
    FOR SHARE;
    IF NOT FOUND THEN
        RAISE EXCEPTION 'achievement earning is disabled for this season' USING ERRCODE = '23514';
    END IF;

    PERFORM 1 FROM empire_profiles p
    WHERE (p.player, p.profile, p.universe, p.epoch) =
          (NEW.player, NEW.profile, NEW.universe, NEW.epoch);
    IF NOT FOUND THEN
        RAISE EXCEPTION 'achievement earner does not belong to this profile and season' USING ERRCODE = '23514';
    END IF;
    RETURN NEW;
END $$;
CREATE TRIGGER achievement_earning_scope
    BEFORE INSERT OR UPDATE OF player, profile, universe, epoch ON achievement_earnings
    FOR EACH ROW EXECUTE FUNCTION check_achievement_earning_scope();
