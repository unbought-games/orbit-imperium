-- No clock alone starts this controller. Stopping it never erases an accepted order.
CREATE TABLE s001_warfare (
    universe uuid NOT NULL, epoch uuid NOT NULL, start_ms bigint NOT NULL, end_ms bigint NOT NULL,
    stopped boolean NOT NULL DEFAULT false, installed_at bigint, vigil_at bigint,
    relief jsonb NOT NULL DEFAULT '{}', announced boolean,
    PRIMARY KEY(universe,epoch), CHECK (end_ms>start_ms AND start_ms>=0),
    FOREIGN KEY(universe,epoch) REFERENCES s001_opening ON DELETE CASCADE
);
CREATE FUNCTION s001_warfare_active(u uuid,e uuid) RETURNS boolean LANGUAGE sql STABLE AS $$
    SELECT EXISTS (SELECT FROM s001_warfare w JOIN s001_opening o USING(universe,epoch)
        WHERE (universe,epoch)=(u,e) AND NOT stopped AND s001_opening_beat(u,e)='salvage'
        AND s001_opening_now(o.rehearsal_ms)>=start_ms AND s001_opening_now(o.rehearsal_ms)<end_ms)
$$;
CREATE TABLE s001_warfare_depots (
    universe uuid NOT NULL, epoch uuid NOT NULL, body uuid PRIMARY KEY,
    FOREIGN KEY(universe,epoch) REFERENCES s001_warfare ON DELETE CASCADE
);
CREATE TABLE s001_warfare_orders (
    universe uuid NOT NULL, epoch uuid NOT NULL, source uuid PRIMARY KEY,
    task text NOT NULL, target uuid NOT NULL, player uuid NOT NULL, intent jsonb NOT NULL,
    due_at bigint NOT NULL, expires bigint NOT NULL, evidence uuid, return_at bigint,
    heavy boolean NOT NULL DEFAULT false, launched_at bigint,
    result uuid UNIQUE, refusal text, rejected boolean NOT NULL DEFAULT false, processed boolean NOT NULL DEFAULT false,
    FOREIGN KEY(universe,epoch) REFERENCES s001_warfare ON DELETE CASCADE
);
CREATE INDEX s001_warfare_due ON s001_warfare_orders(universe,epoch,due_at) WHERE NOT processed;
CREATE TABLE s001_warfare_inbound (
    universe uuid NOT NULL, epoch uuid NOT NULL, yard uuid NOT NULL, planet uuid NOT NULL,
    player uuid NOT NULL, arrival bigint NOT NULL, report uuid NOT NULL, cargos bigint NOT NULL,
    PRIMARY KEY(universe,epoch,player,planet,arrival),
    FOREIGN KEY(universe,epoch) REFERENCES s001_warfare ON DELETE CASCADE
);
CREATE TABLE s001_warfare_leads (
    universe uuid NOT NULL, epoch uuid NOT NULL, planet uuid NOT NULL, player uuid NOT NULL,
    observed_at bigint NOT NULL, return_at bigint NOT NULL, ships bigint NOT NULL, ship text NOT NULL,
    escort_mass bigint NOT NULL DEFAULT 0,
    report uuid NOT NULL, source uuid UNIQUE NOT NULL, decided boolean NOT NULL DEFAULT false,
    PRIMARY KEY(universe,epoch,player,planet,return_at),
    FOREIGN KEY(universe,epoch) REFERENCES s001_warfare ON DELETE CASCADE
);
CREATE TABLE s001_warfare_service (
    universe uuid NOT NULL, epoch uuid NOT NULL, source uuid NOT NULL, player uuid NOT NULL,
    role text NOT NULL, at_ms bigint NOT NULL, target uuid NOT NULL, sons boolean NOT NULL, effect jsonb NOT NULL,
    PRIMARY KEY(universe,epoch,source,player,role),
    FOREIGN KEY(universe,epoch) REFERENCES s001_warfare ON DELETE CASCADE
);
