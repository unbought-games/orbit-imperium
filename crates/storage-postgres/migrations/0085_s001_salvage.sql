-- Catalog and receipts are empty until the operator installs this beat.
CREATE TABLE s001_salvage (
    universe uuid NOT NULL, epoch uuid NOT NULL,
    installed_at bigint NOT NULL,
    PRIMARY KEY (universe,epoch),
    FOREIGN KEY (universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);
CREATE TABLE s001_salvage_stations (
    universe uuid NOT NULL, epoch uuid NOT NULL, body uuid NOT NULL,
    PRIMARY KEY (universe,epoch,body),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
CREATE FUNCTION s001_salvage_visible(f jsonb) RETURNS boolean LANGUAGE SQL IMMUTABLE AS $$
    SELECT coalesce((f->>'marker_present')::boolean AND
        (f->>'metal')::numeric+(f->>'crystal')::numeric+coalesce((f->>'deuterium')::numeric,0)>=300000000,false)
$$;

CREATE TABLE s001_salvage_fields (
    universe uuid NOT NULL, epoch uuid NOT NULL, field uuid NOT NULL,
    sponsor uuid NOT NULL, wave integer NOT NULL, tier text NOT NULL CHECK(tier IN ('starter','rich')),
    coordinates jsonb NOT NULL, station uuid, buoy jsonb, generation bigint NOT NULL,
    PRIMARY KEY (universe,epoch,field),
    UNIQUE (universe,epoch,sponsor,wave,tier),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE,
    CHECK ((station IS NOT NULL AND buoy IS NOT NULL) = (tier='starter'))
);
CREATE TABLE s001_salvage_assignments (
    universe uuid NOT NULL, epoch uuid NOT NULL, sponsor uuid NOT NULL, wave int NOT NULL,
    tier text NOT NULL CHECK(tier IN ('starter','rich')), field uuid NOT NULL,
    PRIMARY KEY(universe,epoch,sponsor,wave,tier),
    FOREIGN KEY(universe,epoch,field) REFERENCES s001_salvage_fields ON DELETE CASCADE
);
CREATE TABLE s001_salvage_relief (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL,
    body uuid NOT NULL, source uuid NOT NULL, at_ms bigint NOT NULL,
    PRIMARY KEY (universe,epoch,player),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
CREATE TABLE s001_salvage_recoveries (
    universe uuid NOT NULL, epoch uuid NOT NULL, field uuid NOT NULL, player uuid NOT NULL,
    fleet uuid NOT NULL UNIQUE, harvest_report uuid NOT NULL UNIQUE, harvested jsonb NOT NULL, discovered_at bigint NOT NULL,
    artifact text CHECK (artifact IN ('bearing','tile','reel')),
    return_report uuid UNIQUE, returned_at bigint,
    used_source uuid, used_at bigint,
    PRIMARY KEY (universe,epoch,player,field),
    FOREIGN KEY (universe,epoch,field) REFERENCES s001_salvage_fields ON DELETE CASCADE,
    CHECK ((return_report IS NULL) = (returned_at IS NULL)),
    CHECK ((used_source IS NULL) = (used_at IS NULL)),
    CHECK (used_source IS NULL OR (returned_at IS NOT NULL AND artifact IS NOT NULL))
);
CREATE TABLE s001_salvage_buoys (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL, report uuid NOT NULL UNIQUE,
    PRIMARY KEY (universe,epoch,player),
    FOREIGN KEY (report) REFERENCES s001_salvage_recoveries(harvest_report) ON DELETE CASCADE
);
CREATE TABLE s001_salvage_hunts (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL,
    report uuid NOT NULL, body uuid NOT NULL, fleet uuid NOT NULL, loot jsonb NOT NULL,
    escort_loss boolean NOT NULL, debris jsonb NOT NULL, message uuid,
    PRIMARY KEY (universe,epoch,player),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
CREATE TABLE s001_salvage_mounts (
    universe uuid NOT NULL, epoch uuid NOT NULL, player uuid NOT NULL,
    first_angle int NOT NULL CHECK(first_angle IN (1,3)),
    artifact uuid NOT NULL UNIQUE REFERENCES s001_salvage_recoveries(harvest_report) ON DELETE CASCADE,
    PRIMARY KEY(universe,epoch,player)
);
CREATE TABLE s001_salvage_surveys (
    universe uuid NOT NULL, epoch uuid NOT NULL, fleet uuid PRIMARY KEY, player uuid NOT NULL,
    angle int NOT NULL CHECK(angle BETWEEN 1 AND 4), tile uuid, launched_at bigint NOT NULL,
    observation_at bigint NOT NULL, settled_at bigint, completed boolean, report uuid,
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
CREATE UNIQUE INDEX s001_tile_in_flight ON s001_salvage_surveys(tile) WHERE settled_at IS NULL;
CREATE TABLE s001_salvage_fixes (
    universe uuid NOT NULL, epoch uuid NOT NULL, angle int NOT NULL CHECK(angle BETWEEN 1 AND 4),
    fleet uuid NOT NULL REFERENCES s001_salvage_surveys ON DELETE CASCADE,
    PRIMARY KEY(universe,epoch,angle)
);
CREATE TABLE s001_salvage_leads (
    universe uuid NOT NULL, epoch uuid NOT NULL, fleet uuid NOT NULL, player uuid NOT NULL,
    source uuid NOT NULL UNIQUE REFERENCES s001_salvage_recoveries(harvest_report) ON DELETE CASCADE,
    decoded_at bigint NOT NULL, destination jsonb NOT NULL, arrival bigint NOT NULL,
    PRIMARY KEY(universe,epoch,fleet)
);
CREATE TABLE s001_salvage_supply (
    radio_checked_at bigint,
    universe uuid NOT NULL, epoch uuid NOT NULL, PRIMARY KEY(universe,epoch),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
CREATE TABLE s001_salvage_runs (
    universe uuid NOT NULL, epoch uuid NOT NULL, shift int NOT NULL, source uuid NOT NULL UNIQUE,
    origin uuid NOT NULL, destination uuid NOT NULL, owner uuid NOT NULL,
    fleet uuid UNIQUE, rejected boolean NOT NULL DEFAULT false,
    PRIMARY KEY(universe,epoch,shift),
    FOREIGN KEY (universe,epoch) REFERENCES s001_salvage ON DELETE CASCADE
);
